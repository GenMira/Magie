use crate::ir::{Expr, LValue, Stmt, UnaryOp};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GlyphToken {
    pub key: String,
    pub kind: GlyphKind,
    pub plain: String,
    #[serde(default)]
    pub uppercase: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlyphKind {
    Rune,
    Digit,
    Operator,
    Keyword,
    Punct,
    StringBody,
    Space,
}

pub fn encode_word(word: &str) -> Vec<GlyphToken> {
    let mut out = Vec::with_capacity(word.len());
    for ch in word.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(GlyphToken {
                key: format!("rune.{}", ch.to_ascii_lowercase()),
                kind: GlyphKind::Rune,
                plain: ch.to_string(),
                uppercase: ch.is_ascii_uppercase(),
            });
        } else if ch.is_ascii_digit() {
            out.push(GlyphToken {
                key: format!("digit.{}", ch),
                kind: GlyphKind::Digit,
                plain: ch.to_string(),
                uppercase: false,
            });
        } else if ch == '_' {
            out.push(GlyphToken {
                key: "sym.underscore".into(),
                kind: GlyphKind::Punct,
                plain: "_".into(),
                uppercase: false,
            });
        } else if ch == ' ' {
            out.push(GlyphToken {
                key: "sym.space".into(),
                kind: GlyphKind::Space,
                plain: " ".into(),
                uppercase: false,
            });
        } else {
            out.push(GlyphToken {
                key: format!("punct.{}", punct_key(ch)),
                kind: GlyphKind::Punct,
                plain: ch.to_string(),
                uppercase: false,
            });
        }
    }
    out
}

fn punct_key(ch: char) -> &'static str {
    match ch {
        '.' => "dot",
        ',' => "comma",
        ';' => "semi",
        ':' => "colon",
        '(' => "lparen",
        ')' => "rparen",
        '<' => "lt",
        '>' => "gt",
        '"' => "quote",
        '#' => "hash",
        '/' => "slash",
        '-' => "dash",
        _ => "other",
    }
}

pub fn op_token(key: &str, plain: &str) -> GlyphToken {
    GlyphToken {
        key: key.into(),
        kind: GlyphKind::Operator,
        plain: plain.into(),
        uppercase: false,
    }
}

pub fn kw_token(key: &str, plain: &str) -> GlyphToken {
    GlyphToken {
        key: key.into(),
        kind: GlyphKind::Keyword,
        plain: plain.into(),
        uppercase: false,
    }
}

fn space_token() -> GlyphToken {
    GlyphToken {
        key: "sym.space".into(),
        kind: GlyphKind::Space,
        plain: " ".into(),
        uppercase: false,
    }
}

pub fn encode_expr(expr: &Expr) -> Vec<GlyphToken> {
    let mut out = Vec::new();
    encode_expr_into(expr, &mut out);
    out
}

fn encode_expr_into(expr: &Expr, out: &mut Vec<GlyphToken>) {
    match expr {
        Expr::IntLit(v) => out.extend(encode_word(&v.to_string())),
        Expr::DoubleLit(v) => out.extend(encode_word(&format!("{}", v))),
        Expr::BoolLit(b) => out.extend(encode_word(if *b { "true" } else { "false" })),
        Expr::StrLit(s) => {
            out.push(GlyphToken {
                key: "punct.quote".into(),
                kind: GlyphKind::Punct,
                plain: "\"".into(),
                uppercase: false,
            });
            for ch in s.chars().take(18) {
                if ch.is_ascii_alphabetic() {
                    out.push(GlyphToken {
                        key: format!("rune.{}", ch.to_ascii_lowercase()),
                        kind: GlyphKind::StringBody,
                        plain: ch.to_string(),
                        uppercase: ch.is_ascii_uppercase(),
                    });
                } else if ch.is_ascii_digit() {
                    out.push(GlyphToken {
                        key: format!("digit.{}", ch),
                        kind: GlyphKind::StringBody,
                        plain: ch.to_string(),
                        uppercase: false,
                    });
                } else {
                    out.push(GlyphToken {
                        key: format!("punct.{}", punct_key(ch)),
                        kind: GlyphKind::StringBody,
                        plain: ch.to_string(),
                        uppercase: false,
                    });
                }
            }
            out.push(GlyphToken {
                key: "punct.quote".into(),
                kind: GlyphKind::Punct,
                plain: "\"".into(),
                uppercase: false,
            });
        }
        Expr::Var(name) => out.extend(encode_word(name)),
        Expr::New { class_name, args } => {
            out.extend(encode_word("new"));
            out.push(space_token());
            out.extend(encode_word(class_name));
            encode_args(args, out);
        }
        Expr::FieldAccess { object, field } => {
            encode_expr_into(object, out);
            out.push(op_token("op.dot", "."));
            out.extend(encode_word(field));
        }
        Expr::Unary { op, expr } => {
            match op {
                UnaryOp::Neg => out.push(op_token("op.sub", "-")),
                UnaryOp::Not => out.push(op_token("op.not", "!")),
            }
            encode_expr_into(expr, out);
        }
        Expr::Binary { op, left, right } => {
            encode_expr_into(left, out);
            out.push(space_token());
            out.push(op_token(op.glyph_key(), op.as_str()));
            out.push(space_token());
            encode_expr_into(right, out);
        }
        Expr::Call { name, args } => {
            out.extend(encode_word(name));
            encode_args(args, out);
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            encode_expr_into(receiver, out);
            out.push(op_token("op.dot", "."));
            out.extend(encode_word(method));
            encode_args(args, out);
        }
    }
}

