use crate::ast::*;
use crate::diag::{Diagnostic, Span};
use crate::frontend::dyh::lexer::{lex_dyh, Token, TokenKind};
use crate::ir::{AssignOp, BinOp, Effect, PassMode, Type, UnaryOp};

pub fn parse_dyh(src: &str, file: Option<&str>) -> Result<Module, Vec<Diagnostic>> {
    let tokens = lex_dyh(src, file)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        file: file.map(|s| s.to_string()),
        diags: Vec::new(),
    };
    let module = parser.parse_module();
    if parser.diags.is_empty() {
        Ok(module)
    } else {
        Err(parser.diags)
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    file: Option<String>,
    diags: Vec<Diagnostic>,
}

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn peek_n(&self, n: usize) -> &Token {
        self.tokens
            .get(self.pos + n)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn at(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn skip_newlines(&mut self) {
        while self.eat(&TokenKind::Newline) {}
    }

    fn error(&mut self, code: &str, msg: impl Into<String>, span: Span, hint: Option<&str>) {
        let mut d = Diagnostic::error(code, msg, span).with_file(self.file.as_deref());
        if let Some(h) = hint {
            d = d.with_hint(h);
        }
        self.diags.push(d);
    }

    fn expect(&mut self, kind: &TokenKind, desc: &str) -> Option<Token> {
        if self.at(kind) {
            Some(self.advance())
        } else {
            let tok = self.peek().clone();
            self.error(
                "E0002",
                format!("expected {}, found `{:?}`", desc, tok.kind),
                tok.span,
                None,
            );
            None
        }
    }

    fn expect_ident(&mut self, desc: &str) -> Option<(String, Span)> {
        let tok = self.peek().clone();
        if let TokenKind::Ident(name) = tok.kind {
            self.advance();
            Some((name, tok.span))
        } else {
            self.error(
                "E0002",
                format!("expected {}, found `{:?}`", desc, tok.kind),
                tok.span,
                None,
            );
            None
        }
    }

    fn expect_str_lit(&mut self, desc: &str) -> Option<(String, Span)> {
        let tok = self.peek().clone();
        if let TokenKind::StrLit(s) = tok.kind {
            self.advance();
            Some((s, tok.span))
        } else {
            self.error(
                "E0002",
                format!("expected {}, found `{:?}`", desc, tok.kind),
                tok.span,
                None,
            );
            None
        }
    }

    fn parse_path(&mut self, desc: &str) -> Option<(Vec<String>, Span)> {
        let (first, span) = self.expect_ident(desc)?;
        let mut segs = vec![first];
        while self.eat(&TokenKind::ColonColon) {
            let (seg, _) = self.expect_ident("path segment")?;
            segs.push(seg);
        }
        Some((segs, span))
    }

    fn parse_module(&mut self) -> Module {
        let mut imports = Vec::new();
        let mut extern_crates = Vec::new();
        let mut extern_fns = Vec::new();
        let mut extern_c_fns = Vec::new();
        let mut extern_js_fns = Vec::new();
        let mut states = Vec::new();
        let mut styles = Vec::new();
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut functions = Vec::new();
        let mut views = Vec::new();

        self.skip_newlines();
        while !self.at(&TokenKind::Eof) {
            match self.peek().kind {
                TokenKind::Import => {
                    if let Some(imp) = self.parse_import() {
                        imports.push(imp);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::State => {
                    if let Some(st) = self.parse_state() {
                        states.push(st);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::Style => {
                    if let Some(sty) = self.parse_style() {
                        styles.push(sty);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::View => {
                    if let Some(v) = self.parse_view() {
                        views.push(v);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::Extern => {
                    if self.peek_n(1).kind == TokenKind::Crate {
                        if let Some(ec) = self.parse_extern_crate() {
                            extern_crates.push(ec);
                        } else {
                            self.sync_top();
                        }
                    } else if self.peek_n(1).kind == TokenKind::Fn {
                        if let Some(ef) = self.parse_extern_fn() {
                            extern_fns.push(ef);
                        } else {
                            self.sync_top();
                        }
                    } else if matches!(self.peek_n(1).kind, TokenKind::Ident(ref s) if s == "js") {
                        if let Some(ejf) = self.parse_extern_js_fn() {
                            extern_js_fns.push(ejf);
                        } else {
                            self.sync_top();
                        }
                    } else if matches!(self.peek_n(1).kind, TokenKind::StrLit(ref s) if s == "C") {
                        if let Some(ecf) = self.parse_extern_c_fn() {
                            extern_c_fns.push(ecf);
                        } else {
                            self.sync_top();
                        }
                    } else {
                        let tok = self.advance();
                        self.error(
                            "E0002",
                            "expected `crate`, `fn`, or `\"C\"` after `extern`",
                            tok.span,
                            None,
                        );
                        self.sync_top();
                    }
                }
                TokenKind::Struct => {
                    if let Some(s) = self.parse_struct() {
                        structs.push(s);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::Enum => {
                    if let Some(e) = self.parse_enum() {
                        enums.push(e);
                    } else {
                        self.sync_top();
                    }
                }
                TokenKind::Async | TokenKind::Fn => {
                    if let Some(f) = self.parse_fn() {
                        functions.push(f);
                    } else {
                        self.sync_top();
                    }
                }
                _ => {
                    let tok = self.advance();
                    self.error(
                        "E0002",
                        format!("unexpected token `{:?}` at top level", tok.kind),
                        tok.span,
                        Some("top-level items in .dyh must start with `import`, `extern`, `struct`, `enum`, or `fn`"),
                    );
                }
            }
            self.skip_newlines();
        }
        Module {
            imports,
            extern_crates,
            extern_fns,
            extern_c_fns,
            extern_js_fns,
            states,
            styles,
            structs,
            enums,
            functions,
            views,
        }
    }

    fn sync_top(&mut self) {
        while !self.at(&TokenKind::Eof)
            && !self.at(&TokenKind::Fn)
            && !self.at(&TokenKind::Struct)
            && !self.at(&TokenKind::Enum)
            && !self.at(&TokenKind::State)
            && !self.at(&TokenKind::Style)
            && !self.at(&TokenKind::View)
            && !self.at(&TokenKind::Import)
            && !self.at(&TokenKind::Extern)
        {
            self.advance();
        }
    }

    fn parse_state(&mut self) -> Option<StateDecl> {
        let start = self.expect(&TokenKind::State, "`state`")?.span;
        let (name, _) = self.expect_ident("state variable name")?;
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "`=`")?;
        let init = self.parse_expr()?;
        self.eat(&TokenKind::Newline);
        Some(StateDecl {
            name,
            ty,
            init,
            span: start,
        })
    }

    fn parse_style(&mut self) -> Option<StyleDecl> {
        let start = self.expect(&TokenKind::Style, "`style`")?.span;
        self.expect(&TokenKind::Colon, "`:`")?;
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented style rules")?;
        let mut rules = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            if let TokenKind::CssRule(rule) = self.peek().kind.clone() {
                self.advance();
                rules.push(rule);
                self.eat(&TokenKind::Newline);
            } else {
                let tok = self.advance();
                self.error(
                    "E0002",
                    format!("expected CSS rule in `style:` block, found `{:?}`", tok.kind),
                    tok.span,
                    None,
                );
            }
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(StyleDecl { rules, span: start })
    }

    fn parse_view(&mut self) -> Option<ViewDecl> {
        let start = self.expect(&TokenKind::View, "`view`")?.span;
        let (name, _) = self.expect_ident("view name")?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let mode = if self.eat(&TokenKind::Mut) {
                Some(PassMode::MutRef)
            } else if self.eat(&TokenKind::Own) {
                Some(PassMode::Own)
            } else {
                None
            };
            let (pname, pspan) = self.expect_ident("view parameter name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            params.push(Param {
                name: pname,
                mode,
                ty,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        self.expect(&TokenKind::Colon, "`:`")?;
        let body = self.parse_ui_block()?;
        Some(ViewDecl {
            name,
            params,
            body,
            span: start,
        })
    }

    fn parse_ui_block(&mut self) -> Option<Vec<UiNode>> {
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented UI block")?;
        let mut nodes = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            if let Some(node) = self.parse_ui_node() {
                nodes.push(node);
            } else {
                while !self.at(&TokenKind::Newline)
                    && !self.at(&TokenKind::Dedent)
                    && !self.at(&TokenKind::Eof)
                {
                    self.advance();
                }
                self.eat(&TokenKind::Newline);
            }
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(nodes)
    }

    fn parse_ui_node(&mut self) -> Option<UiNode> {
        let span = self.peek().span;
        match self.peek().kind.clone() {
            TokenKind::Text => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                self.eat(&TokenKind::Newline);
                Some(UiNode {
                    kind: UiNodeKind::Text(expr),
                    span,
                })
            }
            TokenKind::For => {
                self.advance();
                let var_mode = self.parse_binding_mode();
                let (var, _) = self.expect_ident("loop variable")?;
                self.expect(&TokenKind::In, "`in`")?;
                let iter = self.parse_expr()?;
                self.expect(&TokenKind::Colon, "`:`")?;
                let body = self.parse_ui_block()?;
                Some(UiNode {
                    kind: UiNodeKind::For {
                        var,
                        var_mode,
                        var_ty: None,
                        iter,
                        body,
                    },
                    span,
                })
            }
            TokenKind::If => {
                self.advance();
                let cond = self.parse_expr()?;
                self.expect(&TokenKind::Colon, "`:`")?;
                let then_nodes = self.parse_ui_block()?;
                self.skip_newlines();
                let else_nodes = if self.eat(&TokenKind::Else) {
                    self.expect(&TokenKind::Colon, "`:`")?;
                    self.parse_ui_block()?
                } else {
                    Vec::new()
                };
                Some(UiNode {
                    kind: UiNodeKind::If {
                        cond,
                        then_nodes,
                        else_nodes,
                    },
                    span,
                })
            }
            TokenKind::Ident(tag) => {
                self.advance();
                if tag == "slot" {
                    self.expect(&TokenKind::LParen, "`(`")?;
                    self.expect(&TokenKind::RParen, "`)`")?;
                    self.eat(&TokenKind::Newline);
                    return Some(UiNode {
                        kind: UiNodeKind::Slot,
                        span,
                    });
                }
                let is_component = tag == "render"
                    || tag.starts_with("ui_")
                    || tag.chars().next().is_some_and(|c| c.is_ascii_uppercase());
                if is_component {
                    let comp_name = if tag == "render" {
                        self.expect_ident("component name")?.0
                    } else {
                        tag
                    };
                    self.expect(&TokenKind::LParen, "`(`")?;
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let aspan = self.peek().span;
                        let expr = self.parse_expr()?;
                        args.push(CallArg {
                            mode: None,
                            expr,
                            span: aspan,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                    let children = if self.eat(&TokenKind::Colon) {
                        self.parse_ui_block()?
                    } else {
                        self.eat(&TokenKind::Newline);
                        Vec::new()
                    };
                    return Some(UiNode {
                        kind: UiNodeKind::ComponentCall {
                            name: comp_name,
                            args,
                            children,
                        },
                        span,
                    });
                }
                let mut attrs = Vec::new();
                let mut events = Vec::new();
                if self.eat(&TokenKind::LParen) {
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let (aname, aspan) = self.expect_ident("attribute or event name")?;
                        self.expect(&TokenKind::Eq, "`=`")?;
                        if aname.starts_with("on_") {
                            let (handler, _) = self.expect_ident("event handler name")?;
                            events.push(UiEvent {
                                event: aname,
                                handler,
                                span: aspan,
                            });
                        } else {
                            let value = self.parse_expr()?;
                            attrs.push(UiAttr {
                                name: aname,
                                value,
                                span: aspan,
                            });
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                }
                let children = if self.eat(&TokenKind::Colon) {
                    self.parse_ui_block()?
                } else {
                    self.eat(&TokenKind::Newline);
                    Vec::new()
                };
                Some(UiNode {
                    kind: UiNodeKind::Element {
                        tag,
                        attrs,
                        events,
                        children,
                    },
                    span,
                })
            }
            _ => {
                let tok = self.peek().clone();
                self.error(
                    "E0002",
                    format!("expected UI element, `text`, `for`, or `if`, found `{:?}`", tok.kind),
                    tok.span,
                    None,
                );
                None
            }
        }
    }

    fn parse_import(&mut self) -> Option<ImportDecl> {
        let start = self.expect(&TokenKind::Import, "`import`")?.span;
        let (path, _) = self.parse_path("module path")?;
        self.eat(&TokenKind::Newline);
        Some(ImportDecl { path, span: start })
    }

    fn parse_extern_crate(&mut self) -> Option<ExternCrateDecl> {
        let start = self.expect(&TokenKind::Extern, "`extern`")?.span;
        self.expect(&TokenKind::Crate, "`crate`")?;
        let (name, _) = self.expect_ident("crate name")?;
        self.expect(&TokenKind::Eq, "`=`")?;
        let (version, _) = self.expect_str_lit("crate version string")?;
        let mut features = Vec::new();
        if self.eat(&TokenKind::Features) {
            self.expect(&TokenKind::LBracket, "`[`")?;
            while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
                let (feat, _) = self.expect_str_lit("feature string")?;
                features.push(feat);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RBracket, "`]`")?;
        }
        self.eat(&TokenKind::Newline);
        Some(ExternCrateDecl {
            name,
            version,
            features,
            span: start,
        })
    }

    fn parse_extern_fn(&mut self) -> Option<ExternFnDecl> {
        let start = self.expect(&TokenKind::Extern, "`extern`")?.span;
        self.expect(&TokenKind::Fn, "`fn`")?;
        let (path, _) = self.parse_path("extern function path")?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let mode = if self.eat(&TokenKind::Mut) {
                Some(PassMode::MutRef)
            } else if self.eat(&TokenKind::Own) {
                Some(PassMode::Own)
            } else {
                None
            };
            let (pname, pspan) = self.expect_ident("parameter name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            params.push(Param {
                name: pname,
                mode,
                ty,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        let ret_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let effect = if self.eat(&TokenKind::Not) {
            match self.peek().kind {
                TokenKind::Pure => {
                    self.advance();
                    Some(Effect::Pure)
                }
                TokenKind::Io => {
                    self.advance();
                    Some(Effect::Io)
                }
                TokenKind::Dom => {
                    self.advance();
                    Some(Effect::Dom)
                }
                _ => {
                    let tok = self.peek().clone();
                    self.error("E0002", "expected `pure`, `io`, or `dom` after `!`", tok.span, None);
                    return None;
                }
            }
        } else {
            None
        };
        self.eat(&TokenKind::Newline);
        Some(ExternFnDecl {
            path,
            params,
            ret_type,
            effect,
            span: start,
        })
    }

    fn parse_extern_c_fn(&mut self) -> Option<ExternCFnDecl> {
        let start = self.expect(&TokenKind::Extern, "`extern`")?.span;
        let (abi, _) = self.expect_str_lit("\"C\"")?;
        if abi != "C" {
            self.error("E0002", format!("unsupported ABI `\"{}\"` (expected `\"C\"`)", abi), start, None);
            return None;
        }
        let lib = if self.eat(&TokenKind::From) {
            let (l, _) = self.expect_str_lit("library name string")?;
            Some(l)
        } else {
            None
        };
        self.expect(&TokenKind::Fn, "`fn`")?;
        let (name, _) = self.expect_ident("extern C function name")?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let mode = if self.eat(&TokenKind::Mut) {
                Some(PassMode::MutRef)
            } else if self.eat(&TokenKind::Own) {
                Some(PassMode::Own)
            } else {
                None
            };
            let (pname, pspan) = self.expect_ident("parameter name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            params.push(Param {
                name: pname,
                mode,
                ty,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        let ret_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let effect = if self.eat(&TokenKind::Not) {
            match self.peek().kind {
                TokenKind::Pure => {
                    self.advance();
                    Some(Effect::Pure)
                }
                TokenKind::Io => {
                    self.advance();
                    Some(Effect::Io)
                }
                _ => {
                    let tok = self.peek().clone();
                    self.error("E0002", "expected `pure` or `io` after `!`", tok.span, None);
                    return None;
                }
            }
        } else {
            None
        };
        self.eat(&TokenKind::Newline);
        Some(ExternCFnDecl {
            lib,
            name,
            params,
            ret_type,
            effect,
            span: start,
        })
    }

    fn parse_extern_js_fn(&mut self) -> Option<ExternJsFnDecl> {
        let start = self.expect(&TokenKind::Extern, "`extern`")?.span;
        let (kw, kw_span) = self.expect_ident("`js`")?;
        if kw != "js" {
            self.error("E0002", format!("expected `js`, found `{}`", kw), kw_span, None);
            return None;
        }
        self.expect(&TokenKind::From, "`from`")?;
        let (module, _) = self.expect_str_lit("ES module URL or path")?;
        self.expect(&TokenKind::Fn, "`fn`")?;
        let (name, _) = self.expect_ident("extern js function name")?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let mode = if self.eat(&TokenKind::Mut) {
                Some(PassMode::MutRef)
            } else if self.eat(&TokenKind::Own) {
                Some(PassMode::Own)
            } else {
                None
            };
            let (pname, pspan) = self.expect_ident("parameter name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            params.push(Param {
                name: pname,
                mode,
                ty,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        let ret_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        let effect = if self.eat(&TokenKind::Not) {
            if self.eat(&TokenKind::Dom) {
                Some(Effect::Dom)
            } else {
                let tok = self.peek().clone();
                self.error("E0002", "expected `dom` after `!` on `extern js`", tok.span, None);
                return None;
            }
        } else {
            None
        };
        self.eat(&TokenKind::Newline);
        Some(ExternJsFnDecl {
            module,
            name,
            params,
            ret_type,
            effect,
            span: start,
        })
    }

    fn parse_enum(&mut self) -> Option<EnumDecl> {
        let start = self.expect(&TokenKind::Enum, "`enum`")?.span;
        let (name, _) = self.expect_ident("enum name")?;
        self.expect(&TokenKind::Colon, "`:`")?;
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented enum body")?;
        let mut variants = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            let (vname, vspan) = self.expect_ident("variant name")?;
            let mut fields = Vec::new();
            if self.eat(&TokenKind::LParen) {
                while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                    fields.push(self.parse_type()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen, "`)`")?;
            }
            variants.push(EnumVariant {
                name: vname,
                fields,
                span: vspan,
            });
            self.eat(&TokenKind::Newline);
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(EnumDecl {
            name,
            variants,
            span: start,
        })
    }

    fn parse_struct(&mut self) -> Option<StructDecl> {
        let start = self.expect(&TokenKind::Struct, "`struct`")?.span;
        let (name, _) = self.expect_ident("struct name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented struct body")?;
        let mut fields = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            let (fname, fspan) = self.expect_ident("field name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            fields.push(FieldDecl {
                name: fname,
                ty,
                span: fspan,
            });
            self.eat(&TokenKind::Newline);
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(StructDecl {
            name,
            type_params,
            fields,
            span: start,
        })
    }

    fn parse_type_params(&mut self) -> Option<Vec<String>> {
        let mut params = Vec::new();
        if self.eat(&TokenKind::Lt) {
            while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Eof) {
                let (tp, _) = self.expect_ident("type parameter")?;
                params.push(tp);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "`>`")?;
        }
        Some(params)
    }

    fn looks_like_generic_args(&self) -> bool {
        if !self.at(&TokenKind::Lt) {
            return false;
        }
        let mut depth = 0usize;
        let mut i = self.pos;
        while i < self.tokens.len() {
            match &self.tokens[i].kind {
                TokenKind::Lt => depth += 1,
                TokenKind::Gt => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let next = self.tokens.get(i + 1).map(|t| &t.kind);
                        return matches!(next, Some(TokenKind::LParen | TokenKind::LBrace));
                    }
                }
                TokenKind::Ident(_)
                | TokenKind::ColonColon
                | TokenKind::IntKw
                | TokenKind::FloatKw
                | TokenKind::BoolKw
                | TokenKind::StrKw
                | TokenKind::VoidKw
                | TokenKind::List
                | TokenKind::MapKw
                | TokenKind::OptionKw
                | TokenKind::ResultKw
                | TokenKind::LBracket
                | TokenKind::RBracket
                | TokenKind::Comma => {}
                _ => return false,
            }
            i += 1;
        }
        false
    }

    fn parse_type_args_angle(&mut self) -> Option<Vec<Type>> {
        let mut args = Vec::new();
        if self.eat(&TokenKind::Lt) {
            while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Eof) {
                args.push(self.parse_type()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Gt, "`>`")?;
        }
        Some(args)
    }

    fn parse_fn(&mut self) -> Option<FnDecl> {
        let is_async = self.eat(&TokenKind::Async);
        let start = self.expect(&TokenKind::Fn, "`fn`")?.span;
        let (name, _) = self.expect_ident("function name")?;
        let type_params = self.parse_type_params()?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let mode = if self.eat(&TokenKind::Mut) {
                Some(PassMode::MutRef)
            } else if self.eat(&TokenKind::Own) {
                Some(PassMode::Own)
            } else {
                None
            };
            let (pname, pspan) = self.expect_ident("parameter name")?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            params.push(Param {
                name: pname,
                mode,
                ty,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;

        let ret_type = if self.eat(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(&TokenKind::Colon, "`:`")?;
        let body = self.parse_block()?;
        Some(FnDecl {
            name,
            is_async,
            type_params,
            params,
            ret_type,
            effect: None,
            body,
            span: start,
        })
    }

    fn parse_type(&mut self) -> Option<Type> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::IntKw => {
                self.advance();
                Some(Type::Int)
            }
            TokenKind::FloatKw => {
                self.advance();
                Some(Type::Float)
            }
            TokenKind::BoolKw => {
                self.advance();
                Some(Type::Bool)
            }
            TokenKind::StrKw => {
                self.advance();
                Some(Type::Str)
            }
            TokenKind::VoidKw => {
                self.advance();
                Some(Type::Void)
            }
            TokenKind::List => {
                self.advance();
                self.expect(&TokenKind::LBracket, "`[`")?;
                let inner = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "`]`")?;
                Some(Type::List(Box::new(inner)))
            }
            TokenKind::MapKw => {
                self.advance();
                self.expect(&TokenKind::LBracket, "`[`")?;
                let k = self.parse_type()?;
                self.expect(&TokenKind::Comma, "`,`")?;
                let v = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "`]`")?;
                Some(Type::Map(Box::new(k), Box::new(v)))
            }
            TokenKind::OptionKw => {
                self.advance();
                self.expect(&TokenKind::LBracket, "`[`")?;
                let inner = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "`]`")?;
                Some(Type::Option(Box::new(inner)))
            }
            TokenKind::ResultKw => {
                self.advance();
                self.expect(&TokenKind::LBracket, "`[`")?;
                let ok_ty = self.parse_type()?;
                self.expect(&TokenKind::Comma, "`,`")?;
                let err_ty = self.parse_type()?;
                self.expect(&TokenKind::RBracket, "`]`")?;
                Some(Type::Result(Box::new(ok_ty), Box::new(err_ty)))
            }
            TokenKind::Ident(first) => {
                self.advance();
                let mut name = first;
                while self.eat(&TokenKind::ColonColon) {
                    let (seg, _) = self.expect_ident("type name")?;
                    name.push_str("::");
                    name.push_str(&seg);
                }
                if self.eat(&TokenKind::LBracket) {
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
                        args.push(self.parse_type()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RBracket, "`]`")?;
                    Some(Type::GenericStruct(name, args))
                } else if self.at(&TokenKind::Lt) {
                    let args = self.parse_type_args_angle()?;
                    Some(Type::GenericStruct(name, args))
                } else {
                    Some(Type::Struct(name))
                }
            }
            _ => {
                self.error(
                    "E0002",
                    format!("expected type, found `{:?}`", tok.kind),
                    tok.span,
                    None,
                );
                None
            }
        }
    }

    fn parse_block(&mut self) -> Option<Vec<Stmt>> {
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented block")?;
        let mut stmts = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            // Contextual marker: pass() and pass = ... remain ordinary expressions.
            if matches!(&self.peek().kind, TokenKind::Ident(s) if s == "pass")
                && self.peek_n(1).kind == TokenKind::Newline
                && stmts.is_empty() && self.peek_n(2).kind == TokenKind::Dedent
            {
                self.advance();
                self.advance();
                break;
            }
            if let Some(stmt) = self.parse_stmt() {
                stmts.push(stmt);
            } else {
                while !self.at(&TokenKind::Newline)
                    && !self.at(&TokenKind::Dedent)
                    && !self.at(&TokenKind::Eof)
                {
                    self.advance();
                }
                self.eat(&TokenKind::Newline);
            }
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(stmts)
    }

    fn parse_stmt(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        match self.peek().kind {
            TokenKind::If => self.parse_if(),
            TokenKind::Match => self.parse_match(),
            TokenKind::For => self.parse_for(),
            TokenKind::While => self.parse_while(),
            TokenKind::Return => {
                self.advance();
                if self.eat(&TokenKind::Newline) || self.at(&TokenKind::Dedent) {
                    Some(Stmt {
                        kind: StmtKind::Return(None),
                        span,
                    })
                } else {
                    let expr = self.parse_expr()?;
                    self.eat(&TokenKind::Newline);
                    Some(Stmt {
                        kind: StmtKind::Return(Some(expr)),
                        span,
                    })
                }
            }
            _ => {
                if let TokenKind::Ident(name) = self.peek().kind.clone() {
                    if self.peek_n(1).kind == TokenKind::Colon {
                        self.advance();
                        self.advance();
                        let ty = self.parse_type()?;
                        self.expect(&TokenKind::Eq, "`=`")?;
                        let init = self.parse_expr()?;
                        self.eat(&TokenKind::Newline);
                        return Some(Stmt {
                            kind: StmtKind::Let {
                                name,
                                mutability: None,
                                ty: Some(ty),
                                init,
                            },
                            span,
                        });
                    }
                    if self.peek_n(1).kind == TokenKind::Eq {
                        self.advance();
                        self.advance();
                        let init = self.parse_expr()?;
                        self.eat(&TokenKind::Newline);
                        return Some(Stmt {
                            kind: StmtKind::Let {
                                name,
                                mutability: None,
                                ty: None,
                                init,
                            },
                            span,
                        });
                    }
                }

                let expr = self.parse_expr()?;
                if let Some(op) = self.peek_assign_op() {
                    self.advance();
                    let target = match expr.kind {
                        ExprKind::Var(name) => AssignTarget::Var(name),
                        ExprKind::FieldAccess { object, field } => {
                            if let ExprKind::Var(obj_name) = object.kind {
                                AssignTarget::Field {
                                    object: obj_name,
                                    field,
                                }
                            } else {
                                self.error(
                                    "E0002",
                                    "assignment target field base must be a variable",
                                    expr.span,
                                    None,
                                );
                                return None;
                            }
                        }
                        ExprKind::Index { list, index } => {
                            if let ExprKind::Var(list_name) = list.kind {
                                AssignTarget::Index {
                                    list: list_name,
                                    index: *index,
                                }
                            } else {
                                self.error(
                                    "E0002",
                                    "assignment target index base must be a variable",
                                    expr.span,
                                    None,
                                );
                                return None;
                            }
                        }
                        _ => {
                            self.error("E0002", "invalid assignment target", expr.span, None);
                            return None;
                        }
                    };
                    let value = self.parse_expr()?;
                    self.eat(&TokenKind::Newline);
                    Some(Stmt {
                        kind: StmtKind::Assign { target, op, value },
                        span,
                    })
                } else {
                    self.eat(&TokenKind::Newline);
                    Some(Stmt {
                        kind: StmtKind::ExprStmt(expr),
                        span,
                    })
                }
            }
        }
    }

    fn parse_binding_mode(&mut self) -> Option<PassMode> {
        if self.eat(&TokenKind::Own) {
            Some(PassMode::Own)
        } else if self.eat(&TokenKind::Mut) {
            Some(PassMode::MutRef)
        } else if matches!(&self.peek().kind, TokenKind::Ident(s) if s == "ref")
            && matches!(self.peek_n(1).kind, TokenKind::Ident(_))
        {
            self.advance();
            Some(PassMode::Ref)
        } else {
            None
        }
    }

    fn parse_match(&mut self) -> Option<Stmt> {
        let span = self.expect(&TokenKind::Match, "`match`")?.span;
        let scrutinee_mode = self.parse_binding_mode();
        let scrutinee = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        self.expect(&TokenKind::Newline, "newline")?;
        self.expect(&TokenKind::Indent, "indented match arms")?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::Dedent) && !self.at(&TokenKind::Eof) {
            self.skip_newlines();
            if self.at(&TokenKind::Dedent) || self.at(&TokenKind::Eof) {
                break;
            }
            let arm_span = self.peek().span;
            let pattern = self.parse_pattern()?;
            self.expect(&TokenKind::Colon, "`:`")?;
            let body = self.parse_block()?;
            arms.push(MatchArm {
                pattern,
                body,
                span: arm_span,
            });
        }
        self.expect(&TokenKind::Dedent, "dedent")?;
        Some(Stmt {
            kind: StmtKind::Match {
                scrutinee,
                scrutinee_mode,
                arms,
            },
            span,
        })
    }

    fn parse_pattern(&mut self) -> Option<Pattern> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Underscore => {
                self.advance();
                Some(Pattern::Wildcard)
            }
            TokenKind::NoneKw => {
                self.advance();
                Some(Pattern::None)
            }
            TokenKind::SomeKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let mode = self.parse_binding_mode();
                let (name, span) = self.expect_ident("pattern binding")?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Pattern::Some(PatternBinding {
                    name,
                    mode,
                    ty: None,
                    span,
                }))
            }
            TokenKind::OkKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let mode = self.parse_binding_mode();
                let (name, span) = self.expect_ident("pattern binding")?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Pattern::Ok(PatternBinding {
                    name,
                    mode,
                    ty: None,
                    span,
                }))
            }
            TokenKind::ErrKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let mode = self.parse_binding_mode();
                let (name, span) = self.expect_ident("pattern binding")?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Pattern::Err(PatternBinding {
                    name,
                    mode,
                    ty: None,
                    span,
                }))
            }
            TokenKind::IntLit(v) => {
                self.advance();
                Some(Pattern::IntLit(v))
            }
            TokenKind::True => {
                self.advance();
                Some(Pattern::BoolLit(true))
            }
            TokenKind::False => {
                self.advance();
                Some(Pattern::BoolLit(false))
            }
            TokenKind::StrLit(s) => {
                self.advance();
                Some(Pattern::StrLit(s))
            }
            TokenKind::Ident(_) => {
                let (segs, pspan) = self.parse_path("enum variant pattern")?;
                if segs.len() < 2 {
                    self.error(
                        "E0002",
                        "enum pattern must be qualified as `EnumName::Variant`",
                        pspan,
                        None,
                    );
                    return None;
                }
                let variant = segs.last().unwrap().clone();
                let enum_name = segs[..segs.len() - 1].join("::");
                let mut bindings = Vec::new();
                if self.eat(&TokenKind::LParen) {
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let mode = self.parse_binding_mode();
                        let (bname, bspan) = self.expect_ident("pattern binding")?;
                        bindings.push(PatternBinding {
                            name: bname,
                            mode,
                            ty: None,
                            span: bspan,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                }
                Some(Pattern::EnumVariant {
                    enum_name,
                    variant,
                    bindings,
                })
            }
            _ => {
                self.error(
                    "E0002",
                    format!("expected match pattern, found `{:?}`", tok.kind),
                    tok.span,
                    None,
                );
                None
            }
        }
    }

    fn peek_assign_op(&self) -> Option<AssignOp> {
        match self.peek().kind {
            TokenKind::Eq => Some(AssignOp::Assign),
            TokenKind::PlusEq => Some(AssignOp::AddAssign),
            TokenKind::MinusEq => Some(AssignOp::SubAssign),
            TokenKind::StarEq => Some(AssignOp::MulAssign),
            TokenKind::SlashEq => Some(AssignOp::DivAssign),
            TokenKind::PercentEq => Some(AssignOp::ModAssign),
            _ => None,
        }
    }

    fn parse_if(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        if !self.eat(&TokenKind::If) && !self.eat(&TokenKind::Elif) {
            self.error("E0002", "expected `if` or `elif`", span, None);
            return None;
        }
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        let then_body = self.parse_block()?;
        self.skip_newlines();
        let else_body = if self.at(&TokenKind::Elif) {
            vec![self.parse_if()?]
        } else if self.eat(&TokenKind::Else) {
            self.expect(&TokenKind::Colon, "`:`")?;
            self.parse_block()?
        } else {
            Vec::new()
        };
        Some(Stmt {
            kind: StmtKind::If {
                cond,
                then_body,
                else_body,
            },
            span,
        })
    }

    fn parse_for(&mut self) -> Option<Stmt> {
        let span = self.expect(&TokenKind::For, "`for`")?.span;
        let var_mode = self.parse_binding_mode();
        let (var, _) = self.expect_ident("loop variable")?;
        self.expect(&TokenKind::In, "`in`")?;
        let iter = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        let body = self.parse_block()?;
        Some(Stmt {
            kind: StmtKind::ForIn {
                var,
                var_mode,
                var_ty: None,
                iter,
                body,
            },
            span,
        })
    }

    fn parse_while(&mut self) -> Option<Stmt> {
        let span = self.expect(&TokenKind::While, "`while`")?.span;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "`:`")?;
        let body = self.parse_block()?;
        Some(Stmt {
            kind: StmtKind::While { cond, body },
            span,
        })
    }

    fn parse_expr(&mut self) -> Option<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Option<Expr> {
        let mut left = self.parse_and()?;
        while self.eat(&TokenKind::Or) {
            let right = self.parse_and()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op: BinOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_and(&mut self) -> Option<Expr> {
        let mut left = self.parse_equality()?;
        while self.eat(&TokenKind::And) {
            let right = self.parse_equality()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op: BinOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_equality(&mut self) -> Option<Expr> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_comparison(&mut self) -> Option<Expr> {
        let mut left = self.parse_term()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::Le,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_term()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_term(&mut self) -> Option<Expr> {
        let mut left = self.parse_factor()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_factor()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_factor(&mut self) -> Option<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        let span = self.peek().span;
        if self.eat(&TokenKind::Minus) {
            let expr = self.parse_unary()?;
            return Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                },
                span,
            });
        }
        if self.eat(&TokenKind::Not) {
            let expr = self.parse_unary()?;
            return Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                },
                span,
            });
        }
        if self.eat(&TokenKind::Await) {
            let expr = self.parse_unary()?;
            return Some(Expr {
                kind: ExprKind::Await(Box::new(expr)),
                span,
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Option<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.eat(&TokenKind::Dot) {
                let (field, _) = self.expect_ident("field or method name")?;
                let span = expr.span;
                if self.eat(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let arg_span = self.peek().span;
                        let arg_expr = self.parse_expr()?;
                        args.push(CallArg {
                            mode: None,
                            expr: arg_expr,
                            span: arg_span,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                    expr = Expr {
                        kind: ExprKind::MethodCall {
                            receiver: Box::new(expr),
                            method: field,
                            args,
                        },
                        span,
                    };
                } else {
                    expr = Expr {
                        kind: ExprKind::FieldAccess {
                            object: Box::new(expr),
                            field,
                        },
                        span,
                    };
                }
            } else if self.eat(&TokenKind::LBracket) {
                let index = self.parse_expr()?;
                self.expect(&TokenKind::RBracket, "`]`")?;
                let span = expr.span;
                expr = Expr {
                    kind: ExprKind::Index {
                        list: Box::new(expr),
                        index: Box::new(index),
                    },
                    span,
                };
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::IntLit(v) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::IntLit(v),
                    span: tok.span,
                })
            }
            TokenKind::FloatLit(v) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::FloatLit(v),
                    span: tok.span,
                })
            }
            TokenKind::True => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::BoolLit(true),
                    span: tok.span,
                })
            }
            TokenKind::False => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::BoolLit(false),
                    span: tok.span,
                })
            }
            TokenKind::StrLit(s) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::StrLit(s),
                    span: tok.span,
                })
            }
            TokenKind::SomeKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Expr {
                    kind: ExprKind::Some(Box::new(inner)),
                    span: tok.span,
                })
            }
            TokenKind::NoneKw => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::None { ty_arg: None },
                    span: tok.span,
                })
            }
            TokenKind::OkKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Expr {
                    kind: ExprKind::Ok {
                        ok_ty: None,
                        err_ty: None,
                        expr: Box::new(inner),
                    },
                    span: tok.span,
                })
            }
            TokenKind::ErrKw => {
                self.advance();
                self.expect(&TokenKind::LParen, "`(`")?;
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(Expr {
                    kind: ExprKind::Err {
                        ok_ty: None,
                        err_ty: None,
                        expr: Box::new(inner),
                    },
                    span: tok.span,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Some(inner)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
                    items.push(self.parse_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RBracket, "`]`")?;
                Some(Expr {
                    kind: ExprKind::ListLit(items),
                    span: tok.span,
                })
            }
            TokenKind::Pipe => {
                self.advance();
                let mut params = Vec::new();
                while !self.at(&TokenKind::Pipe) && !self.at(&TokenKind::Eof) {
                    let (pname, pspan) = self.expect_ident("closure parameter")?;
                    params.push(ClosureParam {
                        name: pname,
                        mode: None,
                        ty: None,
                        span: pspan,
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::Pipe, "`|`")?;
                let body_expr = self.parse_expr()?;
                let body_span = body_expr.span;
                Some(Expr {
                    kind: ExprKind::Closure {
                        params,
                        ret_type: None,
                        effect: None,
                        body: vec![Stmt {
                            kind: StmtKind::Return(Some(body_expr)),
                            span: body_span,
                        }],
                    },
                    span: tok.span,
                })
            }
            TokenKind::LBrace => {
                self.advance();
                let mut entries = Vec::new();
                while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                    let key = self.parse_expr()?;
                    self.expect(&TokenKind::Colon, "`:`")?;
                    let val = self.parse_expr()?;
                    entries.push((key, val));
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RBrace, "`}`")?;
                Some(Expr {
                    kind: ExprKind::MapLit {
                        key_ty: None,
                        val_ty: None,
                        entries,
                    },
                    span: tok.span,
                })
            }
            TokenKind::Ident(first) => {
                self.advance();
                let mut name = first;
                while self.eat(&TokenKind::ColonColon) {
                    let (seg, _) = self.expect_ident("path segment")?;
                    name.push_str("::");
                    name.push_str(&seg);
                }
                let type_args = if self.looks_like_generic_args() {
                    self.parse_type_args_angle()?
                } else {
                    Vec::new()
                };
                if self.at(&TokenKind::LParen) {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                        let arg_span = self.peek().span;
                        let arg_expr = self.parse_expr()?;
                        args.push(CallArg {
                            mode: None,
                            expr: arg_expr,
                            span: arg_span,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                    Some(Expr {
                        kind: ExprKind::Call {
                            callee: name,
                            type_args,
                            args,
                        },
                        span: tok.span,
                    })
                } else if self.at(&TokenKind::LBrace)
                    && matches!(self.peek_n(1).kind, TokenKind::Ident(_) | TokenKind::RBrace)
                {
                    self.advance();
                    let mut fields = Vec::new();
                    while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                        let (fname, _) = self.expect_ident("struct field name")?;
                        self.expect(&TokenKind::Colon, "`:`")?;
                        let val = self.parse_expr()?;
                        fields.push((fname, val));
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RBrace, "`}`")?;
                    Some(Expr {
                        kind: ExprKind::StructLit {
                            name,
                            type_args,
                            fields,
                        },
                        span: tok.span,
                    })
                } else {
                    Some(Expr {
                        kind: ExprKind::Var(name),
                        span: tok.span,
                    })
                }
            }
            _ => {
                self.error(
                    "E0002",
                    format!("expected expression, found `{:?}`", tok.kind),
                    tok.span,
                    None,
                );
                None
            }
        }
    }
}
