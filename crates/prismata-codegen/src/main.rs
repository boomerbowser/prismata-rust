//! `prismata-codegen`: typed Rust from `@prismata/core`'s published files.
//!
//! Design 01 §9; plan entry F-02, from spike S-06. Reads `tokens/prismata.tokens.json`
//! (DTCG) and `tokens/prismata.json` (the flat file the resolver reads) from an
//! unpacked `@prismata/core` npm package, and writes `prismata-core/src/generated/`.
//! It is run by maintainers and by CI's freshness check (`cargo xtask
//! verify-generated`), never by a consumer's build.
//!
//! ```text
//! prismata-codegen --core <package dir> --integrity <sha512-…> --out <dir>          write
//! prismata-codegen --core <package dir> --integrity <sha512-…> --out <dir> --check  verify
//! ```
//!
//! The generator refuses anything it does not understand rather than guessing:
//! an unknown `$type`, a value in an unexpected form, an alias to a missing or
//! differently typed token, or two keys that map to one Rust name all fail the
//! run with the token's path.

use heck::{ToShoutySnakeCase, ToSnakeCase};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    match run() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("codegen: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Args {
    core: PathBuf,
    integrity: String,
    out: PathBuf,
    check: bool,
}

fn parse_args() -> Result<Args> {
    let mut core = None;
    let mut integrity = None;
    let mut out = None;
    let mut check = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--core" => core = args.next().map(PathBuf::from),
            "--integrity" => integrity = args.next(),
            "--out" => out = args.next().map(PathBuf::from),
            "--check" => check = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Args {
        core: core.ok_or("--core <unpacked @prismata/core package> is required")?,
        integrity: integrity.ok_or("--integrity <the package's sha512 integrity> is required")?,
        out: out.ok_or("--out <dir> is required")?,
        check,
    })
}

fn run() -> Result<String> {
    let args = parse_args()?;
    let files = generate(&args.core, &args.integrity)?;
    if args.check {
        let mut stale = Vec::new();
        for (name, text) in &files {
            let path = args.out.join(name);
            let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
            if &on_disk != text {
                stale.push(path.display().to_string());
            }
        }
        if stale.is_empty() {
            Ok(format!(
                "verify-generated: {} files are current",
                files.len()
            ))
        } else {
            Err(format!("verify-generated: stale: {}", stale.join(", ")))
        }
    } else {
        std::fs::create_dir_all(&args.out).map_err(|e| e.to_string())?;
        for (name, text) in &files {
            std::fs::write(args.out.join(name), text).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(format!(
            "wrote {} files to {}",
            files.len(),
            args.out.display()
        ))
    }
}

fn read_json(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The component model: `index`, `patterns`, then each category file in the
/// index's order, gathered into one object keyed as the files are.
fn read_model(core: &Path) -> Result<Value> {
    let dir = core.join("tokens/components");
    let index = read_json(&dir.join("index.json"))?;
    let mut model = Map::new();
    let mut files = Vec::new();
    model.insert("index".into(), index.clone());
    model.insert("patterns".into(), read_json(&dir.join("patterns.json"))?);
    for category in index
        .get("categories")
        .and_then(Value::as_array)
        .ok_or("components/index.json has no categories")?
    {
        let file = text_of(category.get("file"), "a category's file")?;
        files.push(Value::String(file.to_owned()));
        model.insert(file.to_owned(), read_json(&dir.join(file))?);
    }
    model.insert("files".into(), Value::Array(files));
    let model = Value::Object(model);
    check_model(&model)?;
    Ok(model)
}

/// A generated module holding one of core's files as a static `Json` tree.
fn static_tree(banner: &str, docs: &str, item: &str, name: &str, tree: &str) -> String {
    format!(
        "{banner}{docs}#![allow(clippy::unreadable_literal, clippy::excessive_precision, reason = \"generated: numbers are written exactly as core publishes them\")]\n\nuse crate::json::Json;\n\n/// {item}\npub static {name}: Json = {tree};\n"
    )
}

/// `geometry.json` as a static tree.
fn geometry_tree(core: &Path, banner: &str) -> Result<String> {
    let geometry = read_json(&core.join("tokens/geometry.json"))?;
    Ok(static_tree(
        banner,
        "//! `tokens/geometry.json`, whole, as a static [`Json`] tree: the baseline's\n//! value at every path the component model's geometry names.\n\n",
        "The geometry file.",
        "GEOMETRY",
        &json_lines(&geometry, 0)?,
    ))
}

/// `haptics.json` as a static tree.
fn haptics_tree(core: &Path, banner: &str) -> Result<String> {
    let haptics = read_json(&core.join("tokens/haptics.json"))?;
    Ok(static_tree(
        banner,
        "//! `tokens/haptics.json`, whole, as a static [`Json`] tree: every cue's\n//! pattern and what each system plays for it. `crate::haptics` reads it\n//! through typed views.\n\n",
        "The haptics file.",
        "HAPTICS",
        &json_lines(&haptics, 0)?,
    ))
}

/// Generates every file, as `(file name, contents)`.
fn generate(core: &Path, integrity: &str) -> Result<Vec<(String, String)>> {
    let dtcg = read_json(&core.join("tokens/prismata.tokens.json"))?;
    let flat = read_json(&core.join("tokens/prismata.json"))?;
    let recipes = read_json(&core.join("tokens/motion-recipes.json"))?;
    let native = read_json(&core.join("tokens/native-recipes.json"))?;
    let surfaces = read_json(&core.join("tokens/surface-recipes.json"))?;
    let surface_rules = read_json(&core.join("tokens/surfaces.json"))?;
    let states = read_json(&core.join("tokens/states.json"))?;
    let model = read_model(core)?;
    let package = read_json(&core.join("package.json"))?;
    let version = package
        .get("version")
        .and_then(Value::as_str)
        .ok_or("package.json has no version")?;
    let banner = format!(
        "// @generated by prismata-codegen from @prismata/core {version} ({integrity}).\n// Do not edit: run `cargo xtask generate`; `cargo xtask verify-generated` fails on any difference.\n"
    );

    let mut tokens = banner.clone();
    tokens.push_str("//! Every token of `core/tokens/prismata.tokens.json`, typed. Aliases are\n//! paths to the token they name, so the relationship survives.\n\n");
    tokens.push_str("#![allow(clippy::unreadable_literal, clippy::doc_markdown, clippy::excessive_precision, clippy::wildcard_imports, reason = \"generated: literals are written exactly as core publishes them, and each module imports the value types\")]\n\n");
    tokens.push_str("use crate::types::{Color, ColorA, CubicBezier, Ink, Length, Ms, Range, Shadow, ShadowLayer, Toward};\n\n");
    let root = dtcg
        .as_object()
        .ok_or("prismata.tokens.json is not an object")?;
    let mut dtcg_emitter = DtcgEmitter {
        root,
        out: String::new(),
        count: 0,
        skipped: Vec::new(),
    };
    dtcg_emitter.group(root, &[], 0)?;
    tokens.push_str(&dtcg_emitter.out);

    let mut flat_out = banner.clone();
    flat_out.push_str(
        "//! `core/tokens/prismata.json`, the file `prismata.js` resolves from, typed.\n\n",
    );
    flat_out.push_str("#![allow(clippy::unreadable_literal, clippy::doc_markdown, clippy::excessive_precision, clippy::wildcard_imports, reason = \"generated: literals are written exactly as core publishes them, and each module imports the value types\")]\n\n");
    flat_out.push_str("use crate::types::{Color, ColorA};\n\n");
    let skipped = emit_flat(&flat, &mut flat_out)?;

    let mut motion_out = banner.clone();
    motion_out.push_str("//! `tokens/motion-recipes.json`, typed: every recipe, its spring and its\n//! keyframes, and the policies. `keyframes` holds core's CSS text and `frames`\n//! the same as numbers. Then `tokens/native-recipes.json`: the native recipes,\n//! the motion tiers and the device classes.\n\n");
    motion_out.push_str("#![allow(clippy::unreadable_literal, clippy::doc_markdown, clippy::excessive_precision, clippy::wildcard_imports, reason = \"generated: literals are written exactly as core publishes them, and each module imports the value types\")]\n\n");
    motion_out.push_str("#[allow(unused_imports, reason = \"the policies may carry a colour; today they do not\")]\nuse crate::types::{Color, ColorA, Ms};\n\n");
    let recipe_count = emit_motion(&recipes, &native, &mut motion_out)?;

    let surfaces_out = static_tree(
        &banner,
        "//! `tokens/surface-recipes.json`, whole, as a static [`Json`] tree. Every\n//! value is core's CSS text; `crate::surfaces` reads it through typed views.\n\n",
        "The surface recipe file.",
        "SURFACE_RECIPES",
        &json_expr(&surfaces)?,
    );

    let dtcg_skipped = &dtcg_emitter.skipped;
    let data_out = static_tree(
        &banner,
        "//! `tokens/prismata.json`, whole, as a static [`Json`] tree: the file\n//! `prismata.js` reads as `data`. The resolver reads the records whose shape\n//! `flat` does not type (the control recipes, the floors' rules) from here.\n\n",
        "The flat token file.",
        "DATA",
        &json_expr(&flat)?,
    );

    let stacking_out = static_tree(
        &banner,
        "//! `tokens/surfaces.json`, whole, as a static [`Json`] tree: the surfaces\n//! and the stacking rules (`allowed`, `conditional`, `never`, `framing`).\n\n",
        "The surfaces file.",
        "SURFACES",
        &json_expr(&surface_rules)?,
    );

    let model_out = static_tree(
        &banner,
        "//! `tokens/components/`, the component model, as a static [`Json`] tree:\n//! `index`, `patterns`, `files` (the category files in the index's order)\n//! and each category file under its name. `crate::model` reads it through\n//! typed views.\n\n",
        "The component model.",
        "MODEL",
        &json_lines(&model, 0)?,
    );

    let states_out = static_tree(
        &banner,
        "//! `tokens/states.json`, whole, as a static [`Json`] tree: the ten state\n//! families, the family of every catalogue state, the control recipes and\n//! the resolved layers per palette and mode.\n\n",
        "The states file.",
        "STATES",
        &json_lines(&states, 0)?,
    );

    let geometry_out = geometry_tree(core, &banner)?;
    let haptics_out = haptics_tree(core, &banner)?;
    let mut module = banner;
    let _ = write!(
        module,
        "//! Generated from `@prismata/core`. Never edited by hand.\n\npub mod data;\npub mod flat;\npub mod geometry;\npub mod haptics;\npub mod model;\npub mod motion;\npub mod stacking;\npub mod states;\npub mod surfaces;\npub mod tokens;\n\n/// The `@prismata/core` version these files were generated from.\npub const CORE_VERSION: &str = {version:?};\n/// The npm integrity of the `@prismata/core` package these files were generated from.\npub const CORE_INTEGRITY: &str = {integrity:?};\n/// Tokens generated from the DTCG file.\npub const TOKEN_COUNT: usize = {};\n/// Values of the flat file the generator could not type and left out.\npub const FLAT_SKIPPED: &[&str] = &{skipped:?};\n/// Data in the DTCG file that is not DTCG tokens, left to the flat file.\npub const DTCG_SKIPPED: &[&str] = &{dtcg_skipped:?};\n/// Motion recipes generated.\npub const RECIPE_COUNT: usize = {recipe_count};\n",
        dtcg_emitter.count
    );
    // Formatted here, so that `cargo fmt` over the workspace leaves generated
    // files alone and `--check` compares like with like.
    Ok(vec![
        ("mod.rs".to_owned(), rustfmt(&module)?),
        ("tokens.rs".to_owned(), rustfmt(&tokens)?),
        ("flat.rs".to_owned(), rustfmt(&flat_out)?),
        ("data.rs".to_owned(), rustfmt(&data_out)?),
        ("motion.rs".to_owned(), rustfmt(&motion_out)?),
        ("surfaces.rs".to_owned(), rustfmt(&surfaces_out)?),
        ("stacking.rs".to_owned(), rustfmt(&stacking_out)?),
        ("geometry.rs".to_owned(), rustfmt(&geometry_out)?),
        ("haptics.rs".to_owned(), rustfmt(&haptics_out)?),
        ("model.rs".to_owned(), rustfmt(&model_out)?),
        ("states.rs".to_owned(), rustfmt(&states_out)?),
    ])
}

/// Formats generated source with the toolchain's `rustfmt`.
fn rustfmt(source: &str) -> Result<String> {
    use std::io::Write as _;
    let mut child = std::process::Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("rustfmt: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("rustfmt: no stdin")?
        .write_all(source.as_bytes())
        .map_err(|e| format!("rustfmt: {e}"))?;
    let output = child
        .wait_with_output()
        .map_err(|e| format!("rustfmt: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "rustfmt failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| format!("rustfmt: {e}"))
}

// ---------------------------------------------------------------- naming

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "box", "break", "const", "continue", "crate", "do", "dyn", "else",
    "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop",
    "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return", "static",
    "struct", "super", "trait", "true", "try", "type", "typeof", "union", "unsafe", "unsized",
    "use", "virtual", "where", "while", "yield", "abstract", "become",
];

fn module_ident(key: &str) -> String {
    let snake = key.to_snake_case();
    let snake = if snake.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{snake}")
    } else {
        snake
    };
    if KEYWORDS.contains(&snake.as_str()) {
        format!("r#{snake}")
    } else {
        snake
    }
}

fn const_ident(key: &str) -> String {
    let shouty = key.to_shouty_snake_case();
    if shouty.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{shouty}")
    } else {
        shouty
    }
}

fn field_ident(key: &str) -> String {
    module_ident(key)
}

fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

fn doc(out: &mut String, depth: usize, text: &str) {
    for line in text.lines() {
        let _ = writeln!(out, "{}/// {}", indent(depth), line.trim_end());
    }
}

/// A Rust float literal that parses back to exactly this double.
fn float(value: f64) -> Result<String> {
    if !value.is_finite() {
        return Err(format!("non-finite number {value}"));
    }
    Ok(format!("{value:?}"))
}

// ---------------------------------------------------------------- values

fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    let expand = |s: &str| -> Option<String> {
        match s.len() {
            3 => Some(s.chars().flat_map(|c| [c, c]).collect()),
            6 => Some(s.to_owned()),
            _ => None,
        }
    };
    let full = expand(hex)?;
    let byte = |range: std::ops::Range<usize>| {
        full.get(range).and_then(|s| u8::from_str_radix(s, 16).ok())
    };
    Some([byte(0..2)?, byte(2..4)?, byte(4..6)?])
}

