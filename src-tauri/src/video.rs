#![allow(deprecated)] // OpenGL is deprecated on macOS but is what libmpv's render API supports.
//! In-window video surface for mpv on macOS.
//!
//! mpv can't embed into a foreign NSView on macOS (`--wid` is X11/Win32/Android
//! only), so we use the libmpv render API: an NSOpenGLView is inserted *behind*
//! the transparent WKWebView, and a dedicated render thread draws mpv frames
//! into its GL context whenever mpv signals a new frame.

use std::ffi::{c_char, c_void, CString};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use libmpv2::Mpv;
use libmpv2_sys as sys;
use tauri::{AppHandle, Manager};

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

/// Raw pointer that may cross threads; we guarantee correct usage manually.
#[derive(Clone, Copy)]
struct SendPtr(usize);
unsafe impl Send for SendPtr {}

#[derive(Default)]
struct Signal {
    pending: Mutex<bool>,
    cv: Condvar,
}
impl Signal {
    fn notify(&self) {
        *self.pending.lock().unwrap() = true;
        self.cv.notify_one();
    }
    fn wait(&self, timeout: Duration) {
        let mut p = self.pending.lock().unwrap();
        if !*p {
            p = self.cv.wait_timeout(p, timeout).unwrap().0;
        }
        *p = false;
    }
}

pub struct VideoSurface {
    view: SendPtr,
    signal: Arc<Signal>,
    stop: Arc<AtomicBool>,
    /// (width << 32) | height, in physical pixels.
    size: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

fn pack(w: u32, h: u32) -> u64 {
    ((w as u64) << 32) | h as u64
}

impl VideoSurface {
    /// Create the GL view (on the main thread) and start the render thread.
    pub fn new(app: &AppHandle, mpv: Arc<Mpv>) -> Result<Self, String> {
        let win = app.get_webview_window("main").ok_or("no main window")?;
        let content = win.ns_view().map_err(|e| e.to_string())? as usize;
        let phys = win.inner_size().map_err(|e| e.to_string())?;
        let size = Arc::new(AtomicU64::new(pack(phys.width, phys.height)));

        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(unsafe { create_gl_view(content) });
        })
        .map_err(|e| e.to_string())?;
        let (view, gl_ctx) = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| e.to_string())?
            .ok_or("could not create an OpenGL view")?;

        let signal = Arc::new(Signal::default());
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (signal, stop, size) = (signal.clone(), stop.clone(), size.clone());
            let ctx = SendPtr(gl_ctx);
            std::thread::Builder::new()
                .name("mio-render".into())
                .spawn(move || unsafe { render_loop(mpv, ctx, signal, stop, size) })
                .map_err(|e| e.to_string())?
        };

        Ok(Self { view: SendPtr(view), signal, stop, size, thread: Some(thread) })
    }

    pub fn resize(&self, w: u32, h: u32) {
        self.size.store(pack(w, h), Ordering::Relaxed);
        self.signal.notify();
    }

    /// Stop rendering and free the mpv render context. Must run before mpv is destroyed.
    pub fn shutdown(mut self, app: &AppHandle) {
        self.stop.store(true, Ordering::SeqCst);
        self.signal.notify();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let view = self.view;
        let _ = app.run_on_main_thread(move || unsafe {
            use objc2::rc::Retained;
            use objc2_app_kit::NSOpenGLView;
            if let Some(v) = Retained::from_raw(view.0 as *mut NSOpenGLView) {
                v.removeFromSuperview();
            }
        });
    }
}

