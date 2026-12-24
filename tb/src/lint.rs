//! `tb lint -f <file>`: everything wrong with a tb file.

use crate::args::Args;
use crate::files::Files;
use crate::duration::Duration;
use crate::show::Show;
use tbfile::{Finding, Level};

pub struct Lint;

impl Lint {
    /// prints the findings and returns the exit code: 0 with no errors, 1 with errors
    pub fn run(args: &Args) -> Result<i32, String> {
        let path = args.file.as_deref().ok_or("lint needs a file: give -f <file>")?;
        let files = Files::read(path)?;
        let mut findings = files.file.lint();
        // the settings of `show`, which need the parsers of `tb`
        if let Some((text, row)) = files.file.setting("interval") {
            // `show` takes seconds only; `bits` takes months and years too, so both are allowed here
            if let Err(why) = Duration::parse(text).and_then(|d| if d.is_positive() { Ok(d) } else { Err("it must come to more than 0".to_string()) }) {
                findings.push(Finding::error(row, "", format!("interval {why}")));
            }
        }
        if let Some((text, row)) = files.file.setting("duration") {
            if let Err(why) = Duration::parse(text).and_then(|d| if d.is_positive() { Ok(d) } else { Err("it must be longer than 0".to_string()) }) {
                findings.push(Finding::error(row, "", format!("duration {why}")));
            }
        }
        if let Some((text, row)) = files.file.setting("zone") {
            if timeblocks_core::Zone::of(text).is_err() {
                findings.push(Finding::error(row, "", format!("zone \"{text}\" is not a time zone")));
            }
        }
        if let Some((text, row)) = files.file.setting("x-width") {
            if Show::width_of(text).is_none() {
                findings.push(Finding::error(row, "", format!("x-width \"{text}\" is not a number of columns, 1 to 100000")));
            }
        }
        findings.sort_by_key(|f| f.row);
        for finding in &findings {
            println!("{path}:{}", finding.text());
        }
        Ok(if findings.iter().any(|f| f.level == Level::Error) { 1 } else { 0 })
    }
}
