use crate::ir::{BinOp, Expr, LValue, Stmt, UnaryOp};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Double(f64),
    Str(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    Semi,
    Comma,
    Dot,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
    Bang,
    PlusAssign,
    MinusAssign,
    Eof,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut pos = 0;
    let mut out = Vec::new();

    while pos < chars.len() {
        let ch = chars[pos];
        if ch.is_whitespace() {
            pos += 1;
            continue;
        }
        if ch == '"' {
            pos += 1;
            let mut s = String::new();
            while pos < chars.len() {
                let c = chars[pos];
                pos += 1;
                if c == '"' {
                    break;
                }
                if c == '\\' && pos < chars.len() {
                    let esc = chars[pos];
                    pos += 1;
                    match esc {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        other => {
                            s.push('\\');
                            s.push(other);
                        }
                    }
                } else {
                    s.push(c);
                }
            }
            out.push(Tok::Str(s));
            continue;
        }
        if ch.is_ascii_digit() {
            let mut s = String::new();
            let mut is_float = false;
            while pos < chars.len() {
                let c = chars[pos];
                if c.is_ascii_digit() {
                    s.push(c);
                    pos += 1;
                } else if c == '.'
                    && !is_float
                    && chars.get(pos + 1).is_some_and(|n| n.is_ascii_digit())
                {
                    is_float = true;
                    s.push(c);
                    pos += 1;
                } else {
                    break;
                }
            }
            if is_float {
                out.push(Tok::Double(
                    s.parse().map_err(|_| format!("Invalid float: {}", s))?,
                ));
            } else {
                out.push(Tok::Int(
                    s.parse().map_err(|_| format!("Invalid int: {}", s))?,
                ));
            }
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let mut s = String::new();
            while pos < chars.len() && (chars[pos].is_ascii_alphanumeric() || chars[pos] == '_') {
                s.push(chars[pos]);
                pos += 1;
            }
            out.push(Tok::Ident(s));
            continue;
        }
        let next = chars.get(pos + 1).copied();
        match (ch, next) {
            ('=', Some('=')) => {
                out.push(Tok::Eq);
                pos += 2;
                continue;
            }
            ('!', Some('=')) => {
                out.push(Tok::Neq);
                pos += 2;
                continue;
            }
            ('<', Some('=')) => {
                out.push(Tok::Lte);
                pos += 2;
                continue;
            }
            ('>', Some('=')) => {
                out.push(Tok::Gte);
                pos += 2;
                continue;
            }
            ('&', Some('&')) => {
                out.push(Tok::And);
                pos += 2;
                continue;
            }
            ('|', Some('|')) => {
                out.push(Tok::Or);
                pos += 2;
                continue;
            }
            ('+', Some('=')) => {
                out.push(Tok::PlusAssign);
                pos += 2;
                continue;
            }
            ('-', Some('=')) => {
                out.push(Tok::MinusAssign);
                pos += 2;
                continue;
            }
            _ => {}
        }
        pos += 1;
        let tok = match ch {
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '{' => Tok::LBrace,
            '}' => Tok::RBrace,
            ';' => Tok::Semi,
            ',' => Tok::Comma,
            '.' => Tok::Dot,
            '=' => Tok::Assign,
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' => Tok::Star,
            '/' => Tok::Slash,
            '%' => Tok::Percent,
            '<' => Tok::Lt,
            '>' => Tok::Gt,
            '!' => Tok::Bang,
            other => return Err(format!("Unexpected character '{}'", other)),
        };
        out.push(tok);
    }
    out.push(Tok::Eof);
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
    known_types: HashSet<String>,
}

impl Parser {
    fn new(tokens: Vec<Tok>, known_types: HashSet<String>) -> Self {
        Self {
            tokens,
            pos: 0,
            known_types,
        }
    }

    fn peek(&self) -> &Tok {
        self.tokens.get(self.pos).unwrap_or(&Tok::Eof)
    }

    fn peek_at(&self, off: usize) -> &Tok {
        self.tokens.get(self.pos + off).unwrap_or(&Tok::Eof)
    }

