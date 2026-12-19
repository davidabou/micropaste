//! The year in review: what was copied and pasted over a year, told in local time.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::Context;
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use storage::{Activity, Clip, Kind};

use crate::{Clips, Look};

const TOP_APPS: usize = 3;

#[derive(Clone, PartialEq, Debug)]
pub struct Wrapped {
    pub year: i16,
    pub copies: usize,
    pub pastes: usize,
    /// Copies left unseen because their app marked them as private.
    pub ignored: usize,
    /// The first day something was copied.
    pub first_day: Option<Date>,
    /// How many copies on a day with some, on average.
    pub per_day: usize,
    pub busiest_day: Option<(Date, usize)>,
    /// How many copies in each hour of the day.
    pub hours: [usize; 24],
    pub kinds: Vec<(Kind, usize)>,
    /// The apps copied from the most.
    pub apps: Vec<WrappedApp>,
    /// The clip used the most, and how many times.
    pub most_used: Option<(Clip, usize)>,
    /// As `0xRRGGBBAA`.
    pub colors: Vec<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WrappedApp {
    pub name: String,
    /// As PNG.
    pub icon: Option<Arc<[u8]>>,
    pub copies: usize,
}

impl Wrapped {
    /// The year looked back on: in January, still the one before.
    pub fn current_year() -> i16 {
        let today = Zoned::now();
        today.year() - i16::from(today.month() == 1)
    }

    fn new(year: i16, activity: Activity, zone: &TimeZone) -> Self {
        let mut hours = [0; 24];
        let mut days = BTreeMap::<Date, usize>::new();
        for at in &activity.copied_at {
            let Ok(at) = Timestamp::from_millisecond(*at) else {
                continue;
            };
            let at = at.to_zoned(zone.clone());
            hours[at.hour() as usize] += 1;
            *days.entry(at.date()).or_default() += 1;
        }
        let copies = activity.copied_at.len();
        Self {
            year,
            copies,
            pastes: activity.pastes,
            ignored: activity.ignored,
            first_day: days.keys().next().copied(),
            per_day: copies
                .checked_div(days.len())
                .map_or(0, |per_day| per_day.max(1)),
            busiest_day: days.into_iter().max_by_key(|(_, copies)| *copies),
            hours,
            kinds: activity.kinds,
            apps: activity
                .apps
                .into_iter()
                .take(TOP_APPS)
                .map(|(name, copies)| WrappedApp {
                    name,
                    icon: None,
                    copies,
                })
                .collect(),
            most_used: None,
            colors: activity.colors,
        }
    }

    /// The hour with the most copies.
    pub fn rush_hour(&self) -> Option<usize> {
        (0..24)
            .filter(|hour| self.hours[*hour] > 0)
            .max_by_key(|hour| self.hours[*hour])
    }
}

impl Clips {
    /// The year in review, empty if its activity can't be read.
    pub fn wrapped(&mut self, cx: &mut Context<Self>) -> Wrapped {
        let year = Wrapped::current_year();
        let zone = TimeZone::system();
        let starts = |year| {
            date(year, 1, 1)
                .to_zoned(zone.clone())
                .map_or(0, |start| start.timestamp().as_millisecond())
        };
        let activity = self
            .store
            .activity(starts(year), starts(year + 1))
            .unwrap_or_else(|error| {
                eprintln!("mimiq: the year could not be read ({error})");
                Activity::default()
            });
        let most_used = activity
            .most_used
            .and_then(|(id, uses)| Some((self.store.get(id).ok().flatten()?, uses)));
        // Maybe not among the clips shown, whose previews are drawn already.
        let look = most_used.as_ref().and_then(|(clip, _)| Look::of(clip));
        self.draw_previews(look, cx);
        let mut wrapped = Wrapped::new(year, activity, &zone);
        wrapped.most_used = most_used;
        for app in &mut wrapped.apps {
            app.icon = self
                .store
                .app_icon(&app.name)
                .ok()
                .flatten()
                .map(Into::into);
        }
        wrapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: i8, hour: i8) -> i64 {
        date(2026, 3, day)
            .at(hour, 30, 0, 0)
            .to_zoned(TimeZone::UTC)
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    #[test]
    fn finds_the_rush_hour_and_the_busiest_day() {
        let activity = Activity {
            copied_at: vec![at(1, 9), at(2, 15), at(2, 15), at(2, 16), at(4, 9)],
            ..Default::default()
        };
        let wrapped = Wrapped::new(2026, activity, &TimeZone::UTC);
        assert_eq!(wrapped.copies, 5);
        assert_eq!(wrapped.first_day, Some(date(2026, 3, 1)));
        assert_eq!(wrapped.busiest_day, Some((date(2026, 3, 2), 3)));
        assert_eq!(wrapped.per_day, 1);
        assert_eq!(wrapped.rush_hour(), Some(15));
    }

    #[test]
    fn an_empty_year_has_nothing_to_show() {
        let wrapped = Wrapped::new(2026, Activity::default(), &TimeZone::UTC);
        assert_eq!((wrapped.copies, wrapped.per_day), (0, 0));
        assert_eq!((wrapped.rush_hour(), wrapped.busiest_day), (None, None));
    }
}