fn parse_rgba(text: &str) -> Option<([u8; 3], f64)> {
    let inner = text.strip_prefix("rgba(")?.strip_suffix(')')?; // lint-tokens: allow(parses the CSS form core writes; reads a value, types none)
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let [r, g, b, a] = parts.as_slice() else {
        return None;
    };
    Some((
        [r.parse().ok()?, g.parse().ok()?, b.parse().ok()?],
        a.parse().ok()?,
    ))
}

fn color_expr(text: &str) -> Option<String> {
    parse_hex(text).map(|[r, g, b]| format!("Color::rgb(0x{r:02X}, 0x{g:02X}, 0x{b:02X})")) // lint-tokens: allow(the Rust the generator emits; the value comes from core)
}

fn color_a_expr(text: &str) -> Result<Option<String>> {
    match parse_rgba(text) {
        Some(([r, g, b], a)) => Ok(Some(format!(
            "ColorA::rgba(0x{r:02X}, 0x{g:02X}, 0x{b:02X}, {})", // lint-tokens: allow(the Rust the generator emits; the value comes from core)
            float(a)?
        ))),
        None => Ok(None),
    }
}

fn number_prefix(text: &str, suffix: &str) -> Option<f64> {
    text.strip_suffix(suffix)?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

// ---------------------------------------------------------------- DTCG

struct DtcgEmitter<'a> {
    root: &'a Map<String, Value>,
    out: String,
    count: usize,
    /// Paths of data in the DTCG file that is not DTCG and is not typed here.
    skipped: Vec<String>,
}

/// Whether a group holds only text, numbers and flags (a timing rule's
/// title and wording), which the emitter keeps as constants.
fn is_prose_group(node: &Map<String, Value>) -> bool {
    node.iter().all(|(k, v)| {
        k.starts_with('$') || matches!(v, Value::String(_) | Value::Number(_) | Value::Bool(_))
    })
}

/// Whether a group holds a DTCG token anywhere beneath it.
fn has_token(node: &Map<String, Value>) -> bool {
    node.contains_key("$value")
        || node
            .iter()
            .any(|(k, v)| !k.starts_with('$') && v.as_object().is_some_and(has_token))
}

