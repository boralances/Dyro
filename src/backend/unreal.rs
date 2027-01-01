//! Dyro UE5 v2 Backend: Rich Blueprint/C++ FFI (FString, FVector, USTRUCT, UENUM, TArray),
//! auto-generated replicated UDyroComponent, std::ue host vtable, shadow-copy Hot-Reload, and PDB debugging.

use crate::ir::{Effect, EnumDecl, PassMode, StructDecl, Type};
use crate::loader::Program;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

pub const DYRO_UE_HOST_RUNTIME: &str = r#"
mod __dyro_ue {
    use std::sync::atomic::{AtomicPtr, Ordering};

    #[repr(C)]
    pub struct DyroHostVTable {
        pub ctx: *mut core::ffi::c_void,
        pub log: Option<extern "C" fn(*mut core::ffi::c_void, *const u8, usize)>,
        pub hud_text: Option<extern "C" fn(*mut core::ffi::c_void, *const u8, usize, f64)>,
        pub get_location: Option<extern "C" fn(*mut core::ffi::c_void, *mut f64, *mut f64, *mut f64)>,
        pub set_location: Option<extern "C" fn(*mut core::ffi::c_void, f64, f64, f64)>,
        pub add_offset: Option<extern "C" fn(*mut core::ffi::c_void, f64, f64, f64)>,
        pub get_rotation: Option<extern "C" fn(*mut core::ffi::c_void, *mut f64, *mut f64, *mut f64)>,
        pub set_rotation: Option<extern "C" fn(*mut core::ffi::c_void, f64, f64, f64)>,
        pub spawn_actor: Option<extern "C" fn(*mut core::ffi::c_void, *const u8, usize, f64, f64, f64) -> bool>,
        pub destroy_owner: Option<extern "C" fn(*mut core::ffi::c_void)>,
        pub line_trace: Option<extern "C" fn(*mut core::ffi::c_void, f64, f64, f64, f64, f64, f64) -> bool>,
        pub apply_damage: Option<extern "C" fn(*mut core::ffi::c_void, f64)>,
        pub is_server: Option<extern "C" fn(*mut core::ffi::c_void) -> bool>,
    }

    static HOST: AtomicPtr<DyroHostVTable> = AtomicPtr::new(core::ptr::null_mut());

    #[no_mangle]
    pub extern "C" fn dyro_ue_set_host(vtable: *const DyroHostVTable) {
        HOST.store(vtable as *mut DyroHostVTable, Ordering::SeqCst);
    }

    fn with_host<T>(default: T, f: impl FnOnce(&DyroHostVTable) -> T) -> T {
        let p = HOST.load(Ordering::SeqCst);
        if p.is_null() { default } else { unsafe { f(&*p) } }
    }

    pub fn log(msg: &str) {
        with_host((), |h| { if let Some(f) = h.log { f(h.ctx, msg.as_ptr(), msg.len()); } });
    }
    pub fn hud_text(msg: &str, seconds: f64) {
        with_host((), |h| { if let Some(f) = h.hud_text { f(h.ctx, msg.as_ptr(), msg.len(), seconds); } });
    }
    fn loc() -> (f64, f64, f64) {
        with_host((0.0, 0.0, 0.0), |h| {
            let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
            if let Some(f) = h.get_location { f(h.ctx, &mut x, &mut y, &mut z); }
            (x, y, z)
        })
    }
    pub fn get_location_x() -> f64 { loc().0 }
    pub fn get_location_y() -> f64 { loc().1 }
    pub fn get_location_z() -> f64 { loc().2 }
    pub fn set_location(x: f64, y: f64, z: f64) {
        with_host((), |h| { if let Some(f) = h.set_location { f(h.ctx, x, y, z); } });
    }
    pub fn add_offset(dx: f64, dy: f64, dz: f64) {
        with_host((), |h| { if let Some(f) = h.add_offset { f(h.ctx, dx, dy, dz); } });
    }
    fn rot() -> (f64, f64, f64) {
        with_host((0.0, 0.0, 0.0), |h| {
            let (mut p, mut y, mut r) = (0.0, 0.0, 0.0);
            if let Some(f) = h.get_rotation { f(h.ctx, &mut p, &mut y, &mut r); }
            (p, y, r)
        })
    }
    pub fn get_rotation_pitch() -> f64 { rot().0 }
    pub fn get_rotation_yaw() -> f64 { rot().1 }
    pub fn get_rotation_roll() -> f64 { rot().2 }
    pub fn set_rotation(pitch: f64, yaw: f64, roll: f64) {
        with_host((), |h| { if let Some(f) = h.set_rotation { f(h.ctx, pitch, yaw, roll); } });
    }
    pub fn spawn_actor(class_path: &str, x: f64, y: f64, z: f64) -> bool {
        with_host(false, |h| h.spawn_actor.map(|f| f(h.ctx, class_path.as_ptr(), class_path.len(), x, y, z)).unwrap_or(false))
    }
    pub fn destroy_owner() {
        with_host((), |h| { if let Some(f) = h.destroy_owner { f(h.ctx); } });
    }
    pub fn line_trace(x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> bool {
        with_host(false, |h| h.line_trace.map(|f| f(h.ctx, x1, y1, z1, x2, y2, z2)).unwrap_or(false))
    }
    pub fn apply_damage(amount: f64) {
        with_host((), |h| { if let Some(f) = h.apply_damage { f(h.ctx, amount); } });
    }
    pub fn is_server() -> bool {
        with_host(true, |h| h.is_server.map(|f| f(h.ctx)).unwrap_or(true))
    }
}
"#;

const DYRO_BRIDGE_MODULE_H: &str = r#"#pragma once

#include "CoreMinimal.h"
#include "Modules/ModuleInterface.h"

class IConsoleObject;

class DYROBRIDGE_API FDyroBridgeModule : public IModuleInterface
{
    void* Library = nullptr;
    FString SourceDllPath;
    FString LiveDllPath;
    FDateTime LastTimestamp;
    int32 Generation = 0;
    IConsoleObject* ReloadCmd = nullptr;

    bool LoadShadowCopy();

public:
    virtual void StartupModule() override;
    virtual void ShutdownModule() override;

    static bool Reload();
    static void CheckAutoReload();
    static void* Resolve(const TCHAR* Symbol);
    static void FreeStr(char* Ptr, uint64 Len);
    static void FreeVec(void* Ptr, uint64 Len, uint64 ElemSize);
};
"#;

const DYRO_FFI_ALLOC_HELPERS: &str = r#"
#[no_mangle]
pub extern "C" fn dyro_free_str(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        unsafe { let _ = Vec::from_raw_parts(ptr, len, len); }
    }
}

