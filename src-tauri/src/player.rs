//! Embedded mpv player.
//!
//! mpv renders through the libmpv render API into an OpenGL view that sits
//! behind the transparent WKWebView (see `video.rs`). The controls are plain
//! HTML on top. A background thread pumps mpv events and forwards property
//! changes to the frontend as `mpv` events.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use libmpv2::{events::Event, events::PropertyData, Format, Mpv};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::nowplaying;
use crate::power::NoSleep;
use crate::preview::{Thumbnails, MAX_THUMBS};
use crate::video::VideoSurface;

struct Session {
    mpv: Arc<Mpv>,
    surface: VideoSurface,
}

#[derive(Default)]
pub struct PlayerState {
    inner: Mutex<Option<Session>>,
    /// Title/episode shown in the system Now Playing widget.
    now: Arc<Mutex<nowplaying::Info>>,
    /// URL of the file currently playing (for seek-bar previews).
    url: Mutex<String>,
    /// Seek-bar thumbnail strip for the current URL.
    preview: Mutex<Option<Thumbnails>>,
}

impl PlayerState {
    pub fn resize(&self, w: u32, h: u32) {
        if let Some(s) = self.inner.lock().unwrap().as_ref() {
            s.surface.resize(w, h);
        }
    }

    pub fn mpv(&self) -> Result<Arc<Mpv>, String> {
        self.inner.lock().unwrap().as_ref().map(|s| s.mpv.clone()).ok_or_else(|| "player not running".into())
    }
}

#[derive(Serialize, Clone)]
struct PropChange {
    name: String,
    value: serde_json::Value,
}

/// Properties forwarded to the UI. `track-list` is sent as parsed JSON.
const OBSERVED: &[(&str, Format)] = &[
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("pause", Format::Flag),
    ("paused-for-cache", Format::Flag),
    ("seeking", Format::Flag),
    ("eof-reached", Format::Flag),
    ("volume", Format::Double),
    ("mute", Format::Flag),
    ("demuxer-cache-time", Format::Double),
    ("track-list/count", Format::Int64),
    ("aid", Format::String),
    ("sid", Format::String),
];

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Human-readable text for libmpv errors (`Raw(-13)` etc.).
fn mpv_err(e: libmpv2::Error) -> String {
    let code = match &e {
        libmpv2::Error::Raw(c) => *c,
        other => return other.to_string(),
    };
    let msg = match code {
        -13 => "The stream could not be opened (link expired, unreachable, or not a video).",
        -14 => "No audio output device could be started.",
        -15 => "The video output could not be started.",
        -16 => "There is no audio or video in this file.",
        -17 => "Unsupported file format.",
        -12 => "Player command failed.",
        _ => "Playback error.",
    };
    format!("{msg} (mpv {code})")
}

/// Push the current state to macOS Now Playing (on the main thread).
fn publish_now_playing(app: &AppHandle, mpv: &Mpv, now: &Arc<Mutex<nowplaying::Info>>, playing: bool) {
    let mut info = now.lock().unwrap().clone();
    info.duration = mpv.get_property::<f64>("duration").unwrap_or(0.0);
    info.elapsed = mpv.get_property::<f64>("time-pos").unwrap_or(0.0);
    info.playing = playing;
    let _ = app.run_on_main_thread(move || nowplaying::publish(&info));
}

