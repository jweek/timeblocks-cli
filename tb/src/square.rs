//! The colored squares of `--format utf8`: one stands for each query, and three for what is not a query.

use crate::color::Rgb;

/// the squares a query can have, with the color each one looks like
const QUERIES: [(&str, Rgb); 7] = [
    ("🟦", (59, 130, 246)),
    ("🟩", (34, 197, 94)),
    ("🟧", (249, 115, 22)),
    ("🟪", (168, 85, 247)),
    ("🟥", (239, 68, 68)),
    ("🟨", (250, 204, 21)),
    ("🟫", (146, 94, 60)),
];

pub struct Square;

impl Square {
    // U+FE0F asks for the emoji: some fonts, Cascadia Mono among them, have a small outline of their own
    pub const OFF: &'static str = "⬜\u{FE0F}";
    pub const SEVERAL: &'static str = "⬛\u{FE0F}";
    pub const OUTSIDE: &'static str = "🔳";

    /// a square for each query: the nearest to its color that is free, else the first free one. Past seven they repeat
    pub fn assign(colors: &[Option<Rgb>]) -> Vec<&'static str> {
        let mut taken = [false; QUERIES.len()];
        colors
            .iter()
            .map(|color| {
                if taken.iter().all(|t| *t) {
                    taken = [false; QUERIES.len()];
                }
                let free = (0..QUERIES.len()).filter(|&i| !taken[i]);
                let found = match color {
                    Some(color) => free.min_by_key(|&i| Self::distance(*color, QUERIES[i].1)),
                    None => free.min(),
                }
                .unwrap_or(0);
                taken[found] = true;
                QUERIES[found].0
            })
            .collect()
    }

    /// the square of a cell, from whether each query is on in it
    pub fn cell(on: &[bool], squares: &[&'static str]) -> &'static str {
        let mut found = on.iter().zip(squares).filter(|(on, _)| **on).map(|(_, square)| *square);
        match (found.next(), found.next()) {
            (None, _) => Self::OFF,
            (Some(one), None) => one,
            _ => Self::SEVERAL,
        }
    }

    fn distance(a: Rgb, b: Rgb) -> i32 {
        let part = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        part(a.0, b.0) + part(a.1, b.1) + part(a.2, b.2)
    }
}
