//! Seek-bar thumbnails.
//!
//! A worker thread owns a second, silent mpv instance on the same stream and renders
//! frames through the libmpv **OpenGL** render API into an offscreen framebuffer — the
//! same GPU path as the main player, so Dolby Vision / HDR colours are correct and
//! decoding uses VideoToolbox. Once started it fills a thumbnail strip in the background
//! (coarse → fine, gently paced); a hover request jumps the queue. `request()` always
//! answers immediately with the nearest thumbnail that's ready.

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::ptr;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use libmpv2::{events::Event, Mpv};
use libmpv2_sys as sys;

pub const W: i32 = 256;
pub const H: i32 = 144;
/// Upper bound on thumbnails per file (memory: 256×144×4 ≈ 147 KB each).
const MAX_THUMBS: f64 = 240.0;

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
    fn glFinish();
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
                i.set_option("cache", "yes")?;
                i.set_option("demuxer-max-bytes", "24MiB")?;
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

    /// RGBA, top row first.
    fn frame(&mut self, time: f64) -> Result<Vec<u8>, String> {
        self.mpv
            .command("seek", &[&format!("{time:.2}"), "absolute+keyframes"])
            .map_err(|e| e.to_string())?;
        self.wait(Duration::from_secs(12), |e| matches!(e, Event::PlaybackRestart))?;
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let flags = unsafe { sys::mpv_render_context_update(self.rctx) };
            if flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0 || Instant::now() > deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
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
        let mut px = vec![0u8; (W * H * 4) as usize];
        unsafe {
            if sys::mpv_render_context_render(self.rctx, rp.as_mut_ptr()) < 0 {
                return Err("render failed".into());
            }
            glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
            glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, px.as_mut_ptr() as *mut c_void);
            glFinish();
        }
        Ok(px)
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

// ---- Shared state between the worker and requests ----

#[derive(Default)]
struct Shared {
    stop: bool,
    failed: bool,
    /// Seconds per thumbnail slot (0 until the file is loaded).
    step: f64,
    thumbs: HashMap<u32, Vec<u8>>,
    /// Most recent hover, in seconds.
    want: Option<f64>,
    /// Background fill order (slot indices), coarse to fine.
    order: Vec<u32>,
    next: usize,
}

pub struct Thumbnails {
    pub url: String,
    shared: Arc<(Mutex<Shared>, Condvar)>,
}

fn coarse_to_fine(n: u32) -> Vec<u32> {
    let mut seen = vec![false; n as usize];
    let mut out = Vec::with_capacity(n as usize);
    for d in [32u32, 16, 8, 4, 2, 1] {
        for i in (0..n).step_by(d as usize) {
            if !seen[i as usize] {
                seen[i as usize] = true;
                out.push(i);
            }
        }
    }
    out
}

impl Thumbnails {
    pub fn start(url: &str) -> Self {
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let s = shared.clone();
        let u = url.to_string();
        std::thread::Builder::new()
            .name("mio-thumbnails".into())
            .spawn(move || worker(&u, s))
            .expect("spawn thumbnail worker");
        Thumbnails { url: url.to_string(), shared }
    }

    /// Nearest ready thumbnail to `time` as (slot time, RGBA); also prioritises `time`.
    /// A negative time only asks (no hover), e.g. to warm the strip up.
    pub fn request(&self, time: f64) -> Option<(f64, Vec<u8>)> {
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        if time >= 0.0 {
            s.want = Some(time);
            cv.notify_all();
        }
        if s.step <= 0.0 || s.thumbs.is_empty() || time < 0.0 {
            return None;
        }
        let slot = (time / s.step).round() as i64;
        let best = s.thumbs.keys().min_by_key(|k| (**k as i64 - slot).abs())?;
        Some((*best as f64 * s.step, s.thumbs[best].clone()))
    }

    pub fn failed(&self) -> bool {
        self.shared.0.lock().unwrap().failed
    }

    fn ready(&self) -> usize {
        self.shared.0.lock().unwrap().thumbs.len()
    }

    pub fn stop(&self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_all();
    }
}

