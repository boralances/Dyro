use dyro::frontend::{dya::emit_dya, dyh::emit_dyh};
use dyro::{compile_source_to_ir, View};

fn roundtrip(src: &str) {
    let first = compile_source_to_ir(src, View::Ai, None).unwrap();
    let human = emit_dyh(&first);
    let second = compile_source_to_ir(&human, View::Human, None)
        .unwrap_or_else(|errors| panic!("{human}\n{errors:?}"));
    assert_eq!(first, second, "{human}");
    let ai = emit_dya(&second);
    let third = compile_source_to_ir(&ai, View::Ai, None).unwrap();
    assert_eq!(second, third);
    assert_eq!(ai, emit_dya(&third));
    assert_eq!(human, emit_dyh(&third));
}

#[test]
fn result_types_survive_nonempty_lists() {
    roundtrip("fn main() -> void !pure { let x: list<Result<int, str>> = [Ok<int, str>(own 2)]; }");
}

#[test]
fn map_values_retain_absent_payload_types() {
    roundtrip(
        r#"fn main() -> void !pure {
        let x: Map<str, Option<int>> = Map<str, Option<int>>{"x": None<int>};
    }"#,
    );
}

#[test]
fn nested_empty_lists_retain_element_type() {
    roundtrip("fn main() -> void !pure { let x: list<list<int>> = [[], [2]]; }");
}

#[test]
fn operator_grouping_survives_both_views() {
    for op in ["+", "-", "*", "/", "%"] {
        for inner in ["+", "-", "*", "/", "%"] {
            roundtrip(&format!(
                "fn main() -> void !pure {{ let x: int = (17 {op} (9 {inner} 2)); }}"
            ));
        }
    }
}

#[test]
fn formatting_preserves_unicode_and_escaped_literals() {
    roundtrip(r#"fn main() -> void !io { print(ref "İstanbul • 雪\n\"Dyro\""); }"#);
}

#[test]
fn strict_ai_rejects_missing_argument_mode() {
    let errors =
        compile_source_to_ir("fn main() -> void !io { print(1); }", View::Ai, None).unwrap_err();
    assert!(errors.iter().any(|e| e.code == "E0107"), "{errors:?}");
}

#[test]
fn malformed_edits_do_not_crash_frontends() {
    for (view, src) in [
        (View::Ai, include_str!("../examples/sum_even.dya")),
        (View::Human, include_str!("../examples/sum_even.dyh")),
    ] {
        for (pos, _) in src.char_indices() {
            let _ = compile_source_to_ir(&src[..pos], view, None);
        }
    }
}
