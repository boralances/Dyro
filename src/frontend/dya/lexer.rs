use crate::diag::{Diagnostic, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Fn,
    Struct,
    Enum,
    State,
    Style,
    View,
    El,
    Text,
    Use,
    Extern,
    Crate,
    Features,
    From,
    Async,
    Await,
    Match,
    Let,
    Mut,
    Own,
    Ref,
    MutRef,
    If,
    Else,
    For,
    In,
    While,
    Return,
    True,
    False,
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
    Semicolon,
    Comma,
    Dot,
    Arrow,
    FatArrow,
    Bang,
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
    AndAnd,
    OrOr,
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

pub fn lex_dya(src: &str, file: Option<&str>) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut diags = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1usize;
    let mut col = 1usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch == ' ' || ch == '\t' || ch == '\r' {
            i += 1;
            col += 1;
            continue;
        }
        if ch == '\n' {
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }

        let start_col = col;

        // String literal
        if ch == '"' {
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let c = chars[i];
                if c == '"' {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if c == '\\' && i + 1 < chars.len() {
                    i += 1;
                    col += 1;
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
                    col += 1;
                } else if c == '\n' {
                    break;
                } else {
                    s.push(c);
                    i += 1;
                    col += 1;
                }
            }
            if !closed {
                diags.push(
                    Diagnostic::error(
                        "E0001",
                        "unterminated string literal",
                        Span::new(line, start_col, col),
                    )
                    .with_file(file),
                );
            } else {
                tokens.push(Token {
                    kind: TokenKind::StrLit(s),
                    span: Span::new(line, start_col, col.saturating_sub(1)),
                });
            }
            continue;
        }

        // Number literal
        if ch.is_ascii_digit() {
            let start = i;
            let mut is_float = false;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
                col += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                is_float = true;
                i += 1;
                col += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                    col += 1;
                }
            }
            let text: String = chars[start..i].iter().collect();
            let span = Span::new(line, start_col, col.saturating_sub(1));
            if is_float {
                match text.parse::<f64>() {
                    Ok(v) => tokens.push(Token {
                        kind: TokenKind::FloatLit(v),
                        span,
                    }),
                    Err(_) => diags.push(
                        Diagnostic::error("E0001", format!("invalid float literal `{}`", text), span)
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
                        Diagnostic::error("E0001", format!("invalid integer literal `{}`", text), span)
                            .with_file(file),
                    ),
                }
            }
            continue;
        }

        // Identifier / keyword
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
                col += 1;
            }
            let text: String = chars[start..i].iter().collect();
            let span = Span::new(line, start_col, col.saturating_sub(1));
            let kind = match text.as_str() {
                "_" => TokenKind::Underscore,
                "fn" => TokenKind::Fn,
                "struct" => TokenKind::Struct,
                "enum" => TokenKind::Enum,
                "state" => TokenKind::State,
                "style" => TokenKind::Style,
                "view" => TokenKind::View,
                "el" => TokenKind::El,
                "text" => TokenKind::Text,
                "use" => TokenKind::Use,
                "extern" => TokenKind::Extern,
                "crate" => TokenKind::Crate,
                "features" => TokenKind::Features,
                "from" => TokenKind::From,
                "async" => TokenKind::Async,
                "await" => TokenKind::Await,
                "match" => TokenKind::Match,
                "let" => TokenKind::Let,
                "mut" => TokenKind::Mut,
                "own" => TokenKind::Own,
                "ref" => TokenKind::Ref,
                "mutref" => TokenKind::MutRef,
                "if" => TokenKind::If,
                "else" => TokenKind::Else,
                "for" => TokenKind::For,
                "in" => TokenKind::In,
                "while" => TokenKind::While,
                "return" => TokenKind::Return,
                "true" => TokenKind::True,
                "false" => TokenKind::False,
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

        // Two-char operators
        let next = chars.get(i + 1).copied();
        let two = match (ch, next) {
            (':', Some(':')) => Some(TokenKind::ColonColon),
            ('-', Some('>')) => Some(TokenKind::Arrow),
            ('=', Some('>')) => Some(TokenKind::FatArrow),
            ('=', Some('=')) => Some(TokenKind::EqEq),
            ('!', Some('=')) => Some(TokenKind::BangEq),
            ('<', Some('=')) => Some(TokenKind::LtEq),
            ('>', Some('=')) => Some(TokenKind::GtEq),
            ('&', Some('&')) => Some(TokenKind::AndAnd),
            ('|', Some('|')) => Some(TokenKind::OrOr),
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
                span: Span::new(line, start_col, start_col + 1),
            });
            i += 2;
            col += 2;
            continue;
        }

        // Single-char tokens
        let one = match ch {
            '(' => Some(TokenKind::LParen),
            ')' => Some(TokenKind::RParen),
            '{' => Some(TokenKind::LBrace),
            '}' => Some(TokenKind::RBrace),
            '[' => Some(TokenKind::LBracket),
            ']' => Some(TokenKind::RBracket),
            ':' => Some(TokenKind::Colon),
            ';' => Some(TokenKind::Semicolon),
            ',' => Some(TokenKind::Comma),
            '.' => Some(TokenKind::Dot),
            '!' => Some(TokenKind::Bang),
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
                span: Span::new(line, start_col, start_col),
            });
            i += 1;
            col += 1;
            continue;
        }

        diags.push(
            Diagnostic::error(
                "E0001",
                format!("unexpected character `{}`", ch),
                Span::point(line, start_col),
            )
            .with_file(file),
        );
        i += 1;
        col += 1;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::point(line, col),
    });

    if diags.is_empty() {
        Ok(tokens)
    } else {
        Err(diags)
    }
}
