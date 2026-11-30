//! Exact geometry of the native traffic lights, so the web header can align to them.

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Clone, Copy, Default)]
pub struct Chrome {
    /// Vertical center of the buttons, from the top of the content area (points).
    pub center_y: f64,
    /// Left edge of the close button.
    pub left: f64,
    /// Right edge of the zoom button.
    pub right: f64,
    /// False in full screen (the buttons are hidden).
    pub visible: bool,
}

#[tauri::command]
pub async fn window_chrome(app: AppHandle) -> Result<Chrome, String> {
    let win = app.get_webview_window("main").ok_or("no main window")?;
    let ns_window = win.ns_window().map_err(|e| e.to_string())? as usize;
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        use objc2_app_kit::{NSWindow, NSWindowButton, NSWindowStyleMask};
        let w: &NSWindow = unsafe { &*(ns_window as *const NSWindow) };
        let measure = || -> Option<Chrome> {
            let content = w.contentView()?;
            let close = w.standardWindowButton(NSWindowButton::CloseButton)?;
            let zoom = w.standardWindowButton(NSWindowButton::ZoomButton)?;
            let c = close.convertRect_toView(close.bounds(), Some(&content));
            let z = zoom.convertRect_toView(zoom.bounds(), Some(&content));
            let h = content.bounds().size.height;
            // AppKit's y axis points up unless the view is flipped.
            let top = if content.isFlipped() { c.origin.y } else { h - (c.origin.y + c.size.height) };
            let fullscreen = w.styleMask().contains(NSWindowStyleMask::FullScreen);
            Some(Chrome {
                center_y: top + c.size.height / 2.0,
                left: c.origin.x,
                right: z.origin.x + z.size.width,
                visible: !fullscreen && !close.isHidden(),
            })
        };
        let _ = tx.send(measure().unwrap_or_default());
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(2)).map_err(|e| e.to_string())
}
