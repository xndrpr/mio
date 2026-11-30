mod player;
mod power;
mod video;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(player::PlayerState::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(size) = event {
                window.state::<player::PlayerState>().resize(size.width, size.height);
            }
        })
        .invoke_handler(tauri::generate_handler![
            player::player_open,
            player::player_command,
            player::player_set,
            player::player_close,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
