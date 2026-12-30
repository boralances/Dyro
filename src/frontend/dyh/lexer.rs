use crate::diag::{Diagnostic, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Indentation
    Newline,
    Indent,
    Dedent,

    // Keywords
    Fn,
    Struct,
    Enum,
    State,
    Style,
    View,
    Text,
    Import,
    Extern,
    Crate,
    Features,
    From,
    Async,
    Await,
    Match,
    Mut,
    Own,
    If,
    Elif,
    Else,
    For,
    In,
    While,
    Return,
    True,
    False,
    And,
    Or,
    Not,
    List,
    MapKw,
    OptionKw,
    ResultKw,
    SomeKw,
    NoneKw,
    OkKw,
    ErrKw,
    IntKw,
    FloatKw,
    BoolKw,
    StrKw,
    VoidKw,
    Pure,
    Io,
    Dom,
    Underscore,
    CssRule(String),

    // Literals & Ident
    Ident(String),
    IntLit(i64),
    FloatLit(f64),
    StrLit(String),

    // Punctuation & Operators
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    ColonColon,
    Comma,
    Dot,
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Pipe,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,

    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex_dyh(src: &str, file: Option<&str>) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut diags = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut paren_depth: usize = 0;
    let mut style_block_indent: Option<usize> = None;

    let raw_lines: Vec<&str> = src.split('\n').collect();
    let total_lines = raw_lines.len();

    for (idx, raw_line) in raw_lines.iter().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let chars: Vec<char> = line.chars().collect();

        let mut i = 0;
        let mut indent = 0usize;
        while i < chars.len() {
            match chars[i] {
                ' ' => {
                    indent += 1;
                    i += 1;
                }
                '\t' => {
                    indent += 4;
                    i += 1;
                }
                _ => break,
            }
        }

        if i >= chars.len() || chars[i] == '#' {
            continue;
        }

        // If we are inside a `style:` block, emit raw CSS lines until indent drops back
        if let Some(base_indent) = style_block_indent {
            if indent > base_indent {
                let current = *indent_stack.last().unwrap();
                if indent > current {
                    indent_stack.push(indent);
                    tokens.push(Token {
                        kind: TokenKind::Indent,
                        span: Span::point(line_no, indent + 1),
                    });
                }
                let rule: String = chars[i..].iter().collect::<String>().trim_end().to_string();
                tokens.push(Token {
                    kind: TokenKind::CssRule(rule),
                    span: Span::new(line_no, i + 1, chars.len()),
                });
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    span: Span::point(line_no, chars.len() + 1),
                });
                continue;
            } else {
                style_block_indent = None;
            }
        }

        // Detect `style:` header line
        let trimmed_rest: String = chars[i..].iter().collect::<String>();
        let trimmed_no_comment = trimmed_rest.split('#').next().unwrap_or("").trim();
        if paren_depth == 0 && trimmed_no_comment == "style:" {
            let current = *indent_stack.last().unwrap();
            if indent < current {
                while indent_stack.len() > 1 && *indent_stack.last().unwrap() > indent {
                    indent_stack.pop();
                    tokens.push(Token {
                        kind: TokenKind::Dedent,
                        span: Span::point(line_no, indent + 1),
                    });
                }
            }
            tokens.push(Token {
                kind: TokenKind::Style,
                span: Span::new(line_no, i + 1, i + 5),
            });
            tokens.push(Token {
                kind: TokenKind::Colon,
                span: Span::point(line_no, i + 6),
            });
            tokens.push(Token {
                kind: TokenKind::Newline,
                span: Span::point(line_no, chars.len() + 1),
            });
            style_block_indent = Some(indent);
            continue;
        }

        if paren_depth == 0 {
            let current = *indent_stack.last().unwrap();
            if indent > current {
                indent_stack.push(indent);
                tokens.push(Token {
                    kind: TokenKind::Indent,
                    span: Span::point(line_no, indent + 1),
                });
            } else if indent < current {
                while indent_stack.len() > 1 && *indent_stack.last().unwrap() > indent {
                    indent_stack.pop();
                    tokens.push(Token {
                        kind: TokenKind::Dedent,
                        span: Span::point(line_no, indent + 1),
                    });
                }
                if *indent_stack.last().unwrap() != indent {
                    diags.push(
                        Diagnostic::error(
                            "E0001",
                            "inconsistent indentation level",
                            Span::point(line_no, indent + 1),
                        )
                        .with_file(file),
                    );
                }
            }
        }

        while i < chars.len() {
            let ch = chars[i];
            if ch == ' ' || ch == '\t' {
                i += 1;
                continue;
            }
            if ch == '#' {
                break;
            }
            let start_col = i + 1;

            if ch == '"' {
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    let c = chars[i];
                    if c == '"' {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if c == '\\' && i + 1 < chars.len() {
                        i += 1;
                        match chars[i] {
                            'n' => s.push('\n'),
                            'r' => s.push('\r'),
                            't' => s.push('\t'),
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            other => {
                                s.push('\\');
                                s.push(other);
                            }
                        }
                        i += 1;
                    } else {
                        s.push(c);
                        i += 1;
                    }
                }
                if !closed {
                    diags.push(
                        Diagnostic::error(
                            "E0001",
                            "unterminated string literal",
                            Span::new(line_no, start_col, i + 1),
                        )
                        .with_file(file),
                    );
                } else {
                    tokens.push(Token {
                        kind: TokenKind::StrLit(s),
                        span: Span::new(line_no, start_col, i),
                    });
                }
                continue;
            }

            if ch.is_ascii_digit() {
                let start = i;
                let mut is_float = false;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                    is_float = true;
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text: String = chars[start..i].iter().collect();
                let span = Span::new(line_no, start_col, i);
                if is_float {
                    match text.parse::<f64>() {
                        Ok(v) => tokens.push(Token {
                            kind: TokenKind::FloatLit(v),
                            span,
                        }),
                        Err(_) => diags.push(
                            Diagnostic::error(
                                "E0001",
                                format!("invalid float literal `{}`", text),
                                span,
                            )
                            .with_file(file),
                        ),
                    }
                } else {
                    match text.parse::<i64>() {
                        Ok(v) => tokens.push(Token {
                            kind: TokenKind::IntLit(v),
                            span,
                        }),
                        Err(_) => diags.push(
                            Diagnostic::error(
                                "E0001",
                                format!("invalid integer literal `{}`", text),
                                span,
                            )
                            .with_file(file),
                        ),
                    }
                }
                continue;
            }

            if ch.is_ascii_alphabetic() || ch == '_' {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                let span = Span::new(line_no, start_col, i);
                let kind = match text.as_str() {
                    "_" => TokenKind::Underscore,
                    "fn" => TokenKind::Fn,
                    "struct" => TokenKind::Struct,
                    "enum" => TokenKind::Enum,
                    "state" => TokenKind::State,
                    "style" => TokenKind::Style,
                    "view" => TokenKind::View,
                    "text" => TokenKind::Text,
                    "import" => TokenKind::Import,
                    "extern" => TokenKind::Extern,
                    "crate" => TokenKind::Crate,
                    "features" => TokenKind::Features,
                    "from" => TokenKind::From,
                    "async" => TokenKind::Async,
                    "await" => TokenKind::Await,
                    "match" => TokenKind::Match,
                    "mut" => TokenKind::Mut,
                    "own" => TokenKind::Own,
                    "if" => TokenKind::If,
                    "elif" => TokenKind::Elif,
                    "else" => TokenKind::Else,
                    "for" => TokenKind::For,
                    "in" => TokenKind::In,
                    "while" => TokenKind::While,
                    "return" => TokenKind::Return,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "and" => TokenKind::And,
                    "or" => TokenKind::Or,
                    "not" => TokenKind::Not,
                    "list" => TokenKind::List,
                    "Map" => TokenKind::MapKw,
                    "Option" => TokenKind::OptionKw,
                    "Result" => TokenKind::ResultKw,
                    "Some" => TokenKind::SomeKw,
                    "None" => TokenKind::NoneKw,
                    "Ok" => TokenKind::OkKw,
                    "Err" => TokenKind::ErrKw,
                    "int" => TokenKind::IntKw,
                    "float" => TokenKind::FloatKw,
                    "bool" => TokenKind::BoolKw,
                    "str" => TokenKind::StrKw,
                    "void" => TokenKind::VoidKw,
                    "pure" => TokenKind::Pure,
                    "io" => TokenKind::Io,
                    "dom" => TokenKind::Dom,
                    _ => TokenKind::Ident(text),
                };
                tokens.push(Token { kind, span });
                continue;
            }

            let next = chars.get(i + 1).copied();
            let two = match (ch, next) {
                (':', Some(':')) => Some(TokenKind::ColonColon),
                ('-', Some('>')) => Some(TokenKind::Arrow),
                ('=', Some('=')) => Some(TokenKind::EqEq),
                ('!', Some('=')) => Some(TokenKind::BangEq),
                ('<', Some('=')) => Some(TokenKind::LtEq),
                ('>', Some('=')) => Some(TokenKind::GtEq),
                ('&', Some('&')) => Some(TokenKind::And),
                ('|', Some('|')) => Some(TokenKind::Or),
                ('+', Some('=')) => Some(TokenKind::PlusEq),
                ('-', Some('=')) => Some(TokenKind::MinusEq),
                ('*', Some('=')) => Some(TokenKind::StarEq),
                ('/', Some('=')) => Some(TokenKind::SlashEq),
                ('%', Some('=')) => Some(TokenKind::PercentEq),
                _ => None,
            };
            if let Some(kind) = two {
                tokens.push(Token {
                    kind,
                    span: Span::new(line_no, start_col, start_col + 1),
                });
                i += 2;
                continue;
            }

            let one = match ch {
                '(' => {
                    paren_depth += 1;
                    Some(TokenKind::LParen)
                }
                ')' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    Some(TokenKind::RParen)
                }
                '{' => {
                    paren_depth += 1;
                    Some(TokenKind::LBrace)
                }
                '}' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    Some(TokenKind::RBrace)
                }
                '[' => {
                    paren_depth += 1;
                    Some(TokenKind::LBracket)
                }
                ']' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    Some(TokenKind::RBracket)
                }
                ':' => Some(TokenKind::Colon),
                ',' => Some(TokenKind::Comma),
                '.' => Some(TokenKind::Dot),
                '!' => Some(TokenKind::Not),
                '+' => Some(TokenKind::Plus),
                '-' => Some(TokenKind::Minus),
                '*' => Some(TokenKind::Star),
                '/' => Some(TokenKind::Slash),
                '%' => Some(TokenKind::Percent),
                '=' => Some(TokenKind::Eq),
                '<' => Some(TokenKind::Lt),
                '>' => Some(TokenKind::Gt),
                '|' => Some(TokenKind::Pipe),
                _ => None,
            };
            if let Some(kind) = one {
                tokens.push(Token {
                    kind,
                    span: Span::new(line_no, start_col, start_col),
                });
                i += 1;
                continue;
            }

            diags.push(
                Diagnostic::error(
                    "E0001",
                    format!("unexpected character `{}`", ch),
                    Span::point(line_no, start_col),
                )
                .with_file(file),
            );
            i += 1;
        }

        if paren_depth == 0 {
            tokens.push(Token {
                kind: TokenKind::Newline,
                span: Span::point(line_no, chars.len() + 1),
            });
        }
    }

    while indent_stack.len() > 1 {
        indent_stack.pop();
        tokens.push(Token {
            kind: TokenKind::Dedent,
            span: Span::point(total_lines + 1, 1),
        });
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::point(total_lines + 1, 1),
    });

    if diags.is_empty() {
        Ok(tokens)
    } else {
        Err(diags)
    }
}
