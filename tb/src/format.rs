//! `--format`: the formats each command can write.

use crate::args::Command;

pub struct Format;

impl Format {
    /// the formats of a command, besides the text it writes without one
    pub fn of(command: Command) -> &'static [&'static str] {
        match command {
            Command::Check | Command::Next | Command::Prev | Command::Spans | Command::Sum | Command::Keys | Command::Get => &["json"],
            Command::Bits => &["01", "hex", "json"],
            Command::Show | Command::Cal => &["html", "utf8"],
            _ => &[],
        }
    }
}
