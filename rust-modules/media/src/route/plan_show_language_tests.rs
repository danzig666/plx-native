//! **A show's own language settings win** (this fork; the owner's kids' shows, 2026-11-29): a
//! series set to Hungarian in Plex plays Hungarian even when PMS has marked the English track
//! selected (PMS applies the account's default language to `Stream.selected`, so an English account
//! made every Hungarian-set show open in English) or the profile remembered an earlier pick. Only
//! this playback's own pick, and a subtitle sidecar the server has selected, still rank above it.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use plx_data::metadata::{PlayingItem, Stream};
use plx_plex::plex::session::prefs::SubtitleTrackMemo;
use plx_plex::plex::ShowLangPrefs;

fn audio(id: i64, lang: &str, selected: bool, default: bool) -> Stream {
    Stream { selected, ..trk(id, "ac3", lang, default) }
}

fn hungarian_show() -> AudioLangPrefs<'static> {
    AudioLangPrefs::new(Some("hu-HU"), Some("en"))
}

/// The reported case: the Hungarian dub is the file default, PMS has the English track selected
/// (the English account's language), and the show is set to Hungarian. Hungarian plays, on direct
/// play, a remux and a re-encode alike.
#[test]
fn the_shows_language_beats_the_servers_selected_track() {
    let tracks = [audio(1, "hun", false, true), audio(2, "eng", true, false)];
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &tracks, "ac3", hungarian_show()), Some((0, "ac3".into(), 1)));
    assert_eq!(encode_audio_id(true, 1, 0, &tracks, hungarian_show()), 1, "remux");
    assert_eq!(encode_audio_id(false, 1, 0, &tracks, hungarian_show()), 1, "re-encode");
    let no_show = AudioLangPrefs::new(None, Some("en"));
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &tracks, "ac3", no_show), Some((1, "ac3".into(), 2)),
        "control: with no show setting the server's selection still plays");
}

/// A pick remembered from an earlier episode in another language no longer overrides the show.
#[test]
fn the_shows_language_beats_a_remembered_pick_in_another_language() {
    let tracks = [audio(1, "hun", false, true), audio(2, "eng", false, false)];
    let prefs = AudioLangPrefs { remembered: Some(1), ..hungarian_show() };
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &tracks, "ac3", prefs), Some((0, "ac3".into(), 1)));
}

/// A remembered or server-selected track IN the show's language is the more specific answer and
/// is kept: of two Hungarian tracks, the one picked before plays, not merely the first.
#[test]
fn a_specific_track_in_the_shows_language_is_kept() {
    let tracks = [audio(1, "hun", false, true), audio(2, "hun", false, false), audio(3, "eng", true, false)];
    let prefs = AudioLangPrefs { remembered: Some(1), ..hungarian_show() };
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &tracks, "ac3", prefs), Some((1, "ac3".into(), 2)));
    let selected_hungarian = [audio(1, "hun", false, true), audio(2, "hun", true, false), audio(3, "eng", false, false)];
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &selected_hungarian, "ac3", hungarian_show()), Some((1, "ac3".into(), 2)));
}

/// This playback's own pick is the viewer's latest word and still wins over the show.
#[test]
fn this_playbacks_own_pick_still_beats_the_show() {
    let tracks = [audio(1, "hun", false, true), audio(2, "eng", false, false)];
    assert_eq!(audio_intents(&tracks, hungarian_show(), 2)[0], AudioIntent::Selection(1));
}

/// A show language the file has no track in changes nothing: the old order decides.
#[test]
fn a_show_language_with_no_track_changes_nothing() {
    let tracks = [audio(1, "eng", false, true), audio(2, "fra", true, false)];
    assert_eq!(pick_dp_audio_pref(&plx_os::devcaps::caps(), &tracks, "ac3", hungarian_show()), Some((1, "ac3".into(), 2)));
}

// ---- subtitles ---------------------------------------------------------------------------------

fn text_sub(id: i64, lang: &str) -> Stream {
    sub(id, id, lang, false)
}

fn episode(subs: Vec<Stream>) -> PlayingItem {
    PlayingItem { kind: "episode".into(), show_rk: "show-1".into(), ..PlayingItem::with_subs(subs) }
}

fn show_subs(lang: Option<&str>, mode: i32) -> ShowLangPrefs {
    ShowLangPrefs { audio: None, subtitle: lang.map(str::to_owned), subtitle_mode: mode }
}