    fn bump(&mut self) -> Tok {
        let t = self.peek().clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn expect(&mut self, expected: &Tok) -> Result<(), String> {
        let got = self.bump();
        if &got == expected {
            Ok(())
        } else {
            Err(format!("Expected {:?}, found {:?}", expected, got))
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.bump() {
            Tok::Ident(s) => Ok(s),
            other => Err(format!("Expected identifier, found {:?}", other)),
        }
    }

    fn is_type_name(&self, s: &str) -> bool {
        matches!(s, "int" | "double" | "float" | "string" | "String" | "char" | "bool" | "void")
            || self.known_types.contains(s)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek() {
            Tok::Eof => Ok(Stmt::Empty),
            Tok::Ident(s) if s == "return" => {
                self.bump();
                let expr = if matches!(self.peek(), Tok::Semi | Tok::Eof | Tok::RBrace) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if matches!(self.peek(), Tok::Semi) {
                    self.bump();
                }
                Ok(Stmt::Return(expr))
            }
            Tok::Ident(s) if s == "if" => {
                self.bump();
                self.expect(&Tok::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Tok::RParen)?;
                let then_body = self.parse_inline_or_block()?;
                let else_body = if matches!(self.peek(), Tok::Ident(e) if e == "else") {
                    self.bump();
                    self.parse_inline_or_block()?
                } else {
                    Vec::new()
                };
                Ok(Stmt::If {
                    cond,
                    then_body,
                    else_body,
                })
            }
            Tok::Ident(s) if s == "while" => {
                self.bump();
                self.expect(&Tok::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Tok::RParen)?;
                let body = self.parse_inline_or_block()?;
                Ok(Stmt::While { cond, body })
            }
            Tok::Ident(s) if s == "for" => {
                self.bump();
                self.expect(&Tok::LParen)?;
                let init = if matches!(self.peek(), Tok::Semi) {
                    None
                } else {
                    Some(Box::new(self.parse_stmt()?))
                };
                if matches!(self.peek(), Tok::Semi) {
                    self.bump();
                }
                let cond = if matches!(self.peek(), Tok::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if matches!(self.peek(), Tok::Semi) {
                    self.bump();
                }
                let step = if matches!(self.peek(), Tok::RParen) {
                    None
                } else {
                    Some(Box::new(self.parse_stmt()?))
                };
                self.expect(&Tok::RParen)?;
                let body = self.parse_inline_or_block()?;
                Ok(Stmt::For {
                    init,
                    cond,
                    step,
                    body,
                })
            }
            Tok::Ident(s) if self.is_type_name(s) && matches!(self.peek_at(1), Tok::Ident(_)) => {
                let ty = self.expect_ident()?;
                let mut vars = Vec::new();
                loop {
                    let name = self.expect_ident()?;
                    let init = if matches!(self.peek(), Tok::Assign) {
                        self.bump();
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    vars.push((name, init));
                    if matches!(self.peek(), Tok::Comma) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                if matches!(self.peek(), Tok::Semi) {
                    self.bump();
                }
                Ok(Stmt::VarDecl { ty, vars })
            }
            _ => {
                let expr = self.parse_expr()?;
                match self.peek() {
                    Tok::Assign => {
                        self.bump();
                        let rhs = self.parse_expr()?;
                        if matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        Ok(Stmt::Assign {
                            target: expr_to_lvalue(expr)?,
                            expr: rhs,
                        })
                    }
                    Tok::PlusAssign | Tok::MinusAssign => {
                        let op = if matches!(self.bump(), Tok::PlusAssign) {
                            BinOp::Add
                        } else {
                            BinOp::Sub
                        };
                        let rhs = self.parse_expr()?;
                        if matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        let target = expr_to_lvalue(expr.clone())?;
                        Ok(Stmt::Assign {
                            target,
                            expr: Expr::Binary {
                                op,
                                left: Box::new(expr),
                                right: Box::new(rhs),
                            },
                        })
                    }
                    _ => {
                        if matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        Ok(Stmt::ExprStmt(expr))
                    }
                }
            }
        }
    }

    fn parse_inline_or_block(&mut self) -> Result<Vec<Stmt>, String> {
        if matches!(self.peek(), Tok::LBrace) {
            self.bump();
            let mut list = Vec::new();
            while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
                list.push(self.parse_stmt()?);
            }
            self.expect(&Tok::RBrace)?;
            Ok(list)
        } else if matches!(self.peek(), Tok::Eof) {
            Ok(Vec::new())
        } else {
            Ok(vec![self.parse_stmt()?])
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Tok::Or) {
            self.bump();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_eq()?;
        while matches!(self.peek(), Tok::And) {
            self.bump();
            let right = self.parse_eq()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_eq(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_rel()?;
        loop {
            let op = match self.peek() {
                Tok::Eq => BinOp::Eq,
                Tok::Neq => BinOp::Neq,
                _ => break,
            };
            self.bump();
            let right = self.parse_rel()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_rel(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Tok::Lt => BinOp::Lt,
                Tok::Lte => BinOp::Lte,
                Tok::Gt => BinOp::Gt,
                Tok::Gte => BinOp::Gte,
                _ => break,
            };
            self.bump();
            let right = self.parse_add()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let right = self.parse_mul()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => break,
            };
            self.bump();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Tok::Minus => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Tok::Bang => {
                self.bump();
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            if matches!(self.peek(), Tok::Dot) {
                self.bump();
                let member = self.expect_ident()?;
                if matches!(self.peek(), Tok::LParen) {
                    let args = self.parse_args()?;
                    expr = Expr::MethodCall {
                        receiver: Box::new(expr),
                        method: member,
                        args,
                    };
                } else {
                    expr = Expr::FieldAccess {
                        object: Box::new(expr),
                        field: member,
                    };
                }
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_args(&mut self) -> Result<Vec<Expr>, String> {
        self.expect(&Tok::LParen)?;
        let mut args = Vec::new();
        if !matches!(self.peek(), Tok::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if matches!(self.peek(), Tok::Comma) {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        self.expect(&Tok::RParen)?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.bump() {
            Tok::Int(v) => Ok(Expr::IntLit(v)),
            Tok::Double(v) => Ok(Expr::DoubleLit(v)),
            Tok::Str(s) => Ok(Expr::StrLit(s)),
            Tok::Ident(s) if s == "true" => Ok(Expr::BoolLit(true)),
            Tok::Ident(s) if s == "false" => Ok(Expr::BoolLit(false)),
            Tok::Ident(s) if s == "new" => {
                let class_name = self.expect_ident()?;
                let args = self.parse_args()?;
                Ok(Expr::New { class_name, args })
            }
            Tok::Ident(name) => {
                if matches!(self.peek(), Tok::LParen) {
                    let args = self.parse_args()?;
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Tok::LParen => {
                let e = self.parse_expr()?;
                self.expect(&Tok::RParen)?;
                Ok(e)
            }
            other => Err(format!("Unexpected token {:?}", other)),
        }
    }
}

fn expr_to_lvalue(expr: Expr) -> Result<LValue, String> {
    match expr {
        Expr::Var(n) => Ok(LValue::Var(n)),
        Expr::FieldAccess { object, field } => Ok(LValue::Field(object, field)),
        _ => Err("Invalid assignment target".into()),
    }
}

pub fn parse_stmt_line(line: &str, known_types: &[String]) -> Result<Stmt, String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(Stmt::Empty);
    }
    let tokens = tokenize(trimmed)?;
    let set: HashSet<String> = known_types.iter().cloned().collect();
    let mut p = Parser::new(tokens, set);
    p.parse_stmt()
}

pub fn parse_expr_text(src: &str, known_types: &[String]) -> Result<Expr, String> {
    let tokens = tokenize(src.trim())?;
    let set: HashSet<String> = known_types.iter().cloned().collect();
    let mut p = Parser::new(tokens, set);
    p.parse_expr()
}