fn spawn_event_loop(app: AppHandle, mpv: Arc<Mpv>, now: Arc<Mutex<nowplaying::Info>>) {
    std::thread::Builder::new()
        .name("mio-mpv-events".into())
        .spawn(move || {
            let emit = |name: &str, value: serde_json::Value| {
                let _ = app.emit("mpv", PropChange { name: name.into(), value });
            };
            let mut last_time = Instant::now() - Duration::from_secs(1);
            // Keep the display awake only while a loaded file is actually playing.
            let mut no_sleep = NoSleep::default();
            let (mut loaded, mut paused) = (false, false);
            loop {
                let Some(ev) = mpv.wait_event(1.0) else { continue };
                match ev {
                    Ok(Event::Shutdown) => break,
                    Ok(Event::PropertyChange { name, change, .. }) => {
                        match (name, &change) {
                            ("pause", PropertyData::Flag(p)) => {
                                paused = *p;
                                no_sleep.set(loaded && !paused);
                                if loaded {
                                    publish_now_playing(&app, &mpv, &now, !paused);
                                }
                            }
                            ("duration", PropertyData::Double(_)) if loaded => {
                                publish_now_playing(&app, &mpv, &now, !paused);
                            }
                            ("eof-reached", PropertyData::Flag(true)) => no_sleep.set(false),
                            _ => {}
                        }
                        if name == "time-pos" {
                            // ~4 updates/s is plenty for a seek bar.
                            if last_time.elapsed() < Duration::from_millis(250) {
                                continue;
                            }
                            last_time = Instant::now();
                        }
                        // Re-send the track list when the selection changes, so the menu's checkmarks stay right.
                        if name == "track-list/count" || name == "aid" || name == "sid" {
                            let tracks = mpv
                                .get_property::<String>("track-list")
                                .ok()
                                .and_then(|s| serde_json::from_str(&s).ok())
                                .unwrap_or(serde_json::Value::Null);
                            emit("track-list", tracks);
                            if name == "track-list/count" {
                                continue;
                            }
                        }
                        let value = match change {
                            PropertyData::Double(v) => serde_json::json!(v),
                            PropertyData::Flag(v) => serde_json::json!(v),
                            PropertyData::Int64(v) => serde_json::json!(v),
                            PropertyData::Str(v) | PropertyData::OsdStr(v) => serde_json::json!(v),
                            PropertyData::None => serde_json::Value::Null,
                        };
                        emit(name, value);
                    }
                    Ok(Event::FileLoaded) => {
                        loaded = true;
                        no_sleep.set(!paused);
                        publish_now_playing(&app, &mpv, &now, !paused);
                        emit("file-loaded", true.into());
                    }
                    Ok(Event::EndFile(reason)) => {
                        loaded = false;
                        no_sleep.set(false);
                        emit("end-file", (reason as i64).into());
                    }
                    // After a seek settles, re-sync the system clock for the widget.
                    Ok(Event::PlaybackRestart) if loaded => publish_now_playing(&app, &mpv, &now, !paused),
                    Ok(_) => {}
                    Err(e) => emit("error", mpv_err(e).into()),
                }
            }
            drop(no_sleep);
            let _ = app.run_on_main_thread(nowplaying::clear);
            // Last reference (render thread already joined): mpv_terminate_destroy runs here.
            drop(mpv);
            emit("closed", true.into());
        })
        .expect("spawn mpv event thread");
}

#[tauri::command]
pub async fn player_open(
    app: AppHandle,
    state: State<'_, PlayerState>,
    url: String,
    start: Option<f64>,
    title: Option<String>,
    subtitle: Option<String>,
    alang: Option<String>,
) -> Result<(), String> {
    // Preferred audio languages, e.g. "ru,rus" (falls back to English).
    let alang = alang.filter(|a| !a.is_empty()).map(|a| format!("{a},en,eng")).unwrap_or_else(|| "en,eng".into());
    {
        let mut current = state.url.lock().unwrap();
        drop(state.preview.lock().unwrap().take());
        *current = url.clone();
    }
    {
        let mut now = state.now.lock().unwrap();
        now.title = title.unwrap_or_else(|| "Mio".into());
        now.subtitle = subtitle.unwrap_or_default();
    }
    let start_opt = start.map(|s| format!("{s}")).unwrap_or_else(|| "none".into());

    // Reuse a running instance: just swap the file.
    if let Ok(mpv) = state.mpv() {
        mpv.set_property("start", start_opt).map_err(mpv_err)?;
        mpv.set_property("alang", alang.clone()).map_err(mpv_err)?;
        return mpv.command("loadfile", &[&url, "replace"]).map_err(mpv_err);
    }

    let log_dir = app.path().app_log_dir().ok();
    let mpv = Mpv::with_initializer(|init| {
        init.set_option("vo", "libmpv")?;
        init.set_option("hwdec", "videotoolbox")?;
        init.set_option("keep-open", "yes")?;
        init.set_option("idle", "yes")?;
        init.set_option("input-default-bindings", "no")?;
        init.set_option("input-vo-keyboard", "no")?;
        init.set_option("osc", "no")?;
        init.set_option("osd-level", 0i64)?;
        // A dropped HTTP range request can look like EOF while the existing
        // buffer still plays. Retry transient failures at the same byte offset.
        init.set_option("network-timeout", 15.0f64)?;
        init.set_option(
            "stream-lavf-o",
            "reconnect=1,reconnect_on_network_error=1,reconnect_on_http_error=5xx,reconnect_delay_max=4,reconnect_max_retries=3",
        )?;
        init.set_option("cache", "yes")?;
        init.set_option("demuxer-max-bytes", "400MiB")?;
        init.set_option("demuxer-readahead-secs", 120i64)?;
        init.set_option("slang", "en,eng")?;
        init.set_option("alang", alang.as_str())?;
        init.set_option("sub-font-size", 44i64)?;
        init.set_option("ytdl", "no")?;
        if cfg!(debug_assertions) {
            if let Some(dir) = &log_dir {
                let _ = std::fs::create_dir_all(dir);
                init.set_option("log-file", dir.join("mpv.log").to_string_lossy().to_string())?;
            }
        }
        Ok(())
    })
    .map_err(mpv_err)?;

    for (i, (name, fmt)) in OBSERVED.iter().enumerate() {
        mpv.observe_property(name, *fmt, i as u64).map_err(mpv_err)?;
    }
    let mpv = Arc::new(mpv);

    // Video surface first, so the render context exists before the file starts.
    let surface = VideoSurface::new(&app, mpv.clone())?;

    mpv.set_property("start", start_opt).map_err(mpv_err)?;
    mpv.command("loadfile", &[&url, "replace"]).map_err(mpv_err)?;

    *state.inner.lock().unwrap() = Some(Session { mpv: mpv.clone(), surface });
    spawn_event_loop(app, mpv, state.now.clone());
    Ok(())
}

