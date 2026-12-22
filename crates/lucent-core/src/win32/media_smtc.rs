//! Windows System Media Transport Controls (GlobalSystemMediaTransportControlsSessionManager): transport commands
//! only. The search box's « next song » and the window previews' play buttons send them; nothing is watched or polled.
//!
//! Session choice: Windows' "current" session is frequently a background browser tab, so what plays comes before
//! what is paused, and a player that names a track before one that does not.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Pause,
    Play,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    Playing,
    Paused,
    #[default]
    Other,
}

impl Status {
    fn from_winrt(status: PlaybackStatus) -> Status {
        match status {
            PlaybackStatus::Playing => Status::Playing,
            PlaybackStatus::Paused => Status::Paused,
            _ => Status::Other,
        }
    }
}

/// Lower is better: what plays comes before what is paused.
pub fn session_rank(status: Status) -> u8 {
    match status {
        Status::Playing => 0,
        Status::Paused => 1,
        Status::Other => 2,
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub status: Status,
    /// This is the session Windows itself reports as current (tie-breaker within a rank).
    pub is_current: bool,
    /// It names a track. A player without one comes after those that do.
    pub titled: bool,
}

/// Index of the session to command, or `None` when there are no sessions.
pub fn pick_session(candidates: &[Candidate]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .min_by_key(|(index, c)| (!c.titled, session_rank(c.status), !c.is_current, *index))
        .map(|(index, _)| index)
}

fn session_status(session: &GlobalSystemMediaTransportControlsSession) -> Status {
    session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(Status::from_winrt)
        .unwrap_or_default()
}

pub fn session_aumid(session: &GlobalSystemMediaTransportControlsSession) -> String {
    session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default()
}

fn session_title(session: &GlobalSystemMediaTransportControlsSession) -> windows::core::Result<String> {
    Ok(session.TryGetMediaPropertiesAsync()?.join()?.Title()?.to_string())
}

pub fn sessions(manager: &GlobalSystemMediaTransportControlsSessionManager) -> Vec<GlobalSystemMediaTransportControlsSession> {
    let mut sessions: Vec<GlobalSystemMediaTransportControlsSession> = Vec::new();
    if let Ok(list) = manager.GetSessions() {
        let count = list.Size().unwrap_or(0);
        for i in 0..count {
            if let Ok(session) = list.GetAt(i) {
                sessions.push(session);
            }
        }
    }
    // GetSessions can momentarily lag behind GetCurrentSession; never lose the current one.
    if sessions.is_empty() {
        sessions.extend(manager.GetCurrentSession().ok());
    }
    sessions
}

fn choose_session(manager: &GlobalSystemMediaTransportControlsSessionManager) -> Option<GlobalSystemMediaTransportControlsSession> {
    let current = manager.GetCurrentSession().ok().map(|s| session_aumid(&s));
    let mut sessions = sessions(manager);
    let several = sessions.len() > 1;
    let candidates: Vec<Candidate> = sessions
        .iter()
        .map(|s| {
            let is_current = current.as_deref() == Some(session_aumid(s).as_str());
            // A lone player has no rival.
            let titled = !several || session_title(s).is_ok_and(|t| !t.trim().is_empty());
            Candidate { status: session_status(s), is_current, titled }
        })
        .collect();
    let index = pick_session(&candidates)?;
    Some(sessions.swap_remove(index))
}

/// Send a command only to this media session.
pub fn try_transport(session: &GlobalSystemMediaTransportControlsSession, command: MediaCommand) -> bool {
    match command {
        MediaCommand::TogglePlayPause => session.TryTogglePlayPauseAsync(),
        MediaCommand::Pause => session.TryPauseAsync(),
        MediaCommand::Play => session.TryPlayAsync(),
        MediaCommand::Next => session.TrySkipNextAsync(),
        MediaCommand::Previous => session.TrySkipPreviousAsync(),
    }
    .and_then(|op| op.join())
    .unwrap_or(false)
}

/// Send `command` to the player that plays (else the one paused, else Windows' current one).
pub fn send(command: MediaCommand) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|op| op.join()).map_err(|e| e.to_string())?;
    let session = choose_session(&manager).ok_or("nothing is playing")?;
    if try_transport(&session, command) { Ok(()) } else { Err("the media app rejected the command".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(status: Status, is_current: bool) -> Candidate {
        Candidate { status, is_current, titled: true }
    }

    #[test]
    fn a_playing_player_beats_the_current_paused_one() {
        assert_eq!(pick_session(&[cand(Status::Paused, true), cand(Status::Playing, false)]), Some(1));
        assert_eq!(pick_session(&[cand(Status::Other, false), cand(Status::Paused, false)]), Some(1));
    }

    #[test]
    fn the_current_session_wins_ties() {
        assert_eq!(pick_session(&[cand(Status::Playing, false), cand(Status::Playing, true)]), Some(1));
        assert_eq!(pick_session(&[]), None);
    }

    #[test]
    fn a_player_without_a_title_never_hides_one_with_a_title() {
        let blank = Candidate { titled: false, ..cand(Status::Playing, true) };
        assert_eq!(pick_session(&[blank.clone(), cand(Status::Paused, false)]), Some(1));
        assert_eq!(pick_session(&[blank]), Some(0));
    }
}
