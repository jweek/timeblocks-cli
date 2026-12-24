//! The machine's zone, when it has a name and when it has none.

use jiff::tz::{Offset, TimeZone};
use timeblocks::clock::Clock;

#[test]
fn a_zone_with_no_name_is_utc_and_says_if_that_differs() {
    let now = 1_798_200_000_000;
    let named = |zone: TimeZone| Clock::named(&zone, now);
    assert_eq!(named(TimeZone::UTC), ("UTC".to_string(), false));
    assert_eq!(named(TimeZone::unknown()), ("UTC".to_string(), false));
    assert_eq!(named(TimeZone::fixed(Offset::from_seconds(-6 * 3600).unwrap())), ("UTC".to_string(), true));
}
