//! TimeBlocks: a language for time schedules.
//!
//! Parse a schedule with [`Schedule::new`], then ask when it is on: [`Schedule::is_active`],
//! [`Schedule::next`], [`Schedule::prev`] and [`Schedule::range`]. The core reads neither the
//! clock nor the machine's time zone, and has no terminal or process code.

mod bits;
mod blockbits;
mod civil;
mod combine;
mod compiler;
mod convd;
mod convt;
mod datetext;
mod days;
mod describeblock;
mod describeconj;
mod describedates;
mod describedesc;
mod describegroup;
mod describelabels;
mod describeordinal;
mod describer;
mod describerepeat;
mod describeruns;
mod describespan;
mod describetime;
mod error;
mod evaluator;
mod explain;
mod interval;
mod jsnum;
mod limits;
mod modular;
mod node;
mod overlap;
mod parser;
mod entry;
mod meta;
mod prerefs;
mod prescanner;
mod preparser;
mod problem;
mod pattern;
mod periodic;
mod pointsearch;
mod repeat;
mod repeating;
mod span;
mod spans;
mod schedule;
mod source;
mod stepbudget;
mod tick;
mod timeofday;
mod timespan;
mod timetext;
mod token;
mod tokenizer;
mod validator;
mod zone;

pub use bits::Bits;
pub use describer::Describer;
pub use error::{Error, LimitError, ParseError};
pub use entry::{Entry, Position};
pub use limits::Limits;
pub use meta::Meta;
pub use preparser::Preparser;
pub use problem::Problem;
pub use span::Span;
pub use schedule::Schedule;
pub use tick::Tick;
pub use zone::{WallClock, Zone};
