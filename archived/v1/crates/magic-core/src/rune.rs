use crate::ir::{BinOp, Expr, LValue, Stmt, TypeName, UnaryOp};
use serde::{Deserialize, Serialize};

/// A single abstract glyph unit emitted by the Rust core.
/// Actual SVG paths / files / styling live in the pluggable glyph-pack JSON + SVG files,
/// so users can swap runes, digits, or operator symbols without rebuilding Rust.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GlyphToken {
    /// Abstract key resolved by the renderer's glyph pack, e.g. "rune.a", "digit.3", "op.add", "kw.return".
    pub key: String,
    /// Kind of token to assist layout sizing & spacing.
    pub kind: GlyphKind,
    /// Original plain-text representation for decipher / hover mode.
    pub plain: String,
    /// True when an alphabetic rune originated from an uppercase Latin letter.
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

/// Converts an identifier or arbitrary ASCII word into abstract glyph keys.
pub fn encode_word(word: &str) -> Vec<GlyphToken> {
    let mut out = Vec::with_capacity(word.len());
    for ch in word.chars() {
        if ch.is_ascii_alphabetic() {
            let lower = ch.to_ascii_lowercase();
            out.push(GlyphToken {
                key: format!("rune.{}", lower),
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
                key: "sym.underscore".to_string(),
                kind: GlyphKind::Punct,
                plain: "_".to_string(),
                uppercase: false,
            });
        } else if ch == ' ' {
            out.push(GlyphToken {
                key: "sym.space".to_string(),
                kind: GlyphKind::Space,
                plain: " ".to_string(),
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
        '[' => "lbracket",
        ']' => "rbracket",
        '<' => "lt",
        '>' => "gt",
        '"' => "quote",
        '\'' => "squote",
        '%' => "percent",
        '\\' => "backslash",
        '#' => "hash",
        '/' => "slash",
        '-' => "dash",
        _ => "other",
    }
}

pub fn op_token(key: &str, plain: &str) -> GlyphToken {
    GlyphToken {
        key: key.to_string(),
        kind: GlyphKind::Operator,
        plain: plain.to_string(),
        uppercase: false,
    }
}

pub fn kw_token(key: &str, plain: &str) -> GlyphToken {
    GlyphToken {
        key: key.to_string(),
        kind: GlyphKind::Keyword,
        plain: plain.to_string(),
        uppercase: false,
    }
}

fn space_token() -> GlyphToken {
    GlyphToken {
        key: "sym.space".to_string(),
        kind: GlyphKind::Space,
        plain: " ".to_string(),
        uppercase: false,
    }
}

pub fn encode_type(ty: &TypeName) -> Vec<GlyphToken> {
    match ty {
        TypeName::Int => vec![kw_token("type.int", "int")],
        TypeName::Double => vec![kw_token("type.double", "double")],
        TypeName::Char => vec![kw_token("type.char", "char")],
        TypeName::Void => vec![kw_token("type.void", "void")],
        TypeName::Class(name) => encode_word(name),
        TypeName::Array { elem, len } => {
            let mut t = encode_type(elem);
            t.push(GlyphToken {
                key: "punct.lbracket".to_string(),
                kind: GlyphKind::Punct,
                plain: "[".to_string(),
                uppercase: false,
            });
            t.extend(encode_word(&len.to_string()));
            t.push(GlyphToken {
                key: "punct.rbracket".to_string(),
                kind: GlyphKind::Punct,
                plain: "]".to_string(),
                uppercase: false,
            });
            t
        }
    }
}

pub fn encode_expr(expr: &Expr) -> Vec<GlyphToken> {
    let mut out = Vec::new();
    encode_expr_into(expr, &mut out);
    out
}

fn encode_expr_into(expr: &Expr, out: &mut Vec<GlyphToken>) {
    match expr {
        Expr::IntLit { value } => {
            if *value < 0 {
                out.push(op_token("op.sub", "-"));
                out.extend(encode_word(&(-value).to_string()));
            } else {
                out.extend(encode_word(&value.to_string()));
            }
        }
        Expr::DoubleLit { value } => {
            let s = format!("{}", value);
            out.extend(encode_word(&s));
        }
        Expr::CharLit { value } => {
            out.extend(encode_word(&format!("'{}'", value)));
        }
        Expr::StrLit { value } => {
            out.push(GlyphToken {
                key: "punct.quote".to_string(),
                kind: GlyphKind::Punct,
                plain: "\"".to_string(),
                uppercase: false,
            });
            let escaped = value
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('"', "\\\"");
            for ch in escaped.chars() {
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
                key: "punct.quote".to_string(),
                kind: GlyphKind::Punct,
                plain: "\"".to_string(),
                uppercase: false,
            });
        }
        Expr::Var { name } => {
            out.extend(encode_word(name));
        }
        Expr::FieldAccess { object, field } => {
            encode_expr_into(object, out);
            out.push(op_token("op.dot", "."));
            out.extend(encode_word(field));
        }
        Expr::Index { array, index } => {
            encode_expr_into(array, out);
            out.push(GlyphToken {
                key: "punct.lbracket".to_string(),
                kind: GlyphKind::Punct,
                plain: "[".to_string(),
                uppercase: false,
            });
            encode_expr_into(index, out);
            out.push(GlyphToken {
                key: "punct.rbracket".to_string(),
                kind: GlyphKind::Punct,
                plain: "]".to_string(),
                uppercase: false,
            });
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
            out.push(GlyphToken {
                key: "punct.lparen".to_string(),
                kind: GlyphKind::Punct,
                plain: "(".to_string(),
                uppercase: false,
            });
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push(GlyphToken {
                        key: "punct.comma".to_string(),
                        kind: GlyphKind::Punct,
                        plain: ",".to_string(),
                        uppercase: false,
                    });
                    out.push(space_token());
                }
                encode_expr_into(a, out);
            }
            out.push(GlyphToken {
                key: "punct.rparen".to_string(),
                kind: GlyphKind::Punct,
                plain: ")".to_string(),
                uppercase: false,
            });
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            encode_expr_into(receiver, out);
            out.push(op_token("op.dot", "."));
            out.extend(encode_word(method));
            out.push(GlyphToken {
                key: "punct.lparen".to_string(),
                kind: GlyphKind::Punct,
                plain: "(".to_string(),
                uppercase: false,
            });
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push(GlyphToken {
                        key: "punct.comma".to_string(),
                        kind: GlyphKind::Punct,
                        plain: ",".to_string(),
                        uppercase: false,
                    });
                    out.push(space_token());
                }
                encode_expr_into(a, out);
            }
            out.push(GlyphToken {
                key: "punct.rparen".to_string(),
                kind: GlyphKind::Punct,
                plain: ")".to_string(),
                uppercase: false,
            });
        }
        Expr::StructInit { fields } => {
            for (i, (k, v)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(GlyphToken {
                        key: "punct.comma".to_string(),
                        kind: GlyphKind::Punct,
                        plain: ",".to_string(),
                        uppercase: false,
                    });
                    out.push(space_token());
                }
                out.extend(encode_word(k));
                out.push(op_token("op.assign", "="));
                encode_expr_into(v, out);
            }
        }
    }
}

