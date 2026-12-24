/// A span or a point of the day, kept with its ends as written so that touching spans can be joined.
#[derive(Clone)]
pub struct DescribeSpan {
    pub from: f64,
    pub to: f64,
    /// a point in time, such as `9:30`, has no end
    pub point: bool,
    pub from_text: String,
    pub to_text: String,
}

impl DescribeSpan {
    pub fn point(at: f64, text: String) -> DescribeSpan {
        DescribeSpan { from: at, to: at, point: true, from_text: text.clone(), to_text: text }
    }

    /// whether it runs past midnight, such as `22–6`. Those are never joined
    fn wraps(&self) -> bool {
        !self.point && self.to < self.from
    }

    pub fn text(&self) -> String {
        if self.point { self.from_text.clone() } else { format!("{}–{}", self.from_text, self.to_text) }
    }

    /// the spans in order of start, with those that touch or overlap joined and points inside a span dropped
    pub fn join(spans: &[DescribeSpan]) -> Vec<DescribeSpan> {
        let mut sorted: Vec<DescribeSpan> = spans.to_vec();
        sorted.sort_by(|a, b| {
            a.from.partial_cmp(&b.from).unwrap_or(std::cmp::Ordering::Equal).then(a.point.cmp(&b.point))
        });
        let mut out: Vec<DescribeSpan> = Vec::new();
        for span in sorted {
            if let Some(last) = out.last_mut() {
                let reach = if last.point { last.from } else { last.to };
                if !last.wraps() && !span.wraps() && span.from <= reach && (!last.point || span.point) {
                    if !(span.point || span.to <= last.to) {
                        last.to = span.to;
                        last.to_text = span.to_text;
                    }
                    continue;
                }
            }
            out.push(span);
        }
        out
    }
}