#[no_mangle]
pub extern "C" fn dyro_free_vec(ptr: *mut u8, len: usize, elem_size: usize) {
    if !ptr.is_null() && elem_size > 0 {
        let bytes = len * elem_size;
        unsafe { let _ = Vec::from_raw_parts(ptr, bytes, bytes); }
    }
}
"#;

pub struct UnrealOutput {
    pub rust: String,
    pub header: String,
    pub cpp: String,
    pub comp_header: Option<String>,
    pub comp_cpp: Option<String>,
    pub actor_header: Option<String>,
    pub actor_cpp: Option<String>,
    pub gas_header: Option<String>,
    pub gas_cpp: Option<String>,
    pub widget_header: Option<String>,
    pub widget_cpp: Option<String>,
}

fn is_vec3(s: &StructDecl) -> bool {
    s.name == "Vec3"
        && s.type_params.is_empty()
        && s.fields.len() == 3
        && s.fields[0].name == "x"
        && s.fields[0].ty == Type::Float
        && s.fields[1].name == "y"
        && s.fields[1].ty == Type::Float
        && s.fields[2].name == "z"
        && s.fields[2].ty == Type::Float
}

fn is_unit_enum(e: &EnumDecl) -> bool {
    e.variants.iter().all(|v| v.fields.is_empty())
}

#[derive(Clone, PartialEq, Eq)]
enum FfiKind {
    Int,
    Float,
    Bool,
    Void,
    Str,
    Vec3,
    Struct(String),
    Enum(String),
    List(Box<FfiKind>),
}

fn classify(
    t: &Type,
    structs: &HashMap<String, &StructDecl>,
    enums: &HashMap<String, &EnumDecl>,
) -> Result<FfiKind, String> {
    match t {
        Type::Int => Ok(FfiKind::Int),
        Type::Float => Ok(FfiKind::Float),
        Type::Bool => Ok(FfiKind::Bool),
        Type::Void => Ok(FfiKind::Void),
        Type::Str => Ok(FfiKind::Str),
        Type::Struct(name) => {
            let s = structs
                .get(name)
                .ok_or_else(|| format!("unknown struct {name}"))?;
            if is_vec3(s) {
                Ok(FfiKind::Vec3)
            } else {
                for f in &s.fields {
                    let fk = classify(&f.ty, structs, enums)?;
                    if !matches!(fk, FfiKind::Int | FfiKind::Float | FfiKind::Bool | FfiKind::Vec3) {
                        return Err(format!(
                            "struct {name} field `{}` has unsupported UE FFI type {:?}",
                            f.name, f.ty
                        ));
                    }
                }
                Ok(FfiKind::Struct(name.clone()))
            }
        }
        Type::Enum(name) => {
            let e = enums
                .get(name)
                .ok_or_else(|| format!("unknown enum {name}"))?;
            if is_unit_enum(e) {
                Ok(FfiKind::Enum(name.clone()))
            } else {
                Err(format!("enum {name} with payloads is unsupported in UE Blueprints"))
            }
        }
        Type::List(inner) => {
            let ik = classify(inner, structs, enums)?;
            if matches!(ik, FfiKind::Int | FfiKind::Float | FfiKind::Bool | FfiKind::Vec3) {
                Ok(FfiKind::List(Box::new(ik)))
            } else {
                Err(format!("unsupported Blueprint list element type {:?}", inner))
            }
        }
        _ => Err(format!(
            "unsupported Blueprint type {t:?}; use int, float, bool, str, Vec3, struct, enum, or list"
        )),
    }
}

fn ue_type(k: &FfiKind) -> String {
    match k {
        FfiKind::Int => "int64".into(),
        FfiKind::Float => "double".into(),
        FfiKind::Bool => "bool".into(),
        FfiKind::Void => "void".into(),
        FfiKind::Str => "FString".into(),
        FfiKind::Vec3 => "FVector".into(),
        FfiKind::Struct(n) => format!("FDyro_{n}"),
        FfiKind::Enum(n) => format!("EDyro_{n}"),
        FfiKind::List(inner) => format!("TArray<{}>", ue_type(inner)),
    }
}

fn rust_ffi_type(k: &FfiKind) -> String {
    match k {
        FfiKind::Int => "i64".into(),
        FfiKind::Float => "f64".into(),
        FfiKind::Bool => "bool".into(),
        FfiKind::Vec3 => "DyroFfiVec3".into(),
        FfiKind::Struct(n) => format!("DyroFfi_{n}"),
        FfiKind::Enum(_) => "u8".into(),
        _ => unreachable!(),
    }
}

fn c_ffi_type(k: &FfiKind) -> String {
    match k {
        FfiKind::Int => "int64".into(),
        FfiKind::Float => "double".into(),
        FfiKind::Bool => "bool".into(),
        FfiKind::Vec3 => "FDyroFfiVec3".into(),
        FfiKind::Struct(n) => format!("FDyro_{n}"),
        FfiKind::Enum(_) => "uint8".into(),
        _ => unreachable!(),
    }
}

pub fn generate(program: &Program) -> Result<(String, String, String), String> {
    let out = generate_v2(program)?;
    Ok((out.rust, out.header, out.cpp))
}