pub fn encode_stmt_header(stmt: &Stmt) -> Vec<GlyphToken> {
    let mut out = Vec::new();
    match stmt {
        Stmt::VarDecl { name, ty, init, .. } => {
            out.extend(encode_type(ty));
            out.push(space_token());
            out.extend(encode_word(name));
            if let Some(e) = init {
                out.push(space_token());
                out.push(op_token("op.assign", "="));
                out.push(space_token());
                encode_expr_into(e, &mut out);
            }
        }
        Stmt::VarDeclGroup { base_ty, vars, .. } => {
            out.extend(encode_type(base_ty));
            out.push(space_token());
            for (i, item) in vars.iter().enumerate() {
                if i > 0 {
                    out.push(GlyphToken {
                        key: "punct.comma".to_string(),
                        kind: GlyphKind::Punct,
                        plain: ",".to_string(),
                        uppercase: false,
                    });
                    out.push(space_token());
                }
                out.extend(encode_word(&item.name));
                if let Some(e) = &item.init {
                    out.push(space_token());
                    out.push(op_token("op.assign", "="));
                    out.push(space_token());
                    encode_expr_into(e, &mut out);
                }
            }
        }
        Stmt::Assign { target, expr, .. } => {
            match target {
                LValue::Var { name } => out.extend(encode_word(name)),
                LValue::Field { object, field } => {
                    out.extend(encode_word(object));
                    out.push(op_token("op.dot", "."));
                    out.extend(encode_word(field));
                }
                LValue::Index { array, index } => {
                    out.extend(encode_word(array));
                    out.push(GlyphToken {
                        key: "punct.lbracket".to_string(),
                        kind: GlyphKind::Punct,
                        plain: "[".to_string(),
                        uppercase: false,
                    });
                    encode_expr_into(index, &mut out);
                    out.push(GlyphToken {
                        key: "punct.rbracket".to_string(),
                        kind: GlyphKind::Punct,
                        plain: "]".to_string(),
                        uppercase: false,
                    });
                }
            }
            out.push(space_token());
            out.push(op_token("op.assign", "="));
            out.push(space_token());
            encode_expr_into(expr, &mut out);
        }
        Stmt::ExprStmt { expr, .. } => {
            encode_expr_into(expr, &mut out);
        }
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
                out.extend(encode_stmt_header(i));
            }
            out.push(GlyphToken {
                key: "punct.semi".to_string(),
                kind: GlyphKind::Punct,
                plain: ";".to_string(),
                uppercase: false,
            });
            out.push(space_token());
            if let Some(c) = cond {
                encode_expr_into(c, &mut out);
            }
            out.push(GlyphToken {
                key: "punct.semi".to_string(),
                kind: GlyphKind::Punct,
                plain: ";".to_string(),
                uppercase: false,
            });
            out.push(space_token());
            if let Some(s) = step {
                out.extend(encode_stmt_header(s));
            }
        }
        Stmt::Return { expr, .. } => {
            out.push(kw_token("kw.return", "return"));
            if let Some(e) = expr {
                out.push(space_token());
                encode_expr_into(e, &mut out);
            }
        }
        Stmt::Empty { .. } => {}
        Stmt::MultiStmt { stmts, .. } => {
            for (i, s) in stmts.iter().enumerate() {
                if i > 0 {
                    out.push(space_token());
                    out.push(op_token("op.dot", ";"));
                    out.push(space_token());
                }
                out.extend(encode_stmt_header(s));
            }
        }
    }
    out
}

