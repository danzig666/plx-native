//! Keeps `plx_os::devcaps::arc` current: whether the soundbar on eARC lists DTS.
//!
//! One worker for the life of the app. It reads `arccontroller/getARCState`, then listens to the active
//! sound output and reads again whenever that changes, or after [`REFRESH`] of silence (another
//! soundbar on the same output moves nothing the subscription reports). Both methods are in the public
//! group, and neither writes anything. Not in a store build, whose manifest does not ask for them.

#[cfg(not(test))]
pub fn start() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static STARTED: AtomicBool = AtomicBool::new(false);
    if plx_os::tv::device::info().major < plx_os::devcaps::arc::FIRST_MAJOR
        || STARTED.swap(true, Ordering::Relaxed)
    {
        return;
    }
    let _ = plx_base::task::spawn("arc-watch", live::run);
}

#[cfg(test)]
pub fn start() {}

#[cfg(not(test))]
mod live {
    use crate::webos::ls2;
    use plx_os::devcaps::arc;
    use plx_os::tv::sound::parse_active_output;
    use std::time::Duration;

    const REFRESH: Duration = Duration::from_secs(5 * 60);
    /// The pause after a bus failure or a reply that ended the subscription early.
    const RETRY: Duration = Duration::from_secs(30);

    pub(super) fn run() {
        loop {
            if !listen_once() {
                std::thread::sleep(RETRY);
            }
        }
    }

    /// One subscription: publishes on its first reply, ends when the output changes. `false` when it
    /// could not listen, so the caller backs off.
    fn listen_once() -> bool {
        let Ok(registration) = ls2::register() else {
            return false;
        };
        let mut output: Option<Option<String>> = None;
        let ended = registration.stream(
            "luna://com.webos.service.audio/getSoundOutput",
            r#"{"subscribe":true}"#,
            REFRESH,
            REFRESH,
            &mut |raw| {
                let now = parse_active_output(raw);
                match &output {
                    None => {
                        publish(now.as_deref());
                        output = Some(now);
                        false
                    }
                    Some(before) => *before != now,
                }
            },
        );
        match ended {
            Ok(()) => true,
            Err(ls2::Fail::Timeout) => output.is_some(),
            Err(ls2::Fail::Setup { .. }) => false,
        }
    }

    fn publish(output: Option<&str>) {
        let state = match ls2::call_once("luna://com.webos.service.arccontroller/getARCState", "{}") {
            Ok(raw) => arc::parse(output, &raw),
            Err(_) => arc::ArcDts::Unknown,
        };
        arc::publish(state);
    }
}
