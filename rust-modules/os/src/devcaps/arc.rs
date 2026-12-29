//! What the soundbar or receiver on HDMI ARC/eARC says it can decode, as far as DTS goes.
//!
//! The device table and `gstcool.conf` ([`super::Caps`]) describe the television's own decoders. A set
//! with a DTS decoder accepts a DTS track, plays the picture and reports no error even where nothing is
//! heard from the soundbar: an OLED65C35LA on webOS 10.2.2 with an eARC soundbar that lists DD, DD+,
//! TrueHD and PCM. The television publishes that list (`com.webos.service.arccontroller/getARCState`),
//! so a play start on such an output leaves DTS out ([`super::start_caps`]) and the server converts it.
//!
//! **Fail-open.** Only a list that was read, is not empty and names no DTS takes anything away.
//! The platform's worker publishes; a play start reads one atomic and never waits.

use std::sync::atomic::{AtomicU8, Ordering};

/// The first webOS release the rule applies to: the one it was observed on.
pub const FIRST_MAJOR: u32 = 10;

/// Whether the active sound output takes DTS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ArcDts {
    /// Not an ARC output, not read yet, or an answer that says nothing.
    Unknown = 0,
    Listed = 1,
    NotListed = 2,
}

static STATE: AtomicU8 = AtomicU8::new(ArcDts::Unknown as u8);

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static THREAD_STATE: std::cell::Cell<Option<ArcDts>> = const { std::cell::Cell::new(None) };
}

/// Make [`dts`] answer `state` on THIS test thread until the guard drops.
#[cfg(any(test, feature = "test-support"))]
pub fn on_this_thread_for_test(state: ArcDts) -> ArcGuard {
    ArcGuard(THREAD_STATE.with(|slot| slot.replace(Some(state))))
}

#[cfg(any(test, feature = "test-support"))]
pub struct ArcGuard(Option<ArcDts>);

#[cfg(any(test, feature = "test-support"))]
impl Drop for ArcGuard {
    fn drop(&mut self) {
        THREAD_STATE.with(|slot| slot.set(self.0.take()));
    }
}

/// The last published answer. Performs no call and never waits.
pub fn dts() -> ArcDts {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(state) = THREAD_STATE.with(|slot| slot.get()) {
        return state;
    }
    match STATE.load(Ordering::Relaxed) {
        1 => ArcDts::Listed,
        2 => ArcDts::NotListed,
        _ => ArcDts::Unknown,
    }
}

/// The platform worker's answer, logged when it changes.
pub fn publish(state: ArcDts) {
    if STATE.swap(state as u8, Ordering::Relaxed) != state as u8 {
        plx_base::eventlog::log(&format!("devcaps: soundbar on ARC/eARC: dts {state:?}"));
    }
}

/// `output` is the active sound output's name; `raw` is `getARCState`'s reply. PURE.
pub fn parse(output: Option<&str>, raw: &str) -> ArcDts {
    if !output.is_some_and(crate::tv::sound::arc_output) {
        return ArcDts::Unknown;
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else {
        return ArcDts::Unknown;
    };
    if v["returnValue"].as_bool() != Some(true) || v["arcActivation"].as_str() != Some("eARC") {
        return ArcDts::Unknown;
    }
    let names: Vec<&str> =
        v["earcCapability"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).collect();
    if names.is_empty() {
        ArcDts::Unknown
    } else if names.iter().any(|n| n.to_ascii_uppercase().starts_with("DTS")) {
        ArcDts::Listed
    } else {
        ArcDts::NotListed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reply of an OLED65C35LA (webOS 10.2.2) with an eARC soundbar, trimmed to the keys read.
    const NO_DTS: &str = r#"{"returnValue":true,"arcProfile":"","arcActivation":"eARC",
        "earcCapability":["DD","DD+","MAT2PCM","TrueHD","PCM"],"earcATMOS":true}"#;

    #[test]
    fn a_read_list_without_dts_is_the_only_answer_that_takes_it_away() {
        assert_eq!(parse(Some("external_arc"), NO_DTS), ArcDts::NotListed);
        for name in ["DTS", "DTSHD", "DTSHD_MA"] {
            let raw = NO_DTS.replace("\"DD\",", &format!("\"DD\",\"{name}\","));
            assert_eq!(parse(Some("external_arc"), &raw), ArcDts::Listed, "{name}");
        }
    }

    #[test]
    fn anything_that_says_nothing_stays_unknown() {
        assert_eq!(parse(Some("tv_speaker"), NO_DTS), ArcDts::Unknown, "the television's own speakers");
        assert_eq!(parse(None, NO_DTS), ArcDts::Unknown);
        let arc = Some("external_arc");
        assert_eq!(parse(arc, r#"{"returnValue":false}"#), ArcDts::Unknown);
        assert_eq!(parse(arc, r#"{"returnValue":true,"arcActivation":"eARC","earcCapability":[]}"#), ArcDts::Unknown);
        assert_eq!(parse(arc, &NO_DTS.replace("\"eARC\"", "\"none\"")), ArcDts::Unknown);
        assert_eq!(parse(arc, "not json"), ArcDts::Unknown);
    }
}
