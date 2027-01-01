use dyro::backend::{emit_wasm_rust, unreal};
use dyro::loader::load_program_from_file;
use dyro::{compile_source_to_ir, convert_source, View};
use std::path::Path;

#[test]
fn both_views_keep_all_media_signatures() {
    let mut human =
        String::from("import std::three\nimport std::audio\nimport std::web\n\nfn effect():\n");
    for op in dyro::media::bindings() {
        let args = op
            .params
            .iter()
            .map(|(_, _, ty)| match ty {
                dyro::ir::Type::Str => "\"x\"",
                dyro::ir::Type::Int => "100",
                dyro::ir::Type::Float => "0.5",
                dyro::ir::Type::Bool => "true",
                _ => unreachable!(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        human.push_str(&format!("    {}({})\n", op.path(), args));
    }
    let ai = convert_source(&human, View::Human, None).unwrap();
    assert!(ai.contains("!dom"));
    assert!(ai.contains("ref \"x\""));
    assert!(ai.contains("own 0.5"));
    let back = convert_source(&ai, View::Ai, None).unwrap();
    assert_eq!(
        compile_source_to_ir(&human, View::Human, None).unwrap(),
        compile_source_to_ir(&ai, View::Ai, None).unwrap()
    );
    assert_eq!(ai, convert_source(&back, View::Human, None).unwrap());
    assert_eq!(human, back);
}

#[test]
fn media_rejects_wrong_modes_types_effects_and_imports() {
    for (src, code) in [
        ("fn f() -> void !dom { std::three::clear(); }", "E0111"),
        (
            "use std::audio; fn f() -> void !pure { std::audio::stop(); }",
            "E0106",
        ),
        (
            "use std::three; fn f() -> void !dom { std::three::remove(own \"x\"); }",
            "E0105",
        ),
        (
            "use std::audio; fn f() -> void !dom { std::audio::volume(own true); }",
            "E0101",
        ),
        (
            "use std::audio; fn f() -> void !dom { std::audio::mute(true); }",
            "E0107",
        ),
    ] {
        let err = compile_source_to_ir(src, View::Ai, None).unwrap_err();
        assert!(err.iter().any(|e| e.code == code), "{src}: {err:?}");
    }
}

#[test]
fn media_and_unreal_outputs_are_target_specific() {
    let web = load_program_from_file(Path::new("examples/projects/orbit/src/main.dyh")).unwrap();
    let ai = load_program_from_file(Path::new("examples/projects/orbit/views/main.dya")).unwrap();
    assert_eq!(web.entry, ai.entry);
    assert_eq!(emit_wasm_rust(&web), emit_wasm_rust(&ai));
    assert!(emit_wasm_rust(&web).contains("dyro_audio_tone("));
    assert!(dyro::backend::emit_rust_program(&web).contains("--target wasm"));
    assert!(unreal::generate(&web).is_err());
    let other = load_program_from_file(Path::new("examples/counter_todo.dyh")).unwrap();
    assert!(!emit_wasm_rust(&other).contains("dyroMedia"));
}

#[test]
fn unreal_exports_are_identical_and_reject_complex_types() {
    let mut p = load_program_from_file(Path::new("examples/unreal/gameplay.dyh")).unwrap();
    let ai = load_program_from_file(Path::new("examples/unreal/gameplay.dya")).unwrap();
    let (rust, h, cpp) = unreal::generate(&p).unwrap();
    assert!(rust.contains("dyro_export_damage_after_armor"));
    assert!(h.contains("static bool Dyro_can_dash(double In_stamina, bool In_grounded)"));
    assert!(cpp.contains("dyro_export_blend_speed"));
    assert_eq!((rust, h, cpp), unreal::generate(&ai).unwrap());
    p.entry = compile_source_to_ir(
        "fn bad(m: Map[str, int]) -> int:\n    return m.len()\n",
        View::Human,
        None,
    )
    .unwrap();
    assert!(unreal::generate(&p).is_err());
}

#[test]
fn nova_compiles_shaders_and_returns_typed_media_values_in_both_views() {
    let root = Path::new("examples/projects/nova");
    let p = load_program_from_file(&root.join("src/main.dyh")).unwrap();
    let ai = load_program_from_file(&root.join("views/main.dya")).unwrap();
    assert_eq!(p.entry, ai.entry);
    let code = dyro::backend::wasm::checked_source(&p).unwrap();
    assert_eq!(code, dyro::backend::wasm::checked_source(&ai).unwrap());
    assert!(code.contains("float dy0 = "));
    assert!(code.contains("dyro_three_trajectory(&String::from"));
    assert!(code.contains("fn dyro_web_pointer_x() -> f64;"));
    assert!(code.contains("fn dyro_audio_ready(id: &str) -> bool;"));
    assert!(code.contains("fn dyro_three_particles(id: &str, count: i64, seed: i64"));
    assert!(unreal::generate(&p).is_err());
}
#[test]
fn invalid_shader_names_signatures_and_bodies_fail_closed() {
    let mut p = load_program_from_file(Path::new("examples/projects/nova/src/main.dyh")).unwrap();
    for (code,name) in [
        ("fn shader_a(x: float) -> float:\n    return x","\"shader_a\""),
        ("fn shader_a(x: float) -> float:\n    return x","\"shader_missing\""),
        ("fn shader_a(x: float) -> float:\n    return x","name"),
        ("fn shader_a(x: float, y: float, t: float, a: float) -> float:\n    if x > y:\n        return t\n    return a","\"shader_a\"")
    ] {
        let source=format!("import std::three\n\n{code}\n\nfn draw(name: str):\n    std::three::shade(\"id\", {name}, \"black\", \"white\")\n");
        p.entry=compile_source_to_ir(&source,View::Human,None).unwrap();
        assert_eq!(dyro::backend::wasm::checked_source(&p).unwrap_err().code,"WEB007");
    }
}

#[test]
fn tide_roundtrips_and_lowers_four_channel_shaders() {
    let root = Path::new("examples/projects/tide");
    let p = load_program_from_file(&root.join("src/main.dyh")).unwrap();
    let ai = load_program_from_file(&root.join("views/main.dya")).unwrap();
    let text = std::fs::read_to_string(root.join("views/main.dya")).unwrap();
    let human = convert_source(&text, View::Ai, None).unwrap();
    let canonical = convert_source(&human, View::Human, None).unwrap();
    assert_eq!(canonical, text.replace("\r\n", "\n"));
    assert_eq!(p.entry, ai.entry);
    let source = dyro::backend::wasm::checked_source(&p).unwrap();
    assert_eq!(source, dyro::backend::wasm::checked_source(&ai).unwrap());
    for snippet in [
        "return vec4(",
        "prior.x",
        "prior.w",
        "dyro_three_simulate(&",
        "dyro_three_bake(&",
    ] {
        assert!(source.contains(snippet), "missing {snippet}");
    }
    assert!(unreal::generate(&p).is_err());
    assert!(dyro::backend::emit_rust_program(&p).contains("compile_error!"));
}

#[test]
fn shader_arity_and_vector_width_are_checked_before_build() {
    let mut p = load_program_from_file(Path::new("examples/projects/tide/src/main.dyh")).unwrap();
    for (ret, call) in [
        ("[x,y,z]", "bake(\"t\", \"shader_a\", 32, 32, 0.0, 0.0)"),
        ("[x,y,z,w]", "simulate(\"p\", \"shader_a\")"),
        ("[x,y,z,w]", "paint(\"p\", \"shader_a\", \"t\")"),
        (
            "[x,y,z,w]",
            "shade(\"p\", \"shader_a\", \"black\", \"white\")",
        ),
    ] {
        let src=format!("import std::three\n\nfn shader_a(x: float, y: float, z: float, w: float) -> list[float]:\n    return {ret}\n\nfn draw():\n    std::three::{call}\n");
        p.entry = compile_source_to_ir(&src, View::Human, None).unwrap();
        assert_eq!(
            dyro::backend::wasm::checked_source(&p).unwrap_err().code,
            "WEB007"
        );
    }
}
