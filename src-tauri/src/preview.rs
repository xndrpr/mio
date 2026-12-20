//! Seek-bar thumbnails.
//!
//! A worker thread owns a second, silent mpv instance on the same stream and renders
//! frames through the libmpv **OpenGL** render API into an offscreen framebuffer — the
//! same GPU path as the main player, so Dolby Vision / HDR colours are correct and
//! decoding uses VideoToolbox. Each slot is delivered once to the webview, which
//! owns the pixel cache. Pointer motion only needs IPC when a slot is missing.

use std::ffi::{c_char, c_void, CString};
use std::ptr;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use libmpv2::{events::Event, Mpv};
use libmpv2_sys as sys;

pub const W: i32 = 256;
pub const H: i32 = 144;
/// Upper bound on thumbnails per file (memory: 256×144×4 ≈ 147 KB each).
pub const MAX_THUMBS: u32 = 240;

// ---- Minimal CGL / GL bindings (OpenGL.framework is linked in build.rs) ----
unsafe extern "C" {
    fn CGLChoosePixelFormat(attribs: *const i32, pix: *mut *mut c_void, npix: *mut i32) -> i32;
    fn CGLCreateContext(pix: *mut c_void, share: *mut c_void, ctx: *mut *mut c_void) -> i32;
    fn CGLDestroyPixelFormat(pix: *mut c_void) -> i32;
    fn CGLSetCurrentContext(ctx: *mut c_void) -> i32;
    fn CGLDestroyContext(ctx: *mut c_void) -> i32;
    fn glGenFramebuffers(n: i32, ids: *mut u32);
    fn glBindFramebuffer(target: u32, fb: u32);
    fn glGenTextures(n: i32, ids: *mut u32);
    fn glBindTexture(target: u32, id: u32);
    fn glTexParameteri(target: u32, pname: u32, param: i32);
    fn glTexImage2D(t: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, fmt: u32, ty: u32, data: *const c_void);
    fn glFramebufferTexture2D(target: u32, attach: u32, textarget: u32, tex: u32, level: i32);
    fn glCheckFramebufferStatus(target: u32) -> u32;
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, fmt: u32, ty: u32, data: *mut c_void);
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_RGBA8: i32 = 0x8058;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_LINEAR: i32 = 0x2601;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe { dlsym(RTLD_DEFAULT, name) }
}

/// One headless GL context + FBO + mpv render context. Lives on the worker thread only.
struct Renderer {
    cgl: *mut c_void,
    fbo: u32,
    rctx: *mut sys::mpv_render_context,
    mpv: Mpv,
}