fn english_memo() -> SubtitleMemo {
    SubtitleMemo::Track(SubtitleTrackMemo { lang: "eng".into(), kind: "text".into(), ..Default::default() })
}

/// The show says "always show, Hungarian": Hungarian is on screen, over the server's selected
/// English track and over a remembered English pick.
#[test]
fn the_shows_subtitle_setting_beats_the_server_selection_and_memory() {
    let item = episode(vec![text_sub(1, "hun"), server_selected(text_sub(2, "eng"))]);
    let show = show_subs(Some("hu-HU"), 2);
    let picked = pick_subtitle(&item, &show, SubtitleLangPrefs::default(), "hun", None, None);
    assert_eq!((picked.pick, picked.source), (Some((1, 0)), SubPickSource::Show));
    let memo = english_memo();
    let remembered = pick_subtitle(&item, &show, SubtitleLangPrefs::default(), "hun", None, Some(&memo));
    assert_eq!((remembered.pick, remembered.source), (Some((1, 0)), SubPickSource::Show));
}

/// The show's own mode says no subtitles ("manually selected"): none are shown, whatever the server
/// selected or the profile remembered.
#[test]
fn the_shows_own_mode_turns_subtitles_off() {
    let item = episode(vec![text_sub(1, "hun"), server_selected(text_sub(2, "eng"))]);
    let memo = english_memo();
    let off = pick_subtitle(&item, &show_subs(Some("hu-HU"), 0), SubtitleLangPrefs::default(), "hun", None, Some(&memo));
    assert_eq!((off.pick, off.source), (None, SubPickSource::Show));
    // "shown with foreign audio" and the audio IS Hungarian: off as well
    let foreign = pick_subtitle(&item, &show_subs(Some("hu-HU"), 1), SubtitleLangPrefs::default(), "hun", None, None);
    assert_eq!((foreign.pick, foreign.source), (None, SubPickSource::Show));
}

/// What still ranks above the show: this playback's own pick, and a sidecar the server selected
/// (the player restores that one itself).
#[test]
fn this_playbacks_pick_and_a_server_sidecar_still_rank_above_the_show() {
    let item = episode(vec![text_sub(1, "hun"), text_sub(2, "eng")]);
    let show = show_subs(Some("hu-HU"), 2);
    let own = pick_subtitle(&item, &show, SubtitleLangPrefs::default(), "hun", Some(2), None);
    assert_eq!((own.pick, own.source), (Some((2, 1)), SubPickSource::Override));
    let with_sidecar = episode(vec![text_sub(1, "hun"), server_selected(Stream { key: "/library/streams/9".into(), ..sub(9, 9, "eng", true) })]);
    assert_ne!(pick_subtitle(&with_sidecar, &show, SubtitleLangPrefs::default(), "hun", None, None).source, SubPickSource::Show);
}

/// A show that sets only a language leaves the mode to the account: with the account wanting none,
/// the show does not force subtitles off over the server's selection; and a show language with no
/// track in the file changes nothing.
#[test]
fn a_show_language_alone_or_one_with_no_track_changes_nothing() {
    let item = episode(vec![text_sub(1, "hun"), server_selected(text_sub(2, "eng"))]);
    let lang_only = pick_subtitle(&item, &show_subs(Some("hu-HU"), -1), SubtitleLangPrefs::default(), "hun", None, None);
    assert_eq!((lang_only.pick, lang_only.source), (Some((2, 1)), SubPickSource::Server));
    let no_track = pick_subtitle(&item, &show_subs(Some("de-DE"), 2), SubtitleLangPrefs::default(), "hun", None, None);
    assert_eq!((no_track.pick, no_track.source), (Some((2, 1)), SubPickSource::Server));
}

/// A subtitle the viewer picked before playback (Detail's Audio & Subtitles, `SubPick::Track`) is the
/// viewer's own word for this start and outranks the show, like a pick during playback.
#[test]
fn a_pre_play_subtitle_pick_beats_the_show() {
    let mut item = episode(vec![text_sub(1, "hun"), server_selected(text_sub(2, "eng"))]);
    item.sub_choice = plx_data::metadata::SubPick::Track(2);
    let picked = pick_subtitle(&item, &show_subs(Some("hu-HU"), 2), SubtitleLangPrefs::default(), "hun", None, None);
    assert_eq!(picked.pick, Some((2, 1)));
    assert_ne!(picked.source, SubPickSource::Show);
}

