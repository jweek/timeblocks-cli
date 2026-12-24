//! The period a calendar shows: a day, a week, a month or a year around an anchor date.

use jiff::civil::{Date, Weekday};
use jiff::{Span, ToSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalView {
    Day,
    Week,
    Month,
    Year,
}

impl CalView {
    pub fn parse(text: &str) -> Option<CalView> {
        match text {
            "day" => Some(CalView::Day),
            "week" => Some(CalView::Week),
            "month" => Some(CalView::Month),
            "year" => Some(CalView::Year),
            _ => None,
        }
    }

    /// one step towards the day
    pub fn finer(self) -> CalView {
        match self {
            CalView::Year => CalView::Month,
            CalView::Month => CalView::Week,
            _ => CalView::Day,
        }
    }

    /// one step towards the year
    pub fn coarser(self) -> CalView {
        match self {
            CalView::Day => CalView::Week,
            CalView::Week => CalView::Month,
            _ => CalView::Year,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub view: CalView,
    pub anchor: Date,
    pub week_start: Weekday,
}

impl Period {
    /// the first day of the period and the day after its last, None if they are outside the years 1000 to 9999
    pub fn bounds(&self) -> Option<(Date, Date)> {
        let a = self.anchor;
        let (first, span): (Date, Span) = match self.view {
            CalView::Day => (a, 1.day()),
            CalView::Week => {
                let back = if self.week_start == Weekday::Sunday { a.weekday().to_sunday_zero_offset() } else { a.weekday().to_monday_zero_offset() };
                (a.checked_sub(i64::from(back).days()).ok()?, 7.days())
            }
            CalView::Month => (a.first_of_month(), 1.month()),
            CalView::Year => (a.first_of_year(), 1.year()),
        };
        let end = first.checked_add(span).ok()?;
        if first.year() < 1000 {
            return None;
        }
        Some((first, end))
    }

    /// the period before (-1) or after (1) this one, or this one if that is outside the years allowed
    pub fn moved(&self, direction: i64) -> Period {
        let step: Span = match self.view {
            CalView::Day => direction.days(),
            CalView::Week => (direction * 7).days(),
            CalView::Month => direction.months(),
            CalView::Year => direction.years(),
        };
        match self.anchor.checked_add(step) {
            Ok(anchor) => {
                let next = Period { anchor, ..*self };
                if next.bounds().is_some() { next } else { *self }
            }
            Err(_) => *self,
        }
    }

    /// the same date seen from the next finer or coarser view
    pub fn zoomed(&self, finer: bool) -> Period {
        Period { view: if finer { self.view.finer() } else { self.view.coarser() }, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn period(view: CalView, anchor: Date, week_start: Weekday) -> Period {
        Period { view, anchor, week_start }
    }

    #[test]
    fn each_view_holds_the_anchor() {
        let a = date(2026, 12, 23);
        assert_eq!(period(CalView::Day, a, Weekday::Monday).bounds(), Some((a, date(2026, 12, 24))));
        assert_eq!(period(CalView::Week, a, Weekday::Monday).bounds(), Some((date(2026, 12, 21), date(2026, 12, 28))));
        assert_eq!(period(CalView::Week, a, Weekday::Sunday).bounds(), Some((date(2026, 12, 20), date(2026, 12, 27))));
        assert_eq!(period(CalView::Month, a, Weekday::Monday).bounds(), Some((date(2026, 12, 1), date(2027, 1, 1))));
        assert_eq!(period(CalView::Year, a, Weekday::Monday).bounds(), Some((date(2026, 1, 1), date(2027, 1, 1))));
        // a week across a month
        assert_eq!(period(CalView::Week, date(2026, 12, 31), Weekday::Monday).bounds(), Some((date(2026, 12, 28), date(2027, 1, 4))));
    }

    #[test]
    fn moves_and_zoom_keep_the_anchor_and_stop_at_the_edges() {
        let p = period(CalView::Month, date(2026, 12, 23), Weekday::Monday);
        assert_eq!(p.moved(1).anchor, date(2027, 1, 23));
        assert_eq!(p.moved(-1).anchor, date(2026, 11, 23));
        assert_eq!(period(CalView::Month, date(2026, 1, 31), Weekday::Monday).moved(1).anchor, date(2026, 2, 28));
        assert_eq!(p.zoomed(true).view, CalView::Week);
        assert_eq!(p.zoomed(true).zoomed(false).anchor, p.anchor);
        assert_eq!(period(CalView::Day, p.anchor, Weekday::Monday).zoomed(true).view, CalView::Day);
        assert_eq!(period(CalView::Year, p.anchor, Weekday::Monday).zoomed(false).view, CalView::Year);
        let first = period(CalView::Year, date(1000, 6, 1), Weekday::Monday);
        assert_eq!(first.moved(-1), first);
        let last = period(CalView::Year, date(9999, 6, 1), Weekday::Monday);
        assert_eq!(last.moved(1), last);
    }
}
