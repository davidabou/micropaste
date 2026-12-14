//! Where the clip list's rows and period headers sit, from the top of the list.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use state::Clip;

use super::panel::{LIST_INSET, ROW_HEIGHT, ROW_PITCH};

/// A period header's height, from its top to the first row's.
pub const SECTION_PITCH: f32 = 26.;
/// The extra space above every header but the first.
const SECTION_GAP: f32 = 8.;
const DAY_SECONDS: i64 = 24 * 60 * 60;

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
    fn days_ago(days: i64) -> Self {
        match days {
            ..=0 => Self::Today,
            1 => Self::Yesterday,
            2..7 => Self::Week,
            7..30 => Self::Month,
            _ => Self::Older,
        }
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
}

impl Layout {
    /// `now` and the clips' times are Unix times in milliseconds.
    pub fn new(clips: &[Clip], now: i64) -> Self {
        let tz = TimeZone::system();
        let today = local_day(now, &tz);
        Self::from_days_ago(
            clips
                .iter()
                .map(|clip| today - local_day(clip.copied_at, &tz)),
        )
    }

    /// Rows only, one under the other.
    pub fn plain(rows: usize) -> Self {
        Self {
            rows: (0..rows).map(|i| i as f32 * ROW_PITCH).collect(),
            sections: Vec::new(),
        }
    }

    fn from_days_ago(days: impl IntoIterator<Item = i64>) -> Self {
        let mut layout = Self::default();
        let mut y = 0.;
        for (i, days) in days.into_iter().enumerate() {
            let period = Period::days_ago(days);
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

    /// How tall the list's content is, inset included.
    pub fn height(&self) -> f32 {
        self.rows
            .last()
            .map_or(0., |top| top + ROW_HEIGHT + LIST_INSET)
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

fn local_day(millis: i64, tz: &TimeZone) -> i64 {
    let offset = Timestamp::from_millisecond(millis).map_or(0, |at| tz.to_offset(at).seconds());
    (millis.div_euclid(1000) + i64::from(offset)).div_euclid(DAY_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_follow_calendar_days() {
        let periods = [0, 1, 2, 6, 7, 29, 30, 400].map(Period::days_ago);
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
        let layout = Layout::from_days_ago([0, 0, 1, 40]);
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
        assert_eq!(Layout::from_days_ago([]).height(), 0.);
    }

    #[test]
    fn days_are_local() {
        let tz = TimeZone::fixed(jiff::tz::offset(2));
        // 23:30 UTC is already the next day at UTC+2.
        let late = (DAY_SECONDS * 1000) - 30 * 60 * 1000;
        assert_eq!(local_day(late, &TimeZone::UTC), 0);
        assert_eq!(local_day(late, &tz), 1);
    }
}