impl DtcgEmitter<'_> {
    fn group(&mut self, node: &Map<String, Value>, path: &[String], depth: usize) -> Result<()> {
        let mut names = BTreeSet::new();
        for (key, child) in node {
            if key.starts_with('$') {
                continue;
            }
            // 4.0 writes prose beside tokens inside a group (the timing
            // rules' `title`, `rule` and `round`). It is kept, as text.
            if let Some(text) = child.as_str() {
                let name = const_ident(key);
                if !names.insert(name.clone()) {
                    return Err(format!("{}.{key}: two keys map to {name}", path.join(".")));
                }
                doc(
                    &mut self.out,
                    depth,
                    &format!("`{}.{key}`, as core writes it.", path.join(".")),
                );
                let _ = writeln!(
                    self.out,
                    "{}pub const {name}: &str = {text:?};",
                    indent(depth)
                );
                continue;
            }
            let at = if path.is_empty() {
                key.clone()
            } else {
                format!("{}.{key}", path.join("."))
            };
            let plain = match child {
                Value::Number(n) => n
                    .as_f64()
                    .map(|v| float(v).map(|f| ("f64", f)))
                    .transpose()?,
                Value::Bool(b) => Some(("bool", b.to_string())),
                Value::Array(items) => items
                    .iter()
                    .map(Value::as_str)
                    .collect::<Option<Vec<_>>>()
                    .map(|items| ("&[&str]", format!("&{items:?}"))),
                _ => None,
            };
            if let Some((rust_type, expr)) = plain {
                let name = const_ident(key);
                if !names.insert(name.clone()) {
                    return Err(format!("{at}: two keys map to {name}"));
                }
                doc(&mut self.out, depth, &format!("`{at}`, as core writes it."));
                let _ = writeln!(
                    self.out,
                    "{}pub const {name}: {rust_type} = {expr};",
                    indent(depth)
                );
                continue;
            }
            // Data with no token beneath it (4.0's `control` and `light`, the
            // overlay records' arrays) is the seed's shape, not DTCG. It is
            // listed, never dropped silently; `prismata.json` carries it.
            let Some(child) = child
                .as_object()
                .filter(|c| has_token(c) || is_prose_group(c))
            else {
                self.skipped.push(at);
                continue;
            };
            let mut child_path = path.to_vec();
            child_path.push(key.clone());
            if child.contains_key("$value") {
                let name = const_ident(key);
                if !names.insert(name.clone()) {
                    return Err(format!("{}: two keys map to {name}", child_path.join(".")));
                }
                self.token(child, &child_path, &name, depth)?;
            } else {
                let name = module_ident(key);
                if !names.insert(name.clone()) {
                    return Err(format!("{}: two keys map to {name}", child_path.join(".")));
                }
                if let Some(text) = child
                    .get("$description")
                    .or_else(|| child.get("$name"))
                    .and_then(Value::as_str)
                {
                    doc(&mut self.out, depth, text);
                } else {
                    doc(&mut self.out, depth, &format!("`{}`", child_path.join(".")));
                }
                let _ = writeln!(self.out, "{}pub mod {name} {{", indent(depth));
                let _ = writeln!(
                    self.out,
                    "{}#[allow(unused_imports, reason = \"a module may use none of the value types\")]\n{}use super::*;",
                    indent(depth.saturating_add(1)),
                    indent(depth.saturating_add(1))
                );
                self.group(child, &child_path, depth.saturating_add(1))?;
                let _ = writeln!(self.out, "{}}}", indent(depth));
            }
        }
        Ok(())
    }

    fn lookup(&self, reference: &str) -> Option<&Map<String, Value>> {
        let mut node = self.root;
        for part in reference.split('.') {
            node = node.get(part)?.as_object()?;
        }
        node.contains_key("$value").then_some(node)
    }

    /// `Color` for a `#RRGGBB` colour, `ColorA` for an `rgba(...)` one; an
    /// alias, the type of the colour it names.
    fn color_type(&self, value: &Value, at: &str) -> Result<&'static str> {
        let mut value = value;
        // Aliases chain; a chain longer than the file is a cycle.
        for _ in 0..=self.root.len().saturating_mul(64) {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{at}: colour is not a string: {value}"))?;
            if let Some(reference) = text.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                value = self
                    .lookup(reference)
                    .and_then(|t| t.get("$value"))
                    .ok_or_else(|| format!("{at}: alias to missing token {{{reference}}}"))?;
                continue;
            }
            if parse_hex(text).is_some() {
                return Ok("Color");
            }
            if parse_rgba(text).is_some() {
                return Ok("ColorA");
            }
            return Err(format!("{at}: colour in an unknown form: {value}"));
        }
        Err(format!("{at}: a cycle of colour aliases"))
    }

    fn token(
        &mut self,
        token: &Map<String, Value>,
        path: &[String],
        name: &str,
        depth: usize,
    ) -> Result<()> {
        let at = path.join(".");
        let kind = token
            .get("$type")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{at}: no $type"))?;
        let value = token
            .get("$value")
            .ok_or_else(|| format!("{at}: no $value"))?;
        let rust_type = match kind {
            // Core writes most colours as `#RRGGBB` and a few (chart lines,
            // gridlines) as `rgba(...)`; each keeps the type its form needs,
            // and an alias takes its target's.
            "color" => self.color_type(value, &at)?,
            "shadow" => "Shadow",
            "dimension" => "Length",
            "number" => "f64",
            "duration" => "Ms",
            "cubicBezier" => "CubicBezier",
            "string" | "fontFamily" => "&str",
            "boolean" => "bool",
            other => return Err(format!("{at}: unknown $type {other}")),
        };
        let expr = if let Some(reference) = value
            .as_str()
            .and_then(|s| s.strip_prefix('{'))
            .and_then(|s| s.strip_suffix('}'))
        {
            let target = self
                .lookup(reference)
                .ok_or_else(|| format!("{at}: alias to missing token {{{reference}}}"))?;
            let target_kind = target
                .get("$type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if target_kind != kind
                || (kind == "color"
                    && target
                        .get("$value")
                        .is_none_or(|v| self.color_type(v, &at).ok() != Some(rust_type)))
            {
                return Err(format!(
                    "{at}: {kind} aliases {{{reference}}}, which is {target_kind}"
                ));
            }
            let mut parts: Vec<&str> = reference.split('.').collect();
            let last = parts.pop().ok_or_else(|| format!("{at}: empty alias"))?;
            let modules: Vec<String> = parts.iter().map(|p| module_ident(p)).collect();
            format!(
                "crate::generated::tokens::{}::{}",
                modules.join("::"),
                const_ident(last)
            )
        } else {
            Self::literal(kind, value).map_err(|e| format!("{at}: {e}"))?
        };
        if let Some(text) = token.get("$description").and_then(Value::as_str) {
            doc(&mut self.out, depth, text);
        } else {
            doc(&mut self.out, depth, &format!("`{at}`"));
        }
        let _ = writeln!(
            self.out,
            "{}pub const {name}: {rust_type} = {expr};",
            indent(depth)
        );
        self.count = self.count.saturating_add(1);

        // A ranged preference carries its range in core's own extension.
        if let Some(ext) = token
            .get("$extensions")
            .and_then(|e| e.get("digital.meridian.prismata"))
            && let (Some(min), Some(max)) = (
                ext.get("minimum").and_then(Value::as_f64),
                ext.get("maximum").and_then(Value::as_f64),
            )
        {
            doc(
                &mut self.out,
                depth,
                &format!("The valid range of `{at}`, from core's extension."),
            );
            let _ = writeln!(
                self.out,
                "{}pub const {name}_RANGE: Range = Range::new({}, {});",
                indent(depth),
                float(min)?,
                float(max)?
            );
        }
        Ok(())
    }

    fn literal(kind: &str, value: &Value) -> Result<String> {
        let text = value.as_str();
        match kind {
            "color" => match text.and_then(color_expr) {
                Some(expr) => Ok(expr),
                None => color_a_expr(text.unwrap_or_default())?
                    .ok_or_else(|| format!("colour in an unknown form: {value}")),
            },
            "shadow" => shadow_expr(value),
            "dimension" => {
                let text = text.ok_or_else(|| format!("dimension is not a string: {value}"))?;
                if let Some(px) = number_prefix(text, "px") {
                    Ok(format!("Length::Px({})", float(px)?))
                } else if let Some(em) = number_prefix(text, "em") {
                    Ok(format!("Length::Em({})", float(em)?))
                } else if let Some(bare) = number_prefix(text, "") {
                    // A dimension with no unit. Typed as what it is, not given one.
                    Ok(format!("Length::Unitless({})", float(bare)?))
                } else {
                    Err(format!("dimension in an unknown form: {text}"))
                }
            }
            "number" => float(
                value
                    .as_f64()
                    .ok_or_else(|| format!("number is not a number: {value}"))?,
            ),
            "duration" => {
                let text = text.ok_or_else(|| format!("duration is not a string: {value}"))?;
                Ok(format!(
                    "Ms({})",
                    float(
                        number_prefix(text, "ms")
                            .ok_or_else(|| format!("duration in an unknown form: {text}"))?
                    )?
                ))
            }
            "cubicBezier" => {
                let text = text.ok_or_else(|| format!("cubicBezier is not a string: {value}"))?;
                let inner = text
                    .strip_prefix("cubic-bezier(")
                    .and_then(|s| s.strip_suffix(')'))
                    .ok_or_else(|| format!("cubicBezier in an unknown form: {text}"))?;
                let numbers: Vec<f64> = inner
                    .split(',')
                    .map(|p| p.trim().parse::<f64>())
                    .collect::<std::result::Result<_, _>>()
                    .map_err(|e| e.to_string())?;
                let [a, b, c, d] = numbers.as_slice() else {
                    return Err(format!("cubicBezier needs four numbers: {text}"));
                };
                Ok(format!(
                    "CubicBezier([{}, {}, {}, {}])",
                    float(*a)?,
                    float(*b)?,
                    float(*c)?,
                    float(*d)?
                ))
            }
            "string" | "fontFamily" => Ok(format!(
                "{:?}",
                text.ok_or_else(|| format!("string is not a string: {value}"))?
            )),
            "boolean" => value
                .as_bool()
                .map(|b| b.to_string())
                .ok_or_else(|| format!("boolean is not a boolean: {value}")),
            other => Err(format!("unknown $type {other}")),
        }
    }
}

/// A DTCG `shadow` value as core 4.0 writes it: a list of layers, each
/// `inner`, `x`, `y`, `blur` and an `ink`. A key the generator does not know
/// fails, so a change in core's shape is seen, not dropped.
fn shadow_expr(value: &Value) -> Result<String> {
    let layers = value
        .as_array()
        .ok_or_else(|| format!("shadow is not a list: {value}"))?;
    let mut out = String::from("&[");
    for layer in layers {
        let layer = layer
            .as_object()
            .ok_or_else(|| format!("shadow layer is not an object: {layer}"))?;
        for key in layer.keys() {
            if !["inner", "x", "y", "blur", "ink"].contains(&key.as_str()) {
                return Err(format!("shadow layer has an unknown key {key}"));
            }
        }
        let number = |key: &str| -> Result<String> {
            match layer.get(key) {
                // `prismata.js` reads a missing offset as none (`l.x||0`).
                None if key == "x" => Ok("0.0".to_owned()),
                Some(v) => float(
                    v.as_f64()
                        .ok_or_else(|| format!("shadow {key} is not a number: {v}"))?,
                ),
                None => Err(format!("shadow layer has no {key}")),
            }
        };
        let inner = layer
            .get("inner")
            .and_then(Value::as_bool)
            .ok_or("shadow layer has no boolean inner")?;
        let ink = layer
            .get("ink")
            .and_then(Value::as_object)
            .ok_or("shadow layer has no ink")?;
        for key in ink.keys() {
            if !["role", "toward", "amount", "alpha", "strength"].contains(&key.as_str()) {
                return Err(format!("shadow ink has an unknown key {key}"));
            }
        }
        let role = ink
            .get("role")
            .and_then(Value::as_str)
            .ok_or("shadow ink has no role")?;
        let toward = match ink.get("toward").map(|v| v.as_str()) {
            None => "None".to_owned(),
            Some(Some("black")) => "Some(Toward::Black)".to_owned(),
            Some(Some("white")) => "Some(Toward::White)".to_owned(),
            Some(other) => return Err(format!("shadow ink toward {other:?}")),
        };
        let optional = |key: &str| -> Result<String> {
            match ink.get(key) {
                None => Ok("None".to_owned()),
                Some(v) => Ok(format!(
                    "Some({})",
                    float(
                        v.as_f64()
                            .ok_or_else(|| format!("shadow ink {key} is not a number: {v}"))?
                    )?
                )),
            }
        };
        let _ = write!(
            out,
            "ShadowLayer {{ inner: {inner}, x: {}, y: {}, blur: {}, ink: Ink {{ role: {role:?}, toward: {toward}, amount: {}, alpha: {}, strength: {} }} }},",
            number("x")?,
            number("y")?,
            number("blur")?,
            optional("amount")?,
            optional("alpha")?,
            optional("strength")?,
        );
    }
    out.push(']');
    Ok(out)
}

// ---------------------------------------------------------------- the flat file

