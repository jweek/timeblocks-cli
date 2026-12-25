pub mod args;
pub mod bits;
pub mod at;
pub mod cli;
pub mod duration;
pub mod extent;
mod format;
mod html;
mod square;
mod properties;
mod property;
mod replace;
pub mod clock;
pub mod completions;
pub mod output;
pub mod spans;
pub mod show;
pub mod sum;
pub mod subset;
pub mod watch;
pub mod blend;
pub mod cal;
pub mod keys;
pub mod period;
pub mod view;
pub mod window;
pub mod files;
pub mod interval;
pub mod lint;
pub mod color;
pub mod timeline;
pub mod glyph;
pub mod axis;

/// runs the command line and returns the exit code
pub fn run() -> i32 {
    cli::Cli::run(std::env::args().skip(1).collect())
}
