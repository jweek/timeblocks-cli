//! `--format html`: a drawing with its terminal codes as one `<pre>` element. Styles are inline, so it can be pasted or
//! mailed, and the output is ASCII, so no charset has to be declared.

use std::fmt::Write;

/// a line of mail may not be longer than 998 characters: past this a tag is broken, where it does not show
const BREAK_AFTER: usize = 800;
const PRE: &str = "<pre style=\"background:#14171b;color:#d4d8de;font-family:Consolas,'Courier New',monospace;font-size:14px;line-height:1.3;padding:12px\">";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    foreground: Option<(u8, u8, u8)>,
    background: Option<(u8, u8, u8)>,
    underline: bool,
}

pub struct Html;

impl Html {
    /// the element that shows `drawing` as a terminal would
    pub fn pre(drawing: &str) -> String {
        let mut out = String::from(PRE);
        let mut style = Style::default();
        // the style of the span that is open, if one is
        let mut open: Option<Style> = None;
        let mut chars = drawing.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                let code: String = chars.by_ref().take_while(|&c| c != 'm').collect();
                Self::apply(&mut style, code.trim_start_matches('['));
                continue;
            }
            // a span does not run over the end of a line
            let wanted = Some(style).filter(|s| *s != Style::default() && c != '\n');
            if wanted != open {
                if open.is_some() {
                    out.push_str("</span>");
                }
                if let Some(style) = wanted {
                    Self::span(&mut out, style);
                }
                open = wanted;
            }
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                c if c.is_ascii() => out.push(c),
                c => {
                    let _ = write!(out, "&#x{:x};", c as u32);
                }
            }
        }
        if open.is_some() {
            out.push_str("</span>");
        }
        out.push_str("</pre>\n");
        out
    }

    /// what one code, such as `38;2;255;0;0`, changes
    fn apply(style: &mut Style, code: &str) {
        let parts: Vec<u8> = code.split(';').filter_map(|p| p.parse().ok()).collect();
        match parts.as_slice() {
            [4] => style.underline = true,
            [38, 2, r, g, b] => style.foreground = Some((*r, *g, *b)),
            [48, 2, r, g, b] => style.background = Some((*r, *g, *b)),
            _ => *style = Style::default(),
        }
    }

    fn span(out: &mut String, style: Style) {
        let line = out.len() - out.rfind('\n').map_or(0, |at| at + 1);
        out.push_str(if line > BREAK_AFTER { "<span\nstyle=\"" } else { "<span style=\"" });
        let mut rules = Vec::new();
        if let Some((r, g, b)) = style.foreground {
            rules.push(format!("color:#{r:02x}{g:02x}{b:02x}"));
        }
        if let Some((r, g, b)) = style.background {
            rules.push(format!("background:#{r:02x}{g:02x}{b:02x}"));
        }
        if style.underline {
            rules.push("text-decoration:underline".to_string());
        }
        out.push_str(&rules.join(";"));
        out.push_str("\">");
    }
}
