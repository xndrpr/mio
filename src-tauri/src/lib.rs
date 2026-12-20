mod chrome;
mod menu;
mod nowplaying;
mod player;
mod power;
mod preview;
mod probe;
mod stremio;
mod video;

use tauri::{Emitter, Manager};

use nowplaying::Remote;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
        .manage(player::PlayerState::default())
        .menu(menu::build)
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().0.as_str());
        })
        .setup(|app| {
            let handle = app.handle().clone();

            // Media keys, headphone buttons, Control Center.
            let h = handle.clone();
            nowplaying::register(move |r| {
                let state = h.state::<player::PlayerState>();
                let Ok(mpv) = state.mpv() else { return false };
                let res = match r {
                    Remote::Toggle => mpv.command("cycle", &["pause"]),
                    Remote::Play => mpv.set_property("pause", false),
                    Remote::Pause => mpv.set_property("pause", true),
                    Remote::SkipForward => mpv.command("seek", &["10", "relative"]),
                    Remote::SkipBackward => mpv.command("seek", &["-10", "relative"]),
                    Remote::Seek(t) => mpv.command("seek", &[&t.to_string(), "absolute"]),
                    Remote::Next => {
                        let _ = h.emit("menu", "playback.next");
                        Ok(())
                    }
                };
                res.is_ok()
            });

            // WebKit: native two-finger swipe for back/forward; no link previews or pinch zoom.
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.with_webview(|wv| unsafe {
                    use objc2_web_kit::WKWebView;
                    let wk: &WKWebView = &*(wv.inner() as *const WKWebView);
                    wk.setAllowsBackForwardNavigationGestures(true);
                    wk.setAllowsLinkPreview(false);
                    wk.setAllowsMagnification(false);
                });
            }
            // The page shows the window after its first paint (no blank flash).
            // Safety net in case the frontend never gets there.
            let h = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(2500));
                if let Some(w) = h.get_webview_window("main") {
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Resized(size) => {
                window.state::<player::PlayerState>().resize(size.width, size.height);
            }
            // Like the TV app: closing the window hides it; Quit (⌘Q) quits.
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.emit("window-hidden", ());
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            chrome::window_chrome,
            player::player_open,
            player::player_command,
            player::player_set,
            player::player_close,
            player::player_previews,
            player::player_preview,
            probe::probe_audio_tracks,
            stremio::stremio_stream_addons,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Mio");

    app.run(|app, event| {
        // Clicking the Dock icon brings the window back.
        if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = event {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    });
}
