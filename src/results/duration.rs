//! Lengths of time.

use {
    super::number::decimal,
    std::fmt::{self, Display, Formatter},
};

/// A duration: XML Schema counts it in months and seconds.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Duration {
    negative: bool,
    months:   u128,
    seconds:  u128,
    /// The digits after the point, without zeros at the end.
    part:     String,
}

impl Duration {
    /// Reads `-P1Y2M3DT4H5M6.7S`. None when it is no duration, or a number in
    /// it is too large to count with. A `dayTimeDuration` has no years and
    /// months, also not `0M`, and a `yearMonthDuration` has nothing else.
    pub(super) fn read(datatype: &str, text: &str) -> Option<Self> {
        let (negative, text) = text
            .strip_prefix('-')
            .map_or((false, text), |rest| (true, rest));
        let text = text.strip_prefix('P')?;
        let (date, time) = match text.split_once('T') {
            Some((_, "")) => return None,
            Some((date, time)) => (date, time),
            None if text.is_empty() => return None,
            None => (text, ""),
        };
        let good = match datatype {
            "dayTimeDuration" => !date.contains(['Y', 'M']),
            "yearMonthDuration" => !text.contains(['D', 'T']),
            _ => true,
        };
        if !good {
            return None;
        }
        let mut result = Self {
            negative,
            months: 0,
            seconds: 0,
            part: String::new(),
        };
        let mut rest = date;
        for (letter, months, seconds) in
            [('Y', 12, 0), ('M', 1, 0), ('D', 0, 86_400)]
        {
            result.take(&mut rest, letter, months, seconds)?;
        }
        if !rest.is_empty() {
            return None;
        }
        rest = time;
        for (letter, seconds) in [('H', 3_600), ('M', 60)] {
            result.take(&mut rest, letter, 0, seconds)?;
        }
        if let Some(seconds) = rest.strip_suffix('S') {
            let good = seconds.starts_with(|c: char| c.is_ascii_digit()) &&
                !seconds.ends_with('.');
            let seconds = good.then(|| decimal(seconds))??;
            let (whole, part) =
                seconds.split_once('.').unwrap_or((&seconds, ""));
            result.seconds = result.seconds.checked_add(whole.parse().ok()?)?;
            part.clone_into(&mut result.part);
            rest = "";
        }
        rest.is_empty().then_some(result)
    }

    /// Takes a number with this letter, if it comes now.
    fn take(
        &mut self,
        rest: &mut &str,
        letter: char,
        months: u128,
        seconds: u128,
    ) -> Option<()> {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        if let Some(after) = rest[end..].strip_prefix(letter) {
            let number: u128 = rest[..end].parse().ok()?;
            self.months =
                self.months.checked_add(number.checked_mul(months)?)?;
            self.seconds =
                self.seconds.checked_add(number.checked_mul(seconds)?)?;
            *rest = after;
        }
        Some(())
    }
}

impl Display for Duration {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let nothing =
            self.months == 0 && self.seconds == 0 && self.part.is_empty();
        if self.negative && !nothing {
            f.write_str("-")?;
        }
        write!(f, "P{}MT{}", self.months, self.seconds)?;
        if !self.part.is_empty() {
            write!(f, ".{}", self.part)?;
        }
        f.write_str("S")
    }
}
