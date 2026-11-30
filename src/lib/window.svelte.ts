/** Native window state mirrored for layout (traffic lights vanish in full screen). */
import { getCurrentWindow } from "@tauri-apps/api/window";

class WindowState {
  fullscreen = $state(false);

  async init() {
    if (!("__TAURI_INTERNALS__" in window)) return; // plain browser preview
    const win = getCurrentWindow();
    const sync = async () => {
      this.fullscreen = await win.isFullscreen();
      document.documentElement.classList.toggle("fullscreen", this.fullscreen);
    };
    await sync();
    await win.onResized(sync);
  }
}

export const appWindow = new WindowState();