/// Emits `prismata.json`. Palettes become a table of typed structs; every other
/// section becomes nested modules of constants. Returns the paths it could not
/// type (arrays of objects, mixed arrays) so the gap is visible, not silent.
#[allow(
    clippy::too_many_lines,
    reason = "one pass over the flat file, kept in one piece to read top to bottom"
)]
fn emit_flat(flat: &Value, out: &mut String) -> Result<Vec<String>> {
    let root = flat.as_object().ok_or("prismata.json is not an object")?;
    let palettes = root
        .get("palettes")
        .and_then(Value::as_object)
        .ok_or("prismata.json has no palettes")?;

    // The role set: the union over every palette and mode, each role in one form.
    // A role some palettes lack (Harbor's dark `contentOwnSurface`) is optional.
    let mut roles: Vec<(String, &'static str, usize)> = Vec::new();
    let mut tables = 0usize;
    for (key, palette) in palettes {
        for mode in ["light", "dark"] {
            let table = palette
                .pointer(&format!("/modes/{mode}"))
                .and_then(Value::as_object)
                .ok_or_else(|| format!("palette {key} has no {mode} mode"))?;
            tables = tables.saturating_add(1);
            for (role, value) in table {
                let text = value.as_str().unwrap_or_default();
                let kind = if parse_hex(text).is_some() {
                    "Color"
                } else if parse_rgba(text).is_some() {
                    "ColorA"
                } else {
                    return Err(format!("palette {key} {mode}: role {role} is not a colour"));
                };
                if let Some(entry) = roles.iter_mut().find(|(name, _, _)| name == role) {
                    if entry.1 != kind {
                        return Err(format!("palette {key} {mode}: role {role} changes form"));
                    }
                    entry.2 = entry.2.saturating_add(1);
                } else {
                    roles.push((role.clone(), kind, 1));
                }
            }
        }
    }
    let roles: Vec<(String, &'static str, bool)> = roles
        .into_iter()
        .map(|(name, kind, seen)| (name, kind, seen == tables))
        .collect();

    out.push_str("/// One mode of a palette: every role, typed.\n#[derive(Debug, Clone, Copy, PartialEq)]\npub struct Roles {\n");
    for (role, kind, everywhere) in &roles {
        if *everywhere {
            let _ = writeln!(
                out,
                "    /// `{role}`\n    pub {}: {kind},",
                field_ident(role)
            );
        } else {
            let _ = writeln!(
                out,
                "    /// `{role}`, which only some palettes carry\n    pub {}: Option<{kind}>,",
                field_ident(role)
            );
        }
    }
    out.push_str("}\n\n/// A palette's two modes.\n#[derive(Debug, Clone, Copy, PartialEq)]\npub struct Modes {\n    /// Light mode.\n    pub light: Roles,\n    /// Dark mode.\n    pub dark: Roles,\n}\n\n");
    out.push_str("/// An authored palette.\n#[derive(Debug, Clone, Copy, PartialEq)]\npub struct Palette {\n    /// The key a preference names it by.\n    pub key: &'static str,\n    /// Its display name.\n    pub name: &'static str,\n    /// Its description.\n    pub description: &'static str,\n    /// The brand colour.\n    pub seed: Color,\n    /// The companion colour.\n    pub companion: Color,\n    /// The light Plastic emits.\n    pub glow: Color,\n    /// Both modes.\n    pub modes: Modes,\n    /// The light roles as core writes them, in core's order (for output that\n    /// passes a role through as written).\n    pub light_text: &'static [(&'static str, &'static str)],\n    /// The dark roles as core writes them, in core's order.\n    pub dark_text: &'static [(&'static str, &'static str)],\n}\n\n");
    out.push_str(
        "/// The authored palettes, in core's order.\npub static PALETTES: &[Palette] = &[\n",
    );
    for (key, palette) in palettes {
        let text = |field: &str| {
            palette
                .get(field)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let colour = |field: &str| {
            color_expr(&text(field))
                .ok_or_else(|| format!("palette {key}: {field} is not a colour"))
        };
        let _ = writeln!(
            out,
            "    Palette {{\n        key: {key:?},\n        name: {:?},\n        description: {:?},\n        seed: {},\n        companion: {},\n        glow: {},\n        modes: Modes {{",
            text("name"),
            text("description"),
            colour("seed")?,
            colour("companion")?,
            colour("glow")?
        );
        for mode in ["light", "dark"] {
            let _ = writeln!(out, "            {mode}: Roles {{");
            for (role, kind, everywhere) in &roles {
                let value = palette
                    .pointer(&format!("/modes/{mode}/{role}"))
                    .and_then(Value::as_str);
                let expr = match value {
                    Some(value) => {
                        let expr = if *kind == "Color" {
                            color_expr(value)
                        } else {
                            color_a_expr(value)?
                        };
                        let expr =
                            expr.ok_or_else(|| format!("palette {key} {mode} {role}: unreadable"))?;
                        if *everywhere {
                            expr
                        } else {
                            format!("Some({expr})")
                        }
                    }
                    None if !*everywhere => "None".to_owned(),
                    None => return Err(format!("palette {key} {mode}: missing {role}")),
                };
                let _ = writeln!(out, "                {}: {expr},", field_ident(role));
            }
            out.push_str("            },\n");
        }
        out.push_str("        },\n");
        for mode in ["light", "dark"] {
            let table = palette
                .pointer(&format!("/modes/{mode}"))
                .and_then(Value::as_object)
                .ok_or_else(|| format!("palette {key} has no {mode} mode"))?;
            let mut pairs = Vec::new();
            for (role, value) in table {
                let text = value
                    .as_str()
                    .ok_or_else(|| format!("palette {key} {mode}: {role} is not text"))?;
                pairs.push(format!("({role:?}, {text:?})"));
            }
            let _ = writeln!(out, "        {mode}_text: &[{}],", pairs.join(", "));
        }
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");

    let mut skipped = Vec::new();
    for (key, value) in root {
        if key == "palettes" {
            continue;
        }
        emit_flat_value(out, key, value, std::slice::from_ref(key), 0, &mut skipped)?;
    }
    Ok(skipped)
}

fn emit_flat_value(
    out: &mut String,
    key: &str,
    value: &Value,
    path: &[String],
    depth: usize,
    skipped: &mut Vec<String>,
) -> Result<()> {
    let at = path.join(".");
    let pad = indent(depth);
    match value {
        Value::Object(map) => {
            let _ = writeln!(
                out,
                "{pad}/// `{at}`\n{pad}pub mod {} {{\n{pad}    #[allow(unused_imports, reason = \"a module may use none of the value types\")]\n{pad}    use super::*;",
                module_ident(key)
            );
            for (child_key, child) in map {
                let mut child_path = path.to_vec();
                child_path.push(child_key.clone());
                emit_flat_value(
                    out,
                    child_key,
                    child,
                    &child_path,
                    depth.saturating_add(1),
                    skipped,
                )?;
            }
            emit_entries(out, map, &at, depth.saturating_add(1))?;
            let _ = writeln!(out, "{pad}}}");
        }
        Value::Number(n) => {
            let v = n
                .as_f64()
                .ok_or_else(|| format!("{at}: number out of range"))?;
            let _ = writeln!(
                out,
                "{pad}/// `{at}`\n{pad}pub const {}: f64 = {};",
                const_ident(key),
                float(v)?
            );
        }
        Value::Bool(b) => {
            let _ = writeln!(
                out,
                "{pad}/// `{at}`\n{pad}pub const {}: bool = {b};",
                const_ident(key)
            );
        }
        Value::String(s) => {
            if let Some(expr) = color_expr(s) {
                let _ = writeln!(
                    out,
                    "{pad}/// `{at}`\n{pad}pub const {}: Color = {expr};",
                    const_ident(key)
                );
            } else if let Some(expr) = color_a_expr(s)? {
                let _ = writeln!(
                    out,
                    "{pad}/// `{at}`\n{pad}pub const {}: ColorA = {expr};",
                    const_ident(key)
                );
            } else {
                let _ = writeln!(
                    out,
                    "{pad}/// `{at}`\n{pad}pub const {}: &str = {s:?};",
                    const_ident(key)
                );
            }
        }
        Value::Array(items) => {
            if let Some(numbers) = items
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<f64>>>()
            {
                let list: Vec<String> = numbers.into_iter().map(float).collect::<Result<_>>()?;
                let _ = writeln!(
                    out,
                    "{pad}/// `{at}`\n{pad}pub const {}: [f64; {}] = [{}];",
                    const_ident(key),
                    list.len(),
                    list.join(", ")
                );
            } else if let Some(strings) = items
                .iter()
                .map(Value::as_str)
                .collect::<Option<Vec<&str>>>()
            {
                let _ = writeln!(
                    out,
                    "{pad}/// `{at}`\n{pad}pub const {}: [&str; {}] = {strings:?};",
                    const_ident(key),
                    strings.len()
                );
            } else {
                skipped.push(at);
            }
        }
        Value::Null => skipped.push(at),
    }
    Ok(())
}

// ---------------------------------------------------------------- motion recipes

fn type_ident(name: &str) -> String {
    use heck::ToUpperCamelCase;
    name.to_upper_camel_case()
}

fn opt_str(value: Option<&Value>, at: &str) -> Result<String> {
    match value {
        None => Ok("None".to_owned()),
        Some(Value::String(text)) => Ok(format!("Some({text:?})")),
        Some(other) => Err(format!("{at}: expected text, found {other}")),
    }
}

/// An enum of every value a recipe field takes, in first-seen order.
fn emit_enum(out: &mut String, name: &str, doc: &str, values: &[String]) {
    let _ = writeln!(
        out,
        "/// {doc}\n#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\npub enum {name} {{"
    );
    for value in values {
        let _ = writeln!(out, "    /// `{value}`\n    {},", type_ident(value));
    }
    let _ = writeln!(
        out,
        "}}\n\nimpl {name} {{\n    /// Core's name for it.\n    #[must_use]\n    pub fn name(self) -> &'static str {{\n        match self {{"
    );
    for value in values {
        let _ = writeln!(out, "            Self::{} => {value:?},", type_ident(value));
    }
    out.push_str("        }\n    }\n}\n\n");
}

/// Emits `native-recipes.json`'s tiers, channels and device classes: what each
/// plays, as core records it.
fn emit_tiers(native: &Value, out: &mut String) -> Result<()> {
    let list = |key: &str| {
        native
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("native-recipes.json has no {key}"))
    };
    let (tiers, channels, classes) = (list("tiers")?, list("channels")?, list("classes")?);
    let ids = |items: &[Value], what: &str| -> Result<Vec<String>> {
        items
            .iter()
            .map(|v| text_of(v.get("id"), what).map(str::to_owned))
            .collect()
    };
    let channels = channels
        .iter()
        .map(|c| text_of(Some(c), "a channel").map(str::to_owned))
        .collect::<Result<Vec<_>>>()?;
    let names = ids(tiers, "a tier's id")?;
    emit_enum(
        out,
        "Channel",
        "What a track of a recipe changes. A tier plays some of them.",
        &channels,
    );
    emit_enum(
        out,
        "Tier",
        "How much of a recipe plays (design 03 §4). Each contains the one before it.",
        &names,
    );
    emit_enum(
        out,
        "DeviceClass",
        "The kind of device, which sets the tier it starts from.",
        &ids(classes, "a class's id")?,
    );
    out.push_str("impl Tier {\n    /// The channels it plays.\n    #[must_use]\n    pub fn plays(self) -> &'static [Channel] {\n        match self {\n");
    for (tier, name) in tiers.iter().zip(&names) {
        let t = tier.as_object().ok_or("a tier is not an object")?;
        only_keys(t, &["id", "plays", "sees"], "a tier")?;
        let plays = t
            .get("plays")
            .and_then(Value::as_array)
            .ok_or("a tier plays no list")?
            .iter()
            .map(|c| {
                let c = text_of(Some(c), "a tier's channel")?;
                if channels.iter().any(|known| known == c) {
                    Ok(format!("Channel::{}", type_ident(c)))
                } else {
                    Err(format!("{name} plays an unknown channel {c}"))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let _ = writeln!(
            out,
            "            // {}\n            Self::{} => &[{}],",
            text_of(t.get("sees"), "what a tier shows")?,
            type_ident(name),
            plays.join(", ")
        );
    }
    out.push_str("        }\n    }\n}\n\n/// How one class of device plays, sounds and feels.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct ClassProfile {\n    /// The class.\n    pub class: DeviceClass,\n    /// The tier it starts from.\n    pub tier: Tier,\n    /// How it differs, in core's words.\n    pub note: &'static str,\n    /// What sounds on it, in core's words.\n    pub sound: &'static str,\n    /// What is felt on it, in core's words.\n    pub haptic: &'static str,\n}\n\n");
    let mut profiles = Vec::new();
    for class in classes {
        let c = class.as_object().ok_or("a class is not an object")?;
        only_keys(
            c,
            &["id", "name", "tier", "note", "sound", "haptic"],
            "a class",
        )?;
        let id = text_of(c.get("id"), "a class's id")?;
        let tier = text_of(c.get("tier"), "a class's tier")?;
        if !names.iter().any(|n| n == tier) {
            return Err(format!("{id} starts from an unknown tier {tier}"));
        }
        profiles.push(format!(
            "ClassProfile {{ class: DeviceClass::{}, tier: Tier::{}, note: {:?}, sound: {:?}, haptic: {:?} }}",
            type_ident(id),
            type_ident(tier),
            text_of(c.get("note"), "a class's note")?,
            text_of(c.get("sound"), "a class's sound")?,
            text_of(c.get("haptic"), "a class's haptic")?,
        ));
    }
    let _ = writeln!(
        out,
        "/// Each class of device, in core's order.\npub static CLASSES: [ClassProfile; {}] = [{}];\n",
        profiles.len(),
        profiles.join(", ")
    );
    Ok(())
}

/// A spring with the parameters core computes for each platform.
fn spring_expr(sp: &Value) -> Result<String> {
    let at = |path: &str| num(sp.pointer(path), path);
    Ok(format!(
        "RecipeSpring {{ stiffness: {}, damping: {}, mass: {}, damping_ratio: {}, swift_ui_response: {}, swift_ui_damping_fraction: {}, compose_damping_ratio: {}, compose_stiffness: {} }}",
        at("/stiffness")?,
        at("/damping")?,
        at("/mass")?,
        at("/dampingRatio")?,
        at("/platform/swiftUI/response")?,
        at("/platform/swiftUI/dampingFraction")?,
        at("/platform/compose/dampingRatio")?,
        at("/platform/compose/stiffness")?,
    ))
}

/// A native recipe's part-way frame, which core gives as a numeric frame.
fn part_way_frame_expr(part_way: &Value) -> Result<String> {
    let p = part_way.as_object().ok_or("partWay is not an object")?;
    only_keys(p, &["offset", "frame", "material"], "partWay")?;
    Ok(format!(
        "Some(PartWayFrame {{ offset: {}, frame: {}, material: {} }})",
        num(p.get("offset"), "partWay.offset")?,
        frame_expr(p.get("frame").ok_or("partWay has no frame")?)?,
        part_way_material_expr(p.get("material"))?,
    ))
}

/// A native recipe's `leaving`: the share of its time it takes backwards.
fn leaving_expr(leaving: &Value) -> Result<String> {
    let l = leaving.as_object().ok_or("leaving is not an object")?;
    only_keys(l, &["reversed", "durationRatio"], "leaving")?;
    if l.get("reversed") != Some(&Value::Bool(true)) {
        return Err("leaving is not the recipe reversed".to_owned());
    }
    Ok(format!(
        "Some({})",
        num(l.get("durationRatio"), "leaving.durationRatio")?
    ))
}

/// Emits `motion-recipes.json` and `native-recipes.json`. Returns the number of
/// recipes in the first.
#[allow(
    clippy::too_many_lines,
    reason = "one pass over the recipe file, kept in one piece to read top to bottom"
)]
fn emit_motion(doc: &Value, native: &Value, out: &mut String) -> Result<usize> {
    let root = doc
        .as_object()
        .ok_or("motion-recipes.json is not an object")?;
    let recipes = root
        .get("recipes")
        .and_then(Value::as_array)
        .ok_or("motion-recipes.json has no recipes")?;
    let (native_recipes, followed): (Vec<&Value>, Vec<&Value>) = native
        .get("recipes")
        .and_then(Value::as_array)
        .ok_or("native-recipes.json has no recipes")?
        .iter()
        .partition(|r| r.get("duration").is_some_and(|d| !d.is_null()));
    let mut signatures: Vec<String> = Vec::new();
    let mut materials: Vec<String> = Vec::new();
    let mut timings: Vec<String> = Vec::new();
    for recipe in recipes.iter().chain(native_recipes.iter().copied()) {
        for (field, list) in [
            ("signature", &mut signatures),
            ("material", &mut materials),
            ("timing", &mut timings),
        ] {
            let value = recipe
                .get(field)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("a recipe has no {field}"))?;
            if !list.iter().any(|v| v == value) {
                list.push(value.to_owned());
            }
        }
    }
    emit_enum(
        out,
        "Signature",
        "The material signature a recipe carries.",
        &signatures,
    );
    emit_enum(out, "Material", "The material a recipe moves.", &materials);
    emit_enum(
        out,
        "Timing",
        "The intention a recipe's length follows (T-5): a touch, an arrival, a departure, a held state or a passive swell.",
        &timings,
    );
    out.push_str(
        r"/// A recipe's spring, with the parameters core pre-computes for each platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecipeSpring {
    /// Stiffness.
    pub stiffness: f64,
    /// Damping.
    pub damping: f64,
    /// Mass.
    pub mass: f64,
    /// The damping ratio core records.
    pub damping_ratio: f64,
    /// SwiftUI's `response`, seconds.
    pub swift_ui_response: f64,
    /// SwiftUI's `dampingFraction`.
    pub swift_ui_damping_fraction: f64,
    /// Compose's `dampingRatio`.
    pub compose_damping_ratio: f64,
    /// Compose's `stiffness`.
    pub compose_stiffness: f64,
}

/// One keyframe: its offset (`None` where core leaves it to be spaced evenly)
/// and its declarations as core writes them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyframe {
    /// Where the keyframe falls, 0 to 1.
    pub offset: Option<f64>,
    /// Property and value, as core writes them.
    pub declarations: &'static [(&'static str, KeyframeValue)],
}

/// A keyframe's value: CSS text, or a bare number where core writes one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyframeValue {
    /// CSS text, such as `scale(1.0549,0.9479)`.
    Text(&'static str),
    /// A number, such as an opacity.
    Number(f64),
}

/// A length of a numeric keyframe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FrameLength {
    /// In points.
    Pt(f64),
    /// In percent of the element's own size.
    Percent(f64),
}

