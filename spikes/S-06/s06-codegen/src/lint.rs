//! Spike S-06: the `lint-tokens` gate (design 09 §6).
//!
//! Fails on a colour, length, duration, frequency or level literal in library
//! source outside generated code. Parses each file with `syn`, so comments do not
//! count and literals inside macro calls (`format!`, `matches!`) do.
//!
//! ```text
//! lint-tokens <dir>...
//! ```
//!
//! Two kinds of file are exempt, and the run reports both by name:
//! - anything under a `generated/` directory;
//! - a file whose first line is `// lint-tokens: ported-constants`. These hold
//!   the numbers that exist only in core's JavaScript and that a port has to
//!   carry until core exports them (S-06 finding; export need X-2). Each one is
//!   cited to its line in core.
//!
//! A single literal may be allowed with a reason on its own line,
//! `// lint-tokens: allow(<reason>)`, for numbers that are not design values
//! (a specification's threshold, a radix, a serialisation template). Each
//! allowance is printed and counted, as design 09 §2 counts lint allowances.
//!
//! What counts as a literal:
//! - a string that contains a colour (`#rgb`, `#rrggbb`, `rgb(`, `rgba(`, `hsl(`),
//!   a length (`12px`, `1.5em`, `2rem`, `4pt`, `8dp`), a duration (`120ms`, `2s`),
//!   a frequency (`440Hz`) or a level (`-12dB`);
//! - a float literal other than 0, 0.5, 1 and 2 (the arithmetic identities and
//!   halves every formula needs);
//! - an integer written in six- or eight-digit hexadecimal (`0x7338EF`), the
//!   form a colour takes as an integer.

use proc_macro2::{TokenStream, TokenTree};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use syn::visit::Visit;

const EXEMPT_MARKER: &str = "// lint-tokens: ported-constants";
const ALLOW_MARKER: &str = "// lint-tokens: allow(";
const ALLOWED_FLOATS: [f64; 4] = [0.0, 0.5, 1.0, 2.0];

fn main() -> ExitCode {
    let roots: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if roots.is_empty() {
        eprintln!("usage: lint-tokens <dir>...");
        return ExitCode::FAILURE;
    }
    let mut files = Vec::new();
    for root in &roots {
        collect(root, &mut files);
    }
    files.sort();
    let mut findings = Vec::new();
    let mut exempt = Vec::new();
    let mut allowed = Vec::new();
    let mut scanned = 0usize;
    for file in &files {
        if file.components().any(|c| c.as_os_str() == "generated") {
            exempt.push(format!("{} (generated)", file.display()));
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            findings.push(format!("{}: unreadable", file.display()));
            continue;
        };
        if text
            .lines()
            .next()
            .is_some_and(|l| l.trim() == EXEMPT_MARKER)
        {
            exempt.push(format!("{} (ported constants)", file.display()));
            continue;
        }
        scanned = scanned.saturating_add(1);
        match syn::parse_file(&text) {
            Ok(ast) => {
                let lines: Vec<&str> = text.lines().collect();
                let mut visitor = Literals {
                    file,
                    lines: &lines,
                    findings: &mut findings,
                    allowed: &mut allowed,
                };
                visitor.visit_file(&ast);
            }
            Err(e) => findings.push(format!("{}: does not parse: {e}", file.display())),
        }
    }
    for line in &exempt {
        println!("exempt: {line}");
    }
    for line in &allowed {
        println!("allowed: {line}");
    }
    for line in &findings {
        println!("literal: {line}");
    }
    println!(
        "lint-tokens: {scanned} files scanned, {} exempt, {} allowed with a reason, {} literals",
        exempt.len(),
        allowed.len(),
        findings.len()
    );
    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                collect(&entry.path(), out);
            }
        }
    } else if path.extension().is_some_and(|e| e == "rs") {
        out.push(path.to_path_buf());
    }
}

struct Literals<'a> {
    file: &'a Path,
    lines: &'a [&'a str],
    findings: &'a mut Vec<String>,
    allowed: &'a mut Vec<String>,
}