/// Run an mpv input command, e.g. `["seek", "10", "relative"]` or `["cycle", "pause"]`.
#[tauri::command]
pub async fn player_command(state: State<'_, PlayerState>, args: Vec<String>) -> Result<(), String> {
    let mpv = state.mpv()?;
    let (name, rest) = args.split_first().ok_or("empty command")?;
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    mpv.command(name, &rest).map_err(mpv_err)
}

#[tauri::command]
pub async fn player_set(
    state: State<'_, PlayerState>,
    name: String,
    value: serde_json::Value,
) -> Result<(), String> {
    let mpv = state.mpv()?;
    match value {
        serde_json::Value::Bool(b) => mpv.set_property(&name, b),
        serde_json::Value::Number(n) if n.is_i64() => mpv.set_property(&name, n.as_i64().unwrap()),
        serde_json::Value::Number(n) => mpv.set_property(&name, n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => mpv.set_property(&name, s),
        other => mpv.set_property(&name, other.to_string()),
    }
    .map_err(mpv_err)
}

/// Stream each thumbnail once as a little-endian slot number followed by RGBA.
/// An empty packet means this source cannot be sampled.
#[tauri::command]
pub async fn player_previews(
    state: State<'_, PlayerState>,
    url: String,
    slots: u32,
    frames: tauri::ipc::Channel<tauri::ipc::Response>,
) -> Result<(), String> {
    let current = state.url.lock().unwrap();
    if url.is_empty() || url != *current || !(1..=MAX_THUMBS).contains(&slots) {
        return Err("invalid preview session".into());
    }
    *state.preview.lock().unwrap() = Some(Thumbnails::start(url, frames.id(), slots, move |data| {
        frames.send(tauri::ipc::Response::new(data)).is_ok()
    })?);
    Ok(())
}

#[tauri::command]
pub fn player_preview(state: State<'_, PlayerState>, id: u32, slot: Option<u32>, buffering: bool, ahead: bool) {
    if let Some(th) = state.preview.lock().unwrap().as_ref().filter(|th| th.id == id) {
        th.request(slot, buffering, ahead);
    }
}

#[tauri::command]
pub async fn player_close(app: AppHandle, state: State<'_, PlayerState>) -> Result<(), String> {
    state.url.lock().unwrap().clear();
    // Stops the thumbnail worker; it tears down its own mpv + GL context.
    drop(state.preview.lock().unwrap().take());
    let Some(Session { mpv, surface }) = state.inner.lock().unwrap().take() else {
        return Ok(());
    };
    // Free the render context (joins the render thread) before mpv is destroyed.
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || surface.shutdown(&app2)).await.map_err(err)?;
    // The event thread sees Shutdown and drops the last handle.
    mpv.command("quit", &[]).map_err(mpv_err)
}
