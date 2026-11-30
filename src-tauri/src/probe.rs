//! Read a file's real audio tracks without playing it: open the stream with a headless
//! mpv, wait for the container header, return the track list, close. Only the header is
//! downloaded (typically a few MB).

use std::time::{Duration, Instant};

use libmpv2::{events::Event, Mpv};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AudioTrack {
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default, rename(deserialize = "demux-channel-count"))]
    pub channels: Option<i64>,
}

#[derive(Deserialize)]
struct Track {
    #[serde(rename = "type")]
    kind: String,
    #[serde(flatten)]
    audio: AudioTrack,
}

pub fn probe_audio(url: &str) -> Result<Vec<AudioTrack>, String> {
    let mpv = Mpv::with_initializer(|i| {
        i.set_option("config", "no")?;
        i.set_option("load-scripts", "no")?;
        i.set_option("terminal", "no")?;
        i.set_option("vo", "null")?;
        i.set_option("ao", "null")?;
        i.set_option("vid", "no")?;
        i.set_option("sid", "no")?;
        i.set_option("pause", "yes")?;
        i.set_option("cache", "no")?;
        i.set_option("demuxer-readahead-secs", 0i64)?;
        i.set_option("ytdl", "no")?;
        i.set_option("network-timeout", 15i64)?;
        Ok(())
    })
    .map_err(|e| e.to_string())?;

    mpv.command("loadfile", &[url, "replace"]).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        if Instant::now() > deadline {
            return Err("timed out reading the file header".into());
        }
        match mpv.wait_event(0.2) {
            Some(Ok(Event::FileLoaded)) => break,
            Some(Ok(Event::EndFile(_))) => return Err("could not open the file".into()),
            // "Nothing to play" with video disabled = the file has no audio tracks.
            Some(Err(libmpv2::Error::Raw(-16))) => return Ok(vec![]),
            Some(Err(e)) => return Err(e.to_string()),
            _ => {}
        }
    }
    let json = mpv.get_property::<String>("track-list").map_err(|e| e.to_string())?;
    let tracks: Vec<Track> = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    Ok(tracks.into_iter().filter(|t| t.kind == "audio").map(|t| t.audio).collect())
}

#[tauri::command]
pub async fn probe_audio_tracks(url: String) -> Result<Vec<AudioTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || probe_audio(&url)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    /// Needs network: `cargo test --lib probe -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn reads_tracks_from_a_remote_file() {
        let url = "https://test-videos.co.uk/vids/jellyfish/mkv/1080/Jellyfish_1080_10s_30MB.mkv";
        let t = std::time::Instant::now();
        let tracks = super::probe_audio(url).expect("probe");
        println!("probed in {:?}: {tracks:?}", t.elapsed());
    }

    /// Official Matroska test file 5: several audio tracks with languages.
    #[test]
    #[ignore]
    fn reads_multiple_audio_languages() {
        let url = "https://raw.githubusercontent.com/ietf-wg-cellar/matroska-test-files/master/test_files/test5.mkv";
        let t = std::time::Instant::now();
        let tracks = super::probe_audio(url).expect("probe");
        println!("probed in {:?}: {tracks:#?}", t.elapsed());
        assert!(tracks.len() >= 2, "expected several audio tracks");
        assert!(tracks.iter().any(|t| t.lang.is_some()), "expected language tags");
    }
}
