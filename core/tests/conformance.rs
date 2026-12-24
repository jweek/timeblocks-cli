//! Runs ../conformance/cases.json exactly as tests/conformance/runner.js does.

use serde_json::Value;
use timeblocks_core::{Limits, Preparser, Problem, Schedule, Tick};

fn positions(text: &str) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split(',')
        .flat_map(|part| {
            let mut it = part.split('-').map(|n| n.parse::<usize>().unwrap());
            let from = it.next().unwrap();
            let to = it.next().unwrap_or(from);
            from..=to
        })
        .collect()
}

/// ISO 8601 UTC with whole seconds, as runner.js writes it
fn iso(ms: Option<i64>) -> String {
    match ms {
        None => "null".to_string(),
        Some(ms) => {
            let t = jiff::Timestamp::from_millisecond(ms).unwrap();
            let s = t.to_string();
            s.replace(".000Z", "Z")
        }
    }
}

fn row(p: &Problem) -> Value {
    serde_json::json!([p.label, p.row, p.message])
}

/// the fields of a preparser case that the case gives, each against what the preparser says
fn preparser(c: &Value) -> Option<String> {
    let text = c["text"].as_str().unwrap();
    let pre = if c["inline"].as_bool().unwrap_or(false) { Preparser::parse_inline(text) } else { Preparser::parse(text) };
    let wrong = |what: &str, got: Value, want: &Value| -> Option<String> {
        if &got == want { None } else { Some(format!("{what}: expected {want} got {got}")) }
    };
    if let Some(want) = c.get("entries") {
        let got: Vec<Value> = pre.entries().iter().map(|e| serde_json::json!([e.label, e.name, e.row])).collect();
        if let Some(m) = wrong("entries", Value::Array(got), want) { return Some(m); }
    }
    if let Some(want) = c.get("ranges") {
        let got: Vec<Value> = pre.entries().iter().map(|e| serde_json::json!([e.from.row, e.from.column, e.to.row, e.to.column])).collect();
        if let Some(m) = wrong("ranges", Value::Array(got), want) { return Some(m); }
    }
    if let Some(want) = c.get("keys") {
        for (handle, list) in want.as_object().unwrap() {
            let got = Value::Array(pre.keys(handle).into_iter().map(Value::String).collect());
            if let Some(m) = wrong(&format!("keys {handle}"), got, list) { return Some(m); }
        }
    }
    if let Some(want) = c.get("values") {
        let got: Vec<Value> = want
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                let (h, k) = (t[0].as_str().unwrap(), t[1].as_str().unwrap());
                serde_json::json!([h, k, pre.value(h, k)])
            })
            .collect();
        if let Some(m) = wrong("values", Value::Array(got), want) { return Some(m); }
    }
    if let Some(want) = c.get("metas") {
        let got: Vec<Value> = pre.metas().iter().map(|m| serde_json::json!([m.name, m.key, m.value, m.row])).collect();
        if let Some(m) = wrong("metas", Value::Array(got), want) { return Some(m); }
    }
    if let Some(want) = c.get("problems") {
        let got: Vec<Value> = pre.problems().iter().map(row).collect();
        if let Some(m) = wrong("problems", Value::Array(got), want) { return Some(m); }
    }
    if let Some(want) = c.get("queries") {
        for (label, text) in want.as_object().unwrap() {
            let got = pre.query(label).map(Value::String).unwrap_or(Value::Null);
            if let Some(m) = wrong(&format!("query {label}"), got, text) { return Some(m); }
        }
    }
    if let Some(want) = c.get("expanded") {
        for (label, text) in want.as_object().unwrap() {
            let index = match pre.entry(label) { Some(e) => e.index, None => return Some(format!("no entry {label}")) };
            let got = match pre.expand_entry(index) { Ok(t) => Value::String(t), Err(p) => row(&p) };
            if let Some(m) = wrong(&format!("expanded {label}"), got, text) { return Some(m); }
        }
    }
    if let Some(want) = c.get("check") {
        let got: Vec<Value> = pre.check().iter().map(row).collect();
        if let Some(m) = wrong("check", Value::Array(got), want) { return Some(m); }
    }
    None
}