/// An axis of a numeric transform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameAxis {
    /// Across.
    X,
    /// Down.
    Y,
    /// Towards the eye.
    Z,
}

/// One function of a numeric transform. They apply in the order listed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transform {
    /// A scale, across and down.
    Scale(f64, f64),
    /// A deformation that keeps its area: `x` across and its reciprocal down,
    /// at every instant, an interrupted one included.
    Stretch(f64),
    /// A move along an axis.
    Translate(FrameAxis, FrameLength),
    /// A turn about an axis, in degrees.
    Rotate(FrameAxis, f64),
    /// A skew along an axis, in degrees.
    Skew(FrameAxis, f64),
    /// The distance of the eye.
    Perspective(FrameLength),
}

/// The shape a numeric keyframe clips to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clip {
    /// A circle.
    Circle {
        /// Its radius.
        radius: FrameLength,
        /// Its centre, across and down.
        at: [FrameLength; 2],
    },
    /// The box, drawn in from each side.
    Inset {
        /// Top, right, bottom and left.
        sides: [FrameLength; 4],
        /// The corners' radius.
        round: Option<FrameLength>,
    },
}

/// A keyframe as numbers (core's `frames`): what a renderer reads in place of
/// [`Keyframe`]'s CSS text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Where it falls, 0 to 1; `None` where core leaves it to be spaced evenly.
    pub offset: Option<f64>,
    /// The transform, in order; empty where the keyframe sets none.
    pub transform: &'static [Transform],
    /// The opacity.
    pub opacity: Option<f64>,
    /// The clip.
    pub clip: Option<Clip>,
    /// The width.
    pub width: Option<FrameLength>,
    /// The room a loading ring takes (`--pr-loading-slot`).
    pub loading_slot: Option<FrameLength>,
    /// The background's place, across and down.
    pub background_position: Option<[FrameLength; 2]>,
    /// The share of a swiped row's width its first action takes, 0 to 1.
    pub reveal: Option<f64>,
    /// How far a strip has grown to full view, 0 to 1.
    pub grow: Option<f64>,
}

/// How a continuous indicator loops, for the recipes that carry no spring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Continuous {
    /// The playback direction.
    pub direction: &'static str,
    /// The easing.
    pub easing: &'static str,
}

/// A recipe's stagger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stagger {
    /// Milliseconds between marks.
    pub step: f64,
    /// Marks past which every mark arrives together.
    pub max_marks: f64,
}

/// One stop of a material bend track (NM-2): the state the material is bent
/// to, and how far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BendStop {
    /// The bend state, such as `rest`, `dipped` or `convex`.
    pub state: &'static str,
    /// How far, 0 to 1.
    pub amount: f64,
}

/// A recipe's material tracks, one value per keyframe where they are lists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tracks {
    /// The bend, per keyframe.
    pub bend: Option<&'static [BendStop]>,
    /// The selected tint, per keyframe, 0 to 1.
    pub tint: Option<&'static [f64]>,
    /// The elevation level, per keyframe, such as `float` or `flat`; empty for
    /// the element's own resting level.
    pub depth: Option<&'static [&'static str]>,
    /// A groove held for the whole recipe.
    pub groove: Option<&'static str>,
}

/// The material at a part-way frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartWayMaterial {
    /// The bend state.
    pub bend: &'static str,
    /// How far, 0 to 1.
    pub amount: f64,
    /// The elevation level, where the recipe has a depth track.
    pub depth: Option<&'static str>,
    /// The tint, where the recipe has a tint track.
    pub tint: Option<f64>,
}

/// A frame part of the way between two keyframes, which the timing rules
/// read (`presets.partWayFrame`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartWay {
    /// The two keyframes, by index.
    pub between: [usize; 2],
    /// How far between them, 0 to 1.
    pub t: f64,
    /// The keyframe's declarations at that point.
    pub keyframe: &'static [(&'static str, KeyframeValue)],
    /// The material at that point.
    pub material: PartWayMaterial,
}

/// A native recipe's part-way frame, as numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartWayFrame {
    /// Where it falls, 0 to 1.
    pub offset: f64,
    /// The frame at that point.
    pub frame: Frame,
    /// The material at that point.
    pub material: PartWayMaterial,
}

/// A spring that never overshoots, and when a native recipe plays it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CriticalSpring {
    /// The spring.
    pub spring: RecipeSpring,
    /// When it plays, in core's words.
    pub when: &'static str,
}

/// One part of a recipe that moves its parts on their own clocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// The part, such as `width` or `ring`.
    pub part: &'static str,
    /// Milliseconds before it starts.
    pub delay: f64,
    /// Its own duration, milliseconds.
    pub duration: f64,
    /// Its easing, by name.
    pub easing: &'static str,
}