fn encode_args(args: &[Expr], out: &mut Vec<GlyphToken>) {
    out.push(GlyphToken {
        key: "punct.lparen".into(),
        kind: GlyphKind::Punct,
        plain: "(".into(),
        uppercase: false,
    });
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            out.push(GlyphToken {
                key: "punct.comma".into(),
                kind: GlyphKind::Punct,
                plain: ",".into(),
                uppercase: false,
            });
            out.push(space_token());
        }
        encode_expr_into(a, out);
    }
    out.push(GlyphToken {
        key: "punct.rparen".into(),
        kind: GlyphKind::Punct,
        plain: ")".into(),
        uppercase: false,
    });
}

pub fn encode_stmt(stmt: &Stmt) -> Vec<GlyphToken> {
    let mut out = Vec::new();
    match stmt {
        Stmt::Empty => {}
        Stmt::VarDecl { ty, vars } => {
            out.extend(encode_word(ty));
            out.push(space_token());
            for (i, (name, init)) in vars.iter().enumerate() {
                if i > 0 {
                    out.push(GlyphToken {
                        key: "punct.comma".into(),
                        kind: GlyphKind::Punct,
                        plain: ",".into(),
                        uppercase: false,
                    });
                    out.push(space_token());
                }
                out.extend(encode_word(name));
                if let Some(e) = init {
                    out.push(space_token());
                    out.push(op_token("op.assign", "="));
                    out.push(space_token());
                    encode_expr_into(e, &mut out);
                }
            }
        }
        Stmt::Assign { target, expr } => {
            match target {
                LValue::Var(n) => out.extend(encode_word(n)),
                LValue::Field(obj, f) => {
                    encode_expr_into(obj, &mut out);
                    out.push(op_token("op.dot", "."));
                    out.extend(encode_word(f));
                }
            }
            out.push(space_token());
            out.push(op_token("op.assign", "="));
            out.push(space_token());
            encode_expr_into(expr, &mut out);
        }
        Stmt::ExprStmt(e) => encode_expr_into(e, &mut out),
        Stmt::If { cond, .. } => {
            out.push(kw_token("kw.if", "if"));
            out.push(space_token());
            encode_expr_into(cond, &mut out);
        }
        Stmt::While { cond, .. } => {
            out.push(kw_token("kw.while", "while"));
            out.push(space_token());
            encode_expr_into(cond, &mut out);
        }
        Stmt::For {
            init, cond, step, ..
        } => {
            out.push(kw_token("kw.for", "for"));
            out.push(space_token());
            if let Some(i) = init {
                out.extend(encode_stmt(i));
            }
            if let Some(c) = cond {
                out.push(space_token());
                encode_expr_into(c, &mut out);
            }
            if let Some(s) = step {
                out.push(space_token());
                out.extend(encode_stmt(s));
            }
        }
        Stmt::Return(e) => {
            out.push(kw_token("kw.return", "return"));
            if let Some(expr) = e {
                out.push(space_token());
                encode_expr_into(expr, &mut out);
            }
        }
    }
    out
}

pub fn encode_line_text(line: &str, known_types: &[String]) -> Vec<GlyphToken> {
    match crate::parser::parse_stmt_line(line, known_types) {
        Ok(stmt) => encode_stmt(&stmt),
        Err(_) => encode_word(line),
    }
}
