//! Where a watch looks: the window of `show` moved along the time line and zoomed.

use crate::timeline::Timeline;
use jiff::civil::DateTime;
use jiff::SignedDuration;

/// the tick lengths zoom steps through
pub const ZOOMS: [i64; 10] = [60, 300, 900, 1800, 3600, 10_800, 21_600, 43_200, 86_400, 604_800];

/// ticks a step moves the window
const STEP: i64 = 5;

/// a window cannot start before year 1000 or end after year 9999
const FIRST: i16 = 1000;
const LAST: i16 = 9999;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Earlier,
    Later,
    PageEarlier,
    PageLater,
    ZoomIn,
    ZoomOut,
    Reset,
}

/// the shift and tick of the window from the one the command line gave
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// seconds the start has moved from that of the command line
    shift: i64,
    /// the tick length, if zoom has changed it
    column: Option<i64>,
}

impl View {
    /// the timeline of the command line moved and zoomed
    pub fn apply(&self, base: Timeline) -> Timeline {
        if *self == View::default() {
            return base;
        }
        let column = self.column.unwrap_or(base.column);
        let start = Self::add(base.start, self.shift).unwrap_or(base.start);
        Timeline { start, span: column * base.columns as i64, column, columns: base.columns }
    }

    /// the view after a move, seen from the window now shown. Unchanged if the move would leave the years allowed
    pub fn moved(&self, now: Move, base: Timeline) -> View {
        let shown = self.apply(base);
        let moved = match now {
            Move::Reset => return View::default(),
            Move::Earlier => self.shifted(-STEP * shown.column, base),
            Move::Later => self.shifted(STEP * shown.column, base),
            Move::PageEarlier => self.shifted(-(shown.columns as i64) * shown.column, base),
            Move::PageLater => self.shifted(shown.columns as i64 * shown.column, base),
            Move::ZoomIn | Move::ZoomOut => self.zoomed(now == Move::ZoomIn, shown, base),
        };
        match moved {
            Some(view) if Self::inside(view.apply(base)) => view,
            _ => *self,
        }
    }

    fn shifted(&self, seconds: i64, _base: Timeline) -> Option<View> {
        Some(View { shift: self.shift.checked_add(seconds)?, column: self.column })
    }

    /// the next tick length of the list, with the centre of the window where it was
    fn zoomed(&self, finer: bool, shown: Timeline, base: Timeline) -> Option<View> {
        let column = if finer {
            ZOOMS.iter().rev().find(|&&z| z < shown.column)?
        } else {
            ZOOMS.iter().find(|&&z| z > shown.column)?
        };
        let centre = Self::add(shown.start, shown.span / 2)?;
        let start = Self::add(centre, -(column * shown.columns as i64 / 2))?;
        let shift = start.duration_since(base.start).as_secs();
        Some(View { shift, column: Some(*column) })
    }

    fn add(at: DateTime, seconds: i64) -> Option<DateTime> {
        at.checked_add(SignedDuration::from_secs(seconds)).ok()
    }

    fn inside(timeline: Timeline) -> bool {
        match Self::add(timeline.start, timeline.span) {
            Some(end) => timeline.start.year() >= FIRST && end.year() <= LAST,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn base() -> Timeline {
        Timeline::new(date(2026, 12, 21).at(0, 0, 0, 0), 3600, 24)
    }

    #[test]
    fn steps_and_pages_move_whole_ticks() {
        let view = View::default().moved(Move::Later, base());
        assert_eq!(view.apply(base()).start, date(2026, 12, 21).at(5, 0, 0, 0));
        let view = view.moved(Move::PageEarlier, base());
        assert_eq!(view.apply(base()).start, date(2026, 12, 20).at(5, 0, 0, 0));
        assert_eq!(view.moved(Move::Reset, base()), View::default());
    }

    #[test]
    fn zoom_keeps_the_centre_and_the_columns() {
        let finer = View::default().moved(Move::ZoomIn, base());
        let shown = finer.apply(base());
        assert_eq!((shown.column, shown.columns), (1800, 24));
        // the centre was 12:00 and still is
        assert_eq!(shown.start.checked_add(SignedDuration::from_secs(shown.span / 2)).unwrap(), date(2026, 12, 21).at(12, 0, 0, 0));
        let coarser = View::default().moved(Move::ZoomOut, base());
        assert_eq!(coarser.apply(base()).column, 10_800);
    }

    #[test]
    fn the_ends_of_the_list_and_of_the_years_do_nothing() {
        let mut view = View::default();
        for _ in 0..20 {
            view = view.moved(Move::ZoomOut, base());
        }
        assert_eq!(view.apply(base()).column, 604_800);
        assert_eq!(view.moved(Move::ZoomOut, base()), view);
        let mut view = View::default();
        for _ in 0..20 {
            view = view.moved(Move::ZoomIn, base());
        }
        assert_eq!(view.apply(base()).column, 60);
        let early = Timeline::new(date(1000, 1, 1).at(0, 0, 0, 0), 3600, 24);
        assert_eq!(View::default().moved(Move::Earlier, early), View::default());
        let late = Timeline::new(date(9999, 12, 31).at(0, 0, 0, 0), 3600, 24);
        assert_eq!(View::default().moved(Move::PageLater, late), View::default());
    }
}
