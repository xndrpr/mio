/** Native window state mirrored for layout: exact traffic-light geometry and full screen. */
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface Chrome {
  center_y: number;
  left: number;
  right: number;
  visible: boolean;
}

class WindowState {
  fullscreen = $state(false);

  apply(c: Chrome) {
    const root = document.documentElement.style;
    if (c.visible && c.right > 0) {
      root.setProperty("--lights-cy", `${c.center_y}px`);
      root.setProperty("--lights-left", `${c.left}px`);
      root.setProperty("--lights-right", `${c.right}px`);
      root.setProperty("--header-left", `${Math.round(c.right + 24)}px`);
    } else {
      root.removeProperty("--lights-cy");
      root.setProperty("--header-left", "32px");
    }
    this.fullscreen = !c.visible;
    document.documentElement.classList.toggle("fullscreen", this.fullscreen);
  }

  async init() {
    if (!("__TAURI_INTERNALS__" in window)) return; // plain browser preview keeps CSS defaults
    const sync = async () => {
      try {
        this.apply(await invoke<Chrome>("window_chrome"));
      } catch (e) {
        console.warn(e);
      }
    };
    await sync();
    const win = getCurrentWindow();
    await win.onResized(sync);
    // AppKit moves the buttons after the full-screen animation finishes.
    await win.onResized(() => setTimeout(sync, 400));
  }
}

export const appWindow = new WindowState();