impl Renderer {
    fn open(url: &str) -> Result<Self, String> {
        unsafe {
            // Offscreen GL 3.2 core context: profile 3.2 core, accelerated, offline renderers.
            let attrs: [i32; 6] = [99, 0x3200, 73, 96, 0, 0];
            let mut pix = ptr::null_mut();
            let mut npix = 0;
            if CGLChoosePixelFormat(attrs.as_ptr(), &mut pix, &mut npix) != 0 || pix.is_null() {
                return Err("no GL pixel format".into());
            }
            let mut cgl = ptr::null_mut();
            let rc = CGLCreateContext(pix, ptr::null_mut(), &mut cgl);
            CGLDestroyPixelFormat(pix);
            if rc != 0 || cgl.is_null() {
                return Err("no GL context".into());
            }
            CGLSetCurrentContext(cgl);

            let (mut fbo, mut tex) = (0u32, 0u32);
            glGenTextures(1, &mut tex);
            glBindTexture(GL_TEXTURE_2D, tex);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, ptr::null());
            glGenFramebuffers(1, &mut fbo);
            glBindFramebuffer(GL_FRAMEBUFFER, fbo);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
            if glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE {
                CGLSetCurrentContext(ptr::null_mut());
                CGLDestroyContext(cgl);
                return Err("framebuffer incomplete".into());
            }

            let mpv = Mpv::with_initializer(|i| {
                i.set_option("config", "no")?;
                i.set_option("load-scripts", "no")?;
                i.set_option("terminal", "no")?;
                i.set_option("vo", "libmpv")?;
                i.set_option("hwdec", "videotoolbox")?;
                i.set_option("aid", "no")?;
                i.set_option("sid", "no")?;
                i.set_option("pause", "yes")?;
                i.set_option("keep-open", "always")?;
                i.set_option("hr-seek", "no")?; // nearest keyframe: one GOP per thumbnail
                // A paused random-access decoder should never fill a playback buffer
                // on every HTTP range seek. Leave bandwidth to the main player.
                i.set_option("cache", "no")?;
                i.set_option("stream-buffer-size", "64KiB")?;
                i.set_option("demuxer-max-bytes", "1MiB")?;
                i.set_option("vd-lavc-threads", 1i64)?;
                i.set_option("demuxer-readahead-secs", 0i64)?;
                i.set_option("ytdl", "no")?;
                i.set_option("osd-level", 0i64)?;
                i.set_option("input-default-bindings", "no")?;
                Ok(())
            })
            .map_err(|e| e.to_string())?;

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
            let mut rctx = ptr::null_mut();
            if sys::mpv_render_context_create(&mut rctx, mpv.ctx.as_ptr(), params.as_mut_ptr()) < 0 || rctx.is_null() {
                CGLSetCurrentContext(ptr::null_mut());
                CGLDestroyContext(cgl);
                return Err("render context failed".into());
            }
            let r = Renderer { cgl, fbo, rctx, mpv };
            r.mpv.command("loadfile", &[url, "replace"]).map_err(|e| e.to_string())?;
            r.wait(Duration::from_secs(25), |e| matches!(e, Event::FileLoaded))?;
            // Consume the initial frame and restart before issuing any seeks.
            r.wait_for_frame(false)?;
            Ok(r)
        }
    }

    fn wait(&self, timeout: Duration, want: impl Fn(&Event) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            match self.mpv.wait_event(0.05) {
                Some(Ok(ev)) if want(&ev) => return Ok(()),
                Some(Ok(Event::EndFile(_))) | Some(Ok(Event::Shutdown)) => return Err("stream ended".into()),
                Some(Err(e)) => return Err(e.to_string()),
                _ => {}
            }
        }
        Err("timed out".into())
    }

    fn duration(&self) -> f64 {
        self.mpv.get_property::<f64>("duration").unwrap_or(0.0)
    }

    /// Four bytes reserved for the slot, then RGBA, top row first.
    fn frame(&mut self, time: f64) -> Result<Vec<u8>, String> {
        self.mpv
            .command("seek", &[&format!("{time:.2}"), "absolute+keyframes"])
            .map_err(|e| e.to_string())?;
        self.wait_for_frame(true)?;
        // Reserve a four-byte slot prefix for the binary channel. glReadPixels
        // already synchronizes the readback, so no extra GPU fence is needed.
        let mut packet = vec![0u8; 4 + (W * H * 4) as usize];
        unsafe {
            glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
            glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, packet[4..].as_mut_ptr().cast());
        }
        Ok(packet)
    }

    // mpv can wait for the renderer before reporting PlaybackRestart. Service
    // redraws while waiting and pair the restart with this seek, not the last one.
    fn wait_for_frame(&self, seek: bool) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut started = !seek;
        let mut rendered = false;
        let mut restarted = false;
        while Instant::now() < deadline {
            match self.mpv.wait_event(0.002) {
                Some(Ok(Event::Seek)) => started = true,
                Some(Ok(Event::PlaybackRestart)) if started => restarted = true,
                Some(Ok(Event::EndFile(_) | Event::Shutdown)) => return Err("stream ended".into()),
                Some(Err(e)) => return Err(e.to_string()),
                _ => {}
            }
            let flags = unsafe { sys::mpv_render_context_update(self.rctx) };
            if flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0 {
                self.draw()?;
                rendered = started;
            }
            if restarted && rendered {
                return Ok(());
            }
        }
        Err("thumbnail timed out".into())
    }

    fn draw(&self) -> Result<(), String> {
        let mut fbo = sys::mpv_opengl_fbo { fbo: self.fbo as i32, w: W, h: H, internal_format: 0 };
        let mut flip: i32 = 0; // FBO read back with glReadPixels → rows come out top-first
        let mut rp = [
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
        if unsafe { sys::mpv_render_context_render(self.rctx, rp.as_mut_ptr()) } < 0 {
            return Err("render failed".into());
        }
        Ok(())
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            sys::mpv_render_context_free(self.rctx);
            CGLSetCurrentContext(ptr::null_mut());
            CGLDestroyContext(self.cgl);
        }
        // `self.mpv` drops afterwards → mpv_terminate_destroy.
    }
}

#[derive(Default)]
struct Shared {
    stop: bool,
    buffering: bool,
    ahead: bool,
    // One replaceable request, so fast scrubbing can't build a queue of old seeks.
    want: Option<u32>,
}

type Control = Arc<(Mutex<Shared>, Condvar)>;

pub struct Thumbnails {
    pub id: u32,
    shared: Control,
}