pub fn generate_v2(program: &Program) -> Result<UnrealOutput, String> {
    let m = &program.entry;
    if m.uses_browser_media()
        || !program.all_extern_crates().is_empty()
        || !m.extern_fns.is_empty()
        || !m.extern_c_fns.is_empty()
        || !m.views.is_empty()
        || program.uses_game()
    {
        return Err(
            "Unreal requires a self-contained logic module without browser/game/crate dependencies"
                .into(),
        );
    }

    let mut structs = HashMap::new();
    for s in &m.structs {
        structs.insert(s.name.clone(), s);
    }
    let mut enums = HashMap::new();
    for e in &m.enums {
        enums.insert(e.name.clone(), e);
    }

    let mut rust = super::emit_rust_program(program);
    rust.push_str(DYRO_FFI_ALLOC_HELPERS);
    rust.push_str(
        "#[repr(C)]\n#[derive(Clone, Copy)]\npub struct DyroFfiVec3 { pub x: f64, pub y: f64, pub z: f64 }\n",
    );

    let mut header = String::from(include_str!("../../unreal/Header.in"));
    let mut cpp = String::from(include_str!("../../unreal/Module.in"));
    cpp.push_str("\nstruct FDyroFfiVec3 { double x; double y; double z; };\n");

    // Emit UENUMs and USTRUCTs
    for e in &m.enums {
        if !is_unit_enum(e) {
            continue;
        }
        header.push_str(&format!(
            "\nUENUM(BlueprintType)\nenum class EDyro_{} : uint8\n{{\n",
            e.name
        ));
        for (idx, v) in e.variants.iter().enumerate() {
            header.push_str(&format!("    {} = {},\n", v.name, idx));
        }
        header.push_str("};\n");
        // Rust conversion helpers
        rust.push_str(&format!(
            "fn __dyro_enum_to_u8_{}(v: {}) -> u8 {{\n    match v {{\n",
            e.name, e.name
        ));
        for (idx, v) in e.variants.iter().enumerate() {
            rust.push_str(&format!("        {}::{} => {},\n", e.name, v.name, idx));
        }
        rust.push_str("    }\n}\n");
        rust.push_str(&format!(
            "fn __dyro_u8_to_enum_{}(v: u8) -> {} {{\n    match v {{\n",
            e.name, e.name
        ));
        for (idx, v) in e.variants.iter().enumerate() {
            rust.push_str(&format!("        {} => {}::{},\n", idx, e.name, v.name));
        }
        rust.push_str(&format!(
            "        _ => {}::{},\n    }}\n}}\n",
            e.name, e.variants[0].name
        ));
    }

    for s in &m.structs {
        if is_vec3(s) {
            rust.push_str("impl From<Vec3> for DyroFfiVec3 { fn from(v: Vec3) -> Self { Self { x: v.x, y: v.y, z: v.z } } }\n");
            rust.push_str("impl From<DyroFfiVec3> for Vec3 { fn from(v: DyroFfiVec3) -> Self { Self { x: v.x, y: v.y, z: v.z } } }\n");
            continue;
        }
        if !s.type_params.is_empty() {
            continue;
        }
        let mut ok_fields = Vec::new();
        let mut supported = true;
        for f in &s.fields {
            match classify(&f.ty, &structs, &enums) {
                Ok(k) if matches!(k, FfiKind::Int | FfiKind::Float | FfiKind::Bool | FfiKind::Vec3) => {
                    ok_fields.push((f, k));
                }
                _ => {
                    supported = false;
                    break;
                }
            }
        }
        if !supported {
            continue;
        }
        header.push_str(&format!(
            "\nUSTRUCT(BlueprintType)\nstruct DYROBRIDGE_API FDyro_{}\n{{\n    GENERATED_BODY()\n",
            s.name
        ));
        rust.push_str(&format!("#[repr(C)]\n#[derive(Clone, Copy)]\npub struct DyroFfi_{} {{\n", s.name));
        for (f, k) in &ok_fields {
            header.push_str(&format!(
                "    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category=\"Dyro\")\n    {} {} = {{}};\n",
                ue_type(k),
                f.name
            ));
            rust.push_str(&format!("    pub {}: {},\n", f.name, rust_ffi_type(k)));
        }
        header.push_str("};\n");
        rust.push_str("}\n");
        // Conversions
        rust.push_str(&format!(
            "impl From<{}> for DyroFfi_{} {{ fn from(v: {}) -> Self {{ Self {{ ",
            s.name, s.name, s.name
        ));
        for (f, k) in &ok_fields {
            if *k == FfiKind::Vec3 {
                rust.push_str(&format!("{}: v.{}.into(), ", f.name, f.name));
            } else {
                rust.push_str(&format!("{}: v.{}, ", f.name, f.name));
            }
        }
        rust.push_str("} } }\n");
        rust.push_str(&format!(
            "impl From<DyroFfi_{}> for {} {{ fn from(v: DyroFfi_{}) -> Self {{ Self {{ ",
            s.name, s.name, s.name
        ));
        for (f, k) in &ok_fields {
            if *k == FfiKind::Vec3 {
                rust.push_str(&format!("{}: v.{}.into(), ", f.name, f.name));
            } else {
                rust.push_str(&format!("{}: v.{}, ", f.name, f.name));
            }
        }
        rust.push_str("} } }\n");
    }

    header.push_str(
        "\nUCLASS()\nclass DYROBRIDGE_API UDyroLibrary : public UBlueprintFunctionLibrary\n{\n    GENERATED_BODY()\npublic:\n    UFUNCTION(BlueprintCallable, Category=\"Dyro\")\n    static bool Dyro_Reload();\n",
    );

    let has_component = true;

    let mut names = HashSet::new();
    for f in &m.functions {
        let name = &f.name;
        if name == "main"
            || name.starts_with("test_")
            || matches!(name.as_str(), "on_begin_play" | "on_tick" | "on_end_play")
        {
            continue;
        }
        if f.is_async || !f.type_params.is_empty() {
            return Err(format!("{name}: expected a non-generic synchronous function"));
        }
        if !has_component && f.effect != Effect::Pure {
            return Err(format!("{name}: expected a !pure function"));
        }
        if !name.is_ascii() || !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("{name}: use unique ASCII names (case insensitive)"));
        }

        let ret_k = classify(&f.ret_type, &structs, &enums)?;
        let mut r_args = Vec::new();
        let mut r_prep = Vec::new();
        let mut r_calls = Vec::new();
        let mut h_pins = Vec::new();
        let mut c_types = Vec::new();
        let mut c_prep = Vec::new();
        let mut c_vals = Vec::new();
        let mut used = HashSet::new();

        for (i, p) in f.params.iter().enumerate() {
            if p.mode == PassMode::MutRef
                || !p.name.is_ascii()
                || !used.insert(p.name.to_ascii_lowercase())
            {
                return Err(format!(
                    "{name}: expected distinct ASCII input names and own/ref modes"
                ));
            }
            let pk = classify(&p.ty, &structs, &enums)?;
            let is_ref = p.mode == PassMode::Ref;
            match &pk {
                FfiKind::Int | FfiKind::Float | FfiKind::Bool => {
                    let rt = rust_ffi_type(&pk);
                    let ct = c_ffi_type(&pk);
                    r_args.push(format!("v{i}: {rt}"));
                    r_calls.push(format!("{}v{i}", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("{ct} In_{}", p.name));
                    c_types.push(ct);
                    c_vals.push(format!("In_{}", p.name));
                }
                FfiKind::Str => {
                    r_args.push(format!("v{i}_ptr: *const u8, v{i}_len: usize"));
                    r_prep.push(format!(
                        "let v{i} = if v{i}_ptr.is_null() {{ String::new() }} else {{ String::from_utf8_lossy(unsafe {{ core::slice::from_raw_parts(v{i}_ptr, v{i}_len) }}).into_owned() }};"
                    ));
                    r_calls.push(format!("{}v{i}", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("const FString& In_{}", p.name));
                    c_types.push("const char*".into());
                    c_types.push("uint64".into());
                    c_prep.push(format!("FTCHARToUTF8 Utf8_{i}(*In_{});", p.name));
                    c_vals.push(format!("Utf8_{i}.Get()"));
                    c_vals.push(format!("static_cast<uint64>(Utf8_{i}.Length())"));
                }
                FfiKind::Vec3 => {
                    r_args.push(format!("v{i}: DyroFfiVec3"));
                    r_prep.push(format!("let v{i}_val: Vec3 = v{i}.into();"));
                    r_calls.push(format!("{}v{i}_val", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("FVector In_{}", p.name));
                    c_types.push("FDyroFfiVec3".into());
                    c_prep.push(format!(
                        "FDyroFfiVec3 Arg_{i}{{ In_{}.X, In_{}.Y, In_{}.Z }};",
                        p.name, p.name, p.name
                    ));
                    c_vals.push(format!("Arg_{i}"));
                }
                FfiKind::Struct(sn) => {
                    r_args.push(format!("v{i}: DyroFfi_{sn}"));
                    r_prep.push(format!("let v{i}_val: {sn} = v{i}.into();"));
                    r_calls.push(format!("{}v{i}_val", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("FDyro_{sn} In_{}", p.name));
                    c_types.push(format!("FDyro_{sn}"));
                    c_vals.push(format!("In_{}", p.name));
                }
                FfiKind::Enum(en) => {
                    r_args.push(format!("v{i}: u8"));
                    r_prep.push(format!("let v{i}_val = __dyro_u8_to_enum_{en}(v{i});"));
                    r_calls.push(format!("{}v{i}_val", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("EDyro_{en} In_{}", p.name));
                    c_types.push("uint8".into());
                    c_vals.push(format!("static_cast<uint8>(In_{})", p.name));
                }
                FfiKind::List(inner) => {
                    let ert = rust_ffi_type(inner);
                    let ect = c_ffi_type(inner);
                    r_args.push(format!("v{i}_ptr: *const {ert}, v{i}_len: usize"));
                    if **inner == FfiKind::Vec3 {
                        r_prep.push(format!(
                            "let v{i}: Vec<Vec3> = if v{i}_ptr.is_null() {{ Vec::new() }} else {{ unsafe {{ core::slice::from_raw_parts(v{i}_ptr, v{i}_len) }}.iter().copied().map(Vec3::from).collect() }};"
                        ));
                    } else {
                        r_prep.push(format!(
                            "let v{i} = if v{i}_ptr.is_null() {{ Vec::new() }} else {{ unsafe {{ core::slice::from_raw_parts(v{i}_ptr, v{i}_len) }}.to_vec() }};"
                        ));
                    }
                    r_calls.push(format!("{}v{i}", if is_ref { "&" } else { "" }));
                    h_pins.push(format!("const TArray<{}>& In_{}", ue_type(inner), p.name));
                    c_types.push(format!("const {ect}*"));
                    c_types.push("uint64".into());
                    if **inner == FfiKind::Vec3 {
                        c_prep.push(format!(
                            "TArray<FDyroFfiVec3> Arr_{i}; Arr_{i}.Reserve(In_{}.Num()); for (const FVector& V : In_{}) Arr_{i}.Add({{V.X, V.Y, V.Z}});",
                            p.name, p.name
                        ));
                        c_vals.push(format!("Arr_{i}.GetData()"));
                        c_vals.push(format!("static_cast<uint64>(Arr_{i}.Num())"));
                    } else {
                        c_vals.push(format!("In_{}.GetData()", p.name));
                        c_vals.push(format!("static_cast<uint64>(In_{}.Num())", p.name));
                    }
                }
                FfiKind::Void => return Err(format!("{name}: void parameter unsupported")),
            }
        }

        let ufn_macro = if f.effect == Effect::Pure && ret_k != FfiKind::Void {
            "UFUNCTION(BlueprintPure, Category=\"Dyro\")"
        } else {
            "UFUNCTION(BlueprintCallable, Category=\"Dyro\")"
        };
        let ret_ue = ue_type(&ret_k);
        let h_pins_s = h_pins.join(", ");
        header.push_str(&format!("\n    {ufn_macro}\n    static {ret_ue} Dyro_{name}({h_pins_s});\n"));

        // Output parameter & return marshaling
        let (r_out_store, c_ret_decl, c_ret_post) = match &ret_k {
            FfiKind::Void => (
                String::new(),
                String::new(),
                String::new(),
            ),
            FfiKind::Int | FfiKind::Float | FfiKind::Bool => {
                let rt = rust_ffi_type(&ret_k);
                let ct = c_ffi_type(&ret_k);
                r_args.push(format!("out: &mut {rt}"));
                c_types.push(format!("{ct}*"));
                c_vals.push("&Result".into());
                ("*out = v;".into(), format!("{ret_ue} Result{{}};"), "return Result;".into())
            }
            FfiKind::Vec3 => {
                r_args.push("out: &mut DyroFfiVec3".into());
                c_types.push("FDyroFfiVec3*".into());
                c_vals.push("&RawOut".into());
                (
                    "*out = v.into();".into(),
                    "FDyroFfiVec3 RawOut{}; FVector Result = FVector::ZeroVector;".into(),
                    "Result = FVector(RawOut.x, RawOut.y, RawOut.z); return Result;".into(),
                )
            }
            FfiKind::Struct(sn) => {
                r_args.push(format!("out: &mut DyroFfi_{sn}"));
                c_types.push(format!("FDyro_{sn}*"));
                c_vals.push("&Result".into());
                ("*out = v.into();".into(), format!("FDyro_{sn} Result{{}};"), "return Result;".into())
            }
            FfiKind::Enum(en) => {
                r_args.push("out: &mut u8".into());
                c_types.push("uint8*".into());
                c_vals.push("&RawOut".into());
                (
                    format!("*out = __dyro_enum_to_u8_{en}(v);"),
                    format!("uint8 RawOut = 0; EDyro_{en} Result = static_cast<EDyro_{en}>(0);"),
                    format!("Result = static_cast<EDyro_{en}>(RawOut); return Result;"),
                )
            }
            FfiKind::Str => {
                r_args.push("out_ptr: &mut *mut u8, out_len: &mut usize".into());
                c_types.push("char**".into());
                c_types.push("uint64*".into());
                c_vals.push("&RawPtr".into());
                c_vals.push("&RawLen".into());
                (
                    "let mut b = v.into_bytes().into_boxed_slice(); *out_len = b.len(); *out_ptr = b.as_mut_ptr(); core::mem::forget(b);".into(),
                    "char* RawPtr = nullptr; uint64 RawLen = 0; FString Result;".into(),
                    "if (RawPtr && RawLen > 0) { Result = FString(static_cast<int32>(RawLen), UTF8_TO_TCHAR(RawPtr)); FDyroBridgeModule::FreeStr(RawPtr, RawLen); } return Result;".into(),
                )
            }
            FfiKind::List(inner) => {
                let ert = rust_ffi_type(inner);
                let ect = c_ffi_type(inner);
                r_args.push(format!("out_ptr: &mut *mut {ert}, out_len: &mut usize"));
                c_types.push(format!("{ect}**"));
                c_types.push("uint64*".into());
                c_vals.push("&RawPtr".into());
                c_vals.push("&RawLen".into());
                let r_conv = if **inner == FfiKind::Vec3 {
                    "let mut b = v.into_iter().map(DyroFfiVec3::from).collect::<Vec<_>>().into_boxed_slice();"
                } else {
                    "let mut b = v.into_boxed_slice();"
                };
                let c_copy = if **inner == FfiKind::Vec3 {
                    "for (uint64 k = 0; k < RawLen; ++k) Result.Add(FVector(RawPtr[k].x, RawPtr[k].y, RawPtr[k].z));"
                } else {
                    "Result.Append(RawPtr, static_cast<int32>(RawLen));"
                };
                (
                    format!("{r_conv} *out_len = b.len(); *out_ptr = b.as_mut_ptr(); core::mem::forget(b);"),
                    format!("{ect}* RawPtr = nullptr; uint64 RawLen = 0; {ret_ue} Result;"),
                    format!("if (RawPtr && RawLen > 0) {{ {c_copy} FDyroBridgeModule::FreeVec(RawPtr, RawLen, sizeof({ect})); }} return Result;"),
                )
            }
        };

        let r_args_s = r_args.join(", ");
        let r_prep_s = r_prep.join("\n        ");
        let r_calls_s = r_calls.join(", ");
        rust.push_str(&format!(
            r#"
#[no_mangle]
pub extern "C" fn dyro_export_{name}({r_args_s}) -> bool {{
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {{
        {r_prep_s}
        {name}({r_calls_s})
    }})) {{
        Ok(v) => {{ {r_out_store} true }}
        Err(_) => false
    }}
}}
"#
        ));

        let c_types_s = c_types.join(", ");
        let c_prep_s = c_prep.join("\n    ");
        let c_vals_s = c_vals.join(", ");
        cpp.push_str(&format!(
            r#"
{ret_ue} UDyroLibrary::Dyro_{name}({h_pins_s})
{{
    using Fn = bool (*)({c_types_s});
    const auto Function = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT("dyro_export_{name}")));
    {c_ret_decl}
    {c_prep_s}
    if (!Function || !Function({c_vals_s}))
    {{
        UE_LOG(LogTemp, Error, TEXT("Dyro: {name} failed. Check DyroLogic.dll and function inputs."));
    }}
    {c_ret_post}
}}
"#
        ));
    }

    if names.is_empty() && !has_component {
        return Err("No Blueprint functions or UE component hooks to export".into());
    }
    header.push_str("};\n");

    let (comp_header, comp_cpp, actor_header, actor_cpp, gas_header, gas_cpp, widget_header, widget_cpp) = if has_component {
        let (ch, cc, r_comp) = generate_component(program, &structs, &enums);
        rust.push_str(&r_comp);
        let (ah, ac) = generate_character_actor();
        let (gh, gc) = generate_gas(program);
        let (wh, wc) = generate_umg_widget();
        (Some(ch), Some(cc), Some(ah), Some(ac), Some(gh), Some(gc), Some(wh), Some(wc))
    } else {
        (None, None, None, None, None, None, None, None)
    };

    Ok(UnrealOutput {
        rust,
        header,
        cpp,
        comp_header,
        comp_cpp,
        actor_header,
        actor_cpp,
        gas_header,
        gas_cpp,
        widget_header,
        widget_cpp,
    })
}

