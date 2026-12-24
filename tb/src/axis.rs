//! The line of labels above the rows, at calendar boundaries.

use crate::timeline::Timeline;
use jiff::civil::{Date, DateTime, Time};
use jiff::{SignedDuration, Span};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DAY: i64 = 86_400;

pub struct Axis;

impl Axis {
    /// the labels as one line as wide as the timeline, to be put after the label column
    pub fn line(timeline: &Timeline) -> String {
        let mut line: Vec<char> = vec![' '; timeline.columns];
        let mut taken = 0; // the first column free for a label
        for (wall, text) in Self::labels(timeline) {
            let Some(column) = timeline.column_of(wall) else { continue };
            let length = text.chars().count();
            if column < taken || column + length > timeline.columns {
                continue;
            }
            for (i, c) in text.chars().enumerate() {
                line[column + i] = c;
            }
            taken = column + length + 1;
        }
        line.into_iter().collect::<String>().trim_end().to_string()
    }

    /// the boundaries in the window and their text
    fn labels(t: &Timeline) -> Vec<(DateTime, String)> {
        let end = t.start.checked_add(SignedDuration::from_secs(t.span)).unwrap_or(t.start);
        let mut out = Vec::new();
        // the least seconds between labels that leaves room for them
        let room = |chars: i64| t.column_seconds() * (chars + 1);
        if t.span <= 2 * DAY {
            let step = [1, 2, 3, 6, 12].into_iter().find(|h| h * 3600 >= room(5)).unwrap_or(24);
            let mut at = t.start.date().to_datetime(Time::midnight());
            while at < end {
                if at >= t.start && i64::from(at.hour()) % step == 0 {
                    out.push((at, format!("{:02}:00", at.hour())));
                }
                at = at.checked_add(SignedDuration::from_secs(3600)).unwrap_or(end);
            }
        } else if t.span <= 93 * DAY {
            let step = [1, 2, 3, 7, 14].into_iter().find(|d| d * DAY >= room(6)).unwrap_or(28);
            let mut day = t.start.date();
            let mut n = 0;
            while day.to_datetime(Time::midnight()) < end {
                let at = day.to_datetime(Time::midnight());
                if at >= t.start && n % step == 0 {
                    let name = DAYS[day.weekday().to_monday_zero_offset() as usize];
                    out.push((at, format!("{name} {}", day.day())));
                }
                day = day.checked_add(Span::new().days(1)).unwrap_or(Date::MAX);
                n += 1;
                if day == Date::MAX {
                    break;
                }
            }
        } else {
            let months_span = t.span <= 3 * 365 * DAY;
            let mut month = Date::new(t.start.year(), t.start.month(), 1).unwrap_or(t.start.date());
            while month.to_datetime(Time::midnight()) < end {
                let at = month.to_datetime(Time::midnight());
                let january = month.month() == 1;
                if at >= t.start {
                    if months_span {
                        let text = if january { format!("Jan {}", month.year()) } else { MONTHS[month.month() as usize - 1].to_string() };
                        out.push((at, text));
                    } else if january {
                        out.push((at, month.year().to_string()));
                    }
                }
                month = month.checked_add(Span::new().months(1)).unwrap_or(Date::MAX);
                if month == Date::MAX {
                    break;
                }
            }
        }
        out
    }
}
