//! macOS "Now Playing" integration: media keys, AirPods/headphone controls,
//! Control Center and the Now Playing widget.

use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSMutableDictionary, NSNumber, NSString};
use objc2_media_player::{
    MPChangePlaybackPositionCommandEvent, MPMediaItemPropertyArtist, MPMediaItemPropertyPlaybackDuration,
    MPMediaItemPropertyTitle, MPNowPlayingInfoCenter, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyMediaType, MPNowPlayingInfoMediaType, MPNowPlayingInfoPropertyPlaybackRate,
    MPNowPlayingPlaybackState, MPRemoteCommand, MPRemoteCommandCenter, MPRemoteCommandEvent,
    MPRemoteCommandHandlerStatus,
};

#[derive(Debug, Clone, Copy)]
pub enum Remote {
    Toggle,
    Play,
    Pause,
    SkipForward,
    SkipBackward,
    Seek(f64),
    Next,
}

/// Register remote-command handlers. `handle` returns false when nothing is playing.
/// Must run on the main thread, once.
pub fn register(handle: impl Fn(Remote) -> bool + Send + Sync + 'static) {
    let handle = Arc::new(handle);
    unsafe {
        let center = MPRemoteCommandCenter::sharedCommandCenter();

        let add = |cmd: Retained<MPRemoteCommand>, what: Remote| {
            let h = handle.clone();
            let block = RcBlock::new(move |_e: NonNull<MPRemoteCommandEvent>| status(h(what)));
            cmd.addTargetWithHandler(&block);
            cmd.setEnabled(true);
        };
        add(center.togglePlayPauseCommand(), Remote::Toggle);
        add(center.playCommand(), Remote::Play);
        add(center.pauseCommand(), Remote::Pause);
        add(center.nextTrackCommand(), Remote::Next);

        let interval = NSArray::from_retained_slice(&[NSNumber::new_f64(10.0)]);
        let fwd = center.skipForwardCommand();
        fwd.setPreferredIntervals(&interval);
        add(Retained::into_super(fwd), Remote::SkipForward);
        let back = center.skipBackwardCommand();
        back.setPreferredIntervals(&interval);
        add(Retained::into_super(back), Remote::SkipBackward);

        // Scrubbing in Control Center / the Now Playing widget.
        let seek = center.changePlaybackPositionCommand();
        let h = handle.clone();
        let block = RcBlock::new(move |e: NonNull<MPRemoteCommandEvent>| {
            let ev = &*(e.as_ptr() as *const MPChangePlaybackPositionCommandEvent);
            status(h(Remote::Seek(ev.positionTime())))
        });
        seek.addTargetWithHandler(&block);
        seek.setEnabled(true);
    }
}

fn status(ok: bool) -> MPRemoteCommandHandlerStatus {
    if ok {
        MPRemoteCommandHandlerStatus::Success
    } else {
        MPRemoteCommandHandlerStatus::NoActionableNowPlayingItem
    }
}

#[derive(Debug, Clone, Default)]
pub struct Info {
    pub title: String,
    pub subtitle: String,
    pub duration: f64,
    pub elapsed: f64,
    pub playing: bool,
}

/// Publish what's playing. The system extrapolates elapsed time from the rate,
/// so this only needs calling on state changes (load, play/pause, seek).
pub fn publish(info: &Info) {
    unsafe {
        let dict: Retained<NSMutableDictionary<NSString, AnyObject>> = NSMutableDictionary::new();
        let put = |k: &NSString, v: &AnyObject| dict.insert(k, v);
        put(MPMediaItemPropertyTitle, &NSString::from_str(&info.title));
        if !info.subtitle.is_empty() {
            put(MPMediaItemPropertyArtist, &NSString::from_str(&info.subtitle));
        }
        put(MPMediaItemPropertyPlaybackDuration, &NSNumber::new_f64(info.duration));
        put(MPNowPlayingInfoPropertyElapsedPlaybackTime, &NSNumber::new_f64(info.elapsed));
        put(MPNowPlayingInfoPropertyPlaybackRate, &NSNumber::new_f64(if info.playing { 1.0 } else { 0.0 }));
        put(MPNowPlayingInfoPropertyMediaType, &NSNumber::new_usize(MPNowPlayingInfoMediaType::Video.0));

        let center = MPNowPlayingInfoCenter::defaultCenter();
        center.setNowPlayingInfo(Some(&dict));
        center.setPlaybackState(if info.playing {
            MPNowPlayingPlaybackState::Playing
        } else {
            MPNowPlayingPlaybackState::Paused
        });
    }
}

pub fn clear() {
    unsafe {
        let center = MPNowPlayingInfoCenter::defaultCenter();
        center.setNowPlayingInfo(None);
        center.setPlaybackState(MPNowPlayingPlaybackState::Stopped);
    }
}