impl Drop for Thumbnails {
    fn drop(&mut self) {
        self.stop();
    }
}

fn worker(url: &str, shared: Arc<(Mutex<Shared>, Condvar)>) {
    let (lock, cv) = &*shared;
    let mut r = match Renderer::open(url) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[mio] thumbnails unavailable: {e}");
            lock.lock().unwrap().failed = true;
            return;
        }
    };
    {
        let dur = r.duration();
        let mut s = lock.lock().unwrap();
        s.step = (dur / MAX_THUMBS).max(6.0);
        let n = if dur > 0.0 { (dur / s.step).floor() as u32 + 1 } else { 0 };
        s.order = coarse_to_fine(n);
    }

    loop {
        // Next job: the hovered slot first, otherwise the background order.
        let (slot, step, from_hover) = {
            let mut s = lock.lock().unwrap();
            loop {
                if s.stop {
                    return;
                }
                if let Some(t) = s.want.take() {
                    let slot = (t / s.step).round() as u32;
                    if !s.thumbs.contains_key(&slot) {
                        break (slot, s.step, true);
                    }
                }
                while s.next < s.order.len() && s.thumbs.contains_key(&s.order[s.next]) {
                    s.next += 1;
                }
                if s.next < s.order.len() {
                    let slot = s.order[s.next];
                    s.next += 1;
                    break (slot, s.step, false);
                }
                s = cv.wait(s).unwrap();
            }
        };
        // Slot 0 is usually a black/logo frame; nudge it in a little.
        let t = if slot == 0 { step.min(4.0) } else { slot as f64 * step };
        match r.frame(t) {
            Ok(px) => {
                lock.lock().unwrap().thumbs.insert(slot, px);
            }
            Err(e) => eprintln!("[mio] thumbnail at {t:.0}s failed: {e}"),
        }
        if !from_hover {
            // Background fill is gentle: leave bandwidth to the movie, but wake early for a hover.
            let s = lock.lock().unwrap();
            let _ = cv.wait_timeout_while(s, Duration::from_millis(350), |s| s.want.is_none() && !s.stop);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIP: &str = "https://test-videos.co.uk/vids/jellyfish/mkv/1080/Jellyfish_1080_10s_30MB.mkv";

    #[test]
    fn coarse_to_fine_covers_every_slot_once() {
        let o = coarse_to_fine(100);
        assert_eq!(o.len(), 100);
        let mut s = o.clone();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), 100);
        assert_eq!(&o[..4], &[0, 32, 64, 96]);
    }

    /// Needs network: `cargo test --lib preview -- --include-ignored --nocapture`
    #[test]
    #[ignore]
    fn renders_real_frames_on_the_gpu() {
        let t = Instant::now();
        let mut r = Renderer::open(CLIP).expect("open");
        println!("opened in {:?}", t.elapsed());
        let t = Instant::now();
        let px = r.frame(5.0).expect("frame");
        println!("frame in {:?}", t.elapsed());
        assert_eq!(px.len(), (W * H * 4) as usize);
        let lit = px.chunks(4).filter(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 30).count();
        assert!(lit > (W * H / 4) as usize, "frame looks empty");
        let (mut sr, mut sg, mut sb) = (0u64, 0u64, 0u64);
        for c in px.chunks(4) {
            sr += c[0] as u64;
            sg += c[1] as u64;
            sb += c[2] as u64;
        }
        let n = (W * H) as u64;
        println!("avg rgb = {} {} {}", sr / n, sg / n, sb / n);
        std::fs::write(std::env::temp_dir().join("mio-thumb.rgba"), &px).unwrap();
    }

    #[test]
    #[ignore]
    fn background_strip_fills_and_hover_answers() {
        let th = Thumbnails::start(CLIP);
        let t = Instant::now();
        while th.ready() == 0 && t.elapsed() < Duration::from_secs(30) {
            assert!(!th.failed(), "worker failed");
            std::thread::sleep(Duration::from_millis(50));
        }
        let got = th.request(7.0).expect("nearest thumbnail");
        println!("first thumbnail after {:?}; nearest to 7s right away: {:.1}s", t.elapsed(), got.0);
    }
}