pub fn format_expr_plain(expr: &Expr) -> String {
    match expr {
        Expr::IntLit { value } => value.to_string(),
        Expr::DoubleLit { value } => {
            let s = format!("{}", value);
            if s.contains('.') {
                s
            } else {
                format!("{}.0", s)
            }
        }
        Expr::CharLit { value } => format!("'{}'", value),
        Expr::StrLit { value } => {
            let esc = value
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\t', "\\t")
                .replace('"', "\\\"");
            format!("\"{}\"", esc)
        }
        Expr::Var { name } => name.clone(),
        Expr::FieldAccess { object, field } => {
            format!("{}.{}", format_expr_plain(object), field)
        }
        Expr::Index { array, index } => {
            format!("{}[{}]", format_expr_plain(array), format_expr_plain(index))
        }
        Expr::Unary { op, expr } => {
            let sym = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            };
            format!("{}{}", sym, format_expr_plain(expr))
        }
        Expr::Binary { op, left, right } => {
            format!(
                "{} {} {}",
                format_expr_plain_nested(left, *op, false),
                op.as_str(),
                format_expr_plain_nested(right, *op, true)
            )
        }
        Expr::Call { name, args } => {
            let arg_str: Vec<String> = args.iter().map(format_expr_plain).collect();
            format!("{}({})", name, arg_str.join(", "))
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            let arg_str: Vec<String> = args.iter().map(format_expr_plain).collect();
            format!(
                "{}.{}({})",
                format_expr_plain(receiver),
                method,
                arg_str.join(", ")
            )
        }
        Expr::StructInit { fields } => {
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!(".{} = {}", k, format_expr_plain(v)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
    }
}

fn precedence(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::Eq | BinOp::Neq => 3,
        BinOp::Lt | BinOp::Lte | BinOp::Gt | BinOp::Gte => 4,
        BinOp::Add | BinOp::Sub => 5,
        BinOp::Mul | BinOp::Div | BinOp::Mod => 6,
    }
}

fn format_expr_plain_nested(expr: &Expr, parent_op: BinOp, is_right: bool) -> String {
    if let Expr::Binary { op, .. } = expr {
        let p_child = precedence(*op);
        let p_parent = precedence(parent_op);
        if p_child < p_parent || (is_right && p_child == p_parent) {
            return format!("({})", format_expr_plain(expr));
        }
    }
    format_expr_plain(expr)
}

pub fn format_stmt_plain(stmt: &Stmt) -> String {
    match stmt {
        Stmt::VarDecl { name, ty, init, .. } => {
            let base = ty.format_decl(name);
            if let Some(e) = init {
                format!("{} = {}", base, format_expr_plain(e))
            } else {
                base
            }
        }
        Stmt::VarDeclGroup { base_ty, vars, .. } => {
            let parts: Vec<String> = vars
                .iter()
                .map(|item| {
                    let decl = match &item.ty {
                        TypeName::Array { len, .. } => format!("{}[{}]", item.name, len),
                        _ => item.name.clone(),
                    };
                    if let Some(e) = &item.init {
                        format!("{} = {}", decl, format_expr_plain(e))
                    } else {
                        decl
                    }
                })
                .collect();
            format!("{} {}", base_ty.to_c_type(), parts.join(", "))
        }
        Stmt::Assign { target, expr, .. } => {
            let lhs = match target {
                LValue::Var { name } => name.clone(),
                LValue::Field { object, field } => format!("{}.{}", object, field),
                LValue::Index { array, index } => {
                    format!("{}[{}]", array, format_expr_plain(index))
                }
            };
            format!("{} = {}", lhs, format_expr_plain(expr))
        }
        Stmt::ExprStmt { expr, .. } => format_expr_plain(expr),
        Stmt::If { cond, .. } => format!("if ({})", format_expr_plain(cond)),
        Stmt::While { cond, .. } => format!("while ({})", format_expr_plain(cond)),
        Stmt::For {
            init, cond, step, ..
        } => {
            let i = init.as_deref().map(format_stmt_plain).unwrap_or_default();
            let c = cond.as_ref().map(format_expr_plain).unwrap_or_default();
            let s = step.as_deref().map(format_stmt_plain).unwrap_or_default();
            format!("for ({}; {}; {})", i, c, s)
        }
        Stmt::Return { expr, .. } => {
            if let Some(e) = expr {
                format!("return {}", format_expr_plain(e))
            } else {
                "return".to_string()
            }
        }
        Stmt::Empty { .. } => String::new(),
        Stmt::MultiStmt { stmts, .. } => stmts
            .iter()
            .map(format_stmt_plain)
            .collect::<Vec<_>>()
            .join("; "),
    }
}
