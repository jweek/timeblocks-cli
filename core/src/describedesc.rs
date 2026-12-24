use crate::describeconj::DescribeConj;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Conj,
    Always,
    Never,
    Or,
    Except,
    And,
    Not,
}

/// What a schedule or a part of it says: a conjunction, or a composite of `or`, `except`, `and` or `not`.
#[derive(Clone)]
pub struct DescribeDesc {
    kind: Kind,
    words: String,
    conj: Option<DescribeConj>,
    /// of an `except`: what is kept and what is taken from it
    base: Option<Box<DescribeDesc>>,
    taken: Option<Box<DescribeDesc>>,
}

impl DescribeDesc {
    fn new(kind: Kind, words: String) -> DescribeDesc {
        DescribeDesc { kind, words, conj: None, base: None, taken: None }
    }

    pub fn of(conj: DescribeConj) -> DescribeDesc {
        DescribeDesc { conj: Some(conj.clone()), ..Self::new(Kind::Conj, conj.text()) }
    }

    pub fn always() -> DescribeDesc {
        Self::new(Kind::Always, "always".into())
    }

    pub fn never() -> DescribeDesc {
        Self::new(Kind::Never, "never".into())
    }

    pub fn text(&self) -> &str {
        &self.words
    }

    pub fn and(&self, other: &DescribeDesc) -> DescribeDesc {
        if self.kind == Kind::Never || other.kind == Kind::Never {
            return Self::never();
        }
        if self.kind == Kind::Always {
            return other.clone();
        }
        if other.kind == Kind::Always {
            return self.clone();
        }
        if let (Some(a), Some(b)) = (&self.conj, &other.conj) {
            return Self::of(a.and(b));
        }
        Self::new(Kind::And, format!("{} and {}", self.wrap(Kind::And, false), other.wrap(Kind::And, false)))
    }

    pub fn or(&self, other: &DescribeDesc) -> DescribeDesc {
        if self.kind == Kind::Always || other.kind == Kind::Always {
            return Self::always();
        }
        if self.kind == Kind::Never {
            return other.clone();
        }
        if other.kind == Kind::Never {
            return self.clone();
        }
        if let (Some(a), Some(b)) = (&self.conj, &other.conj) {
            if let Some(merged) = a.or_merge(b) {
                return Self::of(merged);
            }
        }
        Self::new(Kind::Or, format!("{} or {}", self.wrap(Kind::Or, true), other.wrap(Kind::Or, false)))
    }

    pub fn except(&self, other: &DescribeDesc) -> DescribeDesc {
        if self.kind == Kind::Never || other.kind == Kind::Always {
            return Self::never();
        }
        if other.kind == Kind::Never {
            return self.clone();
        }
        if self.kind == Kind::Except {
            // what is taken twice from one thing is taken once, when the two say it in one breath
            let both = self.taken.as_ref().unwrap().or(other);
            if both.kind == Kind::Conj {
                return self.base.as_ref().unwrap().except(&both);
            }
        }
        let mut made = Self::new(Kind::Except, format!("{} except {}", self.wrap(Kind::Except, true), other.wrap(Kind::Except, false)));
        made.base = Some(Box::new(self.clone()));
        made.taken = Some(Box::new(other.clone()));
        made
    }

    pub fn not(&self) -> DescribeDesc {
        match self.kind {
            Kind::Always => Self::never(),
            Kind::Never => Self::always(),
            _ => Self::new(Kind::Not, format!("not {}", self.wrap(Kind::Not, false))),
        }
    }

    /// the text, in parentheses when it would read as something else inside `parent`
    fn wrap(&self, parent: Kind, left: bool) -> String {
        match self.kind {
            Kind::Always | Kind::Never | Kind::Not => self.words.clone(),
            Kind::Conj => {
                // a part that stands for several kinds of thing is bracketed after `not` and `except`
                let bracket = (parent == Kind::Not || (parent == Kind::Except && !left)) && self.conj.as_ref().unwrap().size() > 1;
                if bracket { format!("({})", self.words) } else { self.words.clone() }
            }
            kind if kind == parent && (left || parent == Kind::Or) => self.words.clone(),
            _ => format!("({})", self.words),
        }
    }
}
