//! **What a start would play with no pick, read off the frame** (this fork): the IO half of the
//! Audio & Subtitles panel's expectation. [`expect_ask`] captures on the MAIN thread what the
//! resolve captures there (the profile's track memory, through the memory door's mirror), and
//! [`expected_tracks`] runs on a worker the application starts: it reads the show's own language
//! settings and the account's audio and subtitle preferences exactly as `build_stream` does (the
//! plex.tv answer is cached), then the plan's pure [`super::expected_choice`].

use plx_data::metadata::{ExpectedTracks, PlayingItem, PreplayTracks, SubPick};
use plx_plex::plex::session::prefs::TrackMemoryEntry;

/// Everything the worker needs, captured on the main thread.
pub struct ExpectAsk {
    pub part_id: i64,
    item: PlayingItem,
    memory: Vec<TrackMemoryEntry>,
    automatic_forced: bool,
}

/// MAIN THREAD: the ask for the panel's item, `None` when its file has no part to name.
pub fn expect_ask(tracks: &PreplayTracks) -> Option<ExpectAsk> {
    let part_id = super::PreplayItem::of(tracks).part_id;
    if part_id <= 0 {
        return None;
    }
    let item = PlayingItem {
        sid: tracks.sid,
        rk: tracks.rk.clone(),
        show_rk: tracks.show_rk.clone(),
        kind: tracks.kind.clone(),
        duration_ms: None,
        audio: tracks.audio.clone(),
        subs: tracks.subs.clone(),
        video_fps: 0.0,
        width: 0,
        height: 0,
        bitrate: 0,
        video_kbps: 0,
        video_bit_depth: None,
        dovi: Default::default(),
        markers: Vec::new(),
        chapters: Vec::new(),
        hdr: false,
        sub_choice: SubPick::Server,
        versions: Vec::new(),
    };
    Some(ExpectAsk { part_id, item, memory: super::decision::track_memory_for(tracks.sid),
        automatic_forced: super::automatic_forced_subtitles() })
}

/// WORKER: the tracks a start of the asked file plays with no pick.
pub fn expected_tracks(ask: &ExpectAsk, client: &plx_plex::plex::Client) -> ExpectedTracks {
    let show = Some(ask.item.show_rk.as_str())
        .filter(|rk| !rk.is_empty())
        .and_then(|rk| client.show_language_prefs(rk))
        .unwrap_or_default();
    let account = account_preferences();
    let (audio, subs) = match &account {
        Some(p) => (p.language.as_deref(), Some((p.subtitle_language.as_deref(), p.subtitle_mode, p.subtitle_forced))),
        None => (None, None),
    };
    let inputs = super::ExpectInputs { show: &show, account_audio: audio, account_subs: subs,
        automatic_forced: ask.automatic_forced, memory: &ask.memory };
    let (audio_sid, sub_sid) = super::expected_choice(&ask.item, &inputs);
    plx_base::eventlog::log(&format!(
        "preplay: a start would play audio {audio_sid}, subtitle {sub_sid} (show audio {}, subtitle {}, mode {}; account audio {})",
        show.audio.as_deref().unwrap_or("-"), show.subtitle.as_deref().unwrap_or("-"), show.subtitle_mode,
        audio.unwrap_or("-")));
    ExpectedTracks { part_id: ask.part_id, audio_sid, sub_sid }
}

/// The active profile's plex.tv audio and subtitle preferences, as the resolve reads them.
fn account_preferences() -> Option<plx_plex::plex::account::AudioPreferences> {
    let profile = plx_plex::plex::session::current_snapshot();
    let user = profile.user.as_ref()?;
    let credential = plx_plex::plex::session::plex_tv_credential(user)?;
    let session = plx_plex::plex::session::peek();
    if session.client_id.is_empty() {
        return None;
    }
    match plx_plex::plex::account::AccountClient::audio_preferences(&session.client_id, &credential, user, profile.generation) {
        plx_plex::plex::account::AudioPreferencesOutcome::Available(prefs) => Some(prefs),
        _ => None,
    }
}
