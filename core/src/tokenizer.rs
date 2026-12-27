use crate::convd::ConvD;
use crate::convt::ConvT;
use crate::datetext::DateText;
use crate::error::Pos;
use crate::interval::Interval;
use crate::jsnum::{is_numeric, parse_int, trim};
use crate::timetext::{Precision, TimeText};
use crate::token::{DateParts, RArgs, Token, TokenData, TokenType};

#[derive(Clone, PartialEq)]
enum Mode {
    Root,
    BlockComment,
    Comment,
    /// reading the arguments of a block, whose name this is
    BlockArgs(String),
}

struct State {
    mode: Mode,
    paren_depth: i64,
    tokens: Vec<Token>,
    read_str: Vec<char>,
    prev_read_str: Vec<char>,
    ch: char,
    token_pos: Pos,
    used_t: bool,
    used_d: bool,
    row: i64,
    col: i64,
    read_cols: Vec<i64>,
    open_parens: Vec<Pos>,
}

fn s(chars: &[char]) -> String {
    chars.iter().collect()
}

/// Turns schedule text into tokens. The text is read in upper case.
pub struct Tokenizer;

impl Tokenizer {
    /// the tokens of the schedule text, with T and D blocks converted. Errors are messages
    /// that end with a position, as the JavaScript tokenizer's do
    pub fn tokenize(upper: &str) -> Result<Vec<Token>, String> {
        Self::tokenize_with(upper, true)
    }

    /// the tokens with T and D blocks as written, for describing a schedule
    pub fn tokenize_as_written(upper: &str) -> Result<Vec<Token>, String> {
        Self::tokenize_with(upper, false)
    }

    fn tokenize_with(upper: &str, convert: bool) -> Result<Vec<Token>, String> {
        let chars: Vec<char> = upper.chars().collect();
        let mut t = State {
            mode: Mode::Root,
            paren_depth: 0,
            tokens: Vec::new(),
            read_str: Vec::new(),
            prev_read_str: Vec::new(),
            ch: ' ',
            token_pos: Pos { row: 1, col_start: 1, col_end: 1 },
            used_t: false,
            used_d: false,
            row: 1,
            col: 0,
            read_cols: Vec::new(),
            open_parens: Vec::new(),
        };
        // where the open /* comment began: index of its *, row and column of its /
        let (mut bc_star, mut bc_row, mut bc_col) = (0usize, 0i64, 0i64);

        for i in 0..chars.len() {
            t.col += 1;
            t.ch = chars[i];
            if t.mode == Mode::BlockComment {
                if t.ch == '\n' {
                    t.col = 0;
                    t.row += 1;
                } else if t.ch == '/' && i > bc_star + 1 && chars[i - 1] == '*' {
                    t.mode = Mode::Root;
                }
                continue;
            }
            if t.mode == Mode::Comment {
                if t.ch == '\n' {
                    t.col = 0;
                    t.row += 1;
                    t.mode = Mode::Root;
                    t.read_str.clear();
                }
                continue;
            }

            t.prev_read_str = t.read_str.clone();
            let in_r = matches!(&t.mode, Mode::BlockArgs(n) if n == "R");
            if (in_r || t.ch != ' ') && t.ch != '\t' && t.ch != '\r' && t.ch != '\n' {
                if t.read_str.is_empty() {
                    t.read_cols.clear();
                }
                t.read_str.push(t.ch);
                t.read_cols.push(t.col);
            }
            t.token_pos = Pos {
                row: t.row,
                col_start: if !t.read_str.is_empty() { t.read_cols[0] } else { t.col },
                col_end: t.col,
            };
            let n = t.read_str.len();
            if n >= 2 && t.read_str[n - 2] == '/' && t.read_str[n - 1] == '/' {
                if n > 2 {
                    let unrecognized = s(&t.read_str[..n - 2]);
                    return Err(format!(
                        "Unrecognized token at row:{}, col:{}-{} \"{}\"",
                        t.row,
                        t.read_cols[0],
                        t.read_cols[n - 3],
                        unrecognized
                    ));
                }
                t.mode = Mode::Comment;
                t.read_str.clear();
                continue;
            }
            if t.mode == Mode::Root && n >= 2 && t.read_str[n - 2] == '/' && t.read_str[n - 1] == '*' {
                if n > 2 {
                    let unrecognized = s(&t.read_str[..n - 2]);
                    return Err(format!(
                        "Unrecognized token at row:{}, col:{}-{} \"{}\"",
                        t.row,
                        t.read_cols[0],
                        t.read_cols[n - 3],
                        unrecognized
                    ));
                }
                bc_star = i;
                bc_row = t.row;
                bc_col = t.col - 1;
                t.mode = Mode::BlockComment;
                t.read_str.clear();
                continue;
            }
            if t.mode == Mode::Root {
                // should never have a closed parenthesis before an open parenthesis
                if t.ch == ')' && t.paren_depth == 0 {
                    return Err(format!(
                        "Closing parenthesis without open parenthesis at row:{}, col:{} \"{}\"",
                        t.token_pos.row,
                        t.token_pos.col_end,
                        s(&t.read_str)
                    ));
                }
                if Self::tokenize_blocks(&mut t) {
                    continue;
                }
                if Self::tokenize_operators(&mut t) {
                    continue;
                }
            } else if let Mode::BlockArgs(name) = t.mode.clone() {
                if t.ch == ')' {
                    // end of block args
                    t.mode = Mode::Root;
                    let arg_token = Self::tokenize_arg_string(
                        &name,
                        &s(&t.prev_read_str),
                        &t.read_cols,
                        t.token_pos,
                    )?;
                    t.tokens.push(arg_token);
                    t.read_str.clear();
                    continue;
                }
            }

            if t.ch == '\n' {
                // end of line. everything in read buffer is unprocessed
                if !t.read_str.is_empty() {
                    return Err(Self::unrecognized(&t));
                }
                t.col = 0;
                t.row += 1;
                t.mode = Mode::Root;
            }
            // nothing recognized, so just keep reading
        }
        if t.mode == Mode::BlockComment {
            return Err(format!("Unclosed comment at row:{}, col:{}", bc_row, bc_col));
        }
        if let Some(open) = t.open_parens.pop() {
            return Err(format!("Unclosed parenthesis at row:{}, col:{}", open.row, open.col_end));
        }
        // confirm that the entire string was parsed
        if !t.read_str.is_empty() {
            return Err(Self::unrecognized(&t));
        }
        let mut tokens = t.tokens;
        if !convert {
            return Ok(tokens);
        }
        if t.used_t {
            tokens = ConvT::convert(&tokens)?;
        }
        if t.used_d {
            tokens = ConvD::convert(&tokens)?;
        }
        Ok(tokens)
    }

