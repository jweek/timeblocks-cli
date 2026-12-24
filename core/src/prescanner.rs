/// Strips comments from lines, one line at a time, remembering whether a `/* */` is still open
pub struct Scanner {
    in_block: bool,
    /// the row where the open `/*` began
    began: usize,
}

impl Scanner {
    pub fn new() -> Scanner {
        Scanner { in_block: false, began: 0 }
    }

    /// true at the start of a line that is inside a `/* */`
    pub fn in_comment(&self) -> bool {
        self.in_block
    }

    /// the row of a `/*` never closed, if one is open
    pub fn unclosed(&self) -> Option<usize> {
        if self.in_block {
            Some(self.began)
        } else {
            None
        }
    }

    /// the line with its comments replaced by spaces, so columns stay where they were
    pub fn strip(&mut self, line: &str, row: usize) -> String {
        let chars: Vec<char> = line.chars().collect();
        let mut out = String::with_capacity(line.len());
        let mut i = 0;
        while i < chars.len() {
            if self.in_block {
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    out.push_str("  ");
                    i += 2;
                    self.in_block = false;
                } else {
                    out.push(' ');
                    i += 1;
                }
            } else if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
                out.extend(std::iter::repeat(' ').take(chars.len() - i));
                break;
            } else if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                out.push_str("  ");
                i += 2;
                self.in_block = true;
                self.began = row;
            } else {
                out.push(chars[i]);
                i += 1;
            }
        }
        out
    }
}
