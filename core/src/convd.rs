use crate::error::Pos;
use crate::jsnum::fmt_num;
use crate::token::{DateParts, SourceSpan, Token, TokenData, TokenType};

/// Converts D tokens into DM, M and Y tokens
pub struct ConvD;

struct Out {
    ret: Vec<Token>,
    pos: Pos,
}

fn v(x: Option<f64>) -> f64 {
    x.unwrap_or(f64::NAN)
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
    fn int(&self, x: f64) -> Token {
        Token::new(TokenType::ArgInt, TokenData::Arg(fmt_num(x)), self.pos)
    }
    fn range(&self, ty: TokenType, lhs: f64, rhs: f64) -> Token {
        Token::new(ty, TokenData::Range { lhs: fmt_num(lhs), rhs: fmt_num(rhs) }, self.pos)
    }
    fn dm(&mut self, x: f64) {
        let a = self.int(x);
        self.block(TokenType::BlockDm, "DM", a);
    }
    fn m(&mut self, x: f64) {
        let a = self.int(x);
        self.block(TokenType::BlockM, "M", a);
    }
    fn y(&mut self, x: f64) {
        let a = self.int(x);
        self.block(TokenType::BlockY, "Y", a);
    }
}

impl ConvD {
    pub fn convert(tokens: &[Token]) -> Result<Vec<Token>, String> {
        let mut ret: Vec<Token> = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            let token = &tokens[i];
            if token.ty == TokenType::BlockD {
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
                    match (&arg.ty, &arg.data) {
                        (TokenType::ArgDMd, TokenData::Date(p)) => Self::arg_d(&mut out, p, false),
                        (TokenType::ArgDYmd, TokenData::Date(p)) => Self::arg_d(&mut out, p, true),
                        (TokenType::ArgDRangeMd, TokenData::DateRange { lhs, rhs }) => {
                            Self::arg_range(&mut out, lhs, rhs, false)
                        }
                        (TokenType::ArgDRangeYmd, TokenData::DateRange { lhs, rhs }) => {
                            Self::arg_range(&mut out, lhs, rhs, true)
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

    /// D(1/23) -> DM(23) && M(1)
    fn arg_d(out: &mut Out, p: &DateParts, ymd: bool) {
        if let Some(d) = p.d {
            // no day: D(2023/3) is the whole month
            out.dm(d);
            out.and();
        }
        out.m(v(p.m));
        if ymd {
            out.and();
            out.y(v(p.y));
        }
    }

    fn arg_range(out: &mut Out, lhs: &DateParts, rhs: &DateParts, ymd: bool) {
        let (ld, lm, ly) = (v(lhs.d), v(lhs.m), v(lhs.y));
        let (rd, rm, ry) = (v(rhs.d), v(rhs.m), v(rhs.y));
        let lhs_y_null = lhs.y.is_none();
        let rhs_y_null = rhs.y.is_none();
        let mut add_or = false;
        let mut m_range_l = lm;
        let mut m_range_r = rm - 1.0; // -1 because we don't want to include the rhs month in the range
        let mut y_range_l = if lhs_y_null { 0.0 } else { ly };
        let y_range_r = if rhs_y_null { -1.0 } else { ry - 1.0 }; // -1 because we don't want to include the rhs year
        let same_y = (lhs_y_null && rhs_y_null) || (!lhs_y_null && !rhs_y_null && ly == ry);
        if same_y && lm == rm && ld == rd {
            // dates are the same. treat as a single value/point.
            out.dm(ld);
            out.and();
            out.m(lm);
            if ymd {
                out.and();
                out.y(ly);
            }
        } else if same_y && lm == rm {
            // date range is within the same month
            Self::range_dm(out, ld, rd, lm, lhs.y);
        } else if same_y {
            // same year
            out.open();
            if ymd {
                out.open();
            }
            if ld > 1.0 {
                Self::range_dm(out, ld, 31.0, lm, None);
                add_or = true;
                m_range_l += 1.0;
            }
            if rd == 31.0 {
                m_range_r += 1.0;
            }
            if m_range_l <= m_range_r {
                if add_or {
                    out.or();
                }
                Self::range_m(out, m_range_l, m_range_r, None);
                add_or = true;
            }
            if rd < 31.0 {
                if add_or {
                    out.or();
                }
                Self::range_dm(out, 1.0, rd, rm, None);
            }
            if ymd {
                out.close();
                out.and();
                out.y(ly);
            }
            out.close();
        } else {
            // different years
            out.open();
            let first_of_year = lm == 1.0 && ld == 1.0;
            if !first_of_year {
                if ld > 1.0 {
                    Self::range_dm(out, ld, 31.0, lm, Some(ly));
                    add_or = true;
                    m_range_l += 1.0;
                }
                if m_range_l < 12.0 {
                    if add_or {
                        out.or();
                    }
                    Self::range_m(out, m_range_l, 12.0, Some(ly));
                    add_or = true;
                }
                y_range_l += 1.0;
            }
            if y_range_l <= y_range_r {
                if add_or {
                    out.or();
                }
                Self::range_y(out, y_range_l, y_range_r);
                add_or = true;
            }
            if rm > 1.0 {
                if add_or {
                    out.or();
                }
                Self::range_m(out, 1.0, m_range_r, Some(ry));
                add_or = true;
            }
            if add_or {
                out.or();
            }
            Self::range_dm(out, 1.0, rd, rm, Some(ry));
            out.close();
        }
    }

    /// (DM(ddMin-ddMax) && M(month) [&& Y(year)])
    fn range_dm(out: &mut Out, dd_min: f64, dd_max: f64, month: f64, year: Option<f64>) {
        out.open();
        let a = if dd_min == dd_max {
            out.int(dd_min)
        } else {
            out.range(TokenType::ArgDmRange, dd_min, dd_max)
        };
        out.block(TokenType::BlockDm, "DM", a);
        out.and();
        out.m(month);
        if let Some(y) = year {
            out.and();
            out.y(y);
        }
        out.close();
    }

    /// (M(monthMin-monthMax) [&& Y(year)])
    fn range_m(out: &mut Out, month_min: f64, month_max: f64, year: Option<f64>) {
        out.open();
        let a = if month_min == month_max {
            out.int(month_min)
        } else {
            out.range(TokenType::ArgMRange, month_min, month_max)
        };
        out.block(TokenType::BlockM, "M", a);
        if let Some(y) = year {
            out.and();
            out.y(y);
        }
        out.close();
    }

    /// Y(yearMin-yearMax)
    fn range_y(out: &mut Out, year_min: f64, year_max: f64) {
        let a = if year_min == year_max {
            out.int(year_min)
        } else {
            out.range(TokenType::ArgYRange, year_min, year_max)
        };
        out.block(TokenType::BlockY, "Y", a);
    }
}