    fn unrecognized(t: &State) -> String {
        format!(
            "Unrecognized token at row:{}, col:{}-{} \"{}\"",
            t.row,
            t.read_cols[0],
            t.read_cols[t.read_cols.len() - 1],
            s(&t.read_str)
        )
    }

    fn tokenize_operators(t: &mut State) -> bool {
        let pos = t.token_pos;
        if t.ch == ')' {
            t.paren_depth -= 1;
            t.open_parens.pop();
            t.tokens.push(Token::plain(TokenType::CloseParen, pos));
            t.read_str.clear();
            return true;
        }
        if t.ch == '+' {
            t.tokens.push(Token::plain(TokenType::Add, pos));
            t.read_str.clear();
            return true;
        }
        if t.ch == '-' {
            t.tokens.push(Token::plain(TokenType::Subtract, pos));
            t.read_str.clear();
            return true;
        }
        let read = s(&t.read_str);
        let ty = match read.as_str() {
            "!" | "NOT" => Some(TokenType::Not),
            "&&" | "AND" => Some(TokenType::And),
            "||" | "OR" => Some(TokenType::Or),
            _ => None,
        };
        if let Some(ty) = ty {
            t.tokens.push(Token::plain(ty, pos));
            t.read_str.clear();
            return true;
        }
        false
    }