/// Returns (retained NSOpenGLView*, retained NSOpenGLContext*).
unsafe fn create_gl_view(content: usize) -> Option<(usize, usize)> {
    use objc2::{rc::Retained, MainThreadMarker};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSOpenGLPixelFormat, NSOpenGLView, NSView, NSWindowOrderingMode,
    };

    let mtm = MainThreadMarker::new()?;
    let content: &NSView = unsafe { &*(content as *const NSView) };

    // NSOpenGLPFA* constants.
    let mut attrs: [u32; 10] = [
        99, 0x3200, // OpenGLProfile = 3.2 Core
        5,  // DoubleBuffer
        73, // Accelerated
        96, // AllowOfflineRenderers
        8, 24, // ColorSize
        11, 8, // AlphaSize
        0,
    ];
    let pf = unsafe {
        NSOpenGLPixelFormat::initWithAttributes(mtm.alloc(), ptr::NonNull::new(attrs.as_mut_ptr())?)
    }?;
    let view = NSOpenGLView::initWithFrame_pixelFormat(mtm.alloc(), content.bounds(), Some(&pf))?;
    view.setWantsBestResolutionOpenGLSurface(true);
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
    let ctx = view.openGLContext()?;
    Some((Retained::into_raw(view) as usize, Retained::into_raw(ctx) as usize))
}

unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe { dlsym(RTLD_DEFAULT, name) }
}

unsafe extern "C" fn on_update(ctx: *mut c_void) {
    let signal = unsafe { &*(ctx as *const Signal) };
    signal.notify();
}

unsafe fn render_loop(
    mpv: Arc<Mpv>,
    gl_ctx: SendPtr,
    signal: Arc<Signal>,
    stop: Arc<AtomicBool>,
    size: Arc<AtomicU64>,
) {
    use objc2::rc::Retained;
    use objc2_app_kit::NSOpenGLContext;

    let Some(gl) = (unsafe { Retained::from_raw(gl_ctx.0 as *mut NSOpenGLContext) }) else { return };
    gl.makeCurrentContext();

    // Create the render context with the GL context current on this thread.
    let api = CString::new("opengl").unwrap();
    let mut init = sys::mpv_opengl_init_params {
        get_proc_address: Some(get_proc_address),
        get_proc_address_ctx: ptr::null_mut(),
    };
    let mut params = [
        sys::mpv_render_param {
            type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
            data: api.as_ptr() as *mut c_void,
        },
        sys::mpv_render_param {
            type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
            data: &mut init as *mut _ as *mut c_void,
        },
        sys::mpv_render_param { type_: 0, data: ptr::null_mut() },
    ];
    let mut rctx: *mut sys::mpv_render_context = ptr::null_mut();
    let rc = unsafe { sys::mpv_render_context_create(&mut rctx, mpv.ctx.as_ptr(), params.as_mut_ptr()) };
    if rc < 0 || rctx.is_null() {
        eprintln!("[mio] mpv_render_context_create failed: {rc}");
        NSOpenGLContext::clearCurrentContext();
        return;
    }
    unsafe {
        sys::mpv_render_context_set_update_callback(
            rctx,
            Some(on_update),
            Arc::as_ptr(&signal) as *mut c_void,
        );
    }

    let mut last_size = 0u64;
    while !stop.load(Ordering::SeqCst) {
        signal.wait(Duration::from_millis(500));
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let packed = size.load(Ordering::Relaxed);
        let resized = packed != last_size;
        last_size = packed;
        let flags = unsafe { sys::mpv_render_context_update(rctx) };
        if flags & (sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64) == 0 && !resized {
            continue;
        }
        let (w, h) = ((packed >> 32) as i32, (packed & 0xffff_ffff) as i32);
        if w <= 0 || h <= 0 {
            continue;
        }
        let mut fbo = sys::mpv_opengl_fbo { fbo: 0, w, h, internal_format: 0 };
        let mut flip: i32 = 1;
        let mut rparams = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                data: &mut fbo as *mut _ as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                data: &mut flip as *mut _ as *mut c_void,
            },
            sys::mpv_render_param { type_: 0, data: ptr::null_mut() },
        ];
        unsafe {
            sys::mpv_render_context_render(rctx, rparams.as_mut_ptr());
        }
        gl.flushBuffer();
        unsafe { sys::mpv_render_context_report_swap(rctx) };
    }

    unsafe {
        sys::mpv_render_context_set_update_callback(rctx, None, ptr::null_mut());
        sys::mpv_render_context_free(rctx);
    }
    NSOpenGLContext::clearCurrentContext();
}
