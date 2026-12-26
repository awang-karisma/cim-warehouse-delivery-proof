//! Automatic uploads without the window: when a Proof Photo has finished
//! copying ([`SettleTracker`]) and when the next upload pass should start
//! ([`PassScheduler`]). Time comes from a [`Stopwatch`] so tests control it.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How long a photo's size and modification time must stay unchanged before
/// it is uploaded.
pub const QUIET_PERIOD: Duration = Duration::from_secs(5);

/// What a photo looked like when last checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Signature {
    size: u64,
    modified: Option<SystemTime>,
}

/// Remembers each photo's size and modification time between passes; a photo
/// is settled once they haven't changed for the quiet period, so a half-copied
/// file is never uploaded.
pub struct SettleTracker {
    quiet: Duration,
    seen: HashMap<PathBuf, (Signature, Instant)>,
    /// When the earliest photo found not yet settled will be.
    retry_at: Option<Instant>,
}

impl SettleTracker {
    pub fn new(quiet: Duration) -> Self {
        Self {
            quiet,
            seen: HashMap::new(),
            retry_at: None,
        }
    }

    /// Whether `photo` has been unchanged for the quiet period at `now`. A
    /// photo that can't be read is not settled.
    pub fn is_settled(&mut self, photo: &Path, now: Instant) -> bool {
        let Ok(metadata) = fs::metadata(photo) else {
            self.seen.remove(photo);
            return false;
        };
        let signature = Signature {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        };
        let (_, since) = self
            .seen
            .entry(photo.to_path_buf())
            .and_modify(|(seen, since)| {
                if *seen != signature {
                    *seen = signature;
                    *since = now;
                }
            })
            .or_insert((signature, now));
        let settles_at = *since + self.quiet;
        if now >= settles_at {
            return true;
        }
        self.retry_at = Some(self.retry_at.map_or(settles_at, |at| at.min(settles_at)));
        false
    }

    /// When the earliest photo found not settled since the last call will be;
    /// `None` if every photo checked was settled.
    pub fn take_retry_at(&mut self) -> Option<Instant> {
        self.retry_at.take()
    }
}

/// Decides when upload passes start: one at a time, at start-up, on request
/// (the folder watcher, "Upload now"), when the periodic rescan is due, and
/// when a photo that wasn't settled yet should be. Requests that arrive
/// during a pass become a single follow-up pass.
pub struct PassScheduler {
    rescan_interval: Duration,
    quiet: Duration,
    next_rescan: Instant,
    /// When the Proof Folder will have been quiet for `quiet` since the last
    /// change the watcher saw.
    changes_settle_at: Option<Instant>,
    retry_at: Option<Instant>,
    requested: bool,
    running: bool,
    /// The settings revision last seen; a new one means setup finished or
    /// Pengaturan saved, so the archive may only now be able to upload.
    settings_revision: u64,
}

impl PassScheduler {
    /// A scheduler whose first [`poll`](Self::poll) starts a pass; folder
    /// changes start one once the folder has been quiet for `quiet`.
    pub fn new(rescan_interval: Duration, quiet: Duration, now: Instant) -> Self {
        Self {
            rescan_interval,
            quiet,
            next_rescan: now + rescan_interval,
            changes_settle_at: None,
            retry_at: None,
            requested: true,
            running: false,
            settings_revision: 0,
        }
    }

    /// Asks for a pass as soon as none is running.
    pub fn request(&mut self) {
        self.requested = true;
    }

    /// The settings' current revision: a new one asks for a pass, so an
    /// archive set up after start-up uploads without waiting for the rescan.
    pub fn settings_revision(&mut self, revision: u64) {
        if revision != self.settings_revision {
            self.settings_revision = revision;
            self.requested = true;
        }
    }

    /// The watcher saw a change in the folder at `now`. No photo it touched
    /// can be settled before the quiet period, so the pass waits for that,
    /// and each further change pushes it back.
    pub fn folder_changed(&mut self, now: Instant) {
        self.changes_settle_at = Some(now + self.quiet);
    }

