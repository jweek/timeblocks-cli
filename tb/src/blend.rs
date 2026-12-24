//! The colour of a calendar cell: the colours of the queries that cover it, blended by how much they cover.

use crate::color::{Color, Rgb};

pub struct Blend;

impl Blend {
    /// the least strength of a cell that any query covers, so that a little time can be seen
    const FLOOR: f64 = 0.25;

    /// the background of a cell from the colour and coverage (0 to 1) of each query, None if nothing covers it.
    /// The hue is the average of the colours weighted by coverage; the strength is the chance that any
    /// query is on; the dim colour is blended towards the hue by the strength
    pub fn background(items: &[(Rgb, f64)]) -> Option<Rgb> {
        let total: f64 = items.iter().map(|(_, c)| c).sum();
        if total <= 0.0 {
            return None;
        }
        let hue = |pick: fn(Rgb) -> u8| items.iter().map(|&(rgb, c)| f64::from(pick(rgb)) * c).sum::<f64>() / total;
        let none: f64 = items.iter().map(|(_, c)| 1.0 - c.clamp(0.0, 1.0)).product();
        let strength = (1.0 - none).max(Self::FLOOR).min(1.0);
        let mix = |dim: u8, hue: f64| (f64::from(dim) + (hue - f64::from(dim)) * strength).round().clamp(0.0, 255.0) as u8;
        let (r, g, b) = Color::DIM;
        Some((mix(r, hue(|c| c.0)), mix(g, hue(|c| c.1)), mix(b, hue(|c| c.2))))
    }

    /// black or white, whichever reads better on `background`
    pub fn label(background: Rgb) -> Rgb {
        let (r, g, b) = background;
        let light = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
        if light > 140.0 { (0, 0, 0) } else { (255, 255, 255) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_covered_has_no_background() {
        assert_eq!(Blend::background(&[((255, 0, 0), 0.0), ((0, 255, 0), 0.0)]), None);
        assert_eq!(Blend::background(&[]), None);
    }

    #[test]
    fn one_query_blends_the_dim_colour_towards_its_own() {
        let (r, g, b) = Color::DIM;
        let full = Blend::background(&[((200, 100, 50), 1.0)]).unwrap();
        assert_eq!(full, (200, 100, 50));
        // a quarter of an hour is raised to the floor of 0.25
        let little = Blend::background(&[((200, 100, 50), 0.01)]).unwrap();
        let want = |dim: u8, hue: u8| (f64::from(dim) + (f64::from(hue) - f64::from(dim)) * 0.25).round() as u8;
        assert_eq!(little, (want(r, 200), want(g, 100), want(b, 50)));
    }

    #[test]
    fn two_queries_average_their_colours_and_add_their_strength() {
        // half each: the hue is the middle, and the strength is 1 - 0.5 * 0.5 = 0.75
        let (r, g, b) = Color::DIM;
        let got = Blend::background(&[((200, 0, 0), 0.5), ((0, 0, 200), 0.5)]).unwrap();
        let want = |dim: u8, hue: f64| (f64::from(dim) + (hue - f64::from(dim)) * 0.75).round() as u8;
        assert_eq!(got, (want(r, 100.0), want(g, 0.0), want(b, 100.0)));
        // a query that covers little changes the hue little
        let mostly = Blend::background(&[((200, 0, 0), 1.0), ((0, 0, 200), 0.01)]).unwrap();
        assert!(mostly.0 > 190 && mostly.2 < 10);
    }

    #[test]
    fn the_label_is_the_more_readable_of_black_and_white() {
        assert_eq!(Blend::label((250, 250, 200)), (0, 0, 0));
        assert_eq!(Blend::label((30, 40, 90)), (255, 255, 255));
    }
}
