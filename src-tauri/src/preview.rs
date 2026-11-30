//! Seek-bar thumbnails: a second, silent mpv instance on the same stream that seeks to
//! keyframes and renders single frames into memory (libmpv software renderer).

use std::ffi::{c_void, CString};
use std::ptr;
use std::time::{Duration, Instant};

use libmpv2::{events::Event, Mpv};
use libmpv2_sys as sys;

pub struct Preview {
    pub url: String,
    rctx: *mut sys::mpv_render_context,
    mpv: Mpv, // dropped after `rctx` is freed (see Drop)
}

// The render context is only touched while holding the owning Mutex.
unsafe impl Send for Preview {}

fn wait_for(mpv: &Mpv, timeout: Duration, want: impl Fn(&Event) -> bool) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        match mpv.wait_event(0.1) {
            Some(Ok(ev)) if want(&ev) => return Ok(()),
            Some(Ok(Event::EndFile(_))) | Some(Ok(Event::Shutdown)) => return Err("stream ended".into()),
            Some(Err(e)) => return Err(e.to_string()),
            _ => {}
        }
    }
    Err("timed out".into())
}

impl Preview {
    pub fn open(url: &str) -> Result<Self, String> {
        let mpv = Mpv::with_initializer(|i| {
            i.set_option("config", "no")?;
            i.set_option("load-scripts", "no")?;
            i.set_option("terminal", "no")?;
            i.set_option("vo", "libmpv")?;
            i.set_option("aid", "no")?;
            i.set_option("sid", "no")?;
            i.set_option("pause", "yes")?;
            i.set_option("keep-open", "always")?;
            i.set_option("hr-seek", "no")?; // keyframes only: fast
            i.set_option("hwdec", "no")?; // the software renderer needs CPU frames
            i.set_option("vd-lavc-skiploopfilter", "all")?;
            i.set_option("vd-lavc-fast", "yes")?;
            i.set_option("cache", "yes")?;
            i.set_option("demuxer-max-bytes", "32MiB")?;
            i.set_option("demuxer-readahead-secs", 1i64)?;
            i.set_option("ytdl", "no")?;
            i.set_option("osd-level", 0i64)?;
            i.set_option("input-default-bindings", "no")?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;

        let api = CString::new("sw").unwrap();
        let mut params = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            sys::mpv_render_param { type_: 0, data: ptr::null_mut() },
        ];
        let mut rctx: *mut sys::mpv_render_context = ptr::null_mut();
        let rc = unsafe { sys::mpv_render_context_create(&mut rctx, mpv.ctx.as_ptr(), params.as_mut_ptr()) };
        if rc < 0 || rctx.is_null() {
            return Err(format!("render context failed ({rc})"));
        }
        let me = Preview { url: url.to_string(), rctx, mpv };
        me.mpv.command("loadfile", &[url, "replace"]).map_err(|e| e.to_string())?;
        wait_for(&me.mpv, Duration::from_secs(20), |e| matches!(e, Event::FileLoaded))?;
        Ok(me)
    }

    /// RGB0 pixels (w*h*4) of the keyframe nearest `time`, letterboxed into w×h.
    pub fn frame(&mut self, time: f64, w: i32, h: i32, exact: bool) -> Result<Vec<u8>, String> {
        let mode = if exact { "absolute+exact" } else { "absolute+keyframes" };
        self.mpv
            .command("seek", &[&format!("{time:.2}"), mode])
            .map_err(|e| e.to_string())?;
        wait_for(&self.mpv, Duration::from_secs(10), |e| matches!(e, Event::PlaybackRestart))?;

        // Wait until the new frame has reached the render context.
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let flags = unsafe { sys::mpv_render_context_update(self.rctx) };
            if flags & sys::mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 != 0 {
                break;
            }
            if Instant::now() > deadline {
                break; // render whatever is current
            }
            std::thread::sleep(Duration::from_millis(8));
        }

        let stride = (w as usize) * 4;
        let mut buf = vec![0u8; stride * h as usize];
        let mut size = [w, h];
        let fmt = CString::new("rgb0").unwrap();
        let mut stride_v: usize = stride;
        let mut rp = [
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_SIZE,
                data: size.as_mut_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_FORMAT,
                data: fmt.as_ptr() as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_STRIDE,
                data: &mut stride_v as *mut usize as *mut c_void,
            },
            sys::mpv_render_param {
                type_: sys::mpv_render_param_type_MPV_RENDER_PARAM_SW_POINTER,
                data: buf.as_mut_ptr() as *mut c_void,
            },
            sys::mpv_render_param { type_: 0, data: ptr::null_mut() },
        ];
        let rc = unsafe { sys::mpv_render_context_render(self.rctx, rp.as_mut_ptr()) };
        if rc < 0 {
            return Err(format!("render failed ({rc})"));
        }
        Ok(buf)
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        unsafe { sys::mpv_render_context_free(self.rctx) };
        // `self.mpv` drops afterwards → mpv_terminate_destroy.
    }
}

#[cfg(test)]
mod tests {
    use super::Preview;

    /// Needs network: `cargo test --lib preview -- --ignored`
    #[test]
    #[ignore]
    fn grabs_a_real_frame() {
        let url = "https://test-videos.co.uk/vids/jellyfish/mkv/1080/Jellyfish_1080_10s_30MB.mkv";
        let mut p = Preview::open(url).expect("open");
        let t = std::time::Instant::now();
        let px = p.frame(5.0, 320, 180, true).expect("frame");
        assert_eq!(px.len(), 320 * 180 * 4);
        let lit = px.chunks(4).filter(|c| c[0] as u32 + c[1] as u32 + c[2] as u32 > 30).count();
        println!("frame in {:?}, {lit} non-black pixels", t.elapsed());
        assert!(lit > 320 * 180 / 4, "frame looks empty");
        let t2 = std::time::Instant::now();
        let px2 = p.frame(8.0, 320, 180, true).expect("second frame");
        println!("second frame in {:?}", t2.elapsed());
        assert!(px != px2, "different times should give different frames");
    }
}
