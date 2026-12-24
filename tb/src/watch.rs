//! `tb show --watch` and `tb cal --watch`: draw again whenever the file of -f changes or the time moves to the next tick of
//! the drawing. On a terminal the keys scroll and zoom the window.

use crate::args::Args;
use crate::clock::Clock;
use crate::keys::{Action, Keys};
use crate::args::Command;
use crate::cal::Cal;
use crate::period::Period;
use crate::show::Show;
use crate::timeline::Timeline;
use crate::view::{Move, View};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal;
use std::io::{IsTerminal, Write};
use std::time::{Duration, SystemTime};

pub struct Watch;

/// raw mode while it lives, whatever way the program ends
struct Raw;

impl Raw {
    fn on() -> Raw {
        let _ = terminal::enable_raw_mode();
        // the alternate screen, with the cursor hidden: the drawing never fills the scrollback
        Self::enter();
        // a panic aborts the program, so the terminal is given back first
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            Self::leave();
            let _ = terminal::disable_raw_mode();
            hook(info);
        }));
        Raw
    }

    fn enter() {
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b[?1049h\x1b[?25l");
        let _ = out.flush();
    }

    fn leave() {
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b[?25h\x1b[?1049l");
        let _ = out.flush();
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        Self::leave();
        let _ = terminal::disable_raw_mode();
    }
}

impl Watch {
    /// runs until it is interrupted
    pub fn run(args: &Args) -> Result<i32, String> {
        let path = args.file.as_deref();
        let terminal = std::io::stdout().is_terminal() && std::io::stdin().is_terminal();
        let _raw = if terminal { Some(Raw::on()) } else { None };
        let mut good: Option<String> = None;
        let mut seen: Option<(u64, Option<SystemTime>)> = None;
        let mut second = 0;
        let mut shown = String::new();
        let mut first = true;
        let mut view = View::default();
        let mut base: Option<Timeline> = None;
        let mut moved = false;
        let calendar = args.command == Command::Cal;
        let mut cal: Option<Period> = None;
        let mut cal_base: Option<Period> = None;
        loop {
            let stamp = path.and_then(|p| std::fs::metadata(p).ok()).map(|m| (m.len(), m.modified().ok()));
            let now = Clock::now_ms() / 1000;
            // a file that cannot be read for a moment, being saved, is tried again
            let gone = path.is_some() && stamp.is_none() && !first;
            if !gone && (first || moved || stamp != seen || now != second) {
                let error = if calendar {
                    match Cal::render(args, cal, terminal) {
                        Ok((text, given)) => {
                            good = Some(text);
                            cal_base = Some(given);
                            None
                        }
                        Err(message) => Some(message),
                    }
                } else {
                    match Show::render_view(args, &view, terminal) {
                        Ok((text, window)) => {
                            good = Some(text);
                            base = Some(window);
                            None
                        }
                        Err(message) => Some(message),
                    }
                };
                // with no file to correct, what cannot be drawn at the start never can be
                if let (None, None, Some(message)) = (path, &good, &error) {
                    return Err(message.clone());
                }
                // drawn when something changed: the file, a key, or the time passing a tick of the drawing
                let drawing = format!("{}\n{}", good.as_deref().unwrap_or(""), error.as_deref().unwrap_or(""));
                if first || moved || stamp != seen || drawing != shown {
                    Self::draw(terminal, good.as_deref(), error.as_deref());
                    shown = drawing;
                }
                seen = stamp;
                second = now;
                first = false;
                moved = false;
            }
            if terminal {
                // wait for a key for as long as the poll of the file would sleep
                if event::poll(Duration::from_millis(250)).unwrap_or(false) {
                    if let Ok(Event::Key(key)) = event::read() {
                        if key.kind == KeyEventKind::Press {
                            match Keys::action(key) {
                                Some(Action::Quit) => return Ok(0),
                                Some(Action::Go(go)) => {
                                    if calendar {
                                        if let Some(given) = cal_base {
                                            let now = cal.unwrap_or(given);
                                            let next = match go {
                                                Move::Earlier | Move::PageEarlier => now.moved(-1),
                                                Move::Later | Move::PageLater => now.moved(1),
                                                Move::ZoomIn => now.zoomed(true),
                                                Move::ZoomOut => now.zoomed(false),
                                                Move::Reset => given,
                                            };
                                            moved = next != now;
                                            cal = if next == given { None } else { Some(next) };
                                        }
                                    } else if let Some(base) = base {
                                        let next = view.moved(go, base);
                                        moved = next != view;
                                        view = next;
                                    }
                                }
                                None => {}
                            }
                        }
                    }
                }
            } else {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }

    fn draw(terminal: bool, good: Option<&str>, error: Option<&str>) {
        let mut text = String::new();
        if terminal {
            // home, not clear: each line is overwritten and its end cleared, so nothing flickers
            text.push_str("\x1b[H");
        }
        if let Some(good) = good {
            text.push_str(good);
        }
        if let Some(error) = error {
            if terminal {
                text.push_str(&format!("\x1b[31m{error}\x1b[0m\n"));
            } else {
                text.push_str(&format!("{error}\n"));
            }
        }
        if !terminal {
            text.push_str("\x0c\n");
        } else {
            // raw mode does not return to the left edge on a new line; clear what the old line left to its right
            text = text.replace('\n', "\x1b[K\r\n");
            text.push_str("\x1b[J");
        }
        let mut out = std::io::stdout();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
}
