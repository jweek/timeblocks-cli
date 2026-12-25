use crate::error::Pos;
use crate::jsnum::parse_int10;
use crate::timetext::Precision;
use crate::token::{SourceSpan, Token, TokenData, TokenType};

/// Converts T tokens to H, N and S tokens
pub struct ConvT;

struct Out {
    ret: Vec<Token>,
    pos: Pos,
}

impl Out {
    fn push(&mut self, ty: TokenType) {
        self.ret.push(Token::plain(ty, self.pos));
    }
    fn and(&mut self) {
        self.push(TokenType::And);
    }
    fn or(&mut self) {
        self.push(TokenType::Or);
    }
    fn open(&mut self) {
        self.push(TokenType::OpenParen);
    }
    fn close(&mut self) {
        self.push(TokenType::CloseParen);
    }
    fn block(&mut self, ty: TokenType, name: &str, arg: Token) {
        self.ret.push(Token::new(ty, TokenData::Block(name.into()), self.pos));
        self.ret.push(Token::new(TokenType::ArgList, TokenData::Args(vec![arg]), self.pos));
    }
    fn int(&self, text: &str) -> Token {
        Token::new(TokenType::ArgInt, TokenData::Arg(text.to_string()), self.pos)
    }
    fn range(&self, ty: TokenType, lhs: i64, rhs: i64) -> Token {
        Token::new(ty, TokenData::Range { lhs: lhs.to_string(), rhs: rhs.to_string() }, self.pos)
    }
    fn h(&mut self, text: &str) {
        let a = self.int(text);
        self.block(TokenType::BlockH, "H", a);
    }
    fn n(&mut self, text: &str) {
        let a = self.int(text);
        self.block(TokenType::BlockN, "N", a);
    }
    fn s(&mut self, text: &str) {
        let a = self.int(text);
        self.block(TokenType::BlockS, "S", a);
    }
}

#[derive(Clone, Copy)]
struct Time {
    h: i64,
    m: i64,
    s: i64,
}

impl Time {
    fn total(&self) -> i64 {
        self.h * 3600 + self.m * 60 + self.s
    }
    fn of(text: &str) -> Time {
        let mut it = text.split(':').map(|p| parse_int10(p).unwrap_or(0.0) as i64);
        let h = it.next().unwrap_or(0);
        let m = it.next().unwrap_or(0);
        let s = it.next().unwrap_or(0);
        Time { h, m, s }
    }
}