/// A motion recipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recipe {
    /// Its id.
    pub id: &'static str,
    /// Its catalogue category.
    pub category: &'static str,
    /// Its label.
    pub label: &'static str,
    /// The authored duration, the authority the spring is fitted to.
    pub duration: Ms,
    /// The web engine that plays it; `None` for a native recipe.
    pub engine: Option<&'static str>,
    /// The material it moves.
    pub material: Material,
    /// The signature it carries.
    pub signature: Signature,
    /// Its spring; `None` for a continuous indicator.
    pub spring: Option<RecipeSpring>,
    /// Its keyframes; empty for a native recipe, which core gives as numbers.
    pub keyframes: &'static [Keyframe],
    /// Its keyframes as numbers.
    pub frames: &'static [Frame],
    /// Where it is used.
    pub usage: &'static str,
    /// What reduced motion does.
    pub reduced: &'static str,
    /// How a measured recipe is measured.
    pub measured: Option<&'static str>,
    /// Its overshoot rule, where it states one.
    pub overshoot: Option<&'static str>,
    /// Why it may exceed the travel policy, where it may.
    pub travel_exception: Option<&'static str>,
    /// Its paint layer, for a layer recipe.
    pub layer: Option<&'static str>,
    /// How it loops, for a continuous indicator.
    pub continuous: Option<Continuous>,
    /// Its stagger.
    pub stagger: Option<Stagger>,
    /// The intention its length follows (T-5).
    pub timing: Timing,
    /// Its material tracks.
    pub tracks: Option<Tracks>,
    /// Its part-way frame.
    pub part_way: Option<PartWay>,
    /// Its parts, each on its own clock.
    pub parts: Option<&'static [Part]>,
    /// For a departure, the arrival it answers (T-4).
    pub arrival: Option<&'static str>,
    /// The ruling that added it, for a recipe added since 3.2.
    pub added: Option<&'static str>,
    /// For a native recipe, its part-way frame as numbers.
    pub part_way_frame: Option<PartWayFrame>,
    /// For a native recipe, the web recipe it is drawn like, in core's words.
    pub like: Option<&'static str>,
    /// For a native recipe, the spring it plays where nothing may overshoot.
    pub critical_spring: Option<CriticalSpring>,
    /// For a native recipe that leaves by playing backwards, the share of its
    /// duration that takes.
    pub leaving_duration_ratio: Option<f64>,
}

",
    );
    let known: BTreeSet<&str> = [
        "id",
        "category",
        "label",
        "duration",
        "engine",
        "keyframes",
        "frames",
        "use",
        "reduced",
        "material",
        "signature",
        "spring",
        "measured",
        "overshoot",
        "travelException",
        "layer",
        "loop",
        "direction",
        "easing",
        "stagger",
        "tracks",
        "partWay",
        "parts",
        "timing",
        "arrival",
        "added",
    ]
    .into_iter()
    .collect();
    let native_known: BTreeSet<&str> = [
        "id",
        "category",
        "label",
        "duration",
        "timing",
        "like",
        "arrival",
        "use",
        "reduced",
        "material",
        "signature",
        "frames",
        "tracks",
        "partWay",
        "spring",
        "overshoot",
        "springCritical",
        "leaving",
    ]
    .into_iter()
    .collect();
    let mut names = Vec::new();
    let mut native_names = Vec::new();
    let every = recipes
        .iter()
        .map(|r| (r, false))
        .chain(native_recipes.iter().map(|r| (*r, true)));
    for (recipe, is_native) in every {
        let known = if is_native { &native_known } else { &known };
        let r = recipe.as_object().ok_or("a recipe is not an object")?;
        let id = r
            .get("id")
            .and_then(Value::as_str)
            .ok_or("a recipe has no id")?;
        if let Some(unknown) = r.keys().find(|k| !known.contains(k.as_str())) {
            return Err(format!("recipe {id}: unknown field {unknown}"));
        }
        let text = |field: &str| -> Result<String> {
            r.get(field)
                .and_then(Value::as_str)
                .map(|t| format!("{t:?}"))
                .ok_or_else(|| format!("recipe {id}: no {field}"))
        };
        let number = |value: Option<&Value>, what: &str| -> Result<String> {
            float(
                value
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("recipe {id}: {what} is not a number"))?,
            )
        };
        let spring = match r.get("spring") {
            None => "None".to_owned(),
            Some(sp) => format!(
                "Some({})",
                spring_expr(sp).map_err(|e| format!("recipe {id}: {e}"))?
            ),
        };
        let mut frames = Vec::new();
        let keyframes = match r.get("keyframes").and_then(Value::as_array) {
            Some(list) => list.as_slice(),
            None if is_native => &[],
            None => return Err(format!("recipe {id}: no keyframes")),
        };
        for frame in keyframes {
            let frame = frame
                .as_object()
                .ok_or_else(|| format!("recipe {id}: a keyframe is not an object"))?;
            let offset = match frame.get("offset") {
                None => "None".to_owned(),
                Some(v) => format!(
                    "Some({})",
                    float(
                        v.as_f64()
                            .ok_or_else(|| format!("recipe {id}: offset is not a number"))?
                    )?
                ),
            };
            let declarations =
                declarations_expr(frame, &["offset"]).map_err(|e| format!("recipe {id}: {e}"))?;
            frames.push(format!(
                "Keyframe {{ offset: {offset}, declarations: {declarations} }}"
            ));
        }
        let numbers = frames_expr(r.get("frames")).map_err(|e| format!("recipe {id}: {e}"))?;
        let continuous = match (r.get("loop"), r.get("direction"), r.get("easing")) {
            (None, None, None) => "None".to_owned(),
            (
                Some(Value::Bool(true)),
                Some(Value::String(direction)),
                Some(Value::String(easing)),
            ) => {
                format!("Some(Continuous {{ direction: {direction:?}, easing: {easing:?} }})")
            }
            _ => {
                return Err(format!(
                    "recipe {id}: loop, direction and easing must come together"
                ));
            }
        };
        let stagger = match r.get("stagger") {
            None => "None".to_owned(),
            Some(st) => format!(
                "Some(Stagger {{ step: {}, max_marks: {} }})",
                number(st.get("step"), "stagger.step")?,
                number(st.get("maxMarks"), "stagger.maxMarks")?
            ),
        };
        let tracks = match r.get("tracks") {
            None => "None".to_owned(),
            Some(t) => tracks_expr(t).map_err(|e| format!("recipe {id}: {e}"))?,
        };
        let part_way = match r.get("partWay").filter(|_| !is_native) {
            None => "None".to_owned(),
            Some(p) => part_way_expr(p).map_err(|e| format!("recipe {id}: {e}"))?,
        };
        let native_only = |field: &str, read: fn(&Value) -> Result<String>| match r
            .get(field)
            .filter(|_| is_native)
        {
            None => Ok("None".to_owned()),
            Some(v) => read(v).map_err(|e| format!("recipe {id}: {e}")),
        };
        let part_way_frame = native_only("partWay", part_way_frame_expr)?;
        let leaving = native_only("leaving", leaving_expr)?;
        let critical = native_only("springCritical", |sp| {
            Ok(format!(
                "Some(CriticalSpring {{ spring: {}, when: {:?} }})",
                spring_expr(sp)?,
                text_of(sp.get("when"), "springCritical.when")?
            ))
        })?;
        let parts = match r.get("parts") {
            None => "None".to_owned(),
            Some(p) => parts_expr(p).map_err(|e| format!("recipe {id}: {e}"))?,
        };
        let timing = type_ident(r.get("timing").and_then(Value::as_str).unwrap_or_default());
        let name = const_ident(id);
        let _ = writeln!(
            out,
            "/// `{id}`\npub static {name}: Recipe = Recipe {{ id: {id:?}, category: {}, label: {}, duration: Ms({}), engine: {}, material: Material::{}, signature: Signature::{}, spring: {spring}, keyframes: &[{}], frames: {numbers}, usage: {}, reduced: {}, measured: {}, overshoot: {}, travel_exception: {}, layer: {}, continuous: {continuous}, stagger: {stagger}, timing: Timing::{timing}, tracks: {tracks}, part_way: {part_way}, parts: {parts}, arrival: {}, added: {}, part_way_frame: {part_way_frame}, like: {}, critical_spring: {critical}, leaving_duration_ratio: {leaving} }};\n",
            text("category")?,
            text("label")?,
            number(r.get("duration"), "duration")?,
            opt_str(r.get("engine"), id)?,
            type_ident(
                r.get("material")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            ),
            type_ident(
                r.get("signature")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            ),
            frames.join(", "),
            text("use")?,
            text("reduced")?,
            opt_str(r.get("measured"), id)?,
            opt_str(r.get("overshoot"), id)?,
            opt_str(r.get("travelException"), id)?,
            opt_str(r.get("layer"), id)?,
            opt_str(r.get("arrival"), id)?,
            opt_str(r.get("added"), id)?,
            opt_str(r.get("like"), id)?,
        );
        if is_native {
            native_names.push(name);
        } else {
            names.push(name);
        }
    }
    let _ = writeln!(
        out,
        "/// Every recipe, in core's order.\npub static RECIPES: [&Recipe; {}] = [{}];\n",
        names.len(),
        names
            .iter()
            .map(|n| format!("&{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let refs: Vec<String> = native_names.iter().map(|n| format!("&{n}")).collect();
    let _ = writeln!(
        out,
        "/// The native recipes (R-71), in core's order: what a finger, a remote or a\n/// keyboard starts, which the web does not play.\npub static NATIVE: [&Recipe; {}] = [{}];\n",
        refs.len(),
        refs.join(", ")
    );
    let mut follows = Vec::new();
    for recipe in followed {
        if recipe
            .get("frames")
            .and_then(Value::as_array)
            .is_none_or(|f| !f.is_empty())
        {
            return Err("a native recipe with no duration has frames".to_owned());
        }
        follows.push(format!(
            "({:?}, {:?})",
            text_of(recipe.get("id"), "a native recipe's id")?,
            text_of(recipe.get("use"), "a native recipe's use")?
        ));
    }
    let _ = writeln!(
        out,
        "/// What moves with the thing it tracks, on no clock of its own: its id, and\n/// core's words for how.\npub static FOLLOWED: [(&str, &str); {}] = [{}];\n",
        follows.len(),
        follows.join(", ")
    );
    emit_tiers(native, out)?;
    let mut skipped = Vec::new();
    out.push_str("/// The policies of `motion-recipes.json`.\npub mod policies {\n    #[allow(unused_imports, reason = \"a module may use none of the value types\")]\n    use super::*;\n");
    for (key, value) in root
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "recipes"))
    {
        emit_flat_value(out, key, value, std::slice::from_ref(key), 1, &mut skipped)?;
    }
    out.push_str("}\n");
    if !skipped.is_empty() {
        let _ = writeln!(
            out,
            "\n/// Policy values the generator could not type and left out.\npub const POLICIES_SKIPPED: &[&str] = &{skipped:?};"
        );
    }
    Ok(names.len())
}

