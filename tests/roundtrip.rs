use dyro::frontend::dya::emit_dya;
use dyro::frontend::dyh::emit_dyh;
use dyro::{compile_source_to_ir, View};

fn assert_lossless_roundtrip_from_dyh(src: &str) {
    let ir1 = compile_source_to_ir(src, View::Human, Some("test.dyh"))
        .expect("initial .dyh should compile to IR");

    let dya1 = emit_dya(&ir1);
    let ir2 = compile_source_to_ir(&dya1, View::Ai, Some("test.dya"))
        .unwrap_or_else(|e| panic!("emitted .dya failed to compile:\n{}\nerrors: {:?}", dya1, e));
    assert_eq!(ir1, ir2, "IR mismatch after dyh -> dya");

    let dyh2 = emit_dyh(&ir2);
    let ir3 = compile_source_to_ir(&dyh2, View::Human, Some("test2.dyh"))
        .unwrap_or_else(|e| panic!("emitted .dyh failed to compile:\n{}\nerrors: {:?}", dyh2, e));
    assert_eq!(ir2, ir3, "IR mismatch after dya -> dyh");

    // Formatting idempotency
    let dya2 = emit_dya(&ir3);
    assert_eq!(dya1, dya2, ".dya formatting is not idempotent");
    let dyh3 = emit_dyh(&ir3);
    assert_eq!(dyh2, dyh3, ".dyh formatting is not idempotent");
}

#[test]
fn roundtrip_sum_even() {
    let dyh = include_str!("../examples/sum_even.dyh");
    let dya = include_str!("../examples/sum_even.dya");

    assert_lossless_roundtrip_from_dyh(dyh);

    let ir_dyh = compile_source_to_ir(dyh, View::Human, Some("sum_even.dyh")).unwrap();
    let ir_dya = compile_source_to_ir(dya, View::Ai, Some("sum_even.dya")).unwrap();
    assert_eq!(ir_dyh, ir_dya, "examples/sum_even.dyh and .dya must produce identical Core IR");
}

#[test]
fn roundtrip_structs_and_lists() {
    let dyh = include_str!("../examples/structs_and_lists.dyh");
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_recursion_and_booleans() {
    let dyh = r#"fn fib(n: int) -> int:
    if n <= 1:
        return n
    return fib(n - 1) + fib(n - 2)

fn is_valid(x: int) -> bool:
    return x > 0 and x < 100 or x == 200
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_option_result_enum_match() {
    let dyh = r#"enum Shape:
    Point
    Circle(int)
    Rect(int, int)

fn safe_div(a: int, b: int) -> Result[int, str]:
    if b == 0:
        return Err("zero")
    return Ok(a / b)

fn describe(s: Shape) -> int:
    match s:
        Shape::Point:
            return 0
        Shape::Circle(r):
            return r * r
        Shape::Rect(w, h):
            return w * h

fn main():
    x: Option[int] = None
    match x:
        Some(v):
            print(v)
        None:
            print(0)
    r = safe_div(10, 2)
    match r:
        Ok(val):
            print(val)
        Err(e):
            print(e)
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_std_fs_and_env() {
    let dyh = include_str!("../examples/file_cli.dyh");
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_extern_crate_and_extern_fn() {
    let dyh = r#"extern crate serde_json = "1"
extern crate reqwest = "0.12" features ["blocking"]

extern fn serde_json::to_string(val: str) -> Result[str, str]
extern fn reqwest::blocking::get(url: str) -> Result[str, str] !io

fn main():
    res = serde_json::to_string("hello")
    match res:
        Ok(s):
            print(s)
        Err(e):
            print(e)
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_counter_todo_view_state_style() {
    let dyh = include_str!("../examples/counter_todo.dyh");
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_coin_collector_game() {
    let dyh = include_str!("../examples/coin_collector.dyh");
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_extern_c_ffi() {
    let dyh = r#"extern "C" fn fabs(x: float) -> float
extern "C" from "SDL2" fn SDL_Init(flags: int) -> int !io

fn main():
    print(fabs(-42.5))
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_map_generics_closures_and_methods() {
    let dyh = r#"import std::math
import std::time

struct Box<T>:
    value: T

fn first<T>(items: list[T]) -> Option[T]:
    if items.len() == 0:
        return None
    return Some(items[0])

fn main():
    scores = {"alice": 10, "bob": 20}
    scores.insert("carol", 30)
    empty_m: Map[str, int] = {}
    b = Box { value: 42 }
    f = first([1, 2, 3])
    nums = [1, 2, 3, 4, 5]
    doubled = nums.filter(|x| x > 2).map(|x| x * 2)
    has_big = doubled.any(|x| x >= 10)
    all_pos = doubled.all(|x| x > 0)
    s = "  hello,world  "
    parts = s.trim().split(",")
    joined = parts.join("-")
    r = std::math::sqrt(16.0)
    t = std::time::now_ms()
    print(scores.len())
    print(empty_m.len())
    print(b.value)
    print(f)
    print(has_big)
    print(all_pos)
    print(joined)
    print(r)
    print(t)
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_std_web_and_on_submit() {
    let dyh = r#"import std::web

state draft = ""

fn handle_submit():
    std::web::log(draft)
    draft = ""

view app():
    form(on_submit=handle_submit):
        button(type="submit"):
            text("Go")
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn roundtrip_assert_and_assert_eq() {
    let dyh = r#"fn add(a: int, b: int) -> int:
    return a + b

fn test_add():
    assert(add(2, 3) == 5)
    assert_eq(add(10, 20), 30)
"#;
    assert_lossless_roundtrip_from_dyh(dyh);
}

#[test]
fn stress_ai_projections() {
    for src in [
        include_str!("../stress-v08/repro/index.dya"),
        include_str!("../stress-v08/repro/capture.dya"),
        include_str!("../stress-v08/repro/empty.dya"),
        include_str!("../stress-v08/repro/mode.dya"),
        include_str!("../stress-v08/repro/nested.dya"),
        include_str!("../stress-v08/logs.dya"),
        include_str!("../stress-v08/pipeline.dya"),
        include_str!("../stress-v08/ledger.dya"),
        include_str!("../stress-v08/catch.dya"),
        "fn main() -> void !pure {}",
        "fn main() -> void !pure { let r: Option<Result<int, str>> = Some(own Ok<int, str>(own 7)); }",
        "fn main() -> void !pure { while (false) {} }",
        "fn main() -> void !pure { for (x: own int in [1]) {} }",
        "fn main() -> void !pure { match (own Some(own 1)) { Some(x: own int) => {} None => {} } }",
        "enum E { P(int, int), } fn main() -> void !pure {
            match (own E::P(own 1, own 2)) { E::P(x: own int, y: ref int) => {} }
        }",
        "fn keep<T>(x: own T) -> T !pure { return x; }
         fn main() -> void !pure {
           let r: Option<Result<int, str>> = keep<Option<Result<int, str>>>(own Some(own Err<int, str>(own \"bad\")));
         }",
    ] {
        let original = compile_source_to_ir(src, View::Ai, None).unwrap();
        let human = emit_dyh(&original);
        let projected = compile_source_to_ir(&human, View::Human, None)
            .unwrap_or_else(|e| panic!("{human}\n{e:?}"));
        assert_eq!(original, projected, "{human}");
        assert_lossless_roundtrip_from_dyh(&human);
    }
}
