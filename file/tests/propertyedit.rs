//! Setting a property changes one line, or adds one.

use tbfile::{PropertyEdit, TbFile};

fn set(text: &str, handle: &str, key: &str, value: &str) -> String {
    let new = PropertyEdit::apply(text, handle, key, value).unwrap();
    assert_eq!(TbFile::parse(&new).value(handle.trim_start_matches('@'), &key.to_lowercase()), Some(value.trim()), "{new:?}");
    new
}

#[test]
fn the_last_line_that_sets_it_is_changed() {
    let text = "@a.label: one\n@a: H(9)\n  @A.Label:  two  \n@b: H(1)\n";
    assert_eq!(set(text, "a", "label", "three"), "@a.label: one\n@a: H(9)\n  @A.Label:  three  \n@b: H(1)\n");
    assert_eq!(set("@a: H(9)\n@a.k:\n", "a", "k", "v"), "@a: H(9)\n@a.k: v\n");
    assert_eq!(set("@a: H(9)\n@a.k:v\n", "a", "k", ""), "@a: H(9)\n@a.k:\n");
}

#[test]
fn a_new_line_goes_after_the_last_property_or_the_last_line_of_the_query() {
    let text = "@Work:\nDW(mon)\n\n// about b\n@b: H(1)\n";
    assert_eq!(set(text, "work", "color", "#fff"), "@Work:\nDW(mon)\n@Work.color: #fff\n\n// about b\n@b: H(1)\n");
    let text = "@a: H(9)\n@a.label: A\nOR H(10)\n";
    assert_eq!(set(text, "@a", "color", "#fff"), "@a: H(9)\n@a.label: A\n@a.color: #fff\nOR H(10)\n");
    assert_eq!(set("@a:\n", "a", "k", "v"), "@a:\n@a.k: v\n");
}

#[test]
fn a_new_line_is_never_inside_a_comment() {
    let text = "@a: H(9) /* from here\n to here */\n@b: H(1)\n";
    assert_eq!(set(text, "a", "k", "v"), "@a: H(9) /* from here\n to here */\n@a.k: v\n@b: H(1)\n");
    // a property inside a comment is not one, and stays
    let text = "@a: H(9)\n/*\n@a.k: old\n*/\n";
    assert_eq!(set(text, "a", "k", "v"), "@a: H(9)\n@a.k: v\n/*\n@a.k: old\n*/\n");
}

#[test]
fn a_setting_of_the_set() {
    assert_eq!(set("@.zone: UTC\n@a: H(9)\n", "", "zone", "Europe/Paris"), "@.zone: Europe/Paris\n@a: H(9)\n");
    assert_eq!(set("@.zone: UTC\n@a: H(9)\n", "", "column", "day"), "@.zone: UTC\n@.column: day\n@a: H(9)\n");
    assert_eq!(set("@a: H(9)\n", "", "zone", "UTC"), "@a: H(9)\n@.zone: UTC\n");
}

#[test]
fn every_other_byte_stays() {
    let text = "\u{feff}@a: H(9)\r\n@b: H(1)";
    assert_eq!(set(text, "a", "k", "v"), "\u{feff}@a: H(9)\r\n@a.k: v\r\n@b: H(1)");
    assert_eq!(set(text, "b", "k", "v"), "\u{feff}@a: H(9)\r\n@b: H(1)\r\n@b.k: v");
    assert_eq!(set("\u{feff}@.k: 1\r\n@a: H(9)\r\n", "", "k", "2"), "\u{feff}@.k: 2\r\n@a: H(9)\r\n");
}

#[test]
fn a_bad_query_key_or_value_is_refused() {
    for (handle, key, value) in [("nope", "k", "v"), ("a", "bad key", "v"), ("a", "", "v"), ("a", "k", "two\nlines")] {
        assert!(PropertyEdit::apply("@a: H(9)\n", handle, key, value).is_err(), "{handle} {key} {value}");
    }
}
