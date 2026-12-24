use crate::token::{Token, TokenType};

/// Checks the order of the tokens before they are parsed
pub struct TokenValidator<'a> {
    tokens: &'a [Token],
    current: usize,
}

impl<'a> TokenValidator<'a> {
    /// None if the tokens are in order, or the message of the first problem, which ends with its position
    pub fn validate(tokens: &'a [Token]) -> Option<String> {
        let mut v = TokenValidator { tokens, current: 0 };
        let result = v.validate_expression().and_then(|_| {
            if !v.is_at_end() {
                Err("Unexpected block or operator, an operator is missing before it".to_string())
            } else {
                Ok(())
            }
        });
        match result {
            Ok(()) => None,
            Err(message) => Some(message + &v.position_text()),
        }
    }

    /// position of the token that failed, or of the last one if the schedule ended early
    fn position_text(&self) -> String {
        let at_end = self.is_at_end();
        let index = if at_end { self.tokens.len().wrapping_sub(1) } else { self.current };
        match self.tokens.get(index) {
            None => String::new(),
            Some(t) => format!(
                " {} row:{}, col:{}-{}",
                if at_end { "after" } else { "at" },
                t.pos.row,
                t.pos.col_start,
                t.pos.col_end
            ),
        }
    }

    fn validate_expression(&mut self) -> Result<(), String> {
        self.validate_unary()?;
        while self.match_any(&[TokenType::And, TokenType::Or, TokenType::Add, TokenType::Subtract]) {
            self.validate_unary()?;
        }
        Ok(())
    }

    fn validate_unary(&mut self) -> Result<(), String> {
        if self.match_any(&[TokenType::Not]) {
            if self.check(TokenType::Not) {
                return Err("Invalid expression: consecutive NOT operators".into());
            }
            self.validate_unary()
        } else {
            self.validate_primary()
        }
    }

    fn validate_primary(&mut self) -> Result<(), String> {
        use TokenType::*;
        if self.match_any(&[OpenParen]) {
            self.validate_expression()?;
            self.consume(CloseParen, "Expect ')' after expression.")
        } else if self.check(BlockAll) || self.check(BlockNone) {
            self.advance();
            Ok(())
        } else if [BlockY, BlockDw, BlockDm, BlockRdm, BlockM, BlockH, BlockN, BlockS]
            .iter()
            .any(|t| self.check(*t))
        {
            self.advance();
            self.consume(ArgList, "Expect block args list")
        } else if self.check(BlockR) {
            self.advance();
            self.consume(ArgR, "Expect block r args")
        } else if self.check(Add) || self.check(Subtract) {
            Err("Invalid expression: + and - go between two blocks. To negate a block, use NOT or !".into())
        } else if self.check(And) || self.check(Or) {
            Err("Invalid expression: Missing block before operator".into())
        } else {
            Err("Invalid primary expression".into())
        }
    }

    fn match_any(&mut self, types: &[TokenType]) -> bool {
        for t in types {
            if self.check(*t) {
                self.advance();
                return true;
            }
        }
        false
    }

    fn consume(&mut self, ty: TokenType, message: &str) -> Result<(), String> {
        if self.check(ty) {
            self.advance();
            Ok(())
        } else {
            Err(message.to_string())
        }
    }

    fn check(&self, ty: TokenType) -> bool {
        !self.is_at_end() && self.tokens[self.current].ty == ty
    }

    fn advance(&mut self) {
        if !self.is_at_end() {
            self.current += 1;
        }
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.tokens.len()
    }
}
