use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub line: usize,
    pub col: usize,
    pub end_col: usize,
}

impl Span {
    pub fn new(line: usize, col: usize, end_col: usize) -> Self {
        Self { line, col, end_col }
    }

    pub fn point(line: usize, col: usize) -> Self {
        Self {
            line,
            col,
            end_col: col,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub file: Option<String>,
    pub span: Span,
    pub hint: Option<String>,
}

impl Diagnostic {
    pub fn error(code: impl Into<String>, message: impl Into<String>, span: Span) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
            file: None,
            span,
            hint: None,
        }
    }

    pub fn with_file(mut self, file: Option<&str>) -> Self {
        self.file = file.map(|s| s.to_string());
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn format_human(&self) -> String {
        let loc = match &self.file {
            Some(f) => format!("{}:{}:{}", f, self.span.line, self.span.col),
            None => format!("{}:{}", self.span.line, self.span.col),
        };
        let mut out = format!(
            "{}[{}]: {} ({})",
            self.severity.as_str(),
            self.code,
            self.message,
            loc
        );
        if let Some(hint) = &self.hint {
            out.push_str(&format!("\n  hint: {}", hint));
        }
        out
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_human())
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn format_json_report(ok: bool, diags: &[Diagnostic]) -> String {
    let mut out = String::new();
    out.push_str("{\"ok\":");
    out.push_str(if ok { "true" } else { "false" });
    out.push_str(",\"diagnostics\":[");
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"code\":");
        out.push_str(&json_escape(&d.code));
        out.push_str(",\"severity\":");
        out.push_str(&json_escape(d.severity.as_str()));
        out.push_str(",\"file\":");
        match &d.file {
            Some(f) => out.push_str(&json_escape(f)),
            None => out.push_str("null"),
        }
        out.push_str(&format!(
            ",\"line\":{},\"col\":{},\"end_col\":{},\"message\":",
            d.span.line, d.span.col, d.span.end_col
        ));
        out.push_str(&json_escape(&d.message));
        out.push_str(",\"hint\":");
        match &d.hint {
            Some(h) => out.push_str(&json_escape(h)),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}
