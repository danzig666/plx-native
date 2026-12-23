//! **What a start would play with no pick** (this fork), as a child of [`super`]: the plan's own
//! audio ranking ([`audio_intents`] through [`encode_audio_id`], which names the intent's track
//! whatever its codec) and its one subtitle ladder ([`pick_subtitle`]) over the same inputs the
//! resolve reads, so the Audio & Subtitles panel shows the tracks a start lands on. PURE.

use super::*;

/// The resolve's inputs for the tracks, as the application read them off the frame.
pub struct ExpectInputs<'a> {
    pub show: &'a plx_plex::plex::ShowLangPrefs,
    /// The account's `defaultAudioLanguage`.
    pub account_audio: Option<&'a str>,
    /// The account's subtitle language, mode and forced rule.
    pub account_subs: Option<(Option<&'a str>, i64, i64)>,
    /// The profile's own "Forced subtitles by audio" setting.
    pub automatic_forced: bool,
    /// The profile's remembered picks on the item's server ([`show_memory`] finds the show's).
    pub memory: &'a [TrackMemoryEntry],
}

/// The audio and subtitle stream ids (`0`: none) a start of `item` with no pick plays.
pub fn expected_choice(item: &plx_data::metadata::PlayingItem, inputs: &ExpectInputs<'_>) -> (i64, i64) {
    let tracks = item.audio.as_slice();
    let entry = show_memory(inputs.memory, item);
    let remembered = entry
        .and_then(|e| e.audio.as_ref())
        .and_then(|memo| match_audio(tracks, memo, |i| audio_is_commentary(tracks, i)).ok());
    let prefs = AudioLangPrefs { remembered, ..AudioLangPrefs::new(inputs.show.audio.as_deref(), inputs.account_audio) };
    let audio_sid = encode_audio_id(false, 0, 0, tracks, prefs);
    let audio_lang = tracks.iter().find(|s| s.id == audio_sid).map(|s| s.lang_code.clone()).unwrap_or_default();
    let (language, mode, forced) = inputs.account_subs.unwrap_or((None, 0, 0));
    let account = SubtitleLangPrefs { language, mode, forced, automatic_forced: inputs.automatic_forced };
    let sub = pick_subtitle(item, inputs.show, account, &audio_lang, None, entry.and_then(|e| e.subtitle.as_ref()));
    (audio_sid, sub.pick.map_or(0, |(id, _)| id))
}
