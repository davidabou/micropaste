//! Where the clip list's rows and period headers sit, from the top of the list.

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use state::Clip;

use super::panel::{LIST_INSET, ROW_HEIGHT, ROW_PITCH};

/// A period header's height, from its top to the first row's.
pub const SECTION_PITCH: f32 = 26.;
/// The extra space above every header but the first.
const SECTION_GAP: f32 = 8.;

/// When a clip was copied, in the calendar's local days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    Week,
    Month,
    Older,
}

impl Period {
    /// How many days ago each one starts, but the last, which never does.
    const STARTS: [(Self, i64); 4] = [
        (Self::Today, 0),
        (Self::Yesterday, 1),
        (Self::Week, 6),
        (Self::Month, 29),
    ];

    /// When each one starts, at midnight, in Unix milliseconds. Comparing a clip's time to these
    /// is much faster than finding its day, for a long list laid out at every frame.
    fn starts(now: i64, tz: &TimeZone) -> [(Self, i64); 4] {
        let today = Timestamp::from_millisecond(now)
            .unwrap_or_default()
            .to_zoned(tz.clone())
            .date();
        Self::STARTS.map(|(period, days)| {
            let start = today
                .saturating_sub(days.days())
                .to_zoned(tz.clone())
                .map_or(i64::MIN, |start| start.timestamp().as_millisecond());
            (period, start)
        })
    }

    fn of(at: i64, starts: &[(Self, i64); 4]) -> Self {
        starts
            .iter()
            .find(|(_, start)| at >= *start)
            .map_or(Self::Older, |(period, _)| *period)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::Week => "Previous 7 days",
            Self::Month => "Previous 30 days",
            Self::Older => "Older",
        }
    }
}

pub struct Section {
    pub period: Period,
    pub top: f32,
    /// The row it heads.
    pub first: usize,
}

#[derive(Default)]
pub struct Layout {
    /// Each row's top.
    pub rows: Vec<f32>,
    pub sections: Vec<Section>,
    /// How many more rows the list has below these, not read yet.
    pub unread: usize,
}

impl Layout {
    /// `now` and the clips' times are Unix times in milliseconds.
    pub fn new(clips: &[Clip], now: i64) -> Self {
        let starts = Period::starts(now, &TimeZone::system());
        Self::of_periods(clips.iter().map(|clip| Period::of(clip.copied_at, &starts)))
    }

    /// Rows only, one under the other.
    pub fn plain(rows: usize) -> Self {
        Self {
            rows: (0..rows).map(|i| i as f32 * ROW_PITCH).collect(),
            ..Self::default()
        }
    }

    fn of_periods(periods: impl IntoIterator<Item = Period>) -> Self {
        let mut layout = Self::default();
        let mut y = 0.;
        for (i, period) in periods.into_iter().enumerate() {
            if layout
                .sections
                .last()
                .is_none_or(|last| last.period != period)
            {
                if i > 0 {
                    y += SECTION_GAP;
                }
                layout.sections.push(Section {
                    period,
                    top: y,
                    first: i,
                });
                y += SECTION_PITCH;
            }
            layout.rows.push(y);
            y += ROW_PITCH;
        }
        layout
    }

    /// How tall the list's content is, inset and unread rows included.
    pub fn height(&self) -> f32 {
        self.rows.last().map_or(0., |top| {
            top + self.unread as f32 * ROW_PITCH + ROW_HEIGHT + LIST_INSET
        })
    }

    /// Where row `i` starts showing, its header included when it heads a section.
    pub fn reach(&self, i: usize) -> f32 {
        self.sections
            .iter()
            .find(|section| section.first == i)
            .map_or_else(
                || self.rows.get(i).copied().unwrap_or(0.),
                |section| section.top,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60 * 1000;
    const DAY: i64 = 24 * HOUR;

    #[test]
    fn periods_follow_calendar_days() {
        let now = 500 * DAY + 12 * HOUR;
        let starts = Period::starts(now, &TimeZone::UTC);
        let periods =
            [0, 1, 2, 6, 7, 29, 30, 400].map(|days| Period::of(now - days * DAY, &starts));
        assert_eq!(
            periods,
            [
                Period::Today,
                Period::Yesterday,
                Period::Week,
                Period::Week,
                Period::Month,
                Period::Month,
                Period::Older,
                Period::Older,
            ]
        );
    }

    #[test]
    fn a_header_opens_each_period() {
        let layout = Layout::of_periods([
            Period::Today,
            Period::Today,
            Period::Yesterday,
            Period::Older,
        ]);
        let firsts: Vec<_> = layout
            .sections
            .iter()
            .map(|s| (s.period, s.first))
            .collect();
        assert_eq!(
            firsts,
            [
                (Period::Today, 0),
                (Period::Yesterday, 2),
                (Period::Older, 3)
            ]
        );
        assert_eq!(layout.rows[0], SECTION_PITCH);
        assert_eq!(layout.rows[1], SECTION_PITCH + ROW_PITCH);
        assert_eq!(
            layout.sections[1].top,
            SECTION_PITCH + 2. * ROW_PITCH + SECTION_GAP
        );
        assert_eq!(layout.reach(2), layout.sections[1].top);
        assert_eq!(layout.reach(1), layout.rows[1]);
    }

    #[test]
    fn an_empty_list_has_no_height() {
        assert_eq!(Layout::of_periods([]).height(), 0.);
    }

    #[test]
    fn unread_rows_take_their_place() {
        let all = Layout::plain(5);
        let some = Layout {
            unread: 3,
            ..Layout::plain(2)
        };
        assert_eq!(some.height(), all.height());
    }

    #[test]
    fn days_are_local() {
        let tz = TimeZone::fixed(jiff::tz::offset(2));
        // 23:00 UTC is already the next day at UTC+2.
        let (late, next) = (DAY - HOUR, DAY + HOUR);
        let period = |tz: TimeZone| Period::of(late, &Period::starts(next, &tz));
        assert_eq!(period(TimeZone::UTC), Period::Yesterday);
        assert_eq!(period(tz), Period::Today);
    }
}
