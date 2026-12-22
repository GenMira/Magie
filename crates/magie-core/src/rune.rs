use crate::ir::{Expr, InterpPart, LValue, Stmt, UnaryOp};
use crate::parser::{parse_line_fragment, LineFragment};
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
        '{' => "lbrace",
        '}' => "rbrace",
        '[' => "lbracket",
        ']' => "rbracket",
        '$' => "dollar",
        '?' => "question",
        '@' => "at",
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
            out.extend(encode_word("\""));
            encode_string_body(s.chars().take(18), out);
            out.extend(encode_word("\""));
        }
        Expr::Nil => out.push(kw_token("kw.nil", "nil")),
        Expr::InterpStr(parts) => {
            out.extend(encode_word("$\""));
            for part in parts {
                match part {
                    InterpPart::Literal(s) => encode_string_body(s.chars(), out),
                    InterpPart::Expr(expr) => {
                        out.extend(encode_word("{"));
                        encode_expr_into(expr, out);
                        out.extend(encode_word("}"));
                    }
                }
            }
            out.extend(encode_word("\""));
        }
        Expr::ListLit { elem_ty, items } => {
            if let Some(ty) = elem_ty {
                out.extend(encode_word(&format!("List<{ty}> ")));
            }
            out.extend(encode_word("["));
            encode_expr_list(items, out);
            out.extend(encode_word("]"));
        }
        Expr::Var(name) => out.extend(encode_word(name)),
        Expr::New {
            class_name,
            type_args,
            args,
        } => {
            out.extend(encode_word("new"));
            out.push(space_token());
            out.extend(encode_word(class_name));
            if !type_args.is_empty() {
                out.extend(encode_word(&format!("<{}>", type_args.join(", "))));
            }
            encode_args(args, out);
        }
        Expr::FieldAccess { object, field } => {
            encode_expr_into(object, out);
            out.push(op_token("op.dot", "."));
            out.extend(encode_word(field));
        }
        Expr::Index { object, index } => encode_index(object, index, out),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            encode_expr_into(cond, out);
            spaced_op("op.ternary", "?", out);
            encode_expr_into(then_expr, out);
            spaced_op("op.colon", ":", out);
            encode_expr_into(else_expr, out);
        }
        Expr::TryPropagate(expr) => {
            encode_expr_into(expr, out);
            out.push(op_token("op.try", "?"));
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

fn encode_string_body(chars: impl Iterator<Item = char>, out: &mut Vec<GlyphToken>) {
    for ch in chars {
        let mut tokens = encode_word(ch.encode_utf8(&mut [0; 4]));
        for token in &mut tokens {
            token.kind = GlyphKind::StringBody;
        }
        out.extend(tokens);
    }
}

fn spaced_op(key: &str, plain: &str, out: &mut Vec<GlyphToken>) {
    out.push(space_token());
    out.push(op_token(key, plain));
    out.push(space_token());
}

fn encode_index(object: &Expr, index: &Expr, out: &mut Vec<GlyphToken>) {
    encode_expr_into(object, out);
    out.extend(encode_word("["));
    encode_expr_into(index, out);
    out.extend(encode_word("]"));
}

fn encode_args(args: &[Expr], out: &mut Vec<GlyphToken>) {
    out.extend(encode_word("("));
    encode_expr_list(args, out);
    out.extend(encode_word(")"));
}

fn encode_expr_list(values: &[Expr], out: &mut Vec<GlyphToken>) {
    for (i, expr) in values.iter().enumerate() {
        if i != 0 {
            out.extend(encode_word(", "));
        }
        encode_expr_into(expr, out);
    }
}

fn encode_body(body: &[Stmt], out: &mut Vec<GlyphToken>) {
    if !body.is_empty() {
        out.extend(encode_word(" { "));
        for (i, stmt) in body.iter().enumerate() {
            if i != 0 {
                out.extend(encode_word("; "));
            }
            out.extend(encode_stmt(stmt));
        }
        out.extend(encode_word(" }"));
    }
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
        Stmt::MultiVarDecl { ty, names, values } => {
            out.extend(encode_word(ty));
            out.push(space_token());
            out.extend(encode_word(&names.join(", ")));
            spaced_op("op.assign", "=", &mut out);
            encode_expr_list(values, &mut out);
        }
        Stmt::Assign { target, expr } => {
            match target {
                LValue::Var(n) => out.extend(encode_word(n)),
                LValue::Field(obj, f) => {
                    encode_expr_into(obj, &mut out);
                    out.push(op_token("op.dot", "."));
                    out.extend(encode_word(f));
                }
                LValue::Index(object, index) => encode_index(object, index, &mut out),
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
        Stmt::ForRange {
            var,
            start,
            end,
            inclusive,
            body,
        } => {
            out.push(kw_token("kw.for", "for"));
            out.extend(encode_word(&format!(" {var} ")));
            out.push(kw_token("kw.in", "in"));
            out.push(space_token());
            encode_expr_into(start, &mut out);
            out.push(op_token("op.range", if *inclusive { "..=" } else { ".." }));
            encode_expr_into(end, &mut out);
            encode_body(body, &mut out);
        }
        Stmt::ForEach {
            index_var,
            item_var,
            iter,
            body,
        } => {
            out.push(kw_token("kw.for", "for"));
            out.push(space_token());
            if let Some(index) = index_var {
                out.extend(encode_word(index));
                out.extend(encode_word(", "));
            }
            out.extend(encode_word(item_var));
            out.push(space_token());
            out.push(kw_token("kw.in", "in"));
            out.push(space_token());
            encode_expr_into(iter, &mut out);
            encode_body(body, &mut out);
        }
        Stmt::Switch {
            expr,
            cases,
            default_body,
        } => {
            out.push(kw_token("kw.switch", "switch"));
            out.push(space_token());
            encode_expr_into(expr, &mut out);
            if !cases.is_empty() || !default_body.is_empty() {
                out.extend(encode_word(" {"));
                for (values, body) in cases {
                    out.push(space_token());
                    encode_case(values, &mut out);
                    encode_body(body, &mut out);
                }
                if !default_body.is_empty() {
                    out.push(space_token());
                    encode_case(&[], &mut out);
                    encode_body(default_body, &mut out);
                }
                out.extend(encode_word(" }"));
            }
        }
        Stmt::Break => out.push(kw_token("kw.break", "break")),
        Stmt::Continue => out.push(kw_token("kw.continue", "continue")),
        Stmt::Return(values) => {
            out.push(kw_token("kw.return", "return"));
            if !values.is_empty() {
                out.push(space_token());
                encode_expr_list(values, &mut out);
            }
        }
    }
    out
}

fn encode_case(values: &[Expr], out: &mut Vec<GlyphToken>) {
    if values.is_empty() {
        out.push(kw_token("kw.default", "default"));
    } else {
        out.push(kw_token("kw.case", "case"));
        out.push(space_token());
        encode_expr_list(values, out);
    }
    out.extend(encode_word(":"));
}

pub fn try_encode_line_text(line: &str, known_types: &[String]) -> Result<Vec<GlyphToken>, String> {
    let fragment = parse_line_fragment(line, known_types)?;
    let tokens = match fragment {
        LineFragment::Statement(stmt) => {
            let mut tokens = encode_stmt(&stmt);
            if matches!(stmt, Stmt::While { .. })
                && line.trim_start().strip_prefix("for").is_some_and(|tail| {
                    !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                })
            {
                tokens[0] = kw_token("kw.for", "for");
            }
            tokens
        }
        LineFragment::Close => encode_word("}"),
        LineFragment::Else => vec![kw_token("kw.else", "else")],
        LineFragment::ElseIf(stmt) => {
            let mut tokens = vec![kw_token("kw.else", "else"), space_token()];
            tokens.extend(encode_stmt(&stmt));
            tokens
        }
        LineFragment::Case(values) => {
            let mut tokens = Vec::new();
            encode_case(&values, &mut tokens);
            tokens
        }
        LineFragment::Default => {
            let mut tokens = Vec::new();
            encode_case(&[], &mut tokens);
            tokens
        }
    };
    Ok(tokens)
}

pub fn encode_line_text(line: &str, known_types: &[String]) -> Vec<GlyphToken> {
    try_encode_line_text(line, known_types).unwrap_or_else(|_| encode_word(line))
}