fn check(c: &Value) -> Option<String> {
    let kind = c["kind"].as_str().unwrap();
    match kind {
        "preparser" => preparser(c),
        "ticks" => {
            let tb = Schedule::new(c["schedule"].as_str().unwrap(), c["zone"].as_str().unwrap()).unwrap();
            let s: Vec<i64> = c["start"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
            let start = tb.to_instant(s[0], s[1], s[2], s[3], s[4], s[5]).unwrap();
            let tick = match &c["tick"] {
                Value::String(m) if m == "month" => Tick::Month,
                v => Tick::Seconds(v.as_i64().unwrap()),
            };
            let count = c["count"].as_u64().unwrap() as usize;
            let bits = tb.range(start, tick, count, &Limits::default()).unwrap();
            let got = bits.ones();
            let want = positions(c["expect"].as_str().unwrap());
            if got == want { None } else { Some(format!("expected {:?} got {:?}", want, got)) }
        }
        "error" => match Schedule::new(c["schedule"].as_str().unwrap(), "UTC") {
            Ok(_) => Some("no error".into()),
            Err(e) => {
                let want = c["message"].as_str().unwrap();
                if e.message() == want { None } else { Some(format!("expected \"{}\" got \"{}\"", want, e.message())) }
            }
        },
        "instant" => {
            let tb = Schedule::new("ALL", c["zone"].as_str().unwrap()).unwrap();
            let w: Vec<i64> = c["wall"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
            let got = tb.to_instant(w[0], w[1], w[2], w[3], w[4], 0).unwrap();
            let want = c["instant"].as_str().unwrap();
            if iso(Some(got)) == want { None } else { Some(format!("expected {} got {}", want, iso(Some(got)))) }
        }
        "point" => {
            let tb = Schedule::new(c["schedule"].as_str().unwrap(), c["zone"].as_str().unwrap()).unwrap();
            let from = c["from"].as_i64().unwrap();
            let within = c["within"].as_i64();
            let next = tb.next(from, within, &Limits::default()).unwrap();
            let prev = tb.prev(from, within, &Limits::default()).unwrap();
            if next != c["next"].as_i64() {
                return Some(format!("next expected {} got {}", iso(c["next"].as_i64()), iso(next)));
            }
            if prev != c["prev"].as_i64() {
                return Some(format!("prev expected {} got {}", iso(c["prev"].as_i64()), iso(prev)));
            }
            None
        }
        "spans" => {
            let tb = Schedule::new(c["schedule"].as_str().unwrap(), c["zone"].as_str().unwrap()).unwrap();
            let (from, to) = (c["from"].as_i64().unwrap(), c["to"].as_i64().unwrap());
            let max = c["max"].as_u64().unwrap() as usize;
            let limits = Limits::default();
            let got = if c["back"].as_bool().unwrap() {
                tb.spans_back(from, to, max, &limits)
            } else {
                tb.spans(from, to, max, &limits)
            }
            .unwrap();
            let got: Vec<(Option<i64>, Option<i64>)> = got.iter().map(|r| (r.start_ms, r.end_ms)).collect();
            let want: Vec<(Option<i64>, Option<i64>)> = c["spans"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| (r[0].as_i64(), r[1].as_i64()))
                .collect();
            if got == want { None } else { Some(format!("expected {:?} got {:?}", want, got)) }
        }
        "describe" => {
            let tb = Schedule::new(c["schedule"].as_str().unwrap(), "UTC").unwrap();
            let want = c["text"].as_str().unwrap();
            let got = tb.describe();
            if got == want { None } else { Some(format!("expected {:?} got {:?}", want, got)) }
        }
        other => Some(format!("unknown kind {}", other)),
    }
}

#[test]
fn conformance_file() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../conformance/cases.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = data["cases"].as_array().unwrap();
    let mut failures = Vec::new();
    let mut per_kind: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for c in cases {
        let kind = c["kind"].as_str().unwrap().to_string();
        let entry = per_kind.entry(kind.clone()).or_default();
        let result = std::panic::catch_unwind(|| check(c)).unwrap_or_else(|_| Some("panicked".into()));
        match result {
            None => entry.0 += 1,
            Some(problem) => {
                entry.1 += 1;
                let name = c["schedule"].as_str().or(c["name"].as_str()).or(c["zone"].as_str()).unwrap_or("");
                failures.push(format!("{} {} ({})", kind, name, problem));
            }
        }
    }
    for (kind, (ok, bad)) in &per_kind {
        println!("{}: {} passed, {} failed", kind, ok, bad);
    }
    for f in failures.iter().take(20) {
        println!("FAIL {}", f);
    }
    assert!(failures.is_empty(), "{} of {} cases failed", failures.len(), cases.len());
}