    fn tokenize_blocks(t: &mut State) -> bool {
        let pos = t.token_pos;
        let read = s(&t.read_str);
        if read == "ALL" {
            t.tokens.push(Token::new(TokenType::BlockAll, TokenData::Block("ALL".into()), pos));
            t.read_str.clear();
            return true;
        }
        if read == "NONE" {
            t.tokens.push(Token::new(TokenType::BlockNone, TokenData::Block("NONE".into()), pos));
            t.read_str.clear();
            return true;
        }
        if t.ch == '(' {
            let prev = s(&t.prev_read_str);
            let ty = match prev.as_str() {
                "Y" => Some(TokenType::BlockY),
                "DW" => Some(TokenType::BlockDw),
                "DM" => Some(TokenType::BlockDm),
                "RDM" => Some(TokenType::BlockRdm),
                "M" => Some(TokenType::BlockM),
                "H" => Some(TokenType::BlockH),
                "N" => Some(TokenType::BlockN),
                "T" => Some(TokenType::BlockT),
                "S" => Some(TokenType::BlockS),
                "D" => Some(TokenType::BlockD),
                "R" => Some(TokenType::BlockR),
                _ => None,
            };
            if let Some(ty) = ty {
                t.tokens.push(Token::new(ty, TokenData::Block(prev.clone()), pos));
                if ty == TokenType::BlockT {
                    t.used_t = true;
                }
                if ty == TokenType::BlockD {
                    t.used_d = true;
                }
                t.mode = Mode::BlockArgs(prev);
                t.read_str.clear();
                return true;
            }
            t.paren_depth += 1;
            t.open_parens.push(pos);
            t.tokens.push(Token::plain(TokenType::OpenParen, pos));
            t.read_str.clear();
            return true;
        }
        false
    }

    fn get_r_block_arg_token(args: &[String], arg_pos: &[Pos], token_pos: Pos) -> Result<Token, String> {
        // spaces are allowed while capturing R arguments. trim all args
        let args: Vec<String> = args.iter().map(|a| trim(a).to_string()).collect();
        if args.len() < 2 || args.len() > 4 {
            return Err(format!(
                "Invalid R block at row:{}, col:{}-{} \"{}\"",
                token_pos.row,
                token_pos.col_start,
                token_pos.col_end,
                args.join(",")
            ));
        }
        let interval = Interval::value_and_units(&args[0]);
        let duration = Interval::value_and_units(&args[1]);
        if interval.units == Interval::UNKNOWN || interval.value < 1 {
            return Err(format!(
                "Invalid R block interval at row:{}, col:{}-{} \"{}\"",
                arg_pos[0].row, arg_pos[0].col_start, arg_pos[0].col_end, args[0]
            ));
        }
        if duration.units == Interval::UNKNOWN || duration.value < 1 {
            return Err(format!(
                "Invalid R block duration at row:{}, col:{}-{} \"{}\"",
                arg_pos[1].row, arg_pos[1].col_start, arg_pos[1].col_end, args[1]
            ));
        }
        let mut start_date = DateParts { d: None, m: None, y: None };
        let mut start_time = String::new();
        if args.len() > 2 {
            let (d, t) = Self::get_block_r_start(&args[2], arg_pos[2])?;
            start_date = d;
            start_time = t;
        }
        let mut count = 0;
        if args.len() > 3 {
            // parse_int stops at what it can't read, so the text has to be a whole number first
            let digits = args[3].trim();
            let digits = digits.strip_prefix(['+', '-']).unwrap_or(digits);
            let whole = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
            match parse_int(&args[3]).filter(|_| whole) {
                Some(c) if c != 0.0 => count = c.clamp(-1e12, 1e12) as i64,
                _ => {
                    return Err(format!(
                        "Invalid R block count at row:{}, col:{}-{} \"{}\"",
                        arg_pos[3].row, arg_pos[3].col_start, arg_pos[3].col_end, args[3]
                    ))
                }
            }
        }
        Ok(Token::new(
            TokenType::ArgR,
            TokenData::R(RArgs { interval, duration, start_date, start_time, count }),
            token_pos,
        ))
    }