/// An audio track picked before playback arrives as the session pick and outranks the show.
#[test]
fn a_pre_play_audio_pick_beats_the_show() {
    let tracks = [audio(1, "hun", false, true), audio(2, "eng", true, false)];
    assert_eq!(audio_intents(&tracks, hungarian_show(), 2)[0], AudioIntent::Selection(1));
}

// ---- what the Audio & Subtitles panel shows: what a start plays (`expected_choice`) ---------------

/// The report (2026-11-29, Super Kitties): the Hungarian dub is the file's default and the server's
/// selection, the account is English with "always show" English subtitles, and the show sets nothing.
/// A start plays English with English subtitles, so that is what the panel must show; with the show
/// set to Hungarian and its subtitles manual, Hungarian and none.
#[test]
fn the_panel_expects_what_a_start_plays() {
    let mut item = episode(vec![text_sub(5, "eng")]);
    item.audio = vec![audio(1, "hun", true, true), audio(2, "eng", false, false)];
    let unset = ShowLangPrefs::default();
    let account = ExpectInputs { show: &unset, account_audio: Some("en"), account_subs: Some((Some("en"), 2, 0)), automatic_forced: false, memory: &[] };
    assert_eq!(expected_choice(&item, &account), (2, 5), "the account's English and its subtitles");
    let set = ShowLangPrefs { audio: Some("hu-HU".into()), subtitle: None, subtitle_mode: 0 };
    let show = ExpectInputs { show: &set, ..account };
    assert_eq!(expected_choice(&item, &show), (1, 0), "the show's Hungarian, subtitles off");
    let nobody = ExpectInputs { show: &unset, account_audio: None, account_subs: None, automatic_forced: false, memory: &[] };
    assert_eq!(expected_choice(&item, &nobody), (1, 0), "no rule: the file's default, no subtitle");
}

/// The report (2026-12-23): a film's audio was switched to Hungarian while it played, and resuming it from
/// Continue Watching came back in the account's English. The Hungarian dub is the file's default, so the
/// server's selection of it says nothing; the film's own remembered pick does, and the Off beside it.
#[test]
fn a_resumed_film_keeps_the_tracks_picked_while_it_played() {
    let mut film = PlayingItem { kind: "movie".into(), rk: "film-1".into(), ..PlayingItem::with_subs(vec![text_sub(5, "eng")]) };
    film.audio = vec![audio(1, "hun", true, true), audio(2, "eng", false, false)];
    let hungarian = crate::route::memo_of_audio(&film.audio, 0);
    let unset = ShowLangPrefs::default();
    let english = |memory| ExpectInputs { show: &unset, account_audio: Some("en"), account_subs: Some((Some("en"), 2, 0)),
        automatic_forced: false, memory };
    assert_eq!(expected_choice(&film, &english(&[])), (2, 5), "control: nothing picked, the account decides");
    let picked = [TrackMemoryEntry::new("machine", "film-1", hungarian, Some(SubtitleMemo::Off))];
    assert_eq!(expected_choice(&film, &english(&picked)), (1, 0), "Hungarian and no subtitle, as it was left");
    film.rk = "film-2".into();
    assert_eq!(expected_choice(&film, &english(&picked)), (2, 5), "another film does not take them");
}

/// "Forced subtitles by audio" ranks below a show's own subtitle settings, and the panel knows of it.
#[test]
fn forced_subtitles_by_audio_follow_the_show_and_reach_the_panel() {
    let forced = Stream { forced: true, ..text_sub(6, "hun") };
    let mut item = episode(vec![text_sub(5, "eng"), forced]);
    item.audio = vec![audio(1, "hun", true, true)];
    let unset = ShowLangPrefs::default();
    let on = ExpectInputs { show: &unset, account_audio: None, account_subs: Some((Some("en"), 2, 0)), automatic_forced: true, memory: &[] };
    assert_eq!(expected_choice(&item, &on), (1, 6), "the forced track of the audio that plays");
    let manual = show_subs(None, 0);
    assert_eq!(expected_choice(&item, &ExpectInputs { show: &manual, ..on }), (1, 0), "the show says none");
}
