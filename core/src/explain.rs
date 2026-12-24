use crate::node::{Node, Op, Span};

/// Writes a tree back as text, with every operation in parentheses in the order it is applied
pub struct Explain<'a> {
    lines: Vec<Vec<char>>,
    _text: &'a str,
}

impl<'a> Explain<'a> {
    /// `text` is the schedule text that the spans of the tree point into
    pub fn of(node: &Node, text: &'a str) -> String {
        let e = Explain { lines: text.split('\n').map(|l| l.chars().collect()).collect(), _text: text };
        e.write(node)
    }

    fn write(&self, node: &Node) -> String {
        match node {
            Node::Block { span, .. } | Node::Converted(_, span) => self.slice(span),
            Node::Not(inner) => format!("NOT {}", self.write(inner)),
            Node::Op(l, op, r) => {
                let name = match op {
                    Op::And => "AND",
                    Op::Or => "OR",
                    Op::Add => "+",
                    Op::Subtract => "-",
                };
                format!("({} {} {})", self.write(l), name, self.write(r))
            }
        }
    }

    /// the text of a span, with the spaces inside kept as written
    fn slice(&self, span: &Span) -> String {
        let line = match self.lines.get((span.row - 1).max(0) as usize) {
            Some(l) => l,
            None => return String::new(),
        };
        let from = (span.col_start - 1).max(0) as usize;
        let to = (span.col_end.max(0) as usize).min(line.len());
        if from >= to {
            return String::new();
        }
        line[from..to].iter().collect()
    }
}
