use tbfile::{Level, TbFile};

fn labels(file: &TbFile) -> Vec<String> {
    file.entries().iter().map(|e| e.label.clone()).collect()
}

fn messages(file: &TbFile) -> Vec<String> {
    file.lint().iter().map(|f| f.text()).collect()
}

#[test]
fn entries_run_from_one_header_to_the_next() {
    let file = TbFile::parse("@john:\nh(1)\n\nand dm(12)\n// a note\n\n@jane:\ndm(4-24)\n");
    assert_eq!(labels(&file), ["john", "jane"]);
    assert_eq!(file.entry("jane").unwrap().row, 7);
    assert_eq!(file.query("john").unwrap().split_whitespace().collect::<Vec<_>>().join(" "), "h(1) and dm(12)");
    assert!(file.problems().is_empty());
}

#[test]
fn a_bare_at_is_an_unnamed_query_and_there_can_be_several() {
    let file = TbFile::parse("@: // the first\nh(1)\n@john:\nh(2)\n@:\nh(3)\n");
    assert_eq!(labels(&file), ["query 1", "john", "query 2"]);
    assert_eq!(file.query("query 2").unwrap().trim(), "h(3)");
    assert_eq!(file.query("QUERY 1").unwrap().trim(), "h(1)");
    assert!(file.entry("query 1").unwrap().name.is_none());
}

#[test]
fn a_query_can_start_on_its_header_line() {
    let file = TbFile::parse("@john: h(1) // one\n and dm(2)\n@:dm(3)\n@joe.label:Joe B\n");
    assert_eq!(file.query("john").unwrap().split_whitespace().collect::<Vec<_>>().join(" "), "h(1) and dm(2)");
    assert_eq!(file.query("query 1").unwrap().trim(), "dm(3)");
    assert_eq!(file.label("joe"), Some("Joe B"));
}

#[test]
fn names_do_not_care_about_case_and_are_unique() {
    let file = TbFile::parse("@John:\nh(1)\n@john:\nh(2)\n");
    assert_eq!(file.query("JOHN").unwrap().trim(), "h(1)");
    assert_eq!(file.problems().len(), 1);
    assert_eq!(file.problems()[0].message, "john is defined twice, at rows 1 and 3");
}

#[test]
fn comments_become_spaces_and_headers_inside_them_are_not_headers() {
    let text = "@john:\nh(1) // @jane\n/* @jane\n@jane\n*/ and dm(12)\n";
    let file = TbFile::parse(text);
    assert_eq!(labels(&file), ["john"]);
    let query = file.query("john").unwrap();
    // columns stay where they were
    assert_eq!(query.lines().next().unwrap(), format!("{:<13}", "h(1)"));
    assert!(query.contains("and dm(12)"));
    assert!(file.problems().is_empty());
}

#[test]
fn metadata_is_a_line_taken_literally() {
    let text = "@john.on-tick: grep \"// TODO\" app.js /* x\n@john:\nh(1)\n@john.color: #F00\n@John.NOTE:   spaced  \n";
    let file = TbFile::parse(text);
    assert_eq!(labels(&file), ["john"]);
    assert!(file.problems().is_empty(), "{:?}", file.problems());
    // a /* in a value did not open a comment, so the header after it is read
    assert_eq!(file.color("john"), Some((255, 0, 0)));
    assert_eq!(file.query("john").unwrap().trim(), "h(1)");
}

#[test]
fn a_commented_out_metadata_line_stays_a_comment() {
    let file = TbFile::parse("@john:\nh(1)\n/*\n@john.color: #F00\n*/\n// @john.color: #0F0\n");
    assert_eq!(file.color("john"), None);
    assert!(file.lint().is_empty());
}

#[test]
fn color_is_rgb_or_rrggbb_and_the_last_one_wins() {
    let file = TbFile::parse("@a:\nh(1)\n@a.color: #3B82F6\n@a.color: #0f0\n@b:\nh(2)\n@b.color: red\n@c:\nh(3)\n");
    assert_eq!(file.color("a"), Some((0, 255, 0)));
    assert_eq!(file.color("b"), None);
    assert_eq!(file.color("c"), None);
    assert_eq!(tbfile_color("#3B82F6"), Some((59, 130, 246)));
}

fn tbfile_color(text: &str) -> Option<(u8, u8, u8)> {
    TbFile::parse(&format!("@a:\nh(1)\n@a.color: {text}\n")).color("a")
}

#[test]
fn label_is_the_text_of_the_last_label_line() {
    let file = TbFile::parse("@oncall:\ndw(sat-sun)\n@oncall.label: On Call\n@a:\nh(1)\n@a.label:\n@a.note: x\n");
    assert_eq!(file.label("ONCALL"), Some("On Call"));
    assert_eq!(file.label("a"), None);
    assert!(file.lint().is_empty());
}