    fn get_block_r_start(start_arg: &str, p: Pos) -> Result<(DateParts, String), String> {
        let parts: Vec<&str> = start_arg.split(' ').collect();
        let (mut start_date, mut start_time): (Option<&str>, Option<&str>) = (None, None);
        let at = format!("row:{}, col:{}-{}", p.row, p.col_start, p.col_end);
        if parts.len() > 2 {
            return Err(format!("Invalid R block start at {} \"{}\"", at, parts[2]));
        } else if parts.len() > 1 {
            // date and time. order doesn't matter
            if TimeText::is_time_format(parts[0]) {
                start_time = Some(parts[0]);
                start_date = Some(parts[1]);
            } else if TimeText::is_time_format(parts[1]) {
                start_time = Some(parts[1]);
                start_date = Some(parts[0]);
            } else {
                return Err(format!("Invalid R block start parameter at {} \"undefined\"", at));
            }
        } else if TimeText::is_time_format(parts[0]) {
            start_time = Some(parts[0]);
        } else if DateText::is_valid_date(parts[0]) {
            start_date = Some(parts[0]);
        } else {
            return Err(format!("Invalid R block start date/time at {} \"{}\"", at, parts[0]));
        }
        let mut date = DateParts { d: None, m: None, y: None };
        let mut time = String::new();
        if let Some(t) = start_time {
            time = t.to_string();
        }
        if let Some(d) = start_date {
            date = DateText::get_date_parts(d);
            if date.d.is_none() && date.m.is_none() && date.y.is_none() {
                return Err(format!("Invalid R block start date at {}", at));
            }
        }
        Ok((date, time))
    }

    fn weekday_alias(text: &str) -> Option<i64> {
        Some(match text {
            "MON" => 1,
            "TUE" => 2,
            "WED" => 3,
            "THU" => 4,
            "FRI" => 5,
            "SAT" => 6,
            "SUN" => 7,
            _ => return None,
        })
    }

    fn month_alias(text: &str) -> Option<i64> {
        Some(match text {
            "JAN" => 1,
            "FEB" => 2,
            "MAR" => 3,
            "APR" => 4,
            "MAY" => 5,
            "JUN" => 6,
            "JUL" => 7,
            "AUG" => 8,
            "SEP" => 9,
            "OCT" => 10,
            "NOV" => 11,
            "DEC" => 12,
            _ => return None,
        })
    }

    fn alias_arg(arg: &str, alias: fn(&str) -> Option<i64>) -> String {
        let map = |x: &str| match alias(x) {
            Some(n) => n.to_string(),
            None => x.to_string(),
        };
        if arg.contains('-') {
            let range: Vec<&str> = arg.split('-').collect();
            format!("{}-{}", map(range[0]), map(range[1]))
        } else {
            map(arg)
        }
    }

