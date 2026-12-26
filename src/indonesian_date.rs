//! Hand-written Indonesian date formatter and parser for Delivery Date labels,
//! e.g. "17 Desember 2026" (no leading zero on the day). Labels posted to
//! Discord are always Indonesian, whatever language the window shows.

use jiff::civil::Date;

const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// "17 Desember 2026".
pub fn format(date: Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).expect("month is 1..=12")];
    format!("{} {month} {}", date.day(), date.year())
}

/// Reads a label written by [`format`] back into a date. Anything [`format`]
/// would not write (English month names, a leading zero, extra spaces, an
/// impossible day) is `None`.
pub fn parse(label: &str) -> Option<Date> {
    let mut parts = label.split(' ');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || day.starts_with('0') {
        return None;
    }
    let day: i8 = digits(day, 1..=2)?.parse().ok()?;
    let year: i16 = digits(year, 4..=4)?.parse().ok()?;
    let month = MONTHS.iter().position(|m| *m == month)?;
    Date::new(year, i8::try_from(month + 1).ok()?, day).ok()
}

fn digits(s: &str, len: std::ops::RangeInclusive<usize>) -> Option<&str> {
    (len.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const EVERY_MONTH: [(i8, i8, &str); 24] = [
        (1, 1, "1 Januari 2026"),
        (1, 31, "31 Januari 2026"),
        (2, 1, "1 Februari 2026"),
        (2, 28, "28 Februari 2026"),
        (3, 1, "1 Maret 2026"),
        (3, 31, "31 Maret 2026"),
        (4, 1, "1 April 2026"),
        (4, 30, "30 April 2026"),
        (5, 1, "1 Mei 2026"),
        (5, 31, "31 Mei 2026"),
        (6, 1, "1 Juni 2026"),
        (6, 30, "30 Juni 2026"),
        (7, 1, "1 Juli 2026"),
        (7, 31, "31 Juli 2026"),
        (8, 1, "1 Agustus 2026"),
        (8, 17, "17 Agustus 2026"),
        (9, 1, "1 September 2026"),
        (9, 30, "30 September 2026"),
        (10, 1, "1 Oktober 2026"),
        (10, 31, "31 Oktober 2026"),
        (11, 1, "1 November 2026"),
        (11, 30, "30 November 2026"),
        (12, 1, "1 Desember 2026"),
        (12, 31, "31 Desember 2026"),
    ];

    #[test]
    fn formats_every_month_without_a_leading_zero() {
        for (month, day, label) in EVERY_MONTH {
            assert_eq!(format(date(2026, month, day)), label);
        }
    }

    #[test]
    fn parses_every_month() {
        for (month, day, label) in EVERY_MONTH {
            assert_eq!(parse(label), Some(date(2026, month, day)), "{label}");
        }
    }

    #[test]
    fn round_trips_every_day_of_2026() {
        let mut day = date(2026, 1, 1);
        while day.year() == 2026 {
            assert_eq!(parse(&format(day)), Some(day), "{day}");
            day = day.tomorrow().unwrap();
        }
    }

    #[test]
    fn rejects_what_format_never_writes() {
        for label in [
            "",
            "17 Desember",
            "17 December 2026",
            "17 desember 2026",
            "07 Desember 2026",
            "30 Februari 2026",
            "0 Januari 2026",
            "17  Desember 2026",
            " 17 Desember 2026",
            "17 Desember 2026 extra",
            "2026-12-17",
            "+1 Januari 2026",
            "1 Januari -2026",
        ] {
            assert_eq!(parse(label), None, "{label:?}");
        }
    }
}
