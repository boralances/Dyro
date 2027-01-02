//! Shared ABI for browser-only calls. Each endpoint is a synchronous !dom call with a typed result.
use crate::ir::{PassMode, Type};

pub struct Binding {
    pub module: &'static str,
    pub name: &'static str,
    pub result: Type,
    pub params: Vec<(&'static str, PassMode, Type)>,
}

impl Binding {
    fn returning(mut self, result: Type) -> Self {
        self.result = result;
        self
    }

    pub fn path(&self) -> String {
        format!("std::{}::{}", self.module, self.name)
    }

    pub fn symbol(&self) -> String {
        format!("dyro_{}_{}", self.module, self.name)
    }
}

pub fn bindings() -> &'static [Binding] {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Vec<Binding>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let text = |n| (n, PassMode::Ref, Type::Str);
        let num = |n| (n, PassMode::Own, Type::Float);
        let flag = |n| (n, PassMode::Own, Type::Bool);
        let three = |name, params| Binding {
            module: "three",
            name,
            params,
            result: Type::Void,
        };
        let audio = |name, params| Binding {
            module: "audio",
            name,
            params,
            result: Type::Void,
        };
        let web = |name, params| Binding {
            module: "web",
            name,
            params,
            result: Type::Void,
        };
        let int = |n| (n, PassMode::Own, Type::Int);
        vec![
            three(
                "water",
                vec![text("id"), num("height"), num("extent"), text("color")],
            ),
            three(
                "bloom",
                vec![num("strength"), num("threshold"), num("radius")],
            ),
            three("texture", vec![text("id"), text("image")]),
            three("texture_ready", vec![text("id")]).returning(Type::Bool),
            three(
                "bake",
                vec![
                    text("id"),
                    text("shader"),
                    int("width"),
                    int("height"),
                    num("time"),
                    num("amount"),
                ],
            ),
            three("paint", vec![text("id"), text("shader"), text("texture")]),
            three("tile", vec![text("id"), num("u"), num("v")]),
            three("drop_texture", vec![text("id")]),
            three("simulation_supported", vec![]).returning(Type::Bool),
            three("simulate", vec![text("id"), text("shader")]),
            three("step", vec![text("id"), num("dt"), num("amount")]),
            three("reset", vec![text("id")]),
            three(
                "trajectory",
                vec![text("id"), text("x"), text("y"), text("z")],
            ),
            three(
                "shade",
                vec![text("id"), text("shader"), text("low"), text("high")],
            ),
            three("sample", vec![text("id"), num("seconds"), num("amount")]),
            three(
                "particles",
                vec![
                    text("id"),
                    int("count"),
                    int("seed"),
                    text("color"),
                    num("size"),
                ],
            ),
            three("lens", vec![num("fov"), num("roll")]),
            three("look_at", vec![num("x"), num("y"), num("z")]),
            three(
                "material",
                vec![text("id"), num("metalness"), num("roughness"), num("glow")],
            ),
            three("available", vec![]).returning(Type::Bool),
            web("pointer_x", vec![]).returning(Type::Float),
            web("pointer_y", vec![]).returning(Type::Float),
            web("key_down", vec![text("code")]).returning(Type::Bool),
            web("reduced_motion", vec![]).returning(Type::Bool),
            web("fullscreen", vec![flag("enter")]),
            web("title", vec![text("value")]),
            web("local_get", vec![text("key")]).returning(Type::Str),
            web("local_set", vec![text("key"), text("val")]),
            web("local_remove", vec![text("key")]),
            web("pathname", vec![]).returning(Type::Str),
            web("hash", vec![]).returning(Type::Str),
            web("query_param", vec![text("key")]).returning(Type::Str),
            web("push_state", vec![text("path")]),
            web("copy_text", vec![text("val")]),
            web("focus", vec![text("id")]),
            web("scroll_to", vec![num("x"), num("y")]),
            web("js_call", vec![text("fn_name"), text("arg_json")]).returning(Type::Str),
            web("sse_poll", vec![text("url")]).returning(Type::Str),
            audio("unlock", vec![]),
            audio("clock", vec![]).returning(Type::Float),
            audio("bus", vec![text("id"), num("gain")]),
            audio("level", vec![text("id")]).returning(Type::Float),
            audio("load", vec![text("id"), text("base64")]),
            audio("ready", vec![text("id")]).returning(Type::Bool),
            audio(
                "play",
                vec![
                    text("id"),
                    text("bus"),
                    num("when"),
                    num("offset"),
                    num("gain"),
                    num("pan"),
                    flag("repeat"),
                ],
            ),
            audio("cancel", vec![text("id")]),
            audio("release", vec![text("id")]),
            audio("speak", vec![text("words"), num("rate")]),
            three(
                "mesh",
                vec![text("id"), text("shape"), text("color"), num("size")],
            ),
            three("scale", vec![text("id"), num("x"), num("y"), num("z")]),
            three("position", vec![text("id"), num("x"), num("y"), num("z")]),
            three("rotation", vec![text("id"), num("x"), num("y"), num("z")]),
            three("spin", vec![text("id"), num("x"), num("y"), num("z")]),
            three("camera", vec![num("x"), num("y"), num("z")]),
            three("wireframe", vec![text("id"), flag("enabled")]),
            three("pause", vec![flag("paused")]),
            three("remove", vec![text("id")]),
            three("clear", vec![]),
            audio(
                "tone",
                vec![num("hz"), num("seconds"), num("gain"), num("pan")],
            ),
            audio("volume", vec![num("gain")]),
            audio("mute", vec![flag("muted")]),
            audio("stop", vec![]),
        ]
    })
}

pub fn capabilities(success: bool, probed: bool) -> String {
    use std::process::Command;
    let probe = if !probed {
        "null"
    } else if success {
        "true"
    } else {
        "false"
    };
    let installed = |tool: &str| {
        Command::new(tool)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let wasm = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|s| s == "wasm32-unknown-unknown")
        });
    let names = bindings()
        .iter()
        .map(|b| format!("{:?}", b.path()))
        .collect::<Vec<_>>()
        .join(",");
    // All names, modes and types here are compiler-defined identifiers.
    let signatures = bindings()
        .iter()
        .map(|b| {
            let args = b
                .params
                .iter()
                .map(|(name, mode, ty)| {
                    format!(r#"[{:?},{:?},{:?}]"#, name, mode.as_str(), ty.format_dya())
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(r#"[{:?},[{}],{:?}]"#, b.path(), args, b.result.format_dya())
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{"version":"{}","browser_abi":2,"targets":["native","wasm","html","static","unreal"],"media":[{}],"media_signatures":[{}],"cargo":{},"wasm_bindgen":{},"wasm_target":{},"html_build":{},"browser_device":null}}"#,
        env!("CARGO_PKG_VERSION"),
        names,
        signatures,
        installed("cargo"),
        installed("wasm-bindgen"),
        wasm,
        probe
    )
}