impl Literals<'_> {
    fn report(&mut self, span: proc_macro2::Span, what: &str) {
        let start = span.start();
        let at = format!(
            "{}:{}:{}",
            self.file.display(),
            start.line,
            start.column.saturating_add(1)
        );
        let line = self
            .lines
            .get(start.line.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        match line.split_once(ALLOW_MARKER) {
            Some((_, reason)) => self.allowed.push(format!(
                "{at}: {what} ({})",
                reason.strip_suffix(')').unwrap_or(reason)
            )),
            None => self.findings.push(format!("{at}: {what}")),
        }
    }

    fn check(&mut self, lit: &syn::Lit, span: proc_macro2::Span) {
        match lit {
            syn::Lit::Str(s) => {
                if let Some(kind) = design_value_in(&s.value()) {
                    self.report(span, &format!("{kind} in a string: {:?}", s.value()));
                }
            }
            syn::Lit::Float(f) => {
                if let Ok(v) = f.base10_parse::<f64>()
                    && !ALLOWED_FLOATS.contains(&v)
                {
                    self.report(span, &format!("float literal {}", f.base10_digits()));
                }
            }
            syn::Lit::Int(i) => {
                let text = i.token().to_string();
                let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
                if let Some(digits) = digits {
                    let digits: String =
                        digits.chars().take_while(char::is_ascii_hexdigit).collect();
                    if digits.len() == 6 || digits.len() == 8 {
                        self.report(span, &format!("colour-shaped integer {text}"));
                    }
                }
            }
            _ => {}
        }
    }

    fn tokens(&mut self, stream: TokenStream) {
        for tree in stream {
            match tree {
                TokenTree::Group(g) => self.tokens(g.stream()),
                TokenTree::Literal(l) => {
                    if let Ok(lit) = syn::parse_str::<syn::Lit>(&l.to_string()) {
                        self.check(&lit, l.span());
                    }
                }
                TokenTree::Ident(_) | TokenTree::Punct(_) => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Literals<'_> {
    fn visit_lit(&mut self, lit: &'ast syn::Lit) {
        self.check(lit, lit.span());
    }
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.tokens(mac.tokens.clone());
    }
    fn visit_attribute(&mut self, _attr: &'ast syn::Attribute) {
        // Doc comments and attributes describe values; they do not carry them.
    }
}

/// Names the kind of design value a string literal carries, if any.
fn design_value_in(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("]
        .iter()
        .any(|p| lower.contains(p))
    {
        return Some("colour");
    }
    let bytes = lower.as_bytes();
    // `#` followed by exactly 3, 4, 6 or 8 hex digits.
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'#' {
            let run = bytes
                .get(i.saturating_add(1)..)
                .unwrap_or_default()
                .iter()
                .take_while(|c| c.is_ascii_hexdigit())
                .count();
            if matches!(run, 3 | 4 | 6 | 8) {
                return Some("colour");
            }
        }
    }
    // A number immediately followed by a unit.
    let units: [(&str, &'static str); 9] = [
        ("px", "length"),
        ("rem", "length"),
        ("em", "length"),
        ("pt", "length"),
        ("dp", "length"),
        ("ms", "duration"),
        ("s", "duration"),
        ("hz", "frequency"),
        ("db", "level"),
    ];
    let mut i = 0usize;
    while let Some(b) = bytes.get(i) {
        if b.is_ascii_digit() {
            let mut j = i;
            while bytes
                .get(j)
                .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
            {
                j = j.saturating_add(1);
            }
            let rest = bytes.get(j..).unwrap_or_default();
            for (unit, kind) in units {
                if rest.starts_with(unit.as_bytes())
                    && !rest.get(unit.len()).is_some_and(u8::is_ascii_alphabetic)
                {
                    return Some(kind);
                }
            }
            i = j;
        } else {
            i = i.saturating_add(1);
        }
    }
    None
}
