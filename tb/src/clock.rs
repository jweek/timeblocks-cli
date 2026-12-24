//! The two things the core never reads: the clock and the machine's time zone.

use jiff::tz::TimeZone;
use jiff::Timestamp;

pub struct Clock;

impl Clock {
    /// milliseconds since the Unix epoch
    pub fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    /// the IANA name of the machine's time zone, UTC if it has none
    pub fn machine_zone() -> String {
        static WARNED: std::sync::Once = std::sync::Once::new();
        let (name, differs) = Self::named(&TimeZone::system(), Self::now_ms());
        if differs {
            WARNED.call_once(|| eprintln!("warning: the machine's time zone has no name, so UTC is used; give --tz, @.zone or TB_TZ"));
        }
        name
    }

    /// the name to use for a zone, and whether the zone's clock is not the clock of that name: a
    /// zone with no name is called UTC, and differs if it is ever off UTC in the year from `now`
    pub fn named(zone: &TimeZone, now: i64) -> (String, bool) {
        match zone.iana_name() {
            Some(name) if name != "Etc/Unknown" => (name.to_string(), false),
            _ => {
                let half_year = 182 * 86_400_000;
                let differs = [now, now + half_year].iter().any(|&ms| Timestamp::from_millisecond(ms).map_or(false, |at| zone.to_offset(at).seconds() != 0));
                ("UTC".to_string(), differs)
            }
        }
    }
}