fn generate_component(
    program: &Program,
    structs: &HashMap<String, &StructDecl>,
    enums: &HashMap<String, &EnumDecl>,
) -> (String, String, String) {
    let m = &program.entry;
    let has_bp = m.functions.iter().any(|f| f.name == "on_begin_play");
    let has_ep = m.functions.iter().any(|f| f.name == "on_end_play");

    let mut r_extra = String::new();
    if has_bp {
        r_extra.push_str("#[no_mangle]\npub extern \"C\" fn dyro_lifecycle_begin_play() -> bool { std::panic::catch_unwind(|| on_begin_play()).is_ok() }\n");
    }
    if let Some(tick_fn) = m.functions.iter().find(|f| f.name == "on_tick") {
        let dt_arg = if tick_fn.params.first().is_some_and(|p| p.mode == PassMode::Ref) {
            "&dt"
        } else {
            "dt"
        };
        r_extra.push_str(&format!(
            "#[no_mangle]\npub extern \"C\" fn dyro_lifecycle_tick(dt: f64) -> bool {{ std::panic::catch_unwind(|| on_tick({dt_arg})).is_ok() }}\n"
        ));
    }
    if has_ep {
        r_extra.push_str("#[no_mangle]\npub extern \"C\" fn dyro_lifecycle_end_play() -> bool { std::panic::catch_unwind(|| on_end_play()).is_ok() }\n");
    }

    let mut props_h = String::new();
    let mut repl_cpp = String::new();
    let mut push_cpp = String::new();
    let mut pull_cpp = String::new();
    for st in &m.states {
        if let Ok(k) = classify(&st.ty, structs, enums) {
            if matches!(k, FfiKind::Int | FfiKind::Float | FfiKind::Bool | FfiKind::Str | FfiKind::Vec3) {
                let sn = &st.name;
                props_h.push_str(&format!(
                    "    UPROPERTY(EditAnywhere, BlueprintReadWrite, Replicated, Category=\"Dyro\")\n    {} {} = {{}};\n",
                    ue_type(&k),
                    sn
                ));
                repl_cpp.push_str(&format!("    DOREPLIFETIME(UDyroComponent, {});\n", sn));
                match k {
                    FfiKind::Int | FfiKind::Float | FfiKind::Bool => {
                        let rt = rust_ffi_type(&k);
                        let ct = c_ffi_type(&k);
                        r_extra.push_str(&format!(
                            "#[no_mangle]\npub extern \"C\" fn dyro_state_get_{sn}(out: &mut {rt}) -> bool {{ *out = __dyro_state().lock().unwrap().{sn}; true }}\n\
                             #[no_mangle]\npub extern \"C\" fn dyro_state_set_{sn}(val: {rt}) -> bool {{ __dyro_state().lock().unwrap().{sn} = val; true }}\n"
                        ));
                        push_cpp.push_str(&format!(
                            "    {{ using Fn = bool (*)({ct}); if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_set_{sn}\")))) F({sn}); }}\n"
                        ));
                        pull_cpp.push_str(&format!(
                            "    {{ using Fn = bool (*)({ct}*); if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_get_{sn}\")))) F(&{sn}); }}\n"
                        ));
                    }
                    FfiKind::Str => {
                        r_extra.push_str(&format!(
                            "#[no_mangle]\npub extern \"C\" fn dyro_state_get_{sn}(out_ptr: &mut *mut u8, out_len: &mut usize) -> bool {{ let mut b = __dyro_state().lock().unwrap().{sn}.clone().into_bytes().into_boxed_slice(); *out_len = b.len(); *out_ptr = b.as_mut_ptr(); core::mem::forget(b); true }}\n\
                             #[no_mangle]\npub extern \"C\" fn dyro_state_set_{sn}(ptr: *const u8, len: usize) -> bool {{ let s = if ptr.is_null() {{ String::new() }} else {{ String::from_utf8_lossy(unsafe {{ core::slice::from_raw_parts(ptr, len) }}).into_owned() }}; __dyro_state().lock().unwrap().{sn} = s; true }}\n"
                        ));
                        push_cpp.push_str(&format!(
                            "    {{ using Fn = bool (*)(const char*, uint64); if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_set_{sn}\")))) {{ FTCHARToUTF8 U(*{sn}); F(U.Get(), static_cast<uint64>(U.Length())); }} }}\n"
                        ));
                        pull_cpp.push_str(&format!(
                            "    {{ using Fn = bool (*)(char**, uint64*); if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_get_{sn}\")))) {{ char* P = nullptr; uint64 L = 0; if (F(&P, &L) && P && L > 0) {{ {sn} = FString(static_cast<int32>(L), UTF8_TO_TCHAR(P)); FDyroBridgeModule::FreeStr(P, L); }} }} }}\n"
                        ));
                    }
                    FfiKind::Vec3 => {
                        r_extra.push_str(&format!(
                            "#[no_mangle]\npub extern \"C\" fn dyro_state_get_{sn}(out: &mut DyroFfiVec3) -> bool {{ *out = __dyro_state().lock().unwrap().{sn}.clone().into(); true }}\n\
                             #[no_mangle]\npub extern \"C\" fn dyro_state_set_{sn}(val: DyroFfiVec3) -> bool {{ __dyro_state().lock().unwrap().{sn} = val.into(); true }}\n"
                        ));
                        push_cpp.push_str(&format!(
                            "    {{ struct FV3 {{ double x; double y; double z; }}; using Fn = bool (*)(FV3); if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_set_{sn}\")))) F({{ {sn}.X, {sn}.Y, {sn}.Z }}); }}\n"
                        ));
                        pull_cpp.push_str(&format!(
                            "    {{ struct FV3 {{ double x; double y; double z; }}; using Fn = bool (*)(FV3*); FV3 Out{{}}; if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT(\"dyro_state_get_{sn}\")))) if (F(&Out)) {{ {sn} = FVector(Out.x, Out.y, Out.z); }} }}\n"
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    let comp_h = format!(
        r#"#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "DyroLibrary.h"
#include "DyroComponent.generated.h"

UCLASS(ClassGroup=(Dyro), meta=(BlueprintSpawnableComponent))
class DYROBRIDGE_API UDyroComponent : public UActorComponent
{{
    GENERATED_BODY()
public:
    UDyroComponent();

{props_h}
    UFUNCTION(BlueprintCallable, Category="Dyro")
    void PushStateToDll();

    UFUNCTION(BlueprintCallable, Category="Dyro")
    void PullStateFromDll();

    void BindHostForCurrentCall();

    virtual void GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps) const override;

protected:
    virtual void BeginPlay() override;
    virtual void TickComponent(float DeltaTime, ELevelTick TickType, FActorComponentTickFunction* ThisTickFunction) override;
    virtual void EndPlay(const EEndPlayReason::Type EndPlayReason) override;
}};
"#
    );

    let comp_cpp = format!(
        r#"#include "DyroComponent.h"
#include "DyroBridgeModule.h"
#include "Net/UnrealNetwork.h"
#include "Engine/World.h"
#include "Engine/Engine.h"
#include "GameFramework/Actor.h"
#include "Kismet/GameplayStatics.h"

struct FDyroHostVTable
{{
    void* Ctx;
    void (*Log)(void*, const char*, uint64);
    void (*HudText)(void*, const char*, uint64, double);
    void (*GetLocation)(void*, double*, double*, double*);
    void (*SetLocation)(void*, double, double, double);
    void (*AddOffset)(void*, double, double, double);
    void (*GetRotation)(void*, double*, double*, double*);
    void (*SetRotation)(void*, double, double, double);
    bool (*SpawnActor)(void*, const char*, uint64, double, double, double);
    void (*DestroyOwner)(void*);
    bool (*LineTrace)(void*, double, double, double, double, double, double);
    void (*ApplyDamage)(void*, double);
    bool (*IsServer)(void*);
}};

static FDyroHostVTable GActiveDyroHost;

static void DyroHost_Log(void*, const char* Ptr, uint64 Len)
{{
    if (Ptr && Len > 0) UE_LOG(LogTemp, Display, TEXT("Dyro: %s"), *FString(static_cast<int32>(Len), UTF8_TO_TCHAR(Ptr)));
}}
static void DyroHost_Hud(void*, const char* Ptr, uint64 Len, double Sec)
{{
    if (GEngine && Ptr && Len > 0) GEngine->AddOnScreenDebugMessage(-1, static_cast<float>(Sec), FColor::Cyan, FString(static_cast<int32>(Len), UTF8_TO_TCHAR(Ptr)));
}}
static void DyroHost_GetLoc(void* Ctx, double* X, double* Y, double* Z)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) {{ const FVector L = Comp->GetOwner()->GetActorLocation(); *X = L.X; *Y = L.Y; *Z = L.Z; }}
}}
static void DyroHost_SetLoc(void* Ctx, double X, double Y, double Z)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) Comp->GetOwner()->SetActorLocation(FVector(X, Y, Z));
}}
static void DyroHost_AddOff(void* Ctx, double DX, double DY, double DZ)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) Comp->GetOwner()->AddActorWorldOffset(FVector(DX, DY, DZ));
}}
static void DyroHost_GetRot(void* Ctx, double* P, double* Y, double* R)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) {{ const FRotator Rot = Comp->GetOwner()->GetActorRotation(); *P = Rot.Pitch; *Y = Rot.Yaw; *R = Rot.Roll; }}
}}
static void DyroHost_SetRot(void* Ctx, double P, double Y, double R)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) Comp->GetOwner()->SetActorRotation(FRotator(P, Y, R));
}}
static bool DyroHost_Spawn(void* Ctx, const char* Ptr, uint64 Len, double X, double Y, double Z)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (!Comp || !Comp->GetWorld() || !Ptr || Len == 0) return false;
    UClass* Cls = StaticLoadClass(AActor::StaticClass(), nullptr, *FString(static_cast<int32>(Len), UTF8_TO_TCHAR(Ptr)));
    return Cls && Comp->GetWorld()->SpawnActor<AActor>(Cls, FVector(X, Y, Z), FRotator::ZeroRotator) != nullptr;
}}
static void DyroHost_Destroy(void* Ctx)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) Comp->GetOwner()->Destroy();
}}
static bool DyroHost_Trace(void* Ctx, double X1, double Y1, double Z1, double X2, double Y2, double Z2)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (!Comp || !Comp->GetWorld()) return false;
    FHitResult Hit;
    return Comp->GetWorld()->LineTraceSingleByChannel(Hit, FVector(X1, Y1, Z1), FVector(X2, Y2, Z2), ECC_Visibility);
}}
static void DyroHost_Damage(void* Ctx, double Amount)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    if (Comp && Comp->GetOwner()) UGameplayStatics::ApplyDamage(Comp->GetOwner(), static_cast<float>(Amount), nullptr, Comp->GetOwner(), nullptr);
}}
static bool DyroHost_IsServer(void* Ctx)
{{
    UDyroComponent* Comp = static_cast<UDyroComponent*>(Ctx);
    return Comp && Comp->GetOwner() && Comp->GetOwner()->HasAuthority();
}}

