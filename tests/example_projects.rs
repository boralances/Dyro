use dyro::frontend::{dya::emit_dya, dyh::emit_dyh};
use dyro::{compile_source_to_ir, View};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn project(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/projects")
        .join(name)
}

#[test]
fn wasm_nested_elements_and_state_methods() {
    use dyro::backend::emit_wasm_rust;
    use dyro::loader::load_program_from_file;
    let cards = load_program_from_file(&project("cards").join("src/main.dyh")).unwrap();
    let html = emit_wasm_rust(&cards);
    assert!(!html.contains("__el.append_child(&__el)"));
    assert!(html.contains("__parent.append_child(&__el)"));
    let web = load_program_from_file(Path::new("stress-v08/probes/web-methods.dya")).unwrap();
    let code = emit_wasm_rust(&web);
    assert!(code.contains("borrow_mut().items.push("));
    assert!(code.contains(".len() as i64"));
}

#[test]
fn project_views_match_and_are_canonical() {
    for name in ["stock", "stack", "weather", "cards", "gates"] {
        let root = project(name);
        let read = |file| {
            fs::read_to_string(root.join(file))
                .unwrap()
                .replace("\r\n", "\n")
        };
        let human = read("src/main.dyh");
        let ai = read("views/main.dya");
        let a = compile_source_to_ir(&human, View::Human, None).unwrap();
        let b = compile_source_to_ir(&ai, View::Ai, None).unwrap();
        assert_eq!(a, b, "{name}");
        assert_eq!(emit_dyh(&b), human, "{name}");
        assert_eq!(emit_dya(&a), ai, "{name}");
        let checked = Command::new(env!("CARGO_BIN_EXE_dyro"))
            .current_dir(root)
            .args(["check", "--json"])
            .output()
            .unwrap();
        assert!(checked.status.success(), "{name}: {checked:?}");
    }
}

struct Binary(PathBuf);
impl Drop for Binary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl Binary {
    fn build(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "dyro-example-{name}-{}{}",
            std::process::id(),
            std::env::consts::EXE_SUFFIX
        ));
        let build = Command::new(env!("CARGO_BIN_EXE_dyro"))
            .current_dir(project(name))
            .args(["build", "-o"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        Self(path)
    }
    fn expect(&self, input: Option<&str>, expected: &str) {
        let out = Command::new(&self.0).args(input).output().unwrap();
        assert!(out.status.success(), "{input:?}: {out:?}");
        assert_eq!(
            std::str::from_utf8(&out.stdout)
                .unwrap()
                .replace("\r\n", "\n"),
            format!("{expected}\n"),
            "{input:?}"
        );
        assert!(out.stderr.is_empty(), "{input:?}: {out:?}");
    }
}

#[test]
fn inventory_preserves_first_seen_order_and_prevents_overflow() {
    let exe = Binary::build("stock");
    exe.expect(None, "bolt\n2\ncap\n3\nseal\n7\nRejected changes\n1");
    for (input, expected) in [
        (
            "  BOX   3,box -3,bag -1,BOX 2",
            "box\n2\nRejected changes\n1",
        ),
        ("a nope,b,+,", "Rejected changes\n4"),
        (
            "x 9223372036854775807,x 1,x -9223372036854775808",
            "x\n9223372036854775807\nRejected changes\n2",
        ),
        ("z 1, A 0,z 4", "z\n5\na\n0\nRejected changes\n0"),
    ] {
        exe.expect(Some(input), expected);
    }
}

#[test]
fn calculator_handles_bad_tokens_and_signed_boundaries() {
    let exe = Binary::build("stack");
    exe.expect(None, "32");
    for (input, expected) in [
        ("", "Expected one result"),
        ("2 3", "Expected one result"),
        ("2 +", "Missing operand"),
        ("8 0 /", "Division by zero"),
        ("bad", "Invalid token"),
        (" -7  3 / ", "-2"),
        ("10 3 -", "7"),
        ("1000000000 1000000000 *", "1000000000000000000"),
        (
            "-9223372036854775808 -1 /",
            "Operand outside supported range",
        ),
        ("9223372036854775807 1 +", "Operand outside supported range"),
        ("1000000000 2 * 2 *", "Operand outside supported range"),
    ] {
        exe.expect(Some(input), expected);
    }
}

#[test]
fn readings_match_a_sorted_reference() {
    let exe = Binary::build("weather");
    exe.expect(
        None,
        "Lower median (C)\n7\nFreezing readings\n0\nRejected readings\n1",
    );
    exe.expect(
        Some("bad,61,-91,"),
        "No usable readings\nRejected readings\n4",
    );
    for size in 1..=16 {
        let mut xs: Vec<i32> = (0..size)
            .map(|i| ((i * 47 + size * 3) % 151) - 90)
            .collect();
        let input = xs.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
        xs.sort_unstable();
        let median = xs[(xs.len() - 1) / 2];
        let cold = xs.iter().filter(|&&n| n <= 0).count();
        exe.expect(
            Some(&input),
            &format!("Lower median (C)\n{median}\nFreezing readings\n{cold}\nRejected readings\n0"),
        );
    }
}
