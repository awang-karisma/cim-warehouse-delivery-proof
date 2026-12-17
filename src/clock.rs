//! "Today" in the company's timezone, behind a trait so tests can fix it.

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
