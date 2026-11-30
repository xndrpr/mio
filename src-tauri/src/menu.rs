//! The native macOS menu bar. Custom items emit a `menu` event with their id;
//! the frontend routes them (navigation, player commands).

use tauri::menu::{AboutMetadataBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

fn item<R: Runtime>(app: &AppHandle<R>, id: &str, text: &str, accel: Option<&str>) -> tauri::Result<tauri::menu::MenuItem<R>> {
    let mut b = MenuItemBuilder::with_id(id, text);
    if let Some(a) = accel {
        b = b.accelerator(a);
    }
    b.build(app)
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let about = AboutMetadataBuilder::new()
        .name(Some("Mio"))
        .version(Some(app.package_info().version.to_string()))
        .comments(Some("A lean player for films and series."))
        .icon(app.default_window_icon().cloned())
        .build();

    let app_menu = SubmenuBuilder::new(app, "Mio")
        .about(Some(about))
        .separator()
        .item(&item(app, "settings", "Settings…", Some("CmdOrCtrl+,"))?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let view = SubmenuBuilder::new(app, "View")
        .item(&item(app, "nav.home", "Home", Some("CmdOrCtrl+1"))?)
        .item(&item(app, "nav.discover", "Discover", Some("CmdOrCtrl+2"))?)
        .item(&item(app, "nav.library", "Library", Some("CmdOrCtrl+3"))?)
        .separator()
        .item(&item(app, "nav.search", "Search", Some("CmdOrCtrl+F"))?)
        .separator()
        .item(&item(app, "nav.back", "Back", Some("CmdOrCtrl+["))?)
        .item(&item(app, "nav.forward", "Forward", Some("CmdOrCtrl+]"))?)
        .separator()
        .fullscreen()
        .build()?;

    // No single-key accelerators here: they would swallow typing in text fields.
    // The player handles Space/arrows itself; these entries are for discoverability and mouse use.
    let playback = SubmenuBuilder::new(app, "Playback")
        .item(&item(app, "playback.toggle", "Play / Pause", None)?)
        .item(&item(app, "playback.forward", "Skip Forward 10 Seconds", Some("CmdOrCtrl+Right"))?)
        .item(&item(app, "playback.back", "Skip Back 10 Seconds", Some("CmdOrCtrl+Left"))?)
        .separator()
        .item(&item(app, "playback.next", "Next Episode", Some("CmdOrCtrl+Shift+Right"))?)
        .separator()
        .item(&item(app, "playback.volup", "Volume Up", Some("CmdOrCtrl+Up"))?)
        .item(&item(app, "playback.voldown", "Volume Down", Some("CmdOrCtrl+Down"))?)
        .item(&item(app, "playback.mute", "Mute", Some("CmdOrCtrl+Alt+Down"))?)
        .separator()
        .item(&item(app, "playback.close", "Stop Playback", Some("CmdOrCtrl+Period"))?)
        .build()?;

    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .separator()
        .close_window()
        .build()?;

    MenuBuilder::new(app).items(&[&app_menu, &edit, &view, &playback, &window]).build()
}