/// A keyframe's declarations, leaving out the keys named.
fn declarations_expr(frame: &Map<String, Value>, leave_out: &[&str]) -> Result<String> {
    let mut declarations = Vec::new();
    for (property, value) in frame
        .iter()
        .filter(|(k, _)| !leave_out.contains(&k.as_str()))
    {
        let value = match value {
            Value::String(text) => format!("KeyframeValue::Text({text:?})"),
            Value::Number(n) => format!(
                "KeyframeValue::Number({})",
                float(
                    n.as_f64()
                        .ok_or_else(|| format!("{property} out of range"))?
                )?
            ),
            other => return Err(format!("{property} is {other}, neither text nor a number")),
        };
        declarations.push(format!("({property:?}, {value})"));
    }
    Ok(format!("&[{}]", declarations.join(", ")))
}

/// Fails on any key of `map` not in `known`.
fn only_keys(map: &Map<String, Value>, known: &[&str], what: &str) -> Result<()> {
    match map.keys().find(|k| !known.contains(&k.as_str())) {
        Some(unknown) => Err(format!("{what}: unknown field {unknown}")),
        None => Ok(()),
    }
}

fn num(value: Option<&Value>, what: &str) -> Result<String> {
    float(
        value
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("{what} is not a number"))?,
    )
}

fn text_of<'a>(value: Option<&'a Value>, what: &str) -> Result<&'a str> {
    value
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{what} is not text"))
}

/// A length of a numeric keyframe.
fn length_expr(value: Option<&Value>, what: &str) -> Result<String> {
    let l = value
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{what} is not a length"))?;
    only_keys(l, &["value", "unit"], what)?;
    let n = num(l.get("value"), what)?;
    match text_of(l.get("unit"), what)? {
        "pt" => Ok(format!("FrameLength::Pt({n})")),
        "%" => Ok(format!("FrameLength::Percent({n})")),
        unit => Err(format!("{what}: unknown unit {unit}")),
    }
}

/// One function of a numeric transform.
fn transform_expr(value: &Value) -> Result<String> {
    // How far core's rounding to four decimals can move a product of two.
    const ROUNDING: f64 = 0.001; // lint-tokens: allow(a tolerance of the check, not a value)
    let t = value
        .as_object()
        .ok_or("a transform function is not an object")?;
    let name = text_of(t.get("fn"), "a transform function's name")?;
    let axis = || match text_of(t.get("axis"), name)? {
        "x" => Ok("FrameAxis::X"),
        "y" => Ok("FrameAxis::Y"),
        "z" => Ok("FrameAxis::Z"),
        other => Err(format!("{name}: unknown axis {other}")),
    };
    let (known, expr): (&[&str], String) = match name {
        "scale" if t.contains_key("by") => {
            let by = num(t.get("by"), name)?;
            (&["fn", "by"], format!("Transform::Scale({by}, {by})"))
        }
        "scale" => (
            &["fn", "x", "y"],
            format!(
                "Transform::Scale({}, {})",
                num(t.get("x"), name)?,
                num(t.get("y"), name)?
            ),
        ),
        "stretch" => (
            // The native file also writes `y`, the reciprocal it implies.
            &["fn", "x", "y"],
            {
                let x = t.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
                if let Some(y) = t.get("y").and_then(Value::as_f64)
                    && (x * y - 1.0).abs() >= ROUNDING
                {
                    return Err(format!("a stretch of {x} by {y} does not keep its area"));
                }
                format!("Transform::Stretch({})", num(t.get("x"), name)?)
            },
        ),
        "translate" => (
            &["fn", "axis", "distance"],
            format!(
                "Transform::Translate({}, {})",
                axis()?,
                length_expr(t.get("distance"), name)?
            ),
        ),
        "rotate" => (
            &["fn", "axis", "deg"],
            format!(
                "Transform::Rotate({}, {})",
                axis()?,
                num(t.get("deg"), name)?
            ),
        ),
        "skew" => (
            &["fn", "axis", "deg"],
            format!("Transform::Skew({}, {})", axis()?, num(t.get("deg"), name)?),
        ),
        "perspective" => (
            &["fn", "distance"],
            format!(
                "Transform::Perspective({})",
                length_expr(t.get("distance"), name)?
            ),
        ),
        other => return Err(format!("unknown transform function {other}")),
    };
    only_keys(t, known, name)?;
    Ok(expr)
}

/// The shape a numeric keyframe clips to.
fn clip_expr(value: &Value) -> Result<String> {
    let c = value.as_object().ok_or("clip is not an object")?;
    match text_of(c.get("shape"), "clip.shape")? {
        "circle" => {
            only_keys(c, &["shape", "radius", "at"], "a circle")?;
            Ok(format!(
                "Clip::Circle {{ radius: {}, at: [{}, {}] }}",
                length_expr(c.get("radius"), "radius")?,
                length_expr(value.pointer("/at/x"), "at.x")?,
                length_expr(value.pointer("/at/y"), "at.y")?
            ))
        }
        "inset" => {
            only_keys(
                c,
                &["shape", "top", "right", "bottom", "left", "round"],
                "an inset",
            )?;
            let sides = ["top", "right", "bottom", "left"]
                .into_iter()
                .map(|side| length_expr(c.get(side), side))
                .collect::<Result<Vec<_>>>()?;
            let round = match c.get("round") {
                None => "None".to_owned(),
                round => format!("Some({})", length_expr(round, "round")?),
            };
            Ok(format!(
                "Clip::Inset {{ sides: [{}], round: {round} }}",
                sides.join(", ")
            ))
        }
        other => Err(format!("unknown clip {other}")),
    }
}

/// A recipe's keyframes as numbers.
fn frame_expr(frame: &Value) -> Result<String> {
    let some = |value: Option<&Value>, read: &dyn Fn(&Value) -> Result<String>| match value {
        None => Ok("None".to_owned()),
        Some(v) => read(v).map(|e| format!("Some({e})")),
    };
    let f = frame.as_object().ok_or("a frame is not an object")?;
    only_keys(
        f,
        &[
            "offset",
            "transform",
            "opacity",
            "clip",
            "width",
            "--pr-loading-slot",
            "backgroundPosition",
            "reveal",
            "grow",
        ],
        "a frame",
    )?;
    let transform = f
        .get("transform")
        .map(|t| t.as_array().ok_or("a frame's transform is not a list"))
        .transpose()?
        .into_iter()
        .flatten()
        .map(transform_expr)
        .collect::<Result<Vec<_>>>()?;
    Ok(format!(
        "Frame {{ offset: {}, transform: &[{}], opacity: {}, clip: {}, width: {}, loading_slot: {}, background_position: {}, reveal: {}, grow: {} }}",
        some(f.get("offset"), &|v| num(Some(v), "offset"))?,
        transform.join(", "),
        some(f.get("opacity"), &|v| num(Some(v), "opacity"))?,
        some(f.get("clip"), &clip_expr)?,
        some(f.get("width"), &|v| length_expr(Some(v), "width"))?,
        some(f.get("--pr-loading-slot"), &|v| length_expr(
            Some(v),
            "slot"
        ))?,
        some(f.get("backgroundPosition"), &|v| Ok(format!(
            "[{}, {}]",
            length_expr(v.get("x"), "backgroundPosition.x")?,
            length_expr(v.get("y"), "backgroundPosition.y")?
        )))?,
        some(f.get("reveal"), &|v| num(Some(v), "reveal"))?,
        some(f.get("grow"), &|v| num(Some(v), "grow"))?,
    ))
}

/// A recipe's numeric frames.
fn frames_expr(frames: Option<&Value>) -> Result<String> {
    let frames = frames
        .and_then(Value::as_array)
        .ok_or("no frames")?
        .iter()
        .map(frame_expr)
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("&[{}]", frames.join(", ")))
}

/// A recipe's `tracks` (NM-2).
fn tracks_expr(tracks: &Value) -> Result<String> {
    let t = tracks.as_object().ok_or("tracks is not an object")?;
    only_keys(t, &["bend", "tint", "depth", "groove"], "tracks")?;
    let bend = match t.get("bend") {
        None => "None".to_owned(),
        Some(list) => {
            let mut stops = Vec::new();
            for stop in list.as_array().ok_or("tracks.bend is not a list")? {
                let stop = stop.as_object().ok_or("a bend stop is not an object")?;
                only_keys(stop, &["state", "amount"], "a bend stop")?;
                stops.push(format!(
                    "BendStop {{ state: {:?}, amount: {} }}",
                    text_of(stop.get("state"), "bend state")?,
                    num(stop.get("amount"), "bend amount")?
                ));
            }
            format!("Some(&[{}])", stops.join(", "))
        }
    };
    let tint = match t.get("tint") {
        None => "None".to_owned(),
        Some(list) => format!(
            "Some(&[{}])",
            list.as_array()
                .ok_or("tracks.tint is not a list")?
                .iter()
                .map(|v| num(Some(v), "a tint"))
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ),
    };
    let depth = match t.get("depth") {
        None => "None".to_owned(),
        Some(list) => format!(
            "Some(&{:?})",
            list.as_array()
                .ok_or("tracks.depth is not a list")?
                .iter()
                .map(|v| if v.is_null() {
                    Ok("")
                } else {
                    text_of(Some(v), "a depth")
                })
                .collect::<Result<Vec<_>>>()?
        ),
    };
    let groove = match t.get("groove") {
        None => "None".to_owned(),
        Some(v) => format!("Some({:?})", text_of(Some(v), "tracks.groove")?),
    };
    Ok(format!(
        "Some(Tracks {{ bend: {bend}, tint: {tint}, depth: {depth}, groove: {groove} }})"
    ))
}

/// A recipe's `partWay`.
#[allow(clippy::many_single_char_names, reason = "named as core's fields are")]
fn part_way_expr(part_way: &Value) -> Result<String> {
    let p = part_way.as_object().ok_or("partWay is not an object")?;
    only_keys(p, &["between", "t", "keyframe", "material"], "partWay")?;
    let between = p
        .get("between")
        .and_then(Value::as_array)
        .and_then(|b| {
            b.iter()
                .map(|v| v.as_u64().and_then(|i| usize::try_from(i).ok()))
                .collect::<Option<Vec<_>>>()
        })
        .ok_or("partWay.between is not two indices")?;
    let [a, b] = between.as_slice() else {
        return Err("partWay.between is not two indices".to_owned());
    };
    let keyframe = declarations_expr(
        p.get("keyframe")
            .and_then(Value::as_object)
            .ok_or("partWay.keyframe is not an object")?,
        &[],
    )?;
    Ok(format!(
        "Some(PartWay {{ between: [{a}, {b}], t: {}, keyframe: {keyframe}, material: {} }})",
        num(p.get("t"), "partWay.t")?,
        part_way_material_expr(p.get("material"))?,
    ))
}

