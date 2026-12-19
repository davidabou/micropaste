//! What is worth celebrating: round numbers of copies, the anniversary of the first one, and
//! the new year.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};

use crate::Clips;

const COPIES: [usize; 10] = [
    100, 500, 1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 1_000_000,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Milestone {
    /// This many copies were made.
    Copies(usize),
    /// The first copy was made this many years ago to the day.
    Years(i16),
    /// The year just turned to this one: whoever watches the calendar says so, not the clips.
    NewYear(i16),
}

impl Clips {
    /// How many years ago to the day the first copy was made, if it was.
    pub fn anniversary(&self) -> Option<i16> {
        let first = self.store.first_copy_at().unwrap_or_else(|error| {
            eprintln!("mimiq: the first copy could not be found ({error})");
            None
        })?;
        let first = Timestamp::from_millisecond(first).ok()?;
        years_on(
            first.to_zoned(TimeZone::system()).date(),
            Zoned::now().date(),
        )
    }

    /// What the copy just made passed: the day's first one brings up the anniversary.
    pub(crate) fn milestone(&self) -> Option<Milestone> {
        let copies = |from| {
            self.store.copies_since(from).unwrap_or_else(|error| {
                eprintln!("mimiq: the copies could not be counted ({error})");
                0
            })
        };
        let total = copies(i64::MIN);
        if COPIES.contains(&total) {
            return Some(Milestone::Copies(total));
        }
        let today = Zoned::now().start_of_day().ok()?;
        if copies(today.timestamp().as_millisecond()) != 1 {
            return None;
        }
        self.anniversary().map(Milestone::Years)
    }
}

/// From February 29, the anniversary is on the 28 in the other years.
fn years_on(first: Date, today: Date) -> Option<i16> {
    let years = today.year() - first.year();
    let anniversary = first.checked_add(years.years()).ok()?;
    (years > 0 && anniversary == today).then_some(years)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn an_anniversary_is_years_later_to_the_day() {
        let first = date(2025, 12, 18);
        assert_eq!(years_on(first, first), None);
        assert_eq!(years_on(first, date(2026, 12, 17)), None);
        assert_eq!(years_on(first, date(2026, 12, 18)), Some(1));
        assert_eq!(years_on(first, date(2028, 12, 18)), Some(3));
        assert_eq!(years_on(date(2028, 2, 29), date(2029, 2, 28)), Some(1));
    }
}
