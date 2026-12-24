use crate::node::{BlockData, Node, Op, Span};
use crate::token::{Token, TokenData, TokenType};

/// Parses a token array into a tree
pub struct Parser<'a> {
    tokens: &'a [Token],
    current: usize,
}

impl<'a> Parser<'a> {
    pub fn get_tree(tokens: &'a [Token]) -> Result<Node, String> {
        let mut p = Parser { tokens, current: 0 };
        p.expression()
    }

    /// AND, OR, + and - are one level, read left to right
    fn expression(&mut self) -> Result<Node, String> {
        let mut expr = self.unary()?;
        while let Some(op) = self.match_op() {
            let right = self.unary()?;
            expr = Node::Op(Box::new(expr), op, Box::new(right));
        }
        Ok(expr)
    }

    fn match_op(&mut self) -> Option<Op> {
        if self.is_at_end() {
            return None;
        }
        let op = match self.tokens[self.current].ty {
            TokenType::And => Op::And,
            TokenType::Or => Op::Or,
            TokenType::Add => Op::Add,
            TokenType::Subtract => Op::Subtract,
            _ => return None,
        };
        self.current += 1;
        Some(op)
    }

    fn unary(&mut self) -> Result<Node, String> {
        if self.check(TokenType::Not) {
            self.current += 1;
            let right = self.unary()?;
            Ok(Node::Not(Box::new(right)))
        } else {
            self.primary()
        }
    }

    fn primary(&mut self) -> Result<Node, String> {
        use TokenType::*;
        if self.check(OpenParen) {
            let open = &self.tokens[self.current];
            let converted = match &open.data {
                TokenData::Converted(span) => {
                    Some(Span { row: span.row, col_start: span.col_start, col_end: span.col_end })
                }
                _ => None,
            };
            self.current += 1;
            let expr = self.expression()?;
            self.consume(CloseParen, "Expect ')' after expression.")?;
            Ok(match converted {
                Some(span) => Node::Converted(Box::new(expr), span),
                None => expr,
            })
        } else if self.check(BlockAll) || self.check(BlockNone) {
            let token = &self.tokens[self.current];
            self.current += 1;
            Ok(Node::Block {
                ty: token.ty,
                data: BlockData::Constant,
                span: token.pos.into(),
            })
        } else if [BlockY, BlockDw, BlockDm, BlockRdm, BlockM, BlockH, BlockN, BlockS]
            .iter()
            .any(|t| self.check(*t))
        {
            let token = &self.tokens[self.current];
            self.current += 1;
            let list = self.consume(ArgList, "Expect block args list")?;
            let args = match &list.data {
                TokenData::Args(a) => a.clone(),
                _ => Vec::new(),
            };
            Ok(Node::Block {
                ty: token.ty,
                data: BlockData::Args(args),
                span: Span { row: token.pos.row, col_start: token.pos.col_start, col_end: list.pos.col_end },
            })
        } else if self.check(BlockR) {
            let token = &self.tokens[self.current];
            self.current += 1;
            let arg = self.consume(ArgR, "Expect block r args")?;
            let r = match &arg.data {
                TokenData::R(r) => r.clone(),
                _ => return Err("Expect block r args".into()),
            };
            Ok(Node::Block {
                ty: BlockR,
                data: BlockData::R(r),
                span: Span { row: token.pos.row, col_start: token.pos.col_start, col_end: arg.pos.col_end },
            })
        } else {
            Err("Invalid expression".into())
        }
    }

    fn consume(&mut self, ty: TokenType, message: &str) -> Result<&'a Token, String> {
        if self.check(ty) {
            let t = &self.tokens[self.current];
            self.current += 1;
            Ok(t)
        } else {
            Err(message.to_string())
        }
    }

    fn check(&self, ty: TokenType) -> bool {
        !self.is_at_end() && self.tokens[self.current].ty == ty
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len()
    }
}