void UDyroComponent::BindHostForCurrentCall()
{{
    GActiveDyroHost = {{ this, DyroHost_Log, DyroHost_Hud, DyroHost_GetLoc, DyroHost_SetLoc, DyroHost_AddOff, DyroHost_GetRot, DyroHost_SetRot, DyroHost_Spawn, DyroHost_Destroy, DyroHost_Trace, DyroHost_Damage, DyroHost_IsServer }};
    using SetFn = void (*)(const FDyroHostVTable*);
    if (auto F = reinterpret_cast<SetFn>(FDyroBridgeModule::Resolve(TEXT("dyro_ue_set_host")))) F(&GActiveDyroHost);
}}

void UDyroComponent::PushStateToDll()
{{
{push_cpp}}}

void UDyroComponent::PullStateFromDll()
{{
{pull_cpp}}}

UDyroComponent::UDyroComponent()
{{
    PrimaryComponentTick.bCanEverTick = true;
    SetIsReplicatedByDefault(true);
}}

void UDyroComponent::GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps) const
{{
    Super::GetLifetimeReplicatedProps(OutLifetimeProps);
{repl_cpp}}}

void UDyroComponent::BeginPlay()
{{
    Super::BeginPlay();
    BindHostForCurrentCall();
    PushStateToDll();
    using Fn = bool (*)();
    if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT("dyro_lifecycle_begin_play")))) F();
    PullStateFromDll();
}}