impl Thumbnails {
    pub fn start(
        url: String,
        id: u32,
        slots: u32,
        send: impl Fn(Vec<u8>) -> bool + Send + 'static,
    ) -> Result<Self, String> {
        let shared = Control::default();
        let control = shared.clone();
        std::thread::Builder::new()
            .name("mio-thumbnails".into())
            .spawn(move || {
                if let Err(e) = worker(&url, slots, &control, &send) {
                    eprintln!("[mio] thumbnails unavailable: {e}");
                    send(Vec::new());
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { id, shared })
    }

    pub fn request(&self, slot: Option<u32>, buffering: bool, ahead: bool) {
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        s.want = slot;
        s.buffering = buffering;
        s.ahead = ahead;
        cv.notify_one();
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_one();
    }
}

/// Cover the entire timeline early, then repeatedly halve the gaps.
fn coarse_to_fine(n: u32) -> Vec<u32> {
    let mut order = Vec::with_capacity(n as usize);
    if n > 0 {
        order.push(0);
    }
    let mut stride = n.next_power_of_two() / 2;
    while stride > 0 {
        order.extend((stride..n).step_by(2 * stride as usize));
        stride /= 2;
    }
    order
}

fn worker(url: &str, slots: u32, shared: &Control, send: &impl Fn(Vec<u8>) -> bool) -> Result<(), String> {
    let mut renderer = Renderer::open(url)?;
    let dur = renderer.duration();
    if !dur.is_finite() || dur <= 0.0 {
        return Err("no video duration".into());
    }
    let step = dur / slots as f64;
    let mut order = coarse_to_fine(slots).into_iter();
    let mut ready = vec![false; slots as usize];
    let mut completed = 0;
    let mut failures = 0;
    let remote = url.starts_with("http:") || url.starts_with("https:");
    let (lock, cv) = &**shared;
    loop {
        let slot = {
            let s = lock.lock().unwrap();
            let mut s = cv.wait_while(s, |s| s.buffering && !s.stop).unwrap();
            if s.stop {
                return Ok(());
            }
            let missing = |&i: &u32| i < slots && !ready[i as usize];
            let Some(slot) = s.want.take().filter(missing).or_else(|| order.find(missing)) else {
                return Ok(());
            };
            slot
        };
        let time = if slot == 0 { (step * 0.5).min(4.0) } else { slot as f64 * step };
        match renderer.frame(time) {
            Ok(mut packet) => {
                if lock.lock().unwrap().stop {
                    return Ok(());
                }
                packet[..4].copy_from_slice(&slot.to_le_bytes());
                if !send(packet) {
                    return Ok(());
                }
                ready[slot as usize] = true;
                completed += 1;
                failures = 0;
            }
            Err(e) => {
                failures += 1;
                if failures >= 3 {
                    return Err(e);
                }
            }
        }
        // After the first overview, pace network reads while the movie builds
        // its buffer. A hover or a healthy playback buffer lifts the delay.
        if remote && completed >= 8 && completed < slots {
            let s = lock.lock().unwrap();
            let _ = cv.wait_timeout_while(s, Duration::from_millis(180), |s| {
                !s.stop && !s.ahead && s.want.is_none()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarse_to_fine_covers_every_slot_once() {
        for n in 1..=MAX_THUMBS {
            let mut order = coarse_to_fine(n);
            assert_eq!(order[0], 0);
            order.sort_unstable();
            assert_eq!(order, (0..n).collect::<Vec<_>>());
        }
        assert_eq!(&coarse_to_fine(240)[..4], &[0, 128, 64, 192]);
    }

    #[test]
    fn latest_hover_wins_and_drop_signals_stop() {
        let shared = Control::default();
        let th = Thumbnails { id: 1, shared: shared.clone() };
        th.request(Some(3), false, true);
        th.request(Some(11), true, false);
        {
            let state = shared.0.lock().unwrap();
            assert_eq!(state.want, Some(11));
            assert!(state.buffering);
            assert!(!state.ahead);
        }
        th.request(None, true, false);
        assert_eq!(shared.0.lock().unwrap().want, None);
        drop(th);
        assert!(shared.0.lock().unwrap().stop);
    }

    /// Set MIO_PREVIEW_CLIP to a seekable video with motion (file or HTTP URL).
    /// Run cargo test --lib preview -- --include-ignored --nocapture.
    #[test]
    #[ignore]
    fn renders_real_frames_on_the_gpu() {
        let url = std::env::var("MIO_PREVIEW_CLIP").unwrap();
        let started = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        let th = Thumbnails::start(url, 1, 20, move |data| tx.send(data).is_ok()).unwrap();
        th.request(Some(14), false, true);
        let mut seen = vec![];
        let mut first = Vec::new();
        let mut changed = false;
        for _ in 0..20 {
            let data = rx.recv_timeout(Duration::from_secs(30)).unwrap();
            assert_eq!(data.len(), 4 + (W * H * 4) as usize);
            let slot = u32::from_le_bytes(data[..4].try_into().unwrap());
            assert!(!seen.contains(&slot));
            if seen.is_empty() {
                assert_eq!(slot, 14);
                first.extend_from_slice(&data[4..]);
                println!("first hover after {:?}", started.elapsed());
            }
            changed |= data[4..] != first;
            seen.push(slot);
        }
        assert!(changed, "decoder kept returning the same image");
        println!("20 thumbnails after {:?}", started.elapsed());
    }
}
