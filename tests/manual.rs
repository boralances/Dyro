use dyro::{compile_source_to_ir, View};

#[test]
fn manual_code_blocks_compile_and_project() {
    for doc in [
        include_str!("../README.md"),
        include_str!("../docs/getting-started.md"),
        include_str!("../docs/language.md"),
        include_str!("../docs/cli.md"),
    ] {
        for block in doc.split("```").skip(1).step_by(2) {
            let (lang, source) = block.split_once('\n').unwrap();
            let (view, opposite) = match lang.trim() {
                "dyh" => (View::Human, View::Ai),
                "dya" => (View::Ai, View::Human),
                _ => continue,
            };
            let ir = compile_source_to_ir(source, view, None)
                .unwrap_or_else(|err| panic!("{source}\n{err:?}"));
            let other = dyro::convert_source(source, view, None).unwrap();
            assert_eq!(
                ir,
                compile_source_to_ir(&other, opposite, None).unwrap(),
                "{source}"
            );
        }
    }
}

#[test]
fn readme_examples_represent_one_program() {
    let doc = include_str!("../README.md").replace("\r\n", "\n");
    let extract = |fence: &str| {
        doc.split_once(fence)
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0
    };
    assert_eq!(
        compile_source_to_ir(extract("```dyh\n"), View::Human, None).unwrap(),
        compile_source_to_ir(extract("```dya\n"), View::Ai, None).unwrap()
    );
}