    /// Whether a pass is running.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Whether to start a pass now; if so it counts as running until
    /// [`finished`](Self::finished).
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.running {
            return false;
        }
        let changes_settled = self.changes_settle_at.is_some_and(|at| now >= at);
        let due = self.requested
            || changes_settled
            || now >= self.next_rescan
            || self.retry_at.is_some_and(|at| now >= at);
        if due {
            self.running = true;
            self.requested = false;
            self.retry_at = None;
            if changes_settled {
                self.changes_settle_at = None;
            }
        }
        due
    }

    /// The running pass ended at `now`; `retry_at` is when a photo it skipped
    /// as not yet settled will be.
    pub fn finished(&mut self, now: Instant, retry_at: Option<Instant>) {
        self.running = false;
        self.next_rescan = now + self.rescan_interval;
        self.retry_at = retry_at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{ManualStopwatch, Stopwatch};

    #[test]
    fn a_photo_settles_once_unchanged_for_the_quiet_period() {
        let dir = tempfile::TempDir::new().unwrap();
        let photo = dir.path().join("a.jpg");
        fs::write(&photo, b"half").unwrap();
        let clock = ManualStopwatch::default();
        let mut tracker = SettleTracker::new(QUIET_PERIOD);

        assert!(!tracker.is_settled(&photo, clock.now()));
        clock.advance(QUIET_PERIOD - Duration::from_millis(1));
        assert!(!tracker.is_settled(&photo, clock.now()));
        clock.advance(Duration::from_millis(1));
        assert!(tracker.is_settled(&photo, clock.now()));
    }

    #[test]
    fn a_photo_still_growing_starts_its_quiet_period_again() {
        let dir = tempfile::TempDir::new().unwrap();
        let photo = dir.path().join("a.jpg");
        fs::write(&photo, b"half").unwrap();
        let clock = ManualStopwatch::default();
        let mut tracker = SettleTracker::new(QUIET_PERIOD);
        assert!(!tracker.is_settled(&photo, clock.now()));

        clock.advance(QUIET_PERIOD);
        fs::write(&photo, b"half and the rest").unwrap();
        assert!(!tracker.is_settled(&photo, clock.now()));
        clock.advance(QUIET_PERIOD - Duration::from_millis(1));
        assert!(!tracker.is_settled(&photo, clock.now()));
        clock.advance(Duration::from_millis(1));
        assert!(tracker.is_settled(&photo, clock.now()));
    }

    #[test]
    fn a_missing_photo_is_not_settled() {
        let dir = tempfile::TempDir::new().unwrap();
        let clock = ManualStopwatch::default();
        let mut tracker = SettleTracker::new(QUIET_PERIOD);
        assert!(!tracker.is_settled(&dir.path().join("gone.jpg"), clock.now()));
    }

    #[test]
    fn the_tracker_says_when_to_look_again_for_photos_not_settled() {
        let dir = tempfile::TempDir::new().unwrap();
        let (first, second) = (dir.path().join("a.jpg"), dir.path().join("b.jpg"));
        fs::write(&first, b"a").unwrap();
        let clock = ManualStopwatch::default();
        let start = clock.now();
        let mut tracker = SettleTracker::new(QUIET_PERIOD);
        assert_eq!(tracker.take_retry_at(), None);

        tracker.is_settled(&first, clock.now());
        clock.advance(Duration::from_secs(2));
        fs::write(&second, b"b").unwrap();
        tracker.is_settled(&second, clock.now());
        assert_eq!(tracker.take_retry_at(), Some(start + QUIET_PERIOD));
        assert_eq!(tracker.take_retry_at(), None);

        clock.advance(QUIET_PERIOD);
        assert!(tracker.is_settled(&first, clock.now()));
        assert_eq!(tracker.take_retry_at(), None);
    }

    const RESCAN: Duration = Duration::from_secs(300);

    #[test]
    fn the_first_pass_starts_right_away() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        assert!(scheduler.is_running());
    }

    #[test]
    fn only_one_pass_runs_and_requests_during_it_coalesce_into_one_follow_up() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));

        scheduler.request();
        scheduler.request();
        scheduler.request();
        assert!(!scheduler.poll(clock.now()), "a pass is already running");

        clock.advance(Duration::from_secs(1));
        scheduler.finished(clock.now(), None);
        assert!(!scheduler.is_running());
        assert!(scheduler.poll(clock.now()), "one follow-up pass");
        scheduler.finished(clock.now(), None);
        assert!(!scheduler.poll(clock.now()), "and only one");
    }

    #[test]
    fn a_request_while_idle_starts_a_pass() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), None);
        clock.advance(Duration::from_secs(10));
        assert!(!scheduler.poll(clock.now()));

        scheduler.request();
        assert!(scheduler.poll(clock.now()));
    }

    #[test]
    fn the_periodic_rescan_starts_a_pass_after_the_interval() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        clock.advance(Duration::from_secs(20));
        scheduler.finished(clock.now(), None);

        clock.advance(RESCAN - Duration::from_millis(1));
        assert!(!scheduler.poll(clock.now()));
        clock.advance(Duration::from_millis(1));
        assert!(scheduler.poll(clock.now()));
    }

    #[test]
    fn folder_changes_start_a_pass_once_the_folder_has_been_quiet() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), None);

        scheduler.folder_changed(clock.now());
        clock.advance(Duration::from_secs(3));
        scheduler.folder_changed(clock.now());
        clock.advance(QUIET_PERIOD - Duration::from_millis(1));
        assert!(!scheduler.poll(clock.now()), "still copying");
        clock.advance(Duration::from_millis(1));
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), None);
        clock.advance(QUIET_PERIOD);
        assert!(!scheduler.poll(clock.now()), "the change is handled");
    }

    #[test]
    fn a_change_during_a_pass_gets_its_own_pass_after_it() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        scheduler.folder_changed(clock.now());
        clock.advance(QUIET_PERIOD);
        scheduler.finished(clock.now(), None);
        assert!(scheduler.poll(clock.now()));
    }

    #[test]
    fn a_pass_runs_again_when_a_skipped_photo_should_be_settled() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), Some(clock.now() + QUIET_PERIOD));

        clock.advance(QUIET_PERIOD - Duration::from_millis(1));
        assert!(!scheduler.poll(clock.now()));
        clock.advance(Duration::from_millis(1));
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), None);
        clock.advance(Duration::from_secs(1));
        assert!(!scheduler.poll(clock.now()), "the retry is used up");
    }

    #[test]
    fn a_settings_save_starts_a_pass_without_waiting_for_the_rescan() {
        let clock = ManualStopwatch::default();
        let mut scheduler = PassScheduler::new(RESCAN, QUIET_PERIOD, clock.now());
        assert!(scheduler.poll(clock.now()));
        scheduler.finished(clock.now(), None);

        scheduler.settings_revision(0);
        assert!(!scheduler.poll(clock.now()), "the revision it started with");

        scheduler.settings_revision(1);
        assert!(scheduler.poll(clock.now()), "setup or Pengaturan saved");
        scheduler.finished(clock.now(), None);
        scheduler.settings_revision(1);
        assert!(!scheduler.poll(clock.now()), "the same save only once");
    }
}
