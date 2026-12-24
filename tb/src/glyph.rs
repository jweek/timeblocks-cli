//! One column of a timeline: on or off.

use crate::color::{Color, Rgb};

pub struct Glyph;

impl Glyph {
    /// the text to print for a column, escapes included. `on` is the library's tick: the schedule
    /// is on at any moment of the column
    pub fn draw(on: bool, row: Rgb, color: Color) -> String {
        if color == Color::Plain {
            return (if on { "#" } else { "." }).to_string();
        }
        let (character, foreground) = if on { ('█', row) } else { (' ', Color::DIM) };
        format!("{}{}{}", color.escape(foreground, true), color.escape(Color::DIM, false), character)
    }
}