impl ConvT {
    pub fn convert(tokens: &[Token]) -> Result<Vec<Token>, String> {
        let mut ret: Vec<Token> = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            let token = &tokens[i];
            if token.ty == TokenType::BlockT {
                let list = match tokens.get(i + 1) {
                    None => return Err("Cannot read properties of undefined (reading 'data')".into()),
                    Some(l) => l,
                };
                let args = match &list.data {
                    TokenData::Args(a) => a,
                    _ => return Err("argArr must be an array".into()),
                };
                let mut out = Out { ret: Vec::new(), pos: token.pos };
                out.ret.push(Token::new(
                    TokenType::OpenParen,
                    TokenData::Converted(SourceSpan {
                        row: token.pos.row,
                        col_start: token.pos.col_start,
                        col_end: list.pos.col_end,
                    }),
                    token.pos,
                ));
                for (j, arg) in args.iter().enumerate() {
                    if j > 0 {
                        out.or();
                    }
                    out.open();
                    let value = arg.text().to_string();
                    match arg.ty {
                        TokenType::ArgTH => out.h(&value),
                        TokenType::ArgTN => {
                            let parts: Vec<&str> = value.split(':').collect();
                            out.h(parts[0]);
                            out.and();
                            out.n(parts[1]);
                        }
                        TokenType::ArgTS => {
                            let parts: Vec<&str> = value.split(':').collect();
                            out.h(parts[0]);
                            out.and();
                            out.n(parts[1]);
                            out.and();
                            out.s(parts[2]);
                        }
                        TokenType::ArgTRangeHH
                        | TokenType::ArgTRangeHN
                        | TokenType::ArgTRangeHS
                        | TokenType::ArgTRangeNH
                        | TokenType::ArgTRangeNN
                        | TokenType::ArgTRangeNS
                        | TokenType::ArgTRangeSH
                        | TokenType::ArgTRangeSN
                        | TokenType::ArgTRangeSS => {
                            if let TokenData::Range { lhs, rhs } = &arg.data {
                                let (l, r) = precisions(arg.ty);
                                Self::range(&mut out, lhs, rhs, l, r);
                            }
                        }
                        _ => {
                            return Err(format!(
                                "Unrecognized token type while converting T token at row: {} col:{}-{} \"{:?}\"",
                                token.pos.row, token.pos.col_start, token.pos.col_end, arg.ty
                            ));
                        }
                    }
                    out.close();
                }
                out.close();
                ret.extend(out.ret);
                i += 2;
            } else {
                ret.push(token.clone());
                i += 1;
            }
        }
        Ok(ret)
    }

    fn range(out: &mut Out, lhs: &str, rhs: &str, mut l_prec: Precision, mut r_prec: Precision) {
        let mut l = Time::of(lhs);
        let mut r = Time::of(rhs);
        let wrap = l.total() > r.total();
        if wrap {
            std::mem::swap(&mut l, &mut r);
            std::mem::swap(&mut l_prec, &mut r_prec);
        }
        let (l_hours, l_mins, l_secs) = (l.h, l.m, l.s);
        let (r_hours, r_mins, r_secs) = (r.h, r.m, r.s);
        let mut add_or = false;
        if wrap {
            // (ALL && NOT([HNS_RANGE_BLOCKS]))
            out.ret.push(Token::new(TokenType::BlockAll, TokenData::Block("ALL".into()), out.pos));
            out.and();
            out.push(TokenType::Not);
            out.open();
        }
        let mut offset_ln = 0;
        let mut offset_lh = 0;
        if l_hours == r_hours && l_mins == r_mins && l_secs == r_secs {
            // times are the same. output a single block based on most specific precision
            let precise = l_prec == Precision::S || r_prec == Precision::S;
            let minute = precise || l_prec != Precision::H || r_prec != Precision::H;
            if precise {
                out.s(&l_secs.to_string());
                out.and();
            }
            if minute {
                out.n(&l_mins.to_string());
                out.and();
            }
            out.h(&l_hours.to_string());
        } else if l_hours == r_hours && l_mins == r_mins {
            // seconds range
            Self::range_s(out, l_secs, r_secs, l_mins, l_hours);
        } else {
            // output second end caps. A piece with equal ends would be one point, so it is left out
            if l_prec == Precision::S {
                offset_ln = 1;
                Self::range_s(out, l_secs, 60, l_mins, l_hours);
                add_or = true;
            }
            if r_prec == Precision::S && r_secs > 0 {
                if add_or {
                    out.or();
                }
                Self::range_s(out, 0, r_secs, r_mins, r_hours);
                add_or = true;
            }
            if l_hours == r_hours {
                // same hour, add minute range
                if l_mins + offset_ln < r_mins {
                    if add_or {
                        out.or();
                    }
                    Self::range_n(out, l_mins + offset_ln, r_mins, l_hours);
                }
            } else {
                // output minute end caps
                if l_prec != Precision::H {
                    if l_mins + offset_ln < 60 {
                        if add_or {
                            out.or();
                        }
                        Self::range_n(out, l_mins + offset_ln, 60, l_hours);
                        add_or = true;
                    }
                    offset_lh = 1;
                }
                if r_prec != Precision::H && r_mins > 0 {
                    if add_or {
                        out.or();
                    }
                    Self::range_n(out, 0, r_mins, r_hours);
                    add_or = true;
                }
                if l_hours + offset_lh < r_hours {
                    // output hour range
                    if add_or {
                        out.or();
                    }
                    Self::range_h(out, l_hours + offset_lh, r_hours);
                }
            }
        }
        if wrap {
            // close paren for NOT
            out.close();
        }
    }

    /// (H(hour) && N(min) && S(secMin-secMax))
    fn range_s(out: &mut Out, sec_min: i64, sec_max: i64, min: i64, hour: i64) {
        out.open();
        out.h(&hour.to_string());
        out.and();
        out.n(&min.to_string());
        out.and();
        let a = out.range(TokenType::ArgSRange, sec_min, sec_max);
        out.block(TokenType::BlockS, "S", a);
        out.close();
    }

    /// (H(hour) && N(minMin-minMax))
    fn range_n(out: &mut Out, min_min: i64, min_max: i64, hour: i64) {
        out.open();
        out.h(&hour.to_string());
        out.and();
        let a = out.range(TokenType::ArgNRange, min_min, min_max);
        out.block(TokenType::BlockN, "N", a);
        out.close();
    }

    /// H(hourMin-hourMax)
    fn range_h(out: &mut Out, hour_min: i64, hour_max: i64) {
        let a = out.range(TokenType::ArgHRange, hour_min, hour_max);
        out.block(TokenType::BlockH, "H", a);
    }
}

fn precisions(ty: TokenType) -> (Precision, Precision) {
    use Precision::{H, N, S};
    match ty {
        TokenType::ArgTRangeHH => (H, H),
        TokenType::ArgTRangeHN => (H, N),
        TokenType::ArgTRangeHS => (H, S),
        TokenType::ArgTRangeNH => (N, H),
        TokenType::ArgTRangeNN => (N, N),
        TokenType::ArgTRangeNS => (N, S),
        TokenType::ArgTRangeSH => (S, H),
        TokenType::ArgTRangeSN => (S, N),
        _ => (S, S),
    }
}
