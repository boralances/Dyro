use std::fs;
use std::path::{Path, PathBuf};

use crate::ir::ExternCrateDecl;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub package: PackageConfig,
    pub dependencies: Vec<CrateDep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageConfig {
    pub name: String,
    pub version: String,
    pub entry: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateDep {
    pub name: String,
    pub version: String,
    pub features: Vec<String>,
}

impl Manifest {
    pub fn new(name: impl Into<String>, entry: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            package: PackageConfig {
                name: name.into(),
                version: "0.1.0".to_string(),
                entry: entry.into(),
                target: target.into(),
            },
            dependencies: Vec::new(),
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let src = fs::read_to_string(path)
            .map_err(|e| format!("failed to read `{}`: {}", path.display(), e))?;
        Self::parse(&src)
    }

    pub fn find_nearest(start: &Path) -> Option<PathBuf> {
        let mut cur = if start.is_file() {
            start.parent()?.to_path_buf()
        } else {
            start.to_path_buf()
        };
        loop {
            let candidate = cur.join("dyro.toml");
            if candidate.is_file() {
                return Some(candidate);
            }
            if !cur.pop() {
                return None;
            }
        }
    }

    pub fn add_dependency(&mut self, dep: CrateDep) {
        if let Some(existing) = self.dependencies.iter_mut().find(|d| d.name == dep.name) {
            existing.version = dep.version;
            existing.features = dep.features;
        } else {
            self.dependencies.push(dep);
        }
    }

    pub fn to_extern_crates(&self) -> Vec<ExternCrateDecl> {
        self.dependencies
            .iter()
            .map(|d| ExternCrateDecl {
                name: d.name.clone(),
                version: d.version.clone(),
                features: d.features.clone(),
            })
            .collect()
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("[package]\n");
        out.push_str(&format!("name = {:?}\n", self.package.name));
        out.push_str(&format!("version = {:?}\n", self.package.version));
        out.push_str(&format!("entry = {:?}\n", self.package.entry));
        out.push_str(&format!("target = {:?}\n", self.package.target));
        out.push_str("\n[dependencies]\n");
        for dep in &self.dependencies {
            if dep.features.is_empty() {
                out.push_str(&format!("{} = {:?}\n", dep.name, dep.version));
            } else {
                let feats: Vec<String> = dep.features.iter().map(|f| format!("{:?}", f)).collect();
                out.push_str(&format!(
                    "{} = {{ version = {:?}, features = [{}] }}\n",
                    dep.name,
                    dep.version,
                    feats.join(", ")
                ));
            }
        }
        out
    }

    pub fn parse(src: &str) -> Result<Self, String> {
        let mut section = String::new();
        let mut name = String::new();
        let mut version = "0.1.0".to_string();
        let mut entry = "src/main.dyh".to_string();
        let mut target = "native".to_string();
        let mut dependencies = Vec::new();

        for (idx, raw_line) in src.lines().enumerate() {
            let line_no = idx + 1;
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_string();
                continue;
            }
            let Some(eq_pos) = line.find('=') else {
                return Err(format!("dyro.toml:{}: expected `key = value`", line_no));
            };
            let key = line[..eq_pos].trim();
            let val = line[eq_pos + 1..].trim();

            match section.as_str() {
                "package" => {
                    let s = parse_quoted(val).ok_or_else(|| {
                        format!("dyro.toml:{}: expected string value for `{}`", line_no, key)
                    })?;
                    match key {
                        "name" => name = s,
                        "version" => version = s,
                        "entry" => entry = s,
                        "target" => target = s,
                        _ => {}
                    }
                }
                "dependencies" => {
                    if val.starts_with('"') {
                        let ver = parse_quoted(val).ok_or_else(|| {
                            format!("dyro.toml:{}: invalid version string for `{}`", line_no, key)
                        })?;
                        dependencies.push(CrateDep {
                            name: key.to_string(),
                            version: ver,
                            features: Vec::new(),
                        });
                    } else if val.starts_with('{') && val.ends_with('}') {
                        let inner = val[1..val.len() - 1].trim();
                        let mut dep_ver = "*".to_string();
                        let mut dep_feats = Vec::new();
                        for part in split_top_level(inner, ',') {
                            let part = part.trim();
                            if part.is_empty() {
                                continue;
                            }
                            let Some(p_eq) = part.find('=') else {
                                return Err(format!(
                                    "dyro.toml:{}: invalid inline table entry `{}`",
                                    line_no, part
                                ));
                            };
                            let pk = part[..p_eq].trim();
                            let pv = part[p_eq + 1..].trim();
                            match pk {
                                "version" => {
                                    dep_ver = parse_quoted(pv).ok_or_else(|| {
                                        format!("dyro.toml:{}: invalid version in `{}`", line_no, key)
                                    })?;
                                }
                                "features" => {
                                    if !(pv.starts_with('[') && pv.ends_with(']')) {
                                        return Err(format!(
                                            "dyro.toml:{}: expected array for `features`",
                                            line_no
                                        ));
                                    }
                                    let arr = pv[1..pv.len() - 1].trim();
                                    for item in split_top_level(arr, ',') {
                                        let item = item.trim();
                                        if item.is_empty() {
                                            continue;
                                        }
                                        let f = parse_quoted(item).ok_or_else(|| {
                                            format!("dyro.toml:{}: invalid feature `{}`", line_no, item)
                                        })?;
                                        dep_feats.push(f);
                                    }
                                }
                                _ => {}
                            }
                        }
                        dependencies.push(CrateDep {
                            name: key.to_string(),
                            version: dep_ver,
                            features: dep_feats,
                        });
                    } else {
                        return Err(format!(
                            "dyro.toml:{}: invalid dependency value for `{}`",
                            line_no, key
                        ));
                    }
                }
                _ => {}
            }
        }

        if name.is_empty() {
            return Err("dyro.toml: missing `[package] name`".to_string());
        }

        Ok(Manifest {
            package: PackageConfig {
                name,
                version,
                entry,
                target,
            },
            dependencies,
        })
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_str => escaped = true,
            '"' => in_str = !in_str,
            '#' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

fn parse_quoted(s: &str) -> Option<String> {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        Some(s[1..s.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\"))
    } else {
        None
    }
}

fn split_top_level(s: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_str = false;
    let mut depth = 0usize;
    for (i, ch) in s.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            '[' | '{' if !in_str => depth += 1,
            ']' | '}' if !in_str => depth = depth.saturating_sub(1),
            c if c == sep && !in_str && depth == 0 => {
                parts.push(&s[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}
