//! A window of time cut into columns. Each column is one tick of the library, and the window
//! starts at a clean multiple of the column.

use jiff::civil::{DateTime, Time};
use jiff::SignedDuration;

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
/// the most columns a drawing has
const MOST: i64 = 100_000;

/// the column lengths tried, shortest first, when no interval is given
const LENGTHS: [i64; 14] = [60, 120, 300, 600, 900, 1800, 3600, 7200, 10_800, 14_400, 21_600, 28_800, 43_200, DAY];

#[derive(Clone, Copy)]
pub struct Timeline {
    /// the wall clock at the left edge, on a multiple of the column
    pub start: DateTime,
    /// seconds from `start` to the right edge: a whole number of columns
    pub span: i64,
    /// seconds in one column
    pub column: i64,
    pub columns: usize,
}

impl Timeline {
    /// `columns` columns of `column` seconds, from `start` moved back to a clean point
    pub fn new(start: DateTime, column: i64, columns: usize) -> Timeline {
        let columns = columns.max(1);
        Timeline { start: Self::snap(start, column), span: column * columns as i64, column, columns }
    }

    /// no interval given: the shortest column that fits a week in `columns`, and as many columns as the week takes
    pub fn week(start: DateTime, columns: usize) -> Timeline {
        let mut found = Self::new(start, DAY, 7);
        for column in LENGTHS {
            let snapped = Self::snap(start, column);
            let lead = start.duration_since(snapped).as_secs();
            let needed = (lead + WEEK + column - 1) / column;
            if needed <= columns.max(1) as i64 {
                found = Self::new(start, column, needed as usize);
                break;
            }
        }
        found
    }

    /// as many columns of `column` seconds as reach `end`, or None if that is more than can be drawn
    pub fn covering(start: DateTime, end: DateTime, column: i64) -> Option<Timeline> {
        let needed = Self::needed(start, end, column);
        (needed <= MOST).then(|| Self::new(start, column, needed as usize))
    }

    /// the shortest column that reaches `end` in no more than `columns`, and only the columns it takes
    pub fn fitting(start: DateTime, end: DateTime, columns: usize) -> Timeline {
        let column = Self::shortest(start, end, columns);
        Self::new(start, column, Self::needed(start, end, column) as usize)
    }

    /// exactly `columns` columns, each the shortest length that lets them reach `end`
    pub fn stretched(start: DateTime, end: DateTime, columns: usize) -> Timeline {
        Self::new(start, Self::shortest(start, end, columns), columns)
    }

    /// the columns of this length from the clean point at or before `start` to `end`
    fn needed(start: DateTime, end: DateTime, column: i64) -> i64 {
        (end.duration_since(Self::snap(start, column)).as_secs() + column - 1) / column
    }

    /// one of the usual lengths, else a number of days
    fn shortest(start: DateTime, end: DateTime, columns: usize) -> i64 {
        let most = columns.max(1) as i64;
        let fits = |column: &i64| Self::needed(start, end, *column) <= most;
        LENGTHS.into_iter().find(fits).unwrap_or_else(|| {
            let mut days = (end.duration_since(start).as_secs() / DAY / most).max(2);
            while !fits(&(days * DAY)) {
                days += 1;
            }
            days * DAY
        })
    }

    /// `start` moved back to a clean point for the column: a multiple of it from midnight for a column
    /// under a day, the Monday before for whole weeks, else midnight
    fn snap(start: DateTime, column: i64) -> DateTime {
        let midnight = start.date().to_datetime(Time::midnight());
        let back = |seconds: i64| midnight.checked_add(SignedDuration::from_secs(seconds)).unwrap_or(start);
        if column < DAY {
            back(start.duration_since(midnight).as_secs() / column * column)
        } else if column % WEEK == 0 {
            back(-i64::from(start.date().weekday().to_monday_zero_offset()) * DAY)
        } else {
            midnight
        }
    }

    /// seconds one column covers
    pub fn column_seconds(&self) -> i64 {
        self.column
    }

    /// the column length written short: 15m, 2h, 7d
    pub fn column_text(&self) -> String {
        let c = self.column;
        if c % DAY == 0 {
            format!("{}d", c / DAY)
        } else if c % 3600 == 0 {
            format!("{}h", c / 3600)
        } else if c % 60 == 0 {
            format!("{}m", c / 60)
        } else {
            format!("{c}s")
        }
    }

    /// the column that holds a wall clock, if it is inside the window
    pub fn column_of(&self, wall: DateTime) -> Option<usize> {
        let offset = wall.duration_since(self.start).as_secs();
        if offset < 0 || offset >= self.span {
            return None;
        }
        Some((offset / self.column) as usize)
    }
}
