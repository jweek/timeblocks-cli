use crate::error::Error;
use crate::jsnum::parse_int;
use crate::token::{Token, TokenData, TokenType};

/// Which values a block with these arguments lets through, as a list of flags
pub struct BlockBits;

impl BlockBits {
    pub fn get_block(block: TokenType, args: &[Token]) -> Result<Vec<bool>, Error> {
        let (size, range_type, end_inclusive, offset): (usize, TokenType, bool, f64) = match block {
            TokenType::BlockDw => (7, TokenType::ArgDwRange, true, -1.0),
            TokenType::BlockDm => (31, TokenType::ArgDmRange, true, -1.0),
            TokenType::BlockRdm => (31, TokenType::ArgRdmRange, true, -1.0),
            TokenType::BlockM => (12, TokenType::ArgMRange, true, -1.0),
            TokenType::BlockH => (24, TokenType::ArgHRange, false, 0.0),
            TokenType::BlockN => (60, TokenType::ArgNRange, false, 0.0),
            TokenType::BlockS => (60, TokenType::ArgSRange, false, 0.0),
            _ => return Err(Error::Argument(format!("Unknown block type: {:?}", block))),
        };
        let mut bits = vec![false; size];
        let max_idx = (size - 1) as f64;
        for arg in args {
            if arg.ty == range_type {
                let (lhs, rhs) = match &arg.data {
                    TokenData::Range { lhs, rhs } => (lhs, rhs),
                    _ => continue,
                };
                let (a, b) = match (parse_int(lhs), parse_int(rhs)) {
                    (Some(a), Some(b)) => (a + offset, b + offset),
                    // a number that is not one sets nothing
                    _ => continue,
                };
                let (mut start, mut end) = (a, b);
                if start < 0.0 {
                    start = 0.0;
                }
                if end < 0.0 {
                    end = 0.0;
                }
                if end_inclusive {
                    start = start.min(max_idx);
                    end = end.min(max_idx);
                } else {
                    start = start.min(max_idx + 1.0);
                    end = end.min(max_idx + 1.0);
                }
                let (start, end) = (start as usize, end as usize);
                let last = size - 1;
                if end_inclusive {
                    if start <= end {
                        for i in start..=end {
                            bits[i] = true;
                        }
                    } else {
                        for i in start..=last {
                            bits[i] = true;
                        }
                        for i in 0..=end {
                            bits[i] = true;
                        }
                    }
                } else if start == end {
                    // a range with equal ends is that one point
                    if start <= last {
                        bits[start] = true;
                    }
                } else if start < end {
                    for i in start..end {
                        bits[i] = true;
                    }
                } else {
                    for i in start..=last {
                        bits[i] = true;
                    }
                    for i in 0..end {
                        bits[i] = true;
                    }
                }
            } else if arg.ty == TokenType::ArgInt {
                let idx = match parse_int(arg.text()) {
                    Some(v) => v + offset,
                    None => continue,
                };
                if idx >= size as f64 || idx < 0.0 {
                    return Err(Error::Argument("Bit index out of range".into()));
                }
                bits[idx as usize] = true;
            } else {
                return Err(Error::Argument(format!("Unknown block arg type for {:?}: {:?}", block, arg.ty)));
            }
        }
        Ok(bits)
    }
}