#[test]
fn layout_errors() {
    let first = |text: &str| TbFile::parse(text).problems().first().map(|p| (p.row, p.message.clone()));
    assert_eq!(first("h(1)\n@a:\nh(2)\n").unwrap(), (1, "an expression comes before the first header: start a query with @handle:".to_string()));
    assert_eq!(first("@john\nh(1)\n").unwrap(), (1, "a header needs a colon: @john:".to_string()));
    assert_eq!(first("@\nh(1)\n").unwrap(), (1, "a header needs a colon: @:".to_string()));
    assert!(first("@john:\nh(1)\n@john AND h(2)\n").is_none());
    assert_eq!(first("@john:\nh(1)\n@john.color\n").unwrap().1, "a metadata line is @handle.key: value");
    assert_eq!(first("@1a: h(1)\n").unwrap().1, "a name starts with a letter: @1a:");
    assert_eq!(first("@john:\nh(1)\n/* never closed\n").unwrap(), (3, "a /* comment is never closed".to_string()));
    assert!(first("// only a comment\n\n@a:\nh(1)\n").is_none());
    assert!(first("").is_none());
}

#[test]
fn a_bom_and_crlf_are_fine() {
    let file = TbFile::parse("\u{feff}@john:\r\nh(1)\r\n@jane:\r\nh(2)\r\n@jane.color: #fff\r\n");
    assert_eq!(labels(&file), ["john", "jane"]);
    assert_eq!(file.color("jane"), Some((255, 255, 255)));
    assert!(file.problems().is_empty());
}

#[test]
fn lint_reads_each_query_on_its_own() {
    let text = "@good:\nh(1)\n@bad:\nh(1\n@empty:\n// nothing\n@good2:\ndm(1)\n";
    let found = messages(&TbFile::parse(text));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("3: error: bad: "), "{}", found[0]);
    assert_eq!(found[1], "5: error: empty: empty has no expression");
}

#[test]
fn lint_checks_the_metadata() {
    let text = "@john:\nh(1)\n@joh.x-on-tick: ls\n@john.color: nope\n@john.colour: #fff\n@john.x-on-activated: ls\n@john.note: hi\n";
    let found = TbFile::parse(text).lint();
    let lines: Vec<String> = found.iter().map(|f| f.text()).collect();
    assert_eq!(
        lines,
        [
            "3: error: there is no query named joh",
            "4: error: john: color \"nope\" is not #RGB or #RRGGBB",
            "5: warning: john: \"colour\" is not a key tb knows",
        ]
    );
    assert_eq!(found[2].level, Level::Warning);
}

#[test]
fn lint_warns_of_a_comment_after_a_command() {
    let warned = |command: &str| !TbFile::parse(&format!("@a:\nh(1)\n@a.x-on-activated: {command}\n")).lint().is_empty();
    for command in ["backup.sh // nightly", "backup.sh //nightly", "backup.sh /* nightly */"] {
        assert!(warned(command), "{command}");
    }
    for command in ["curl https://example.com//a", "echo 'a // b'", "rm /tmp/x /*", "backup.sh"] {
        assert!(!warned(command), "{command}");
    }
}

#[test]
fn metadata_can_come_before_the_query_it_names() {
    let file = TbFile::parse("@john.color: #123456\n@john:\nh(1)\n");
    assert_eq!(file.color("john"), Some((0x12, 0x34, 0x56)));
    assert!(file.lint().is_empty());
}

fn expanded(text: &str, name: &str) -> Result<String, (String, usize, String)> {
    let file = TbFile::parse(text);
    let index = file.entry(name).unwrap().index;
    file.expand_entry(index).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).map_err(|p| (p.label, p.row, p.message))
}

#[test]
fn headers_may_start_anywhere_after_whitespace() {
    let file = TbFile::parse("@a: dw(mon) @b: @a and h(9)\n  @c:dm(1)\n");
    assert_eq!(labels(&file), ["a", "b", "c"]);
    assert_eq!(file.query("a").unwrap().trim(), "dw(mon)");
    assert_eq!(file.entry("c").unwrap().row, 2);
    assert!(file.problems().is_empty());
    assert_eq!(expanded("@a: dw(mon) @b: @a and h(9)\n", "b").unwrap(), "( dw(mon) ) and h(9)");
}

