//! A moment written as RFC 3339 with the zone's offset: `2026-12-25T09:00:00-06:00`.

use timeblocks_core::Zone;

pub struct Stamp;

impl Stamp {
    pub fn of(zone: &Zone, ms: i64) -> String {
        let w = zone.wall_clock(ms);
        let offset = zone.offset_at(ms.div_euclid(1000));
        let sign = if offset < 0 { '-' } else { '+' };
        let minutes = offset.abs() / 60;
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
            w.year, w.month, w.day, w.hour, w.minute, w.second, minutes / 60, minutes % 60
        )
    }
}
