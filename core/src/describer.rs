use crate::describeblock::DescribeBlock;
use crate::describedesc::DescribeDesc;
use crate::jsnum::is_js_space;
use crate::token::{Token, TokenType};
use crate::tokenizer::Tokenizer;

/// Writes a short description of a schedule from its tokens as written.
pub struct Describer<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl<'a> Describer<'a> {
    /// a short English description of a schedule, such as `Mon–Fri 9–17 except 12–13`. It
    /// never fails: what it cannot describe comes back as the text without comments
    pub fn describe(schedule: &str) -> String {
        let walked = Tokenizer::tokenize_as_written(&schedule.to_uppercase()).ok().and_then(|tokens| {
            let mut describer = Describer { tokens: &tokens, at: 0 };
            let result = describer.expression().ok()?;
            (describer.at >= tokens.len()).then(|| result.text().to_string())
        });
        walked.unwrap_or_else(|| Self::plain(schedule))
    }

    /// the schedule text without comments and with its whitespace collapsed
    fn plain(schedule: &str) -> String {
        // /* ... */ comments, each one becoming a space
        let chars: Vec<char> = schedule.chars().collect();
        let mut open = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                if let Some(end) = (i + 2..chars.len().saturating_sub(1)).find(|&j| chars[j] == '*' && chars[j + 1] == '/') {
                    open.push(' ');
                    i = end + 2;
                    continue;
                }
            }
            open.push(chars[i]);
            i += 1;
        }
        // // comments to the end of the line
        let mut lines = Vec::new();
        for line in open.split('\n') {
            lines.push(match line.find("//") {
                Some(at) => format!("{} ", &line[..at]),
                None => line.to_string(),
            });
        }
        lines.join("\n").split(is_js_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    }

    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    /// operands joined by AND, OR, + and -, one level, left to right
    fn expression(&mut self) -> Result<DescribeDesc, ()> {
        let mut acc = self.operand()?.0;
        while let Some(token) = self.peek() {
            let ty = token.ty;
            if !matches!(ty, TokenType::And | TokenType::Or | TokenType::Add | TokenType::Subtract) {
                break;
            }
            self.at += 1;
            let (right, negated) = self.operand()?;
            acc = match (ty, negated) {
                (TokenType::Subtract, _) => acc.except(&right),
                (TokenType::And, Some(negated)) => acc.except(&negated),
                (TokenType::And, None) => acc.and(&right),
                _ => acc.or(&right),
            };
        }
        Ok(acc)
    }

    /// a block, a group, or NOT and one of them. The second is what a NOT was put before
    fn operand(&mut self) -> Result<(DescribeDesc, Option<DescribeDesc>), ()> {
        let token = self.peek().ok_or(())?;
        self.at += 1;
        match token.ty {
            TokenType::Not => {
                let inner = self.operand()?.0;
                Ok((inner.not(), Some(inner)))
            }
            TokenType::OpenParen => {
                let inner = self.expression()?;
                if self.peek().map(|t| t.ty) != Some(TokenType::CloseParen) {
                    return Err(());
                }
                self.at += 1;
                Ok((inner, None))
            }
            TokenType::BlockAll | TokenType::BlockNone => Ok((DescribeBlock::of(token.ty, None), None)),
            _ => {
                let arg = self.peek().ok_or(())?;
                self.at += 1;
                Ok((DescribeBlock::of(token.ty, Some(arg)), None))
            }
        }
    }
}
