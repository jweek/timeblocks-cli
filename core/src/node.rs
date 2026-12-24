use crate::error::Pos;
use crate::token::{RArgs, Token, TokenType};

/// what a block holds
#[derive(Clone, Debug)]
pub enum BlockData {
    /// ALL or NONE
    Constant,
    /// the argument tokens of Y, DW, DM, RDM, M, H, N and S
    Args(Vec<Token>),
    R(RArgs),
}

/// where the text of a block is: a row and columns
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub row: i64,
    pub col_start: i64,
    pub col_end: i64,
}

impl From<Pos> for Span {
    fn from(p: Pos) -> Span {
        Span { row: p.row, col_start: p.col_start, col_end: p.col_end }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    And,
    Or,
    Add,
    Subtract,
}

/// A node of the tree a schedule is parsed into
#[derive(Clone, Debug)]
pub enum Node {
    Block { ty: TokenType, data: BlockData, span: Span },
    Not(Box<Node>),
    Op(Box<Node>, Op, Box<Node>),
    /// a T or D block, already converted to a tree of H, N, S, DM, M and Y blocks, with where its text is
    Converted(Box<Node>, Span),
}