    fn tokenize_arg_string(
        block: &str,
        arg_str: &str,
        arg_cols: &[i64],
        token_pos: Pos,
    ) -> Result<Token, String> {
        // split the argument string into individual arguments
        let mut args: Vec<String> = arg_str.split(',').map(|a| a.to_string()).collect();

        // position of each argument, ignoring surrounding spaces. offsets count characters
        let mut offset = 0usize;
        let col = |i: usize| arg_cols.get(i).copied().unwrap_or(0);
        let arg_pos: Vec<Pos> = args
            .iter()
            .map(|arg| {
                let len = arg.chars().count();
                let lead = arg.chars().take_while(|c| crate::jsnum::is_js_space(*c)).count();
                let first = offset + lead;
                let trimmed_end = arg.trim_end_matches(crate::jsnum::is_js_space).chars().count();
                // an empty argument is reported at the delimiter that follows it
                let delimiter = col(offset + len);
                let non_empty = !trim(arg).is_empty();
                let pos = Pos {
                    row: token_pos.row,
                    col_start: if non_empty { col(first) } else { delimiter },
                    col_end: if non_empty { col((offset + trimmed_end).wrapping_sub(1)) } else { delimiter },
                };
                offset += len + 1;
                pos
            })
            .collect();

        if block == "R" {
            return Self::get_r_block_arg_token(&args, &arg_pos, token_pos);
        }

        if block == "DW" {
            args = args.iter().map(|a| Self::alias_arg(a, Self::weekday_alias)).collect();
        } else if block == "M" {
            args = args.iter().map(|a| Self::alias_arg(a, Self::month_alias)).collect();
        }

        // R args are order dependent, others are sorted
        let mut sorted: Vec<(String, Pos)> =
            args.into_iter().zip(arg_pos.into_iter()).collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));

        let mut arg_tokens: Vec<Token> = Vec::new();
        for (arg, pos) in sorted {
            let at = format!("row:{}, col:{}-{}", pos.row, pos.col_start, pos.col_end);
            if arg.contains('-') {
                let range: Vec<&str> = arg.split('-').collect();
                if range.len() != 2 {
                    return Err(format!("Invalid range at {} \"{}\"", at, arg));
                }
                let (lhs, rhs) = (range[0], range[1]);
                let ty = match block {
                    "DW" | "DM" | "RDM" | "H" | "N" | "S" | "Y" | "M" => {
                        let spec = Spec::of(block);
                        if !is_numeric(lhs) || !is_numeric(rhs) {
                            return Err(format!("{} {} \"{}\"", spec.numeric, at, lhs));
                        }
                        if parse_int(lhs).unwrap_or(f64::NAN) < spec.min {
                            return Err(format!("{} {} \"{}\"", spec.min_msg, at, lhs));
                        }
                        if parse_int(rhs).unwrap_or(f64::NAN) > spec.range_max {
                            return Err(format!("{} {} \"{}\"", spec.range_msg, at, rhs));
                        }
                        spec.range_type
                    }
                    "T" => {
                        let pl = TimeText::precision(lhs);
                        let pr = TimeText::precision(rhs);
                        if pl == Precision::Unknown || pr == Precision::Unknown {
                            return Err(format!("Invalid time format at {} \"{}\"", at, arg));
                        }
                        match (pl, pr) {
                            (Precision::H, Precision::H) => TokenType::ArgTRangeHH,
                            (Precision::H, Precision::N) => TokenType::ArgTRangeHN,
                            (Precision::H, Precision::S) => TokenType::ArgTRangeHS,
                            (Precision::N, Precision::H) => TokenType::ArgTRangeNH,
                            (Precision::N, Precision::N) => TokenType::ArgTRangeNN,
                            (Precision::N, Precision::S) => TokenType::ArgTRangeNS,
                            (Precision::S, Precision::H) => TokenType::ArgTRangeSH,
                            (Precision::S, Precision::N) => TokenType::ArgTRangeSN,
                            _ => TokenType::ArgTRangeSS,
                        }
                    }
                    "D" => {
                        let mut l = DateText::get_date_parts(lhs);
                        if l.d.is_none() || l.m.is_none() {
                            return Err(format!("Invalid date at {} \"{}\"", at, lhs));
                        }
                        let mut r = DateText::get_date_parts(rhs);
                        if r.d.is_none() || r.m.is_none() {
                            return Err(format!("Invalid date at {} \"{}\"", at, rhs));
                        }
                        // copy year from other side if missing. prec always matches
                        if l.y.is_none() && r.y.is_some() {
                            l.y = r.y;
                        } else if r.y.is_none() && l.y.is_some() {
                            r.y = l.y;
                        }
                        let ty = if l.y.is_some() { TokenType::ArgDRangeYmd } else { TokenType::ArgDRangeMd };
                        arg_tokens.push(Token::new(ty, TokenData::DateRange { lhs: l, rhs: r }, pos));
                        continue;
                    }
                    _ => {
                        return Err(format!("Unknown block type at {} \"{}\"", at, block));
                    }
                };
                arg_tokens.push(Token::new(
                    ty,
                    TokenData::Range { lhs: lhs.to_string(), rhs: rhs.to_string() },
                    pos,
                ));
            } else {
                match block {
                    "DW" | "DM" | "RDM" | "H" | "N" | "S" | "Y" | "M" => {
                        let spec = Spec::of(block);
                        if !is_numeric(&arg) {
                            return Err(format!("{} {} \"{}\"", spec.numeric, at, arg));
                        }
                        let v = parse_int(&arg).unwrap_or(f64::NAN);
                        if v < spec.min {
                            return Err(format!("{} {} \"{}\"", spec.min_msg, at, arg));
                        }
                        if v > spec.single_max {
                            return Err(format!("{} {} \"{}\"", spec.single_msg, at, arg));
                        }
                        arg_tokens.push(Token::new(TokenType::ArgInt, TokenData::Arg(arg), pos));
                    }
                    "T" => {
                        let ty = match TimeText::precision(&arg) {
                            Precision::H => TokenType::ArgTH,
                            Precision::N => TokenType::ArgTN,
                            Precision::S => TokenType::ArgTS,
                            Precision::Unknown => {
                                return Err(format!("Invalid time format at {} \"{}\"", at, arg));
                            }
                        };
                        arg_tokens.push(Token::new(ty, TokenData::Arg(arg), pos));
                    }
                    "D" => {
                        let mut parts = DateText::get_date_parts(&arg);
                        // YYYY/M is the whole month, so it has no day
                        let whole_month = is_whole_month(&arg);
                        if whole_month && parts.m.is_some() {
                            parts.d = None;
                        }
                        if parts.m.is_none() || (parts.d.is_none() && !whole_month) {
                            return Err(format!("Invalid date at {} \"{}\"", at, arg));
                        }
                        let ty = if parts.y.is_some() { TokenType::ArgDYmd } else { TokenType::ArgDMd };
                        arg_tokens.push(Token::new(ty, TokenData::Date(parts), pos));
                    }
                    _ => {
                        return Err(format!("Unknown block type at {} \"{}\"", at, block));
                    }
                }
            }
        }
        // a list token with the argument tokens as its value
        Ok(Token::new(TokenType::ArgList, TokenData::Args(arg_tokens), token_pos))
    }
}

