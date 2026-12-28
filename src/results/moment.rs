//! Dates and times.

use std::fmt::{self, Display, Formatter};

/// A date and a time, or one of both, in one spelling: no zeros at the end of
/// the seconds, `Z` for the time zone zero, and the end of a day as the start
/// of the next one. XML Schema 1.1 says in 3.3.7 that `24:00:00` is that.
///
/// The time zone stays as it is, because it is a part of the value.
#[derive(Debug)]
pub(super) struct Moment<'t> {
    date: Option<Date>,
    time: Option<Time<'t>>,
    zone: &'t str,
}

#[derive(Debug)]
struct Date {
    year:  i128,
    month: u8,
    day:   u8,
}

#[derive(Debug)]
struct Time<'t> {
    /// Hours and minutes, and the whole seconds.
    whole: &'t str,
    /// The digits after the point, without zeros at the end.
    part:  &'t str,
}

/// Exactly two digits.
fn two(text: &str) -> Option<u8> {
    (text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

impl<'t> Moment<'t> {
    /// Reads a value of this datatype of XML Schema. None when it is none.
    pub(super) fn read(datatype: &str, text: &'t str) -> Option<Self> {
        let (rest, zone) = Self::split_zone(text)?;
        let (date, time) = match datatype {
            "date" => (Some(rest), None),
            "time" => (None, Some(rest)),
            "dateTime" | "dateTimeStamp" => {
                let (date, time) = rest.split_once('T')?;
                (Some(date), Some(time))
            },
            _ => return None,
        };
        if datatype == "dateTimeStamp" && zone.is_empty() {
            return None;
        }
        let mut date = match date {
            None => None,
            Some(date) => Some(Date::read(date)?),
        };
        let mut time = match time {
            None => None,
            Some(time) => Some(Time::read(time)?),
        };
        if let Some(time) = &mut time &&
            time.is_end_of_day()
        {
            time.whole = "00:00:00";
            date = date.map(Date::next);
        }
        Some(Self { date, time, zone })
    }

    fn split_zone(text: &'t str) -> Option<(&'t str, &'t str)> {
        if let Some(rest) = text.strip_suffix('Z') {
            return Some((rest, "Z"));
        }
        let Some((rest, zone)) = text
            .len()
            .checked_sub(6)
            .and_then(|at| text.split_at_checked(at))
            .filter(|(_, zone)| {
                zone.starts_with(['+', '-']) && zone.as_bytes()[3] == b':'
            })
        else {
            return Some((text, ""));
        };
        let (hours, minutes) = (two(&zone[1..3])?, two(&zone[4..])?);
        match (hours, minutes) {
            (0, 0) => Some((rest, "Z")),
            (0..14, 0..60) | (14, 0) => Some((rest, zone)),
            _ => None,
        }
    }
}

impl Date {
    fn read(text: &str) -> Option<Self> {
        let (rest, day) = text.rsplit_once('-')?;
        let (year, month) = rest.rsplit_once('-')?;
        let digits = year.strip_prefix('-').unwrap_or(year);
        let good = digits.len() >= 4 &&
            digits.bytes().all(|byte| byte.is_ascii_digit()) &&
            (digits.len() == 4 || !digits.starts_with('0'));
        let date = Self {
            year:  year.parse().ok().filter(|_| good)?,
            month: two(month).filter(|month| (1..=12).contains(month))?,
            day:   two(day)?,
        };
        (1..=date.days()).contains(&date.day).then_some(date)
    }

    /// The number of days in its month.
    const fn days(&self) -> u8 {
        let year = self.year;
        match self.month {
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    const fn next(mut self) -> Self {
        if self.day < self.days() {
            self.day += 1;
        } else {
            self.day = 1;
            if self.month < 12 {
                self.month += 1;
            } else {
                self.month = 1;
                self.year = self.year.saturating_add(1);
            }
        }
        self
    }
}

impl<'t> Time<'t> {
    fn read(text: &'t str) -> Option<Self> {
        let (whole, part) = match text.split_once('.') {
            None => (text, ""),
            Some((_, "")) => return None,
            Some((whole, part)) => (whole, part.trim_end_matches('0')),
        };
        let time = Self { whole, part };
        let mut numbers = whole.split(':').map(two);
        let (hours, minutes, seconds) = (
            numbers.next()??,
            numbers.next()??,
            numbers.next()??,
        );
        let good = numbers.next().is_none() &&
            part.bytes().all(|byte| byte.is_ascii_digit()) &&
            minutes < 60 &&
            seconds < 60 &&
            (hours < 24 || time.is_end_of_day());
        good.then_some(time)
    }

    fn is_end_of_day(&self) -> bool {
        self.whole == "24:00:00" && self.part.is_empty()
    }
}

impl Display for Moment<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(Date { year, month, day }) = &self.date {
            let sign = if *year < 0 { "-" } else { "" };
            let year = year.unsigned_abs();
            write!(f, "{sign}{year:04}-{month:02}-{day:02}")?;
        }
        if self.date.is_some() && self.time.is_some() {
            f.write_str("T")?;
        }
        if let Some(Time { whole, part }) = &self.time {
            f.write_str(whole)?;
            if !part.is_empty() {
                write!(f, ".{part}")?;
            }
        }
        f.write_str(self.zone)
    }
}
