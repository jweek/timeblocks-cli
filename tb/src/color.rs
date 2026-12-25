//! How much colour the terminal can show.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Plain,
    Palette256,
    TrueColor,
}

pub type Rgb = (u8, u8, u8);

impl Color {
    /// `choice` is --color: always, never or auto. HTML has every colour, whatever the terminal, unless it is never
    pub fn detect(choice: Option<&str>, html: bool) -> Result<Color, String> {
        use std::io::IsTerminal;
        let allowed = match choice.unwrap_or("auto") {
            "always" => true,
            "never" => false,
            "auto" => std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
            other => return Err(format!("--color \"{other}\" is not always, never or auto")),
        };
        if html {
            return Ok(if choice == Some("never") { Color::Plain } else { Color::TrueColor });
        }
        if !allowed {
            return Ok(Color::Plain);
        }
        // an old Windows console shows the codes as text until it is told to read them
        #[cfg(windows)]
        if std::io::stdout().is_terminal() && !crossterm::ansi_support::supports_ansi() {
            return Ok(Color::Plain);
        }
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        Ok(if colorterm == "truecolor" || colorterm == "24bit" || cfg!(windows) {
            Color::TrueColor
        } else if term.contains("256color") {
            Color::Palette256
        } else {
            Color::Plain
        })
    }

    /// the escape that sets the foreground (`foreground`) or the background
    pub fn escape(self, (r, g, b): Rgb, foreground: bool) -> String {
        let layer = if foreground { 38 } else { 48 };
        match self {
            Color::TrueColor => format!("\x1b[{layer};2;{r};{g};{b}m"),
            Color::Palette256 => {
                let step = |c: u8| (c as u32 * 5 + 127) / 255;
                format!("\x1b[{layer};5;{}m", 16 + 36 * step(r) + 6 * step(g) + step(b))
            }
            Color::Plain => String::new(),
        }
    }

    pub const RESET: &'static str = "\x1b[0m";
    pub const DIM: Rgb = (38, 44, 56);
    /// the colours of the rows, in turn
    pub const ROWS: [Rgb; 6] =
        [(59, 130, 246), (16, 185, 129), (245, 158, 11), (236, 72, 153), (139, 92, 246), (6, 182, 212)];
}