/// /^\d{4}\/\d+$/
fn is_whole_month(arg: &str) -> bool {
    let b = arg.as_bytes();
    b.len() >= 6
        && b[..4].iter().all(|c| c.is_ascii_digit())
        && b[4] == b'/'
        && b[5..].iter().all(|c| c.is_ascii_digit())
}

/// the limits and messages of one kind of block argument
struct Spec {
    numeric: &'static str,
    min: f64,
    min_msg: &'static str,
    single_max: f64,
    single_msg: &'static str,
    range_max: f64,
    range_msg: &'static str,
    range_type: TokenType,
}

impl Spec {
    fn of(block: &str) -> Spec {
        match block {
            "DW" => Spec {
                numeric: "Weekdays must be numeric.",
                min: 1.0,
                min_msg: "Weekdays must be greater than 0.",
                single_max: 7.0,
                single_msg: "Weekdays must be 7 or less.",
                range_max: 7.0,
                range_msg: "Weekday range values must be 7 or less.",
                range_type: TokenType::ArgDwRange,
            },
            "DM" => Spec {
                numeric: "Days must be numeric.",
                min: 1.0,
                min_msg: "Days must be greater than 0.",
                single_max: 31.0,
                single_msg: "Days must be 31 or less.",
                range_max: 31.0,
                range_msg: "Days range values must be 31 or less.",
                range_type: TokenType::ArgDmRange,
            },
            "RDM" => Spec {
                numeric: "Reverse days must be numeric.",
                min: 1.0,
                min_msg: "Reverse days must be greater than 0.",
                single_max: 31.0,
                single_msg: "Reverse days must be 31 or less.",
                range_max: 31.0,
                range_msg: "Reverse days range values must be 31 or less.",
                range_type: TokenType::ArgRdmRange,
            },
            "H" => Spec {
                numeric: "Hours must be numeric.",
                min: 0.0,
                min_msg: "Hours must be greater than 0.",
                single_max: 23.0,
                single_msg: "Hours must be 23 or less.",
                range_max: 24.0,
                range_msg: "Hour range values must be 24 or less.",
                range_type: TokenType::ArgHRange,
            },
            "N" => Spec {
                numeric: "Minutes must be numeric.",
                min: 0.0,
                min_msg: "Minutes must be greater than 0.",
                single_max: 59.0,
                single_msg: "Minutes must be 59 or less.",
                range_max: 60.0,
                range_msg: "Minute range values must be 60 or less.",
                range_type: TokenType::ArgNRange,
            },
            "S" => Spec {
                numeric: "Seconds must be numeric.",
                min: 0.0,
                min_msg: "Seconds must be greater than 0.",
                single_max: 59.0,
                single_msg: "Seconds must be 59 or less.",
                range_max: 60.0,
                range_msg: "Second range values must be 60 or less.",
                range_type: TokenType::ArgSRange,
            },
            "Y" => Spec {
                numeric: "Years must be numeric.",
                min: 1000.0,
                min_msg: "Years must be greater than 1000.",
                single_max: 9999.0,
                single_msg: "Years must be 9999 or less.",
                range_max: 9999.0,
                range_msg: "Years must be 9999 or less.",
                range_type: TokenType::ArgYRange,
            },
            _ => Spec {
                numeric: "Months must be numeric.",
                min: 1.0,
                min_msg: "Months must be greater than 0.",
                single_max: 12.0,
                single_msg: "Months must be 12 or less.",
                range_max: 12.0,
                range_msg: "Months must be 12 or less.",
                range_type: TokenType::ArgMRange,
            },
        }
    }
}
