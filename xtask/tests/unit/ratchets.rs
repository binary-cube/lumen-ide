use super::*;

fn source(path: &str, text: &str) -> Source {
    Source { path: path.into(), text: text.into() }
}

#[test]
fn a_function_past_the_limit_is_counted_once() {
    let body = "    let a = 1;\n".repeat(FUNCTION_LINES + 1);
    let text = format!("fn long() {{\n{body}}}\n\nfn short() {{\n    1;\n}}\n");
    assert_eq!(long_functions(&text), 1);
    let trait_decl = "trait T {\n    fn f(&self);\n}\n";
    assert_eq!(long_functions(trait_decl), 0);
}

#[test]
fn pens_built_again_and_literal_sizes_are_counted() {
    let text = "let Pen { layer, text, icons, ds } = pen.lend();\n\
                f(&mut Pen { layer, text, icons, ds });\n\
                let a = ds.px(8.0) + to_px(3.0) + px(space::SM);\n\
                let f = ds.ui_font(-1.0);\n";
    assert_eq!(pen_destructured(text), 1);
    assert_eq!(literal_sizes(text), 2);
}

#[test]
fn same_type_tuples_are_found_in_signatures_only() {
    let text = "fn a(x: (bool, bool), y: (&str, usize)) {}\nlet t: (bool, bool) = (true, false);\n";
    assert_eq!(same_type_tuples(text), 1);
}

#[test]
fn downcasts_count_only_where_a_view_is_given_data() {
    let one = "fn set_data(&mut self, d: &dyn Any) { d.downcast_ref::<A>(); }\n";
    assert_eq!(data_downcasts(one), 0, "one type read is plain");
    let chain = "fn set_data(&mut self, d: &dyn Any) {\n d.downcast_ref::<A>();\n d.downcast_ref::<B>();\n}\n";
    assert_eq!(data_downcasts(chain), 1);
    assert_eq!(data_downcasts("fn other() { d.downcast_ref::<A>(); }\n"), 0);
}

#[test]
fn which_files_a_rule_reads() {
    assert!(module_crate("modules/vcs/git/src/status.rs"));
    assert!(!module_crate("modules/vcs/git/infra/src/repo.rs"));
    assert!(!module_crate("modules/vcs/git/domain/src/ref.rs"));
    assert!(module_crate_outside_views("modules/vcs/git/src/status.rs"));
    assert!(!module_crate_outside_views("modules/vcs/git/src/views/commit.rs"));
    assert!(domain_source("platform/x/domain/src/a.rs"));
}

#[test]
fn the_list_only_shrinks() {
    let rule = RULES.iter().find(|r| r.name == "pen-destructured").expect("rule");
    let twice = "let Pen { layer, .. } = pen.lend();\nlet Pen { text, .. } = pen.lend();\n";
    let sources = [source("a/src/x.rs", twice)];
    let listed = read_listed("# before\na/src/x.rs 2\n");
    assert!(violations(rule, &sources, &listed).is_empty());
    let more = [source("a/src/x.rs", &twice.repeat(2))];
    assert_eq!(violations(rule, &more, &listed).len(), 1, "grew");
    let less = [source("a/src/x.rs", "let Pen { layer, .. } = pen.lend();\n")];
    assert_eq!(violations(rule, &less, &listed).len(), 1, "the list follows it down");
    let none = [source("a/src/x.rs", "")];
    assert_eq!(violations(rule, &none, &listed).len(), 1, "taken off");
    let new = [source("b/src/y.rs", twice)];
    assert_eq!(violations(rule, &new, &BTreeMap::new()).len(), 1, "a new one");
}

#[test]
fn lowering_never_adds_nor_raises() {
    let rule = RULES.iter().find(|r| r.name == "pen-destructured").expect("rule");
    let one = "let Pen { layer, .. } = pen.lend();\n";
    let sources = [
        source("a/src/x.rs", one),
        source("b/src/y.rs", &one.repeat(3)),
        source("c/src/new.rs", one),
    ];
    let listed = read_listed("a/src/x.rs 2\nb/src/y.rs 1\nd/src/gone.rs 4\n");
    let text = lowered(rule, &sources, &listed);
    let after = read_listed(&text);
    assert_eq!(after.get("a/src/x.rs"), Some(&1), "brought down");
    assert_eq!(after.get("b/src/y.rs"), Some(&1), "never raised");
    assert!(!after.contains_key("c/src/new.rs"), "never added");
    assert!(!after.contains_key("d/src/gone.rs"), "fixed: taken off");
}

#[test]
fn a_struct_past_its_fields_is_counted_by_what_it_has_too_many() {
    let fields: String = (0..STRUCT_FIELDS + 3).map(|i| format!("    f{i}: u8,\n")).collect();
    let text = format!("pub struct Wide {{\n{fields}}}\n\nstruct Narrow {{\n    a: u8,\n}}\n");
    assert_eq!(wide_structs(&text), 3);
}

#[test]
fn braces_in_a_text_or_a_character_open_no_block() {
    assert_eq!(braces("if a { b('{', \"}\") }"), (1, 1));
    assert_eq!(braces("raw.find(['{', ';'])"), (0, 0));
}

#[test]
fn only_results_failing_with_a_text_are_counted() {
    assert_eq!(string_errors("fn a() -> Result<(), String> {}\n"), 1);
    assert_eq!(string_errors("fn b() -> Result<HashMap<String, String>, Failure> {}\n"), 0);
    assert_eq!(string_errors("pub env: HashMap<String, String>,\n"), 0);
    assert_eq!(string_errors("fn c() -> Option<Reply<Result<Vec<u8>, String>>> {}\n"), 1);
}
