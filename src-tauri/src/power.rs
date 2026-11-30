//! Keep the display awake while video is playing (IOKit power assertion).

use std::ffi::{c_char, c_void, CString};

type CFStringRef = *const c_void;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(kind: CFStringRef, level: u32, name: CFStringRef, id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: *const c_void, s: *const c_char, encoding: u32) -> CFStringRef;
    fn CFRelease(cf: *const c_void);
}

const UTF8: u32 = 0x0800_0100;
const LEVEL_ON: u32 = 255;

fn cfstr(s: &str) -> CFStringRef {
    let c = CString::new(s).unwrap();
    unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8) }
}

/// Holds a "no idle display sleep" assertion while enabled.
#[derive(Default)]
pub struct NoSleep(Option<u32>);

impl NoSleep {
    pub fn set(&mut self, on: bool) {
        match (on, self.0) {
            (true, None) => {
                let kind = cfstr("PreventUserIdleDisplaySleep");
                let name = cfstr("Mio is playing video");
                let mut id = 0u32;
                let rc = unsafe { IOPMAssertionCreateWithName(kind, LEVEL_ON, name, &mut id) };
                unsafe {
                    CFRelease(kind);
                    CFRelease(name);
                }
                if rc == 0 {
                    self.0 = Some(id);
                }
            }
            (false, Some(id)) => {
                unsafe { IOPMAssertionRelease(id) };
                self.0 = None;
            }
            _ => {}
        }
    }
}

impl Drop for NoSleep {
    fn drop(&mut self) {
        self.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::NoSleep;

    fn listed() -> bool {
        let out = std::process::Command::new("pmset").args(["-g", "assertions"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).contains("Mio is playing video")
    }

    #[test]
    fn assertion_is_created_and_released() {
        let mut ns = NoSleep::default();
        ns.set(true);
        assert!(listed(), "assertion should be active");
        ns.set(false);
        assert!(!listed(), "assertion should be released");
    }
}