/// The material at a part-way frame.
fn part_way_material_expr(material: Option<&Value>) -> Result<String> {
    let m = material
        .and_then(Value::as_object)
        .ok_or("partWay.material is not an object")?;
    only_keys(m, &["bend", "amount", "depth", "tint"], "partWay.material")?;
    let depth = match m.get("depth").filter(|d| !d.is_null()) {
        None => "None".to_owned(),
        Some(v) => format!("Some({:?})", text_of(Some(v), "partWay.material.depth")?),
    };
    let tint = match m.get("tint") {
        None => "None".to_owned(),
        Some(v) => format!("Some({})", num(Some(v), "partWay.material.tint")?),
    };
    Ok(format!(
        "PartWayMaterial {{ bend: {:?}, amount: {}, depth: {depth}, tint: {tint} }}",
        text_of(m.get("bend"), "partWay.material.bend")?,
        num(m.get("amount"), "partWay.material.amount")?,
    ))
}

/// A recipe's `parts`.
fn parts_expr(parts: &Value) -> Result<String> {
    let mut out = Vec::new();
    for part in parts.as_array().ok_or("parts is not a list")? {
        let part = part.as_object().ok_or("a part is not an object")?;
        only_keys(part, &["part", "delay", "duration", "easing"], "a part")?;
        out.push(format!(
            "Part {{ part: {:?}, delay: {}, duration: {}, easing: {:?} }}",
            text_of(part.get("part"), "part")?,
            num(part.get("delay"), "part delay")?,
            num(part.get("duration"), "part duration")?,
            text_of(part.get("easing"), "part easing")?,
        ));
    }
    Ok(format!("Some(&[{}])", out.join(", ")))
}

/// For an object whose values are all numbers, or all records with the same
/// fields of the same kinds, an `ENTRIES` table in core's key order, so code
/// that walks the object (the resolver's spacing, type scale, layout and
/// status loops) can walk it too. Record strings are kept as core writes them.
fn emit_entries(out: &mut String, map: &Map<String, Value>, at: &str, depth: usize) -> Result<()> {
    let pad = indent(depth);
    if map.is_empty() {
        return Ok(());
    }
    if let Some(numbers) = map
        .values()
        .map(Value::as_f64)
        .collect::<Option<Vec<f64>>>()
    {
        let rows: Vec<String> = map
            .keys()
            .zip(numbers)
            .map(|(k, v)| Ok(format!("({k:?}, {})", float(v)?)))
            .collect::<Result<_>>()?;
        let _ = writeln!(
            out,
            "{pad}/// `{at}`, entry by entry, in core's order.\n{pad}pub const ENTRIES: [(&str, f64); {}] = [{}];",
            rows.len(),
            rows.join(", ")
        );
        return Ok(());
    }
    let records: Option<Vec<&Map<String, Value>>> = map.values().map(Value::as_object).collect();
    let Some(records) = records else {
        return Ok(());
    };
    let kind = |v: &Value| match v {
        Value::Number(_) => Some("f64"),
        Value::String(_) => Some("&'static str"),
        Value::Bool(_) => Some("bool"),
        _ => None,
    };
    let Some(first) = records.first() else {
        return Ok(());
    };
    let shape: Option<Vec<(String, &'static str)>> = first
        .iter()
        .map(|(k, v)| kind(v).map(|t| (k.clone(), t)))
        .collect();
    let Some(shape) = shape else { return Ok(()) };
    let same = records.iter().all(|r| {
        r.len() == shape.len()
            && shape
                .iter()
                .all(|(k, t)| r.get(k).and_then(kind) == Some(*t))
    });
    if !same {
        return Ok(());
    }
    let _ = writeln!(
        out,
        "{pad}/// One record of `{at}`.\n{pad}#[derive(Debug, Clone, Copy, PartialEq)]\n{pad}pub struct Entry {{"
    );
    for (k, t) in &shape {
        let _ = writeln!(
            out,
            "{pad}    /// `{k}`\n{pad}    pub {}: {t},",
            field_ident(k)
        );
    }
    let _ = writeln!(out, "{pad}}}");
    let mut rows = Vec::new();
    for (key, record) in map.keys().zip(&records) {
        let mut fields = Vec::new();
        for (k, t) in &shape {
            let v = record.get(k).ok_or_else(|| format!("{at}.{key}: no {k}"))?;
            let expr = match *t {
                "f64" => float(
                    v.as_f64()
                        .ok_or_else(|| format!("{at}.{key}.{k}: not a number"))?,
                )?,
                "bool" => v.as_bool().map_or_else(String::new, |b| b.to_string()),
                _ => format!("{:?}", v.as_str().unwrap_or_default()),
            };
            fields.push(format!("{}: {expr}", field_ident(k)));
        }
        rows.push(format!("({key:?}, Entry {{ {} }})", fields.join(", ")));
    }
    let _ = writeln!(
        out,
        "{pad}/// `{at}`, record by record, in core's order.\n{pad}pub const ENTRIES: [(&str, Entry); {}] = [{}];",
        rows.len(),
        rows.join(", ")
    );
    Ok(())
}

/// A JSON value as a `crate::json::Json` constant expression.
/// Fails on a field of a component's `sizing`, `grows`, `follows` or `keyboard` that
/// `prismata_core::model` does not know.
fn check_sizing(entry: &Map<String, Value>, id: &str) -> Result<()> {
    const SIZING: &[&str] = &["kind", "below", "between", "min", "max", "exception"];
    const GROWTH: &[&str] = &[
        "state",
        "pattern",
        "subElement",
        "axis",
        "side",
        "size",
        "gap",
        "enter",
        "exit",
        "drawn",
        "hold",
        "label",
    ];
    const FOLLOWS: &[&str] = &[
        "input", "from", "to", "distance", "says", "reduced", "reading", "title",
    ];
    let sizing = entry
        .get("sizing")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{id}: no sizing"))?;
    only_keys(sizing, SIZING, &format!("{id}: sizing"))?;
    for growth in entry
        .get("grows")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{id}: grows is not a list"))?
    {
        let growth = growth
            .as_object()
            .ok_or_else(|| format!("{id}: a growth is not an object"))?;
        only_keys(growth, GROWTH, &format!("{id}: grows"))?;
    }
    if let Some(follows) = entry.get("follows").and_then(Value::as_object) {
        only_keys(follows, FOLLOWS, &format!("{id}: follows"))?;
    }
    if let Some(keyboard) = entry.get("keyboard").and_then(Value::as_object) {
        only_keys(keyboard, &["pattern", "says"], &format!("{id}: keyboard"))?;
    }
    Ok(())
}

/// Fails on a field of the component model that `prismata_core::model` does
/// not know, so a change in core's schema is seen, not dropped. The lists are
/// `baseline/record/components/schema.json`'s, with what the published files
/// add (`name`, `category`, `motion`, `availability`, each state's `family`).
fn check_model(model: &Value) -> Result<()> {
    const ENTRY: &[&str] = &[
        "id",
        "name",
        "category",
        "role",
        "layout",
        "parts",
        "states",
        "motion",
        "availability",
        "uses",
        "sizing",
        "grows",
        "follows",
        "keyboard",
    ];
    const PART: &[&str] = &[
        "name",
        "kind",
        "pattern",
        "variant",
        "with",
        "drawnAs",
        "drawnWithin",
        "surface",
        "form",
        "level",
        "geometry",
        "layout",
        "type",
        "role",
        "when",
        "optional",
        "repeats",
        "content",
        "component",
        "parts",
        "standIn",
    ];
    const CHANGE: &[&str] = &[
        "family", "appears", "hidden", "tint", "signal", "at", "lift",
    ];
    fn object<'a>(value: &'a Value, what: &str) -> Result<&'a Map<String, Value>> {
        value
            .as_object()
            .ok_or_else(|| format!("{what} is not an object"))
    }
    fn parts(list: Option<&Value>, at: &str) -> Result<()> {
        for part in list.and_then(Value::as_array).into_iter().flatten() {
            let part = object(part, at)?;
            only_keys(part, PART, &format!("{at}: a part"))?;
            parts(part.get("parts"), at)?;
        }
        Ok(())
    }
    for file in model
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let entries = model
            .get(file)
            .and_then(|c| c.get("components"))
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{file} has no components"))?;
        for entry in entries {
            let entry = object(entry, file)?;
            let id = text_of(entry.get("id"), "a component's id")?;
            only_keys(entry, ENTRY, id)?;
            parts(entry.get("parts"), id)?;
            check_sizing(entry, id)?;
            for (name, state) in entry
                .get("states")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                let state = object(state, id)?;
                only_keys(state, &["family", "parts"], &format!("{id}: state {name}"))?;
                for change in state
                    .get("parts")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flat_map(Map::values)
                {
                    only_keys(object(change, id)?, CHANGE, &format!("{id}: state {name}"))?;
                }
            }
        }
    }
    let patterns = model
        .pointer("/patterns/patterns")
        .and_then(Value::as_object)
        .ok_or("patterns.json has no patterns")?;
    for (name, pattern) in patterns {
        parts(pattern.get("parts"), name)?;
    }
    Ok(())
}

/// `json_expr`, one member or item per line, indented by depth: for trees
/// too deep for `rustfmt` to lay out, so that a change to one value changes
/// only its own lines.
fn json_lines(value: &Value, depth: usize) -> Result<String> {
    let pad = indent(depth.saturating_add(1));
    let close = indent(depth);
    Ok(match value {
        Value::Array(items) if !items.is_empty() => format!(
            "Json::Array(&[\n{}\n{close}])",
            items
                .iter()
                .map(|v| Ok(format!("{pad}{},", json_lines(v, depth.saturating_add(1))?)))
                .collect::<Result<Vec<_>>>()?
                .join("\n")
        ),
        Value::Object(map) if !map.is_empty() => format!(
            "Json::Object(&[\n{}\n{close}])",
            map.iter()
                .map(|(k, v)| Ok(format!(
                    "{pad}({k:?}, {}),",
                    json_lines(v, depth.saturating_add(1))?
                )))
                .collect::<Result<Vec<_>>>()?
                .join("\n")
        ),
        other => json_expr(other)?,
    })
}

fn json_expr(value: &Value) -> Result<String> {
    Ok(match value {
        Value::Null => "Json::Null".to_owned(),
        Value::Bool(b) => format!("Json::Bool({b})"),
        Value::Number(n) => format!(
            "Json::Number({})",
            float(n.as_f64().ok_or("a number out of range")?)?
        ),
        Value::String(text) => format!("Json::Text({text:?})"),
        Value::Array(items) => format!(
            "Json::Array(&[{}])",
            items
                .iter()
                .map(json_expr)
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ),
        Value::Object(map) => format!(
            "Json::Object(&[{}])",
            map.iter()
                .map(|(k, v)| Ok(format!("({k:?}, {})", json_expr(v)?)))
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ),
    })
}