void UDyroComponent::TickComponent(float DeltaTime, ELevelTick TickType, FActorComponentTickFunction* ThisTickFunction)
{{
    Super::TickComponent(DeltaTime, TickType, ThisTickFunction);
    FDyroBridgeModule::CheckAutoReload();
    BindHostForCurrentCall();
    PushStateToDll();
    using Fn = bool (*)(double);
    if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT("dyro_lifecycle_tick")))) F(static_cast<double>(DeltaTime));
    PullStateFromDll();
}}

void UDyroComponent::EndPlay(const EEndPlayReason::Type EndPlayReason)
{{
    BindHostForCurrentCall();
    PushStateToDll();
    using Fn = bool (*)();
    if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(TEXT("dyro_lifecycle_end_play")))) F();
    PullStateFromDll();
    Super::EndPlay(EndPlayReason);
}}
"#
    );

    (comp_h, comp_cpp, r_extra)
}

pub fn build(program: &Program, dir: &Path) -> Result<(), String> {
    build_with_options(program, dir, false)
}

pub fn build_with_options(program: &Program, dir: &Path, dev_mode: bool) -> Result<(), String> {
    let out = generate_v2(program)?;
    let (plat_dir, lib_name) = if cfg!(target_os = "windows") {
        ("ThirdParty/Win64", "DyroLogic.dll")
    } else if cfg!(target_os = "linux") {
        ("ThirdParty/Linux", "libDyroLogic.so")
    } else if cfg!(target_os = "macos") {
        ("ThirdParty/Mac", "libDyroLogic.dylib")
    } else {
        return Err("Unsupported host OS for Unreal shared library build".into());
    };
    if dir.exists()
        && !dir.join(".dyro-generated").is_file()
        && dir.read_dir().map_err(|e| e.to_string())?.next().is_some()
    {
        return Err("Select an empty output directory or a previously generated DyroBridge".into());
    }
    let native = dir.join(plat_dir);
    let src = dir.join("Source/DyroBridge");
    for folder in [&native, &src] {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let write = |file: &Path, data: &str| {
        fs::write(file, data).map_err(|e| format!("{}: {e}", file.display()))
    };
    write(
        &dir.join(".dyro-generated"),
        "Generated by dyro build --target unreal (UE5 v3)\n",
    )?;
    let input = dir.join("DyroLogic.rs");
    write(&input, &out.rust)?;
    let mut cmd = Command::new("rustc");
    cmd.args([
        "--edition=2021",
        "--crate-type=cdylib",
        "-C",
        "panic=unwind",
        "--crate-name",
        "dyro_logic",
    ]);
    if dev_mode {
        cmd.args(["-g", "-C", "opt-level=0"]);
    } else {
        cmd.args(["-C", "opt-level=3"]);
    }
    let res = cmd
        .arg(&input)
        .arg("-o")
        .arg(native.join(lib_name))
        .output()
        .map_err(|e| e.to_string())?;
    if !res.status.success() {
        return Err(String::from_utf8_lossy(&res.stderr).into_owned());
    }
    write(
        &dir.join("DyroBridge.uplugin"),
        include_str!("../../unreal/DyroBridge.uplugin"),
    )?;
    write(
        &src.join("DyroBridge.Build.cs"),
        include_str!("../../unreal/DyroBridge.Build.cs"),
    )?;
    write(
        &src.join("DyroBridgeModule.h"),
        DYRO_BRIDGE_MODULE_H,
    )?;
    write(&src.join("DyroLibrary.h"), &out.header)?;
    write(&src.join("DyroBridge.cpp"), &out.cpp)?;
    if let (Some(ch), Some(cc)) = (out.comp_header, out.comp_cpp) {
        write(&src.join("DyroComponent.h"), &ch)?;
        write(&src.join("DyroComponent.cpp"), &cc)?;
    }
    if let (Some(ah), Some(ac)) = (out.actor_header, out.actor_cpp) {
        write(&src.join("DyroActor.h"), &ah)?;
        write(&src.join("DyroActor.cpp"), &ac)?;
    }
    if let (Some(gh), Some(gc)) = (out.gas_header, out.gas_cpp) {
        write(&src.join("DyroGAS.h"), &gh)?;
        write(&src.join("DyroGAS.cpp"), &gc)?;
    }
    if let (Some(wh), Some(wc)) = (out.widget_header, out.widget_cpp) {
        write(&src.join("DyroWidget.h"), &wh)?;
        write(&src.join("DyroWidget.cpp"), &wc)?;
    }
    Ok(())
}

fn generate_character_actor() -> (String, String) {
    let h = r#"#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Character.h"
#include "DyroComponent.h"
#include "DyroActor.generated.h"

UCLASS(Blueprintable)
class DYROBRIDGE_API ADyroCharacter : public ACharacter
{
    GENERATED_BODY()
public:
    ADyroCharacter();

    UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category="Dyro")
    UDyroComponent* DyroComponent;
};
"#.to_string();
    let cpp = r#"#include "DyroActor.h"

ADyroCharacter::ADyroCharacter()
{
    PrimaryActorTick.bCanEverTick = true;
    bReplicates = true;
    DyroComponent = CreateDefaultSubobject<UDyroComponent>(TEXT("DyroComponent"));
}
"#.to_string();
    (h, cpp)
}

