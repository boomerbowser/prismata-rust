//! `lint-tokens`: no design value is typed into library source.
//!
//! Brought into the workspace by plan entry F-01 from spike S-06
//! (`spikes/S-06/s06-codegen/src/lint.rs`), where it was shown to catch a
//! float, a hex colour string, a colour-shaped integer and a unit string.
//!
//! It parses each file with `syn`, so comments do not count and literals inside
//! macro calls do. It reports:
//! - a string that carries a colour (`#rgb`, `#rrggbb`, `rgb(`, `rgba(`,
//!   `hsl(`, `oklch(`), a length (`12px`, `1.5em`, `2rem`, `4pt`, `8dp`), a
//!   duration (`120ms`, `2s`), a frequency (`440Hz`) or a level (`-12dB`);
//! - a float other than 0, 0.5, 1 and 2;
//! - an integer written in six or eight hexadecimal digits.
//!
//! Exempt, and named in the report: anything under a `generated/` directory,
//! and a file whose first line is `// lint-tokens: ported-constants`. A single
//! literal may carry `// lint-tokens: allow(<reason>)` on its own line; each
//! allowance is printed and counted (design 09 §2).

use proc_macro2::{Span, TokenStream, TokenTree};
use std::path::{Path, PathBuf};
use syn::visit::Visit;

const EXEMPT_MARKER: &str = "// lint-tokens: ported-constants";
const ALLOW_MARKER: &str = "// lint-tokens: allow(";
const ALLOWED_FLOATS: [f64; 4] = [0.0, 0.5, 1.0, 2.0];

/// What one run found.
#[derive(Debug, Default)]
pub(crate) struct Report {
    pub(crate) scanned: usize,
    pub(crate) exempt: Vec<String>,
    pub(crate) allowed: Vec<String>,
    pub(crate) findings: Vec<String>,
}

impl Report {
    /// Prints the report in the gate's format.
    pub(crate) fn print(&self) {
        for line in &self.exempt {
            println!("exempt: {line}");
        }
        for line in &self.allowed {
            println!("allowed: {line}");
        }
        for line in &self.findings {
            println!("literal: {line}");
        }
        println!(
            "lint-tokens: {} files scanned, {} exempt, {} allowed with a reason, {} literals",
            self.scanned,
            self.exempt.len(),
            self.allowed.len(),
            self.findings.len()
        );
    }
}

/// Lints every `.rs` file under `roots`.
pub(crate) fn run(roots: &[PathBuf]) -> Report {
    let mut files = Vec::new();
    for root in roots {
        collect(root, &mut files);
    }
    files.sort();
    let mut report = Report::default();
    for file in &files {
        if file.components().any(|c| c.as_os_str() == "generated") {
            report
                .exempt
                .push(format!("{} (generated)", file.display()));
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            report
                .findings
                .push(format!("{}: unreadable", file.display()));
            continue;
        };
        if text
            .lines()
            .next()
            .is_some_and(|l| l.trim() == EXEMPT_MARKER)
        {
            report
                .exempt
                .push(format!("{} (ported constants)", file.display()));
            continue;
        }
        report.scanned = report.scanned.saturating_add(1);
        match syn::parse_file(&text) {
            Ok(ast) => {
                let lines: Vec<&str> = text.lines().collect();
                let mut visitor = Literals {
                    file,
                    lines: &lines,
                    report: &mut report,
                };
                visitor.visit_file(&ast);
            }
            Err(e) => report
                .findings
                .push(format!("{}: does not parse: {e}", file.display())),
        }
    }
    report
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
    report: &'a mut Report,
}

impl Literals<'_> {
    fn found(&mut self, span: Span, what: &str) {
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
            Some((_, reason)) => {
                let reason = reason.trim_end();
                let reason = reason.strip_suffix(')').unwrap_or(reason);
                self.report.allowed.push(format!("{at}: {what} ({reason})"));
            }
            None => self.report.findings.push(format!("{at}: {what}")),
        }
    }

    fn check(&mut self, lit: &syn::Lit, span: Span) {
        match lit {
            syn::Lit::Str(s) => {
                if let Some(kind) = design_value_in(&s.value()) {
                    self.found(span, &format!("{kind} in a string: {:?}", s.value()));
                }
            }
            syn::Lit::Float(f) => {
                if let Ok(v) = f.base10_parse::<f64>()
                    && !ALLOWED_FLOATS.contains(&v)
                {
                    self.found(span, &format!("float literal {}", f.base10_digits()));
                }
            }
            syn::Lit::Int(i) => {
                let text = i.token().to_string();
                if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                    let count = digits.chars().take_while(char::is_ascii_hexdigit).count();
                    if count == 6 || count == 8 {
                        self.found(span, &format!("colour-shaped integer {text}"));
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

/// Names the kind of design value a string carries, if any.
fn design_value_in(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("]
        .iter()
        .any(|p| lower.contains(p))
    {
        return Some("colour");
    }
    let bytes = lower.as_bytes();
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

#[cfg(test)]
mod tests {
    use super::design_value_in;

    #[test]
    fn finds_each_kind_of_value() {
        assert_eq!(design_value_in("#7338EF"), Some("colour"));
        assert_eq!(design_value_in("rgba(1, 2, 3, 0.5)"), Some("colour"));
        assert_eq!(design_value_in("12px"), Some("length"));
        assert_eq!(design_value_in("120ms"), Some("duration"));
        assert_eq!(design_value_in("440Hz"), Some("frequency"));
        assert_eq!(design_value_in("-12dB"), Some("level"));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        assert_eq!(design_value_in("issue #12 in 3 steps"), None);
        assert_eq!(design_value_in("version 2 of the plan"), None);
        assert_eq!(design_value_in("x86_64"), None);
    }
}