#[test]
fn references_expand_in_parentheses_forward_and_in_any_case() {
    let text = "@jane: dm(4-24) - @JOHN\n@john: dm(12) OR dm(20)\n@both: @jane AND @john\n";
    assert_eq!(expanded(text, "jane").unwrap(), "dm(4-24) - ( dm(12) OR dm(20) )");
    assert_eq!(expanded(text, "both").unwrap(), "( dm(4-24) - ( dm(12) OR dm(20) ) ) AND ( dm(12) OR dm(20) )");
    assert_eq!(expanded("@a: (@b)\n@b: h(1)\n", "a").unwrap(), "(( h(1) ))");
    // a reference in a comment is not one
    assert_eq!(expanded("@a: h(1) // @nope\n/* @nope */ and h(2)\n", "a").unwrap(), "h(1) and h(2)");
    assert_eq!(expanded("@a: h(1)\n@b: @a // @a\n", "b").unwrap(), "( h(1) )");
}

#[test]
fn a_reference_keeps_the_precedence_it_was_written_with() {
    let file = TbFile::parse("@john: h(9) OR h(10)\n@x: dm(1-20) AND NOT @john\n");
    let schedule = timeblocks_core::Schedule::new(&file.expand_entry(1).unwrap(), "UTC").unwrap();
    // 10:00 on the 10th is in john, so it is off; 11:00 is on
    let at = |h: i64| schedule.is_active(1_767_571_200_000 + 5 * 86_400_000 + h * 3_600_000).unwrap();
    assert!(!at(10) && at(11), "{} {}", at(10), at(11));
}

#[test]
fn expansion_errors_name_the_query_and_the_row() {
    assert_eq!(expanded("@a: h(1)\n@b: h(2)\n  AND @joh\n", "b").unwrap_err(), ("b".to_string(), 3, "@joh is not defined".to_string()));
    // the error is the inner query's, not the one that used it
    assert_eq!(expanded("@a: @b\n@b: @joh\n", "a").unwrap_err(), ("b".to_string(), 2, "@joh is not defined".to_string()));
    assert_eq!(expanded("@a: @\n", "a").unwrap_err().2, "an @ must be followed by a name");
}

#[test]
fn a_cycle_is_named_from_wherever_it_is_found() {
    let text = "@jane: @john\n@john: @jane\n";
    assert_eq!(expanded(text, "jane").unwrap_err(), ("jane".to_string(), 1, "a cycle: jane -> john -> jane".to_string()));
    assert_eq!(expanded(text, "john").unwrap_err(), ("jane".to_string(), 1, "a cycle: jane -> john -> jane".to_string()));
    assert_eq!(expanded("@a: @a\n", "a").unwrap_err().2, "a cycle: a -> a");
    let three = "@a: @b\n@b: @c\n@c: @a\n@d: @b\n";
    assert_eq!(expanded(three, "d").unwrap_err().2, "a cycle: a -> b -> c -> a");
    // lint says it once
    let lint = messages(&TbFile::parse(three));
    assert_eq!(lint, ["1: error: a: a cycle: a -> b -> c -> a"]);
}

#[test]
fn the_expanded_size_has_a_limit() {
    let mut text = String::from("@q0: h(1)\n");
    for i in 1..=20 {
        text.push_str(&format!("@q{i}: @q{} AND @q{}\n", i - 1, i - 1));
    }
    let error = expanded(&text, "q20").unwrap_err();
    assert!(error.2.ends_with("expands to more than 100000 characters"), "{}", error.2);
    assert!(expanded(&text, "q5").is_ok());
}

#[test]
fn lint_reads_each_query_alone_and_each_reference_error_once() {
    let text = "@a: h(1\n@b: @a AND @nope\n@c: @b\n";
    let found = messages(&TbFile::parse(text));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].starts_with("1: error: a: "), "{}", found[0]);
    assert_eq!(found[1], "2: error: b: @nope is not defined");
    assert!(messages(&TbFile::parse("@a: h(1)\n@b: @a AND h(2)\n")).is_empty());
}

#[test]
fn a_line_holding_only_a_name_is_still_the_colon_error() {
    let file = TbFile::parse("@a: h(1)\n@b\n");
    assert_eq!(file.problems()[0].message, "a header needs a colon: @b:");
}

#[test]
fn an_argument_is_read_like_a_file_and_merged_into_one() {
    let mut file = TbFile::parse("@office: dw(mon-fri) AND h(9-17)\n@office.label: Office\n");
    let arg = TbFile::parse_arg("DW(sat) @beep: h(0) AND @office @:dw(sun)\n@beep.color: #fff");
    assert_eq!(labels(&arg), ["DW(sat)", "beep", "dw(sun)"]);
    let range = file.merge(arg).unwrap();
    assert_eq!(range, 1..4);
    assert_eq!(file.color("beep"), Some((255, 255, 255)));
    assert_eq!(file.label("office"), Some("Office"));
    let beep = file.entry("beep").unwrap().index;
    assert_eq!(file.expand_entry(beep).unwrap().split_whitespace().collect::<Vec<_>>().join(" "), "h(0) AND ( dw(mon-fri) AND h(9-17) )");
    assert_eq!(file.merge(TbFile::parse_arg("@beep: h(1)")).unwrap_err(), "beep is defined twice");
}

