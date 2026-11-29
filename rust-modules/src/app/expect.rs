//! **What a start would play, read off the frame** (this fork): the Audio & Subtitles panel's
//! expectation. A panel asks (`AppFx::ExpectTracks`); the Bridge captures the item's tracks and the
//! profile's track memory on the main thread (`route::expect_ask`) and a worker reads the show's and
//! the account's language settings and runs the plan's own ladder (`route::expected_tracks`). What
//! landed is published with each frame's views (`AppViews::expected`) and the panel moves its checks
//! to it. Every ask reads afresh (a setting changed in Plex since is seen on the next open); the last
//! reading stays published meanwhile.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;

use plx_data::metadata::{ExpectedTracks, PreplayTracks};
use plx_plex::plex::ServerId;

type Key = (ServerId, String);

/// How many items' readings are kept before the cache starts over.
const KEPT_READINGS: usize = 64;

pub(crate) struct TrackExpect {
    /// A live run reads; a controlled recording or replay and a test host never start the network read,
    /// so their frames stay what the recording says (the panel then shows the server's selection).
    enabled: bool,
    known: HashMap<Key, ExpectedTracks>,
    asked: HashSet<Key>,
    tx: mpsc::Sender<(Key, ExpectedTracks)>,
    rx: mpsc::Receiver<(Key, ExpectedTracks)>,
}

impl TrackExpect {
    /// The reader of a run: `live` is the Bridge's own live-or-controlled answer.
    pub(crate) fn for_run(live: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { enabled: live, known: HashMap::new(), asked: HashSet::new(), tx, rx }
    }

    /// The reading for `(sid, rk)`, if one has landed.
    pub(crate) fn get(&self, sid: ServerId, rk: &str) -> Option<ExpectedTracks> {
        self.known.get(&(sid, rk.to_owned())).copied()
    }

    /// Start a reading for the panel's item, unless one is already out for it. MAIN THREAD.
    pub(crate) fn ask(&mut self, tracks: &PreplayTracks) {
        let key = (tracks.sid, tracks.rk.clone());
        if !self.enabled || self.asked.contains(&key) {
            return;
        }
        let Some(ask) = plx_media::route::expect_ask(tracks) else { return };
        let Some(client) = plx_plex::plex::client_for(tracks.sid) else { return };
        let tx = self.tx.clone();
        let sent = key.clone();
        let started = plx_base::task::spawn_small("track-expect", move || {
            let expected = plx_media::route::expected_tracks(&ask, client);
            let _ = tx.send((sent, expected));
            plx_machine::present::wake_from_worker();
        });
        if started {
            self.asked.insert(key);
        }
    }

    /// One frame's look at the workers.
    pub(crate) fn tick(&mut self) {
        while let Ok((key, expected)) = self.rx.try_recv() {
            self.asked.remove(&key);
            // A reading is per opened item; a long session does not need every one it ever made.
            if self.known.len() >= KEPT_READINGS {
                self.known.clear();
            }
            self.known.insert(key, expected);
        }
    }
}