fn generate_gas(program: &Program) -> (String, String) {
    let mut attrs_h = String::new();
    let mut onrep_h = String::new();
    let mut repl_cpp = String::new();
    let mut onrep_cpp = String::new();
    for st in &program.entry.states {
        if matches!(st.ty, Type::Float | Type::Int) {
            let n = &st.name;
            attrs_h.push_str(&format!(
                "    UPROPERTY(BlueprintReadOnly, Category=\"Dyro|GAS\", ReplicatedUsing=OnRep_{n})\n    FGameplayAttributeData {n};\n    GAMEPLAYATTRIBUTE_PROPERTY_GETTER(UDyroAttributeSet, {n})\n    GAMEPLAYATTRIBUTE_VALUE_GETTER({n})\n    GAMEPLAYATTRIBUTE_VALUE_SETTER({n})\n    GAMEPLAYATTRIBUTE_VALUE_INITTER({n})\n\n"
            ));
            onrep_h.push_str(&format!("    UFUNCTION()\n    virtual void OnRep_{n}(const FGameplayAttributeData& OldVal);\n"));
            repl_cpp.push_str(&format!("    DOREPLIFETIME_CONDITION_NOTIFY(UDyroAttributeSet, {n}, COND_None, REPNOTIFY_Always);\n"));
            onrep_cpp.push_str(&format!("void UDyroAttributeSet::OnRep_{n}(const FGameplayAttributeData& OldVal) {{ GAMEPLAYATTRIBUTE_REPNOTIFY(UDyroAttributeSet, {n}, OldVal); }}\n"));
        }
    }
    let h = format!(
        r#"#pragma once

#include "CoreMinimal.h"
#include "AttributeSet.h"
#include "AbilitySystemComponent.h"
#include "Abilities/GameplayAbility.h"
#include "Net/UnrealNetwork.h"
#include "DyroGAS.generated.h"

UCLASS()
class DYROBRIDGE_API UDyroAttributeSet : public UAttributeSet
{{
    GENERATED_BODY()
public:
{attrs_h}
    virtual void GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps) const override;
{onrep_h}}};

UCLASS(Blueprintable)
class DYROBRIDGE_API UDyroGameplayAbility : public UGameplayAbility
{{
    GENERATED_BODY()
public:
    UPROPERTY(EditAnywhere, BlueprintReadWrite, Category="Dyro|GAS")
    FName AbilityFunctionName = TEXT("on_ability");

    virtual void ActivateAbility(const FGameplayAbilitySpecHandle Handle, const FGameplayAbilityActorInfo* ActorInfo, const FGameplayAbilityActivationInfo ActivationInfo, const FGameplayEventData* TriggerEventData) override;
}};
"#
    );
    let cpp = format!(
        r#"#include "DyroGAS.h"
#include "DyroBridgeModule.h"
#include "DyroComponent.h"
#include "Net/UnrealNetwork.h"
#include "GameFramework/Actor.h"

void UDyroAttributeSet::GetLifetimeReplicatedProps(TArray<FLifetimeProperty>& OutLifetimeProps) const
{{
    Super::GetLifetimeReplicatedProps(OutLifetimeProps);
{repl_cpp}}}

{onrep_cpp}
void UDyroGameplayAbility::ActivateAbility(const FGameplayAbilitySpecHandle Handle, const FGameplayAbilityActorInfo* ActorInfo, const FGameplayAbilityActivationInfo ActivationInfo, const FGameplayEventData* TriggerEventData)
{{
    Super::ActivateAbility(Handle, ActorInfo, ActivationInfo, TriggerEventData);
    UDyroComponent* Comp = nullptr;
    if (ActorInfo && ActorInfo->AvatarActor.IsValid())
    {{
        Comp = ActorInfo->AvatarActor->FindComponentByClass<UDyroComponent>();
    }}
    if (Comp)
    {{
        Comp->BindHostForCurrentCall();
        Comp->PushStateToDll();
    }}
    const FString Sym = FString::Printf(TEXT("dyro_export_%s"), *AbilityFunctionName.ToString());
    using Fn = bool (*)();
    if (auto F = reinterpret_cast<Fn>(FDyroBridgeModule::Resolve(*Sym)))
    {{
        F();
    }}
    if (Comp)
    {{
        Comp->PullStateFromDll();
    }}
    EndAbility(Handle, ActorInfo, ActivationInfo, true, false);
}}
"#
    );
    (h, cpp)
}

fn generate_umg_widget() -> (String, String) {
    let h = r#"#pragma once

#include "CoreMinimal.h"
#include "Blueprint/UserWidget.h"
#include "DyroWidget.generated.h"

UCLASS(Blueprintable)
class DYROBRIDGE_API UDyroWidget : public UUserWidget
{
    GENERATED_BODY()
public:
    UFUNCTION(BlueprintImplementableEvent, Category="Dyro|UI")
    void OnDyroHudRefresh(float DeltaTime);

protected:
    virtual void NativeTick(const FGeometry& MyGeometry, float InDeltaTime) override;
};
"#.to_string();
    let cpp = r#"#include "DyroWidget.h"

void UDyroWidget::NativeTick(const FGeometry& MyGeometry, float InDeltaTime)
{
    Super::NativeTick(MyGeometry, InDeltaTime);
    OnDyroHudRefresh(InDeltaTime);
}
"#.to_string();
    (h, cpp)
}