#[test]
fn expand_text_expands_a_typed_expression() {
    let file = TbFile::parse("@office: dw(mon-fri)\n");
    assert_eq!(file.expand_text("@office AND NOT h(12) // @x").unwrap().trim(), "( dw(mon-fri) ) AND NOT h(12)");
    assert_eq!(file.expand_text("h(1) AND @nobody").unwrap_err().message, "@nobody is not defined");
    assert!(file.check_text("h(1 AND @office").is_some());
    assert!(file.check_text("h(1) AND @office").is_none());
}

#[test]
fn the_primary_is_the_first_query_unless_a_setting_names_one() {
    assert_eq!(TbFile::parse("@a: h(1)\n@b: h(2)\n").primary(), Some(0));
    assert_eq!(TbFile::parse("@: h(1)\n@b: h(2)\n").primary(), Some(0));
    assert_eq!(TbFile::parse("@a: h(1)\n@b: h(2)\n@.primary: @B\n").primary(), Some(1));
    assert_eq!(TbFile::parse("@.primary: @b\n@a: h(1)\n@b: h(2)\n").primary(), Some(1));
    assert_eq!(TbFile::parse("@a: h(1)\n@b: h(2)\n@c: h(3)\n@.primary: @b\n@.primary: @c\n").primary(), Some(2));
    // a bad setting leaves the first query, and lint says why
    assert_eq!(TbFile::parse("@a: h(1)\n@.primary: @nope\n").primary(), Some(0));
    assert_eq!(TbFile::parse("// nothing\n").primary(), None);
    // in a comment it is not read
    assert_eq!(TbFile::parse("@a: h(1)\n@b: h(2)\n/*\n@.primary: @b\n*/\n// @.primary: @b\n").primary(), Some(0));
}

#[test]
fn lint_checks_the_settings_and_an_empty_file() {
    let found = messages(&TbFile::parse("@a: h(1)\n@.primary: @nope\n@.primary: john\n@.nonsense: UTC\n@.primary: @a\n"));
    assert_eq!(
        found,
        [
            "2: error: @nope is not defined",
            "3: error: primary \"john\" is not @handle",
            "4: warning: \"nonsense\" is not a key tb knows",
        ]
    );
    assert_eq!(messages(&TbFile::parse("// nothing\n")), ["1: error: the file has no queries"]);
    assert_eq!(messages(&TbFile::parse("")), ["1: error: the file has no queries"]);
    assert_eq!(TbFile::parse("@a: h(1)\n@.primary\n").problems()[0].message, "a setting line is @.key: value");
}

#[test]
fn settings_are_read_with_the_last_value_and_its_row() {
    let file = TbFile::parse("@a: h(1)\n@.x-width: 40\n@.interval: 2h\n@.x-width: 50\n");
    assert_eq!(file.setting("x-width"), Some(("50", 4)));
    assert_eq!(file.setting("interval"), Some(("2h", 3)));
    assert_eq!(file.setting("primary"), None);
    assert!(file.lint().is_empty());
}

#[test]
fn a_subset_is_a_list_of_handles_that_exist() {
    assert_eq!(TbFile::handles("@a @B, @c_1").unwrap(), ["a", "B", "c_1"]);
    assert_eq!(TbFile::handles("@a@b,@c ,@d").unwrap(), ["a", "b", "c", "d"]);
    assert_eq!(TbFile::handles("@query 2 @a").unwrap(), ["query 2", "a"]);
    assert_eq!(TbFile::handles("@a b").unwrap_err(), "subset \"@a b\" is not a list of @handles");
    assert_eq!(TbFile::handles("a @b").unwrap_err(), "subset \"a @b\" is not a list of @handles");
    assert_eq!(TbFile::handles("@a AND @b").unwrap_err(), "subset \"@a AND @b\" is not a list of @handles");
    assert_eq!(TbFile::handles("  ").unwrap_err(), "subset is empty");
    assert!(TbFile::is_subset("@a") && TbFile::is_subset(" @a@b ") && TbFile::is_subset("@a, @b"));
    assert!(!TbFile::is_subset("@a AND @b") && !TbFile::is_subset("@a: h(1)") && !TbFile::is_subset("h(1)") && !TbFile::is_subset(""));
    let found = messages(&TbFile::parse("@a: h(1)\n@.subset: @a @nope\n@.subset: a\n@.subset:\n"));
    assert_eq!(
        found,
        [
            "2: error: @nope is not defined",
            "3: error: subset \"a\" is not a list of @handles",
            "4: error: subset is empty",
        ]
    );
}
