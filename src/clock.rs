//! "Today" in the company's timezone and elapsed time, behind traits so
//! tests can fix them.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

pub trait Clock: Send + Sync {
    /// Today's date in the company's timezone.
    fn today(&self) -> Date;
}

/// The real clock, in a given timezone (by default the PC's own).
pub struct SystemClock {
    time_zone: TimeZone,
}

impl SystemClock {
    pub fn new(time_zone: TimeZone) -> Self {
        Self { time_zone }
    }

    /// The PC's local timezone; the office runs on WITA.
    pub fn local() -> Self {
        Self::new(TimeZone::system())
    }
}

impl Clock for SystemClock {
    fn today(&self) -> Date {
        Timestamp::now()
            .to_zoned_datetime(self.time_zone.clone())
            .date()
    }
}

/// A clock stuck on one date, for tests.
pub struct FixedClock(pub Date);

impl Clock for FixedClock {
    fn today(&self) -> Date {
        self.0
    }
}

/// Elapsed time for timers and quiet periods, behind a trait so tests can
/// move it by hand.
pub trait Stopwatch: Send + Sync {
    fn now(&self) -> Instant;
}

/// The real monotonic clock.
pub struct SystemStopwatch;

impl Stopwatch for SystemStopwatch {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// A stopwatch that only moves when a test calls [`ManualStopwatch::advance`].
pub struct ManualStopwatch(Mutex<Instant>);

impl Default for ManualStopwatch {
    fn default() -> Self {
        Self(Mutex::new(Instant::now()))
    }
}

impl ManualStopwatch {
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) += by;
    }
}

impl Stopwatch for ManualStopwatch {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
