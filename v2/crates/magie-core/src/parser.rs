use crate::ir::{
    BinOp, ClassFile, Expr, InterpPart, LValue, MethodDef, MethodLineError, ParamDef, PlaneKind,
    Stmt, UnaryOp, Visibility,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tok {
    Ident(String),
    Int(i64),
    Double(f64),
    Str(String),
    Interp(Vec<StringPart>),
    Invalid(String),
    Newline,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Dot,
    Range,
    RangeInclusive,
    Colon,
    Question,
    At,
    Arrow,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    Binary(BinOp),
    Bang,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StringPart {
    Literal(String),
    Expr(Vec<Token>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    pub(crate) kind: Tok,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

struct Lexer<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if self.rest().starts_with(prefix) {
            self.pos += prefix.len();
            true
        } else {
            false
        }
    }

    fn take_while(&mut self, predicate: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&predicate) {
            self.bump();
        }
    }

    fn token(&self, start: usize, kind: Tok) -> Token {
        Token {
            kind,
            start,
            end: self.pos,
        }
    }

    fn next_token(&mut self) -> Token {
        loop {
            self.take_while(|ch| ch != '\n' && ch.is_whitespace());
            let start = self.pos;
            if self.eat("//") {
                self.take_while(|ch| ch != '\n');
                continue;
            }
            if self.eat("/*") {
                if let Some(end) = self.rest().find("*/") {
                    self.pos += end + 2;
                    continue;
                }
                self.take_while(|ch| ch != '\n');
                return self.token(start, Tok::Invalid("Unclosed block comment".into()));
            }
            let Some(ch) = self.bump() else {
                return self.token(start, Tok::Eof);
            };
            let kind =
                match ch {
                    '"' | '$' if ch == '"' || self.eat("\"") => match self.string(ch == '$') {
                        Ok(kind) => kind,
                        Err(message) => {
                            // Resume at the following physical line after an unfinished string.
                            self.pos = start;
                            self.take_while(|ch| ch != '\n');
                            Tok::Invalid(message)
                        }
                    },
                    '0'..='9' => {
                        self.take_while(|c| c.is_ascii_digit());
                        let is_double = self
                            .rest()
                            .strip_prefix('.')
                            .is_some_and(|tail| tail.starts_with(|c: char| c.is_ascii_digit()));
                        if is_double {
                            self.pos += 1;
                            self.take_while(|c| c.is_ascii_digit());
                        }
                        let number = &self.source[start..self.pos];
                        if is_double {
                            number.parse().map(Tok::Double).unwrap_or_else(|_| {
                                Tok::Invalid(format!("Invalid double: {number}"))
                            })
                        } else {
                            number.parse().map(Tok::Int).unwrap_or_else(|_| {
                                Tok::Invalid(format!("Invalid integer: {number}"))
                            })
                        }
                    }
                    c if c == '_' || c.is_alphabetic() => {
                        self.take_while(|c| c == '_' || c.is_alphanumeric());
                        Tok::Ident(self.source[start..self.pos].into())
                    }
                    '\n' => Tok::Newline,
                    '(' => Tok::LParen,
                    ')' => Tok::RParen,
                    '{' => Tok::LBrace,
                    '}' => Tok::RBrace,
                    '[' => Tok::LBracket,
                    ']' => Tok::RBracket,
                    ';' => Tok::Semi,
                    ',' => Tok::Comma,
                    '.' if self.eat(".=") => Tok::RangeInclusive,
                    '.' if self.eat(".") => Tok::Range,
                    '.' => Tok::Dot,
                    '?' => Tok::Question,
                    ':' => Tok::Colon,
                    '@' => Tok::At,
                    '=' if self.eat(">") => Tok::Arrow,
                    '=' if self.eat("=") => Tok::Binary(BinOp::Eq),
                    '=' => Tok::Assign,
                    '!' if self.eat("=") => Tok::Binary(BinOp::Neq),
                    '!' => Tok::Bang,
                    '<' if self.eat("=") => Tok::Binary(BinOp::Lte),
                    '<' => Tok::Binary(BinOp::Lt),
                    '>' if self.eat("=") => Tok::Binary(BinOp::Gte),
                    '>' => Tok::Binary(BinOp::Gt),
                    '&' if self.eat("&") => Tok::Binary(BinOp::And),
                    '|' if self.eat("|") => Tok::Binary(BinOp::Or),
                    '+' if self.eat("=") => Tok::PlusAssign,
                    '-' if self.eat("=") => Tok::MinusAssign,
                    '*' if self.eat("=") => Tok::StarAssign,
                    '/' if self.eat("=") => Tok::SlashAssign,
                    '+' => Tok::Binary(BinOp::Add),
                    '-' => Tok::Binary(BinOp::Sub),
                    '*' => Tok::Binary(BinOp::Mul),
                    '/' => Tok::Binary(BinOp::Div),
                    '%' => Tok::Binary(BinOp::Mod),
                    _ => Tok::Invalid(format!("Unexpected character {ch:?}")),
                };
            return self.token(start, kind);
        }
    }

    fn string(&mut self, interpolated: bool) -> Result<Tok, String> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        loop {
            match self.bump() {
                Some('"') => {
                    if !interpolated {
                        return Ok(Tok::Str(literal));
                    }
                    if !literal.is_empty() {
                        parts.push(StringPart::Literal(literal));
                    }
                    return Ok(Tok::Interp(parts));
                }
                Some('\\') => match self.bump() {
                    Some('n') => literal.push('\n'),
                    Some('t') => literal.push('\t'),
                    Some('r') => literal.push('\r'),
                    Some(c @ ('"' | '\\')) => literal.push(c),
                    Some('\n') | None => return Err("Unclosed string literal".into()),
                    Some(c) => {
                        literal.push('\\');
                        literal.push(c);
                    }
                },
                Some('{') if interpolated && !self.eat("{") => {
                    if !literal.is_empty() {
                        parts.push(StringPart::Literal(std::mem::take(&mut literal)));
                    }
                    let mut tokens = Vec::new();
                    let mut depth = 0;
                    loop {
                        let mut token = self.next_token();
                        match token.kind {
                            Tok::RBrace if depth == 0 => {
                                token.kind = Tok::Eof;
                                tokens.push(token);
                                break;
                            }
                            Tok::LBrace => depth += 1,
                            Tok::RBrace => depth -= 1,
                            Tok::Eof => return Err("Unclosed interpolation".into()),
                            Tok::Invalid(message) => return Err(message),
                            _ => {}
                        }
                        tokens.push(token);
                    }
                    parts.push(StringPart::Expr(tokens));
                }
                Some('}') if interpolated && !self.eat("}") => {
                    return Err("Unescaped '}' in interpolated string".into());
                }
                Some('\n') | None => return Err("Unclosed string literal".into()),
                Some(c) => literal.push(c),
            }
        }
    }
}

pub(crate) fn tokenize(source: &str) -> Vec<Token> {
    let mut lexer = Lexer { source, pos: 0 };
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token();
        let done = token.kind == Tok::Eof;
        tokens.push(token);
        if done {
            return tokens;
        }
    }
}

#[derive(Debug)]
pub(crate) struct ParseError {
    pub(crate) at: usize,
    pub(crate) message: String,
}

pub(crate) type Parsed<T> = Result<T, ParseError>;

pub(crate) struct Parser<'a> {
    tokens: &'a [Token],
    known_types: &'a [String],
    pub(crate) pos: usize,
    ternaries: HashMap<usize, bool>,
    tries: Vec<usize>,
    access_offsets: Option<HashMap<*const u8, usize>>,
    errors: Vec<ParseError>,
    recover: bool,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(tokens: &'a [Token], known_types: &'a [String]) -> Self {
        Self {
            tokens,
            known_types,
            pos: 0,
            ternaries: HashMap::new(),
            tries: Vec::new(),
            access_offsets: None,
            errors: Vec::new(),
            recover: false,
        }
    }

    pub(crate) fn token(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_at(&self, ahead: usize) -> &Tok {
        self.tokens
            .get(self.pos + ahead)
            .map_or(&Tok::Eof, |t| &t.kind)
    }

    pub(crate) fn peek(&self) -> &Tok {
        &self.token().kind
    }

    pub(crate) fn bump(&mut self) -> &Token {
        let token = &self.tokens[self.pos];
        if token.kind != Tok::Eof {
            self.pos += 1;
        }
        token
    }

    pub(crate) fn eat(&mut self, kind: Tok) -> bool {
        if *self.peek() == kind {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            at: self.token().start,
            message: match self.peek() {
                Tok::Invalid(message) => message.clone(),
                _ => message.into(),
            },
        }
    }

    pub(crate) fn expect(&mut self, kind: Tok) -> Parsed<()> {
        if self.eat(kind.clone()) {
            Ok(())
        } else {
            Err(self.error(format!("Expected {kind:?}, found {:?}", self.peek())))
        }
    }

    pub(crate) fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == word)
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn ident(&mut self) -> Parsed<String> {
        match self.peek() {
            Tok::Ident(s) if !reserved(s) => {
                let name = s.clone();
                self.bump();
                Ok(name)
            }
            _ => Err(self.error(format!("Expected identifier, found {:?}", self.peek()))),
        }
    }

    pub(crate) fn newlines(&mut self) {
        while self.eat(Tok::Newline) {}
    }

    pub(crate) fn separators(&mut self) {
        while self.eat(Tok::Newline) || self.eat(Tok::Semi) {}
    }

    fn type_args(&mut self) -> Parsed<Vec<String>> {
        if !self.eat(Tok::Binary(BinOp::Lt)) {
            return Ok(Vec::new());
        }
        let mut args = vec![self.ty()?];
        while self.eat(Tok::Comma) {
            args.push(self.ty()?);
        }
        self.expect(Tok::Binary(BinOp::Gt))?;
        Ok(args)
    }

    pub(crate) fn qualified_name(&mut self) -> Parsed<String> {
        let mut name = self.ident()?;
        while self.eat(Tok::Dot) {
            name.push('.');
            name.push_str(&self.ident()?);
        }
        Ok(name)
    }

    pub(crate) fn ty(&mut self) -> Parsed<String> {
        let mut name = self.qualified_name()?;
        let args = self.type_args()?;
        if !args.is_empty() {
            write!(name, "<{}>", args.join(", ")).unwrap();
        }
        Ok(name)
    }

    fn is_decl(&mut self) -> bool {
        if !matches!(self.peek(), Tok::Ident(s) if
            matches!(s.as_str(), "var" | "int" | "double" | "float" | "string" | "String"
                | "char" | "bool" | "void" | "err" | "List" | "Queue" | "Stack")
                || self.known_types.contains(s)
                || matches!(self.peek_at(1), Tok::Ident(_) | Tok::Dot)
        ) {
            return false;
        }
        let start = self.pos;
        let is_decl = self.ty().is_ok_and(|ty| {
            let base = ty.split('<').next().unwrap_or(&ty);
            let short = base.rsplit('.').next().unwrap_or(base);
            let known = matches!(
                base,
                "var"
                    | "int"
                    | "double"
                    | "float"
                    | "string"
                    | "String"
                    | "char"
                    | "bool"
                    | "void"
                    | "err"
                    | "List"
                    | "Queue"
                    | "Stack"
            ) || self
                .known_types
                .iter()
                .any(|known| known == short || known == base);
            self.ident().is_ok() && (known || *self.peek() == Tok::Assign)
        });
        self.pos = start;
        is_decl
    }

    fn declaration(&mut self) -> Parsed<Stmt> {
        let ty = self.ty()?;
        let mut vars = Vec::new();
        loop {
            let name = self.ident()?;
            let value = if self.eat(Tok::Assign) {
                Some(self.expr()?)
            } else {
                None
            };
            vars.push((name, value));
            if !self.eat(Tok::Comma) {
                break;
            }
            // A comma followed by a name and an initializer continues a legacy declaration.
            // Otherwise, a final initializer can be the first value of a parallel declaration.
            let parallel = vars.len() > 1
                && vars[..vars.len() - 1]
                    .iter()
                    .all(|(_, value)| value.is_none())
                && vars.last().is_some_and(|(_, value)| value.is_some())
                && !matches!((self.peek(), self.peek_at(1)), (Tok::Ident(_), Tok::Assign));
            if parallel {
                let mut values = vec![vars.last_mut().unwrap().1.take().unwrap()];
                values.extend(self.expr_list()?);
                return Ok(Stmt::MultiVarDecl {
                    ty,
                    names: vars.into_iter().map(|(name, _)| name).collect(),
                    values,
                });
            }
        }
        if ty == "var"
            && vars.len() > 1
            && vars[..vars.len() - 1]
                .iter()
                .all(|(_, value)| value.is_none())
            && vars.last().is_some_and(|(_, value)| value.is_some())
        {
            let value = vars.last_mut().unwrap().1.take().unwrap();
            return Ok(Stmt::MultiVarDecl {
                ty,
                names: vars.into_iter().map(|(name, _)| name).collect(),
                values: vec![value],
            });
        }
        Ok(Stmt::VarDecl { ty, vars })
    }

    fn stmt(&mut self) -> Parsed<Stmt> {
        if self.eat_word("return") {
            let values = if self.at_stmt_end() {
                Vec::new()
            } else {
                self.expr_list()?
            };
            return Ok(Stmt::Return(values));
        }
        if self.eat_word("break") {
            return Ok(Stmt::Break);
        }
        if self.eat_word("continue") {
            return Ok(Stmt::Continue);
        }
        if self.eat_word("if") {
            let (cond, legacy) = self.condition()?;
            let then_body = self.control_body(legacy)?;
            let end = self.pos;
            self.newlines();
            let else_body = if self.eat_word("else") {
                self.newlines();
                if self.at_word("if") {
                    vec![self.stmt()?]
                } else {
                    self.control_body(legacy)?
                }
            } else {
                self.pos = end;
                Vec::new()
            };
            return Ok(Stmt::If {
                cond,
                then_body,
                else_body,
            });
        }
        if self.eat_word("while") {
            let (cond, legacy) = self.condition()?;
            return Ok(Stmt::While {
                cond,
                body: self.control_body(legacy)?,
            });
        }
        if self.eat_word("for") {
            return self.for_stmt();
        }
        if self.eat_word("switch") {
            return self.switch_stmt();
        }
        if self.is_decl() {
            return self.declaration();
        }
        let lhs = self.expr()?;
        let op = match self.peek() {
            Tok::Assign => None,
            Tok::PlusAssign => Some(BinOp::Add),
            Tok::MinusAssign => Some(BinOp::Sub),
            Tok::StarAssign => Some(BinOp::Mul),
            Tok::SlashAssign => Some(BinOp::Div),
            _ => return Ok(Stmt::ExprStmt(lhs)),
        };
        self.bump();
        let rhs = self.expr()?;
        let (place, expr) = if let Some(op) = op {
            // The original left expression retains its source positions for diagnostics.
            let place = lhs.clone();
            let expr = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
            (place, expr)
        } else {
            (lhs, rhs)
        };
        let target = match place {
            Expr::Var(name) => LValue::Var(name),
            Expr::FieldAccess { object, field } => LValue::Field(object, field),
            Expr::Index { object, index } => LValue::Index(object, index),
            _ => return Err(self.error("Invalid assignment target")),
        };
        Ok(Stmt::Assign { target, expr })
    }

    fn record_access(&mut self, name: &str, at: usize) {
        if let Some(offsets) = &mut self.access_offsets {
            offsets.insert(name.as_ptr(), at);
        }
    }

    fn at_stmt_end(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Newline | Tok::Semi | Tok::RBrace | Tok::Eof
        ) || self.at_word("else")
            || self.at_word("case")
            || self.at_word("default")
    }

    fn condition(&mut self) -> Parsed<(Expr, bool)> {
        let legacy = *self.peek() == Tok::LParen;
        // Parentheses are also valid inside a v0.3 condition, e.g. (a + b) > c.
        Ok((self.expr()?, legacy))
    }

    fn control_body(&mut self, legacy: bool) -> Parsed<Vec<Stmt>> {
        let start = self.pos;
        self.newlines();
        if *self.peek() == Tok::LBrace {
            return self.block();
        }
        if legacy {
            self.pos = start;
            if self.eat(Tok::Semi) {
                return Ok(Vec::new());
            }
            let stmt = self.stmt()?;
            self.eat(Tok::Semi);
            return Ok(vec![stmt]);
        }
        self.pos = start;
        Err(self.error("Expected '{' to start a block"))
    }

    fn block(&mut self) -> Parsed<Vec<Stmt>> {
        let open = self.token().start;
        self.expect(Tok::LBrace)?;
        let body = self.statements(true, false)?;
        if self.eat(Tok::RBrace) {
            Ok(body)
        } else {
            Err(ParseError {
                at: open,
                message: "Unclosed block".into(),
            })
        }
    }

    fn statements(&mut self, in_block: bool, in_case: bool) -> Parsed<Vec<Stmt>> {
        let mut stmts = Vec::new();
        let boundary = |p: &Self| {
            *p.peek() == Tok::Eof
                || (in_block && *p.peek() == Tok::RBrace)
                || (in_case && (p.at_word("case") || p.at_word("default")))
        };
        self.separators();
        while !boundary(self) {
            let start = self.pos;
            let try_start = self.tries.len();
            let stmt = self.stmt().and_then(|stmt| {
                if self.at_stmt_end()
                    || self.tokens[self.pos - 1].kind == Tok::Semi
                    || matches!(
                        stmt,
                        Stmt::If { .. }
                            | Stmt::While { .. }
                            | Stmt::For { .. }
                            | Stmt::ForRange { .. }
                            | Stmt::ForEach { .. }
                            | Stmt::Switch { .. }
                    )
                {
                    Ok(stmt)
                } else {
                    Err(self.error(format!("Unexpected token {:?}", self.peek())))
                }
            });
            match stmt {
                Ok(stmt) => stmts.push(stmt),
                Err(mut error) if self.recover => {
                    if let Some(newline) = self.unclosed_before_statement(start, error.at) {
                        self.pos = newline;
                        error.at = self.token().start;
                        self.tries.truncate(try_start);
                    }
                    self.errors.push(error);
                    if self.pos == start {
                        self.bump();
                    }
                    while !self.at_stmt_end()
                        || self.at_word("else")
                        || (!in_case && (self.at_word("case") || self.at_word("default")))
                    {
                        if *self.peek() == Tok::LBrace {
                            match self.block() {
                                Ok(body) => stmts.extend(body),
                                Err(error) => self.errors.push(error),
                            }
                        } else {
                            self.bump();
                        }
                    }
                }
                Err(error) => return Err(error),
            }
            self.separators();
        }
        Ok(stmts)
    }

    fn unclosed_before_statement(&self, start: usize, error_at: usize) -> Option<usize> {
        // An unfinished call or index can consume the next otherwise valid statement
        // as an argument. Restore that line when recovery reaches an open delimiter.
        let mut depth = 0;
        for (i, token) in self.tokens.iter().enumerate().skip(start) {
            if token.start >= error_at || matches!(token.kind, Tok::LBrace | Tok::Eof) {
                break;
            }
            match token.kind {
                Tok::LParen | Tok::LBracket => depth += 1,
                Tok::RParen | Tok::RBracket => depth -= 1,
                Tok::Newline if depth > 0 => {
                    let mut end = i + 1;
                    while !matches!(self.tokens[end].kind, Tok::Newline | Tok::Eof) {
                        end += 1;
                    }
                    if end == i + 1 {
                        continue;
                    }
                    let mut line = self.tokens[i + 1..end].to_vec();
                    line.push(Token {
                        kind: Tok::Eof,
                        ..self.tokens[end].clone()
                    });
                    let mut parser = Parser::new(&line, self.known_types);
                    if parser.stmt().is_ok() {
                        parser.separators();
                        if *parser.peek() == Tok::Eof {
                            return Some(i);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn for_stmt(&mut self) -> Parsed<Stmt> {
        // Only a parenthesized header containing a top-level semicolon is a C-style loop.
        let mut legacy = false;
        if *self.peek() == Tok::LParen {
            let mut depth = 1;
            for token in &self.tokens[self.pos + 1..] {
                match token.kind {
                    Tok::LParen => depth += 1,
                    Tok::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    Tok::Semi if depth == 1 => {
                        legacy = true;
                        break;
                    }
                    Tok::LBrace | Tok::RBrace | Tok::Eof => break,
                    _ => {}
                }
            }
        }
        if legacy {
            self.expect(Tok::LParen)?;
            self.newlines();
            let init = if *self.peek() == Tok::Semi {
                None
            } else {
                Some(Box::new(self.stmt()?))
            };
            self.expect(Tok::Semi)?;
            self.newlines();
            let cond = if *self.peek() == Tok::Semi {
                None
            } else {
                Some(self.expr()?)
            };
            self.expect(Tok::Semi)?;
            self.newlines();
            let step = if *self.peek() == Tok::RParen {
                None
            } else {
                Some(Box::new(self.stmt()?))
            };
            self.newlines();
            self.expect(Tok::RParen)?;
            let body = self.control_body(true)?;
            return Ok(Stmt::For {
                init,
                cond,
                step,
                body,
            });
        }
        if matches!(self.peek(), Tok::Ident(s) if !reserved(s))
            && (matches!(self.peek_at(1), Tok::Ident(s) if s == "in")
                || *self.peek_at(1) == Tok::Comma)
        {
            let first = self.ident()?;
            let (index_var, item_var) = if self.eat(Tok::Comma) {
                (Some(first), self.ident()?)
            } else {
                (None, first)
            };
            if !self.eat_word("in") {
                return Err(self.error("Expected 'in'"));
            }
            let iter = self.expr()?;
            if index_var.is_none() && matches!(self.peek(), Tok::Range | Tok::RangeInclusive) {
                let inclusive = self.bump().kind == Tok::RangeInclusive;
                let end = self.expr()?;
                return Ok(Stmt::ForRange {
                    var: item_var,
                    start: iter,
                    end,
                    inclusive,
                    body: self.control_body(false)?,
                });
            }
            return Ok(Stmt::ForEach {
                index_var,
                item_var,
                iter,
                body: self.control_body(false)?,
            });
        }
        let cond = self.expr()?;
        Ok(Stmt::While {
            cond,
            body: self.control_body(false)?,
        })
    }

    fn switch_stmt(&mut self) -> Parsed<Stmt> {
        let expr = self.expr()?;
        self.newlines();
        let open = self.token().start;
        self.expect(Tok::LBrace)?;
        let mut cases = Vec::new();
        let mut default_body = None;
        self.separators();
        while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
            let label = if self.eat_word("case") {
                self.expr_list().map(Some)
            } else if self.eat_word("default") && default_body.is_none() {
                Ok(None)
            } else {
                Err(self.error("Expected 'case' or a single 'default'"))
            };
            match label.and_then(|label| self.expect(Tok::Colon).map(|()| label)) {
                Ok(label) => {
                    let body = self.statements(true, true)?;
                    if let Some(values) = label {
                        cases.push((values, body));
                    } else {
                        default_body = Some(body);
                    }
                }
                Err(error) if self.recover => {
                    self.errors.push(error);
                    while !matches!(self.peek(), Tok::Newline | Tok::RBrace | Tok::Eof) {
                        self.bump();
                    }
                    self.separators();
                    self.statements(true, true)?;
                }
                Err(error) => return Err(error),
            }
        }
        if !self.eat(Tok::RBrace) {
            return Err(ParseError {
                at: open,
                message: "Unclosed switch".into(),
            });
        }
        Ok(Stmt::Switch {
            expr,
            cases,
            default_body: default_body.unwrap_or_default(),
        })
    }

    fn expr_list(&mut self) -> Parsed<Vec<Expr>> {
        let mut values = vec![self.expr()?];
        while self.eat(Tok::Comma) {
            values.push(self.expr()?);
        }
        Ok(values)
    }

    pub(crate) fn expr(&mut self) -> Parsed<Expr> {
        let cond = self.binary(1)?;
        if self.eat(Tok::Question) {
            let then_expr = self.expr()?;
            self.expect(Tok::Colon)?;
            let else_expr = self.expr()?;
            Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            })
        } else {
            Ok(cond)
        }
    }

    fn binary(&mut self, min_precedence: u8) -> Parsed<Expr> {
        let mut left = self.unary()?;
        while let Tok::Binary(op) = *self.peek() {
            let precedence = match op {
                BinOp::Or => 1,
                BinOp::And => 2,
                BinOp::Eq | BinOp::Neq => 3,
                BinOp::Lt | BinOp::Lte | BinOp::Gt | BinOp::Gte => 4,
                BinOp::Add | BinOp::Sub => 5,
                BinOp::Mul | BinOp::Div | BinOp::Mod => 6,
            };
            if precedence < min_precedence {
                break;
            }
            self.bump();
            let right = self.binary(precedence + 1)?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parsed<Expr> {
        if self.eat(Tok::Bang) {
            Ok(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(self.unary()?),
            })
        } else if self.eat(Tok::Binary(BinOp::Sub)) {
            Ok(Expr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(self.unary()?),
            })
        } else {
            self.postfix()
        }
    }

    fn question_is_ternary(&mut self) -> bool {
        let question = self.pos;
        if let Some(&is_ternary) = self.ternaries.get(&question) {
            return is_ternary;
        }
        let tries = self.tries.len();
        let access_offsets = self.access_offsets.take();
        self.bump();
        let is_ternary = self.expr().is_ok() && *self.peek() == Tok::Colon;
        self.pos = question;
        self.tries.truncate(tries);
        self.access_offsets = access_offsets;
        self.ternaries.insert(question, is_ternary);
        is_ternary
    }

    fn postfix(&mut self) -> Parsed<Expr> {
        let mut expr = self.primary()?;
        loop {
            expr = match self.peek() {
                Tok::Question => {
                    if self.question_is_ternary() {
                        break;
                    }
                    let at = self.bump().start;
                    self.tries.push(at);
                    Expr::TryPropagate(Box::new(expr))
                }
                Tok::LBracket => {
                    self.bump();
                    self.newlines();
                    let index = self.expr()?;
                    self.newlines();
                    self.expect(Tok::RBracket)?;
                    Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                    }
                }
                Tok::Dot => {
                    self.bump();
                    let at = self.token().start;
                    let member = self.ident()?;
                    self.record_access(&member, at);
                    if self.eat(Tok::LParen) {
                        let args = self.delimited_exprs(Tok::RParen)?;
                        Expr::MethodCall {
                            receiver: Box::new(expr),
                            method: member,
                            args,
                        }
                    } else {
                        Expr::FieldAccess {
                            object: Box::new(expr),
                            field: member,
                        }
                    }
                }
                _ => break,
            };
        }
        Ok(expr)
    }

    fn delimited_exprs(&mut self, close: Tok) -> Parsed<Vec<Expr>> {
        let mut args = Vec::new();
        self.newlines();
        while *self.peek() != close {
            args.push(self.expr()?);
            let end = self.pos;
            self.newlines();
            if !self.eat(Tok::Comma) {
                if *self.peek() != close {
                    self.pos = end;
                }
                break;
            }
            self.newlines();
        }
        self.expect(close)?;
        Ok(args)
    }

    fn complete_expr(&mut self) -> Parsed<Expr> {
        self.newlines();
        let expr = self.expr()?;
        self.newlines();
        self.expect(Tok::Eof)?;
        Ok(expr)
    }

    fn primary(&mut self) -> Parsed<Expr> {
        let token = &self.tokens[self.pos];
        match &token.kind {
            Tok::Int(v) => {
                let v = *v;
                self.bump();
                Ok(Expr::IntLit(v))
            }
            Tok::Double(v) => {
                let v = *v;
                self.bump();
                Ok(Expr::DoubleLit(v))
            }
            Tok::Str(s) => {
                let s = s.clone();
                self.bump();
                Ok(Expr::StrLit(s))
            }
            Tok::Interp(parts) => {
                let mut result = Vec::new();
                for part in parts {
                    result.push(match part {
                        StringPart::Literal(s) => InterpPart::Literal(s.clone()),
                        StringPart::Expr(tokens) => {
                            let mut p = Parser::new(tokens, self.known_types);
                            if self.access_offsets.is_some() {
                                p.access_offsets = Some(HashMap::new());
                            }
                            let expr = p.complete_expr()?;
                            if let (Some(offsets), Some(inner)) =
                                (&mut self.access_offsets, p.access_offsets)
                            {
                                offsets.extend(inner);
                            }
                            self.tries.extend(p.tries);
                            InterpPart::Expr(expr)
                        }
                    });
                }
                self.bump();
                Ok(Expr::InterpStr(result))
            }
            Tok::LParen => {
                self.bump();
                self.newlines();
                let expr = self.expr()?;
                self.newlines();
                self.expect(Tok::RParen)?;
                Ok(expr)
            }
            Tok::LBracket => {
                self.bump();
                Ok(Expr::ListLit {
                    elem_ty: None,
                    items: self.delimited_exprs(Tok::RBracket)?,
                })
            }
            Tok::Ident(s) => match s.as_str() {
                "true" | "false" => {
                    let value = s == "true";
                    self.bump();
                    Ok(Expr::BoolLit(value))
                }
                "nil" => {
                    self.bump();
                    Ok(Expr::Nil)
                }
                "new" => {
                    self.bump();
                    let class_name = self.qualified_name()?;
                    let type_args = self.type_args()?;
                    self.expect(Tok::LParen)?;
                    let args = self.delimited_exprs(Tok::RParen)?;
                    Ok(Expr::New {
                        class_name,
                        type_args,
                        args,
                    })
                }
                _ => {
                    let at = token.start;
                    let name = self.ident()?;
                    if name == "List" && *self.peek() == Tok::Binary(BinOp::Lt) {
                        let start = self.pos;
                        if let Ok(args) = self.type_args() {
                            if args.len() == 1 && self.eat(Tok::LBracket) {
                                return Ok(Expr::ListLit {
                                    elem_ty: args.into_iter().next(),
                                    items: self.delimited_exprs(Tok::RBracket)?,
                                });
                            }
                        }
                        self.pos = start;
                    }
                    self.record_access(&name, at);
                    if self.eat(Tok::LParen) {
                        Ok(Expr::Call {
                            name,
                            args: self.delimited_exprs(Tok::RParen)?,
                        })
                    } else {
                        Ok(Expr::Var(name))
                    }
                }
            },
            other => Err(self.error(format!("Unexpected token {other:?}"))),
        }
    }
}

fn reserved(word: &str) -> bool {
    matches!(
        word,
        "if" | "else"
            | "while"
            | "for"
            | "in"
            | "switch"
            | "case"
            | "default"
            | "return"
            | "break"
            | "continue"
            | "func"
            | "public"
            | "private"
            | "static"
            | "true"
            | "false"
            | "nil"
            | "new"
            | "class"
            | "interface"
            | "enum"
            | "struct"
            | "invariant"
            | "package"
            | "import"
            | "extends"
            | "implements"
    )
}

pub fn parse_stmt_line(line: &str, known_types: &[String]) -> Result<Stmt, String> {
    let tokens = tokenize(line);
    let mut parser = Parser::new(&tokens, known_types);
    parser.separators();
    if *parser.peek() == Tok::Eof {
        return Ok(Stmt::Empty);
    }
    let stmt = parser.stmt().map_err(|e| e.message)?;
    parser.separators();
    parser.expect(Tok::Eof).map_err(|e| e.message)?;
    Ok(stmt)
}

pub fn parse_stmt_block(lines: &[String], known_types: &[String]) -> Result<Vec<Stmt>, String> {
    let tokens = tokenize(&lines.join("\n"));
    Parser::new(&tokens, known_types)
        .statements(false, false)
        .map_err(|e| e.message)
}

pub fn parse_expr_text(src: &str, known_types: &[String]) -> Result<Expr, String> {
    let tokens = tokenize(src);
    Parser::new(&tokens, known_types)
        .complete_expr()
        .map_err(|e| e.message)
}

/// Parsed statement information used for Monaco diagnostics and error propagation checks.
pub(crate) struct BodyAnalysis {
    pub errors: Vec<MethodLineError>,
    pub tries: Vec<(usize, Option<usize>)>,
    pub statements: Vec<Stmt>,
    access_locations: HashMap<*const u8, (usize, Option<usize>)>,
}

impl BodyAnalysis {
    pub(crate) fn access_location(&self, name: &str) -> Option<(usize, Option<usize>)> {
        self.access_locations.get(&name.as_ptr()).copied()
    }
}

pub(crate) fn analyze_method_body(method: &MethodDef, known_types: &[String]) -> BodyAnalysis {
    analyze_body(&method.id, &method.body, &method.line_map, known_types)
}

pub(crate) fn analyze_body(
    id: &str,
    body: &[String],
    line_map: &[usize],
    known_types: &[String],
) -> BodyAnalysis {
    // An expression body or an inline block comment can span several physical lines.
    let mut source = String::new();
    let starts: Vec<_> = body
        .iter()
        .map(|line| {
            let start = source.len();
            source.push_str(line);
            source.push('\n');
            start
        })
        .collect();
    let location = |at: usize| {
        let idx = starts
            .partition_point(|&start| start <= at)
            .saturating_sub(1);
        let line = line_map
            .get(idx)
            .copied()
            .filter(|&line| line != 0)
            .map(|line| {
                line + source[starts[idx]..at]
                    .bytes()
                    .filter(|&b| b == b'\n')
                    .count()
            });
        (idx, line)
    };
    let tokens = tokenize(&source);
    let mut parser = Parser::new(&tokens, known_types);
    parser.recover = true;
    parser.access_offsets = Some(HashMap::new());
    let statements = parser.statements(false, false).unwrap_or_else(|error| {
        parser.errors.push(error);
        Vec::new()
    });
    let mut seen = HashSet::new();
    let errors = parser
        .errors
        .into_iter()
        .filter_map(|error| {
            let (idx, line) = location(error.at);
            if !seen.insert((idx, line)) {
                return None;
            }
            Some(MethodLineError {
                line: line.unwrap_or(idx + 1),
                body_index: idx,
                zone_id: format!("{id}:L{}", idx + 1),
                text: body.get(idx).cloned().unwrap_or_default(),
                message: error.message,
            })
        })
        .collect();
    let tries = parser.tries.into_iter().map(location).collect();
    // The statement AST owns the name allocations used as keys. Addresses distinguish
    // repeated members on the same line and remain valid when the AST is moved.
    let access_locations = parser
        .access_offsets
        .unwrap()
        .into_iter()
        .map(|(key, at)| (key, location(at)))
        .collect();
    BodyAnalysis {
        errors,
        tries,
        statements,
        access_locations,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodsBufferParseResult {
    pub methods: Vec<MethodDef>,
    pub errors: Vec<MethodLineError>,
}

pub(crate) struct SourceLines<'a> {
    source: &'a str,
    starts: Vec<usize>,
}

impl<'a> SourceLines<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        let starts = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self { source, starts }
    }

    pub(crate) fn line(&self, offset: usize) -> usize {
        self.starts.partition_point(|&start| start <= offset)
    }

    fn text(&self, line: usize) -> &'a str {
        let end = self.starts.get(line).copied().unwrap_or(self.source.len());
        self.source[self.starts[line - 1]..end].trim_end_matches(['\r', '\n'])
    }

    fn header_error(&self, id: &str, error: ParseError) -> MethodLineError {
        let line = self.line(error.at);
        MethodLineError {
            line,
            body_index: usize::MAX,
            zone_id: id.into(),
            text: self.text(line).into(),
            message: error.message,
        }
    }

    pub(crate) fn block_body(&self, tokens: &[Token]) -> (Vec<String>, Vec<usize>) {
        tokens
            .split(|token| token.kind == Tok::Newline)
            .filter_map(|line| {
                let (first, last) = (line.first()?, line.last()?);
                Some((
                    self.source[first.start..last.end].trim().to_owned(),
                    self.line(first.start),
                ))
            })
            .unzip()
    }
}

impl Parser<'_> {
    pub(crate) fn header(
        &mut self,
        class_name: Option<&str>,
        kind: PlaneKind,
        source: &SourceLines<'_>,
    ) -> Parsed<(MethodDef, Option<String>)> {
        let mut annotations = Vec::new();
        while self.eat(Tok::At) {
            let Tok::Ident(name) = self.peek() else {
                return Err(self.error("Expected an annotation name"));
            };
            annotations.push(name.clone());
            self.bump();
            self.newlines();
        }
        let source_start_line = source.line(self.token().start);
        let visibility = if self.eat_word("private") {
            Visibility::Private
        } else {
            self.eat_word("public");
            Visibility::Public
        };
        self.eat_word("static");
        if !self.eat_word("func") {
            return Err(self.error("Expected 'func'"));
        }
        let (receiver_name, receiver_type) = if self.eat(Tok::LParen) {
            if kind == PlaneKind::Interface {
                return Err(self.error("Interface methods omit the receiver"));
            }
            let at = self.token().start;
            let ty = self.ty()?;
            if let Some(class_name) = class_name.filter(|&name| name != ty) {
                return Err(ParseError {
                    at,
                    message: format!("Expected receiver type {class_name}, found {ty}"),
                });
            }
            let recv = self.ident()?;
            self.expect(Tok::RParen)?;
            (Some(recv), Some(ty))
        } else {
            (None, None)
        };
        let name = self.ident()?;
        self.expect(Tok::LParen)?;
        let params = self.params()?;

        let return_types = if self.eat(Tok::LParen) {
            let mut types = vec![self.ty()?];
            self.expect(Tok::Comma)?;
            types.push(self.ty()?);
            while self.eat(Tok::Comma) {
                types.push(self.ty()?);
            }
            self.expect(Tok::RParen)?;
            types
        } else if matches!(self.peek(), Tok::Ident(name) if !reserved(name)) {
            vec![self.ty()?]
        } else {
            Vec::new()
        };
        let return_type = match return_types.as_slice() {
            [] => "void".into(),
            [ty] => ty.clone(),
            types => format!("({})", types.join(", ")),
        };
        let is_static = receiver_name.is_none() && kind != PlaneKind::Interface;
        Ok((
            MethodDef {
                id: format!("m:{name}"),
                name,
                return_type,
                params,
                visibility,
                is_static,
                body: Vec::new(),
                receiver_name,
                annotations,
                is_expr_body: false,
                return_types,
                source_start_line,
                origin_file: None,
                line_map: Vec::new(),
                parse_errors: Vec::new(),
            },
            receiver_type,
        ))
    }

    pub(crate) fn params(&mut self) -> Parsed<Vec<ParamDef>> {
        let mut params = Vec::new();
        self.newlines();
        while *self.peek() != Tok::RParen {
            let ty = self.ty()?;
            params.push(ParamDef {
                name: self.ident()?,
                ty,
            });
            self.newlines();
            if !self.eat(Tok::Comma) {
                break;
            }
            self.newlines();
        }
        self.expect(Tok::RParen)?;

        Ok(params)
    }

    fn at_header(&self, source: &SourceLines<'_>) -> bool {
        let token = self.token();
        let line = source.line(token.start);
        source.source[source.starts[line - 1]..token.start]
            .trim()
            .is_empty()
            && (*self.peek() == Tok::At
                || ["func", "public", "private", "static"]
                    .iter()
                    .any(|word| self.at_word(word)))
    }
}

pub fn parse_methods_buffer(
    source: &str,
    class_name: &str,
    plane_kind: PlaneKind,
    known_types: &[String],
) -> MethodsBufferParseResult {
    let source = SourceLines::new(source);
    let tokens = tokenize(source.source);
    let mut parser = Parser::new(&tokens, known_types);
    let mut result = MethodsBufferParseResult {
        methods: Vec::new(),
        errors: Vec::new(),
    };
    let mut ids = HashSet::new();

    parser.separators();
    while *parser.peek() != Tok::Eof {
        let start = parser.pos;
        let mut method = match parser.header(Some(class_name), plane_kind, &source) {
            Ok((method, _)) => method,
            Err(mut error) => {
                if parser.pos > start && (parser.at_header(&source) || *parser.peek() == Tok::Eof) {
                    // Point an incomplete signature at its last token when the next
                    // declaration or the end of the buffer is where it was detected.
                    if let Some(previous) = tokens[start..parser.pos]
                        .iter()
                        .rev()
                        .find(|token| token.kind != Tok::Newline)
                    {
                        error.at = previous.start;
                    }
                }
                let line = source.line(error.at);
                result
                    .errors
                    .push(source.header_error(&format!("buffer:L{line}"), error));
                if parser.pos == start {
                    parser.bump();
                }
                while !matches!(parser.peek(), Tok::Newline | Tok::Eof)
                    && !parser.at_header(&source)
                {
                    parser.bump();
                }
                parser.separators();
                continue;
            }
        };
        if !ids.insert(method.id.clone()) {
            let base = method.id.clone();
            let mut idx = 2;
            loop {
                method.id = format!("{base}_{idx}");
                if ids.insert(method.id.clone()) {
                    break;
                }
                idx += 1;
            }
        }

        let header_end = parser.token().start;
        let after_signature = parser.pos;
        parser.newlines();
        let interface_body = (plane_kind == PlaneKind::Interface
            && matches!(parser.peek(), Tok::Arrow | Tok::LBrace))
        .then_some(parser.token().start);
        let mut missing_close = None;
        if parser.eat(Tok::Arrow) {
            method.is_expr_body = true;
            let arrow = &tokens[parser.pos - 1];
            parser.newlines();
            let expr_start = parser.pos;
            if matches!(parser.peek(), Tok::Eof | Tok::Semi) || parser.at_header(&source) {
                method.parse_errors.push(source.header_error(
                    &method.id,
                    ParseError {
                        at: arrow.start,
                        message: "Expected an expression after '=>'".into(),
                    },
                ));
            } else {
                let parsed = parser.expr();
                if parsed.is_err() || !matches!(parser.peek(), Tok::Newline | Tok::Semi | Tok::Eof)
                {
                    while !matches!(parser.peek(), Tok::Newline | Tok::Semi | Tok::Eof)
                        && !parser.at_header(&source)
                    {
                        parser.bump();
                    }
                }
                let begin = tokens[expr_start].start;
                let end = if parser.pos > expr_start {
                    tokens[parser.pos - 1].end
                } else {
                    begin
                };
                let expr_src = source.source[begin..end].trim();
                method.body.push(format!("return {expr_src}"));
                method.line_map.push(source.line(begin));
                if let Err(error) = parsed {
                    // Expression bodies must contain an expression even if the synthetic
                    // return statement could parse as a bare return.
                    let line = if parser.at_header(&source) {
                        source.line(tokens[parser.pos.saturating_sub(1)].start)
                    } else {
                        source.line(error.at)
                    };
                    method.parse_errors.push(MethodLineError {
                        line,
                        body_index: 0,
                        zone_id: format!("{}:L1", method.id),
                        text: source.text(line).into(),
                        message: error.message,
                    });
                }
            }
        } else if parser.eat(Tok::LBrace) {
            let open = tokens[parser.pos - 1].start;
            let begin = parser.pos;
            let mut depth = 1;
            while *parser.peek() != Tok::Eof && !parser.at_header(&source) {
                match parser.peek() {
                    Tok::LBrace => depth += 1,
                    Tok::RBrace => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                parser.bump();
            }
            (method.body, method.line_map) = source.block_body(&tokens[begin..parser.pos]);
            if !parser.eat(Tok::RBrace) {
                missing_close = Some(ParseError {
                    at: open,
                    message: "Unclosed method body".into(),
                });
            }
        } else {
            parser.pos = after_signature;
            let signature_only = plane_kind == PlaneKind::Interface
                && matches!(parser.peek(), Tok::Newline | Tok::Semi | Tok::Eof);
            if !signature_only {
                method.parse_errors.push(source.header_error(
                    &method.id,
                    ParseError {
                        at: header_end,
                        message: "Expected a method body".into(),
                    },
                ));
                while !matches!(parser.peek(), Tok::Newline | Tok::Semi | Tok::Eof)
                    && !parser.at_header(&source)
                {
                    parser.bump();
                }
            }
        }

        if method.parse_errors.is_empty() {
            let analysis = analyze_method_body(&method, known_types);
            method.parse_errors = analysis.errors;
            for error in &mut method.parse_errors {
                error.text = source.text(error.line).into();
            }
            if let Some(error) = missing_close {
                if method.parse_errors.is_empty() {
                    method
                        .parse_errors
                        .push(source.header_error(&method.id, error));
                }
            }
        }
        if let Some(at) = interface_body {
            method.parse_errors.push(source.header_error(
                &method.id,
                ParseError {
                    at,
                    message: "Interface methods must be signatures".into(),
                },
            ));
        }
        result.errors.extend(method.parse_errors.iter().cloned());
        result.methods.push(method);
        parser.separators();
    }
    result.errors.sort_by_key(|error| error.line);
    result
}

pub(crate) fn format_method_signature(cf: &ClassFile, method: &MethodDef) -> String {
    let vis = match method.visibility {
        Visibility::Public => "public",
        Visibility::Private => "private",
    };
    let mut signature = format!("{vis} func ");
    if !method.is_static && cf.kind != PlaneKind::Interface {
        let receiver = method.receiver_name.as_deref().unwrap_or("this");
        write!(signature, "({} {receiver}) ", cf.class_name).unwrap();
    }
    let params = method
        .params
        .iter()
        .map(|p| format!("{} {}", p.ty, p.name))
        .collect::<Vec<_>>()
        .join(", ");
    write!(signature, "{}({params})", method.name).unwrap();
    if !method.return_type.is_empty() && method.return_type != "void" {
        write!(signature, " {}", method.return_type).unwrap();
    }
    signature
}

pub fn format_methods_buffer(cf: &ClassFile) -> String {
    if let Some(source) = cf.methods_source.as_ref().filter(|s| !s.is_empty()) {
        return source.clone();
    }
    cf.methods
        .iter()
        .map(|method| {
            let mut source = String::new();
            for annotation in &method.annotations {
                writeln!(source, "@{annotation}").unwrap();
            }
            source.push_str(&format_method_signature(cf, method));
            if cf.kind == PlaneKind::Interface {
                return source;
            }
            if let (true, [line]) = (method.is_expr_body, method.body.as_slice()) {
                if let Some(expr) = line.trim_start().strip_prefix("return ") {
                    write!(source, " => {expr}").unwrap();
                    return source;
                }
            }
            source.push_str(" {\n");
            source.push_str(&format_body(&method.body));
            source.push('}');
            source
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub(crate) fn format_body(body: &[String]) -> String {
    let mut out = String::new();
    // Stored Monaco lines are trimmed. Use lexical braces to recover their indentation.
    let joined = body.join("\n");
    let tokens = tokenize(&joined);
    let lines = SourceLines::new(&joined);
    let mut depth: usize = 1;
    let mut tokens = tokens.iter().peekable();
    for (i, line) in joined.lines().enumerate() {
        let end = lines.starts.get(i + 1).copied().unwrap_or(joined.len());
        let closes_block = tokens
            .peek()
            .is_some_and(|t| t.start < end && t.kind == Tok::RBrace);
        if !line.trim().is_empty() {
            let depth = depth.saturating_sub(usize::from(closes_block)).max(1);
            writeln!(out, "{}{}", "    ".repeat(depth), line.trim()).unwrap();
        } else {
            out.push('\n');
        }
        while let Some(token) = tokens.next_if(|t| t.start < end) {
            match token.kind {
                Tok::LBrace => depth += 1,
                Tok::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    out
}

pub(crate) enum LineFragment {
    Statement(Stmt),
    Close,
    Else,
    ElseIf(Stmt),
    Case(Vec<Expr>),
    Default,
}

pub(crate) fn parse_line_fragment(
    line: &str,
    known_types: &[String],
) -> Result<LineFragment, String> {
    if let Ok(stmt) = parse_stmt_line(line, known_types) {
        return Ok(LineFragment::Statement(stmt));
    }
    let mut tokens = tokenize(line);
    let eof = tokens.pop().unwrap();
    while tokens.last().is_some_and(|t| t.kind == Tok::Newline) {
        tokens.pop();
    }
    let opens = tokens.last().is_some_and(|t| t.kind == Tok::LBrace);
    if opens {
        tokens.push(Token {
            kind: Tok::RBrace,
            ..eof.clone()
        });
    }
    tokens.push(eof);
    let mut p = Parser::new(&tokens, known_types);
    p.newlines();
    let closes = p.eat(Tok::RBrace);
    let result = if p.eat_word("else") {
        if p.at_word("if") {
            p.stmt().map(LineFragment::ElseIf)
        } else {
            p.block().map(|_| LineFragment::Else)
        }
    } else if closes {
        Ok(LineFragment::Close)
    } else if p.eat_word("case") {
        p.expr_list()
            .and_then(|exprs| p.expect(Tok::Colon).map(|()| LineFragment::Case(exprs)))
    } else if p.eat_word("default") {
        p.expect(Tok::Colon).map(|()| LineFragment::Default)
    } else if opens
        && ["if", "while", "for", "switch"]
            .iter()
            .any(|word| p.at_word(word))
    {
        p.stmt().map(LineFragment::Statement)
    } else {
        Err(p.error(format!("Unexpected token {:?}", p.peek())))
    };
    result
        .and_then(|fragment| p.expect(Tok::Eof).map(|()| fragment))
        .map_err(|e| e.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::GrimoireProject;
    use crate::layout::build_class_scene;
    use crate::rune::{encode_word, try_encode_line_text};
    use crate::scene::{DrawCmd, RingStyle};

    fn file(name: &str, kind: PlaneKind, methods: Vec<MethodDef>) -> ClassFile {
        ClassFile {
            id: name.into(),
            class_name: name.into(),
            kind,
            methods,
            package: String::new(),
            enum_variants: Vec::new(),
            methods_source: None,
            is_entry: false,
            summary: String::new(),
            imports: Vec::new(),
            extends: None,
            implements: Vec::new(),
            invariants: Vec::new(),
            fields: Vec::new(),
            structs: Vec::new(),
            constructor: None,
        }
    }

    #[test]
    fn parses_all_documented_method_buffers() {
        let docs = include_str!("../../../../docs/magie-examples.md");
        let known_types = [
            "People",
            "Student",
            "Main",
            "Direction",
            "Position",
            "Solver",
            "EuclideanSolver",
            "Minotaur",
            "PathFinder",
            "ArcanaMath",
        ]
        .map(str::to_owned);
        let mut count = 0;
        for section in docs.split("### `").skip(1) {
            let (path, rest) = section.split_once('`').unwrap();
            let Some(buffer) = rest
                .split_once("```go\n")
                .and_then(|(_, body)| body.split_once("```").map(|(body, _)| body))
            else {
                continue;
            };
            let name = path
                .rsplit('/')
                .next()
                .unwrap()
                .strip_suffix(".magie")
                .unwrap();
            // Direction's documentation contains a plane declaration owned by the form UI.
            if name == "Direction" {
                continue;
            }
            let kind = if name == "Solver" {
                PlaneKind::Interface
            } else {
                PlaneKind::Class
            };
            let parsed = parse_methods_buffer(buffer, name, kind, &known_types);
            assert!(parsed.errors.is_empty(), "{name}: {:?}", parsed.errors);
            assert!(!parsed.methods.is_empty(), "{name}");
            let cf = file(name, kind, parsed.methods);
            let formatted = format_methods_buffer(&cf);
            let roundtrip = parse_methods_buffer(&formatted, name, kind, &known_types);
            assert!(
                roundtrip.errors.is_empty(),
                "{formatted}\n{:?}",
                roundtrip.errors
            );
            assert_eq!(roundtrip.methods.len(), cf.methods.len());
            for (original, formatted) in cf.methods.iter().zip(roundtrip.methods.iter()) {
                assert_eq!(original.body, formatted.body);
                assert_eq!(original.receiver_name, formatted.receiver_name);
                assert_eq!(original.annotations, formatted.annotations);
            }
            count += 1;
        }
        assert_eq!(count, 9);
    }

    #[test]
    fn distinguishes_ternary_from_postfix_propagation() {
        let parse = |source| parse_expr_text(source, &[]).unwrap();
        assert!(matches!(parse("a || b ? -c : d ? e : f"),
            Expr::Ternary { cond, else_expr, .. }
            if matches!(*cond, Expr::Binary { op: BinOp::Or, .. })
                && matches!(*else_expr, Expr::Ternary { .. })));
        assert!(matches!(parse("ready ? inner ? a : b : c"),
            Expr::Ternary { then_expr, .. } if matches!(*then_expr, Expr::Ternary { .. })));
        assert!(matches!(parse("obj.run()?[0] + next()?"),
            Expr::Binary { left, right, .. }
            if matches!(&*left, Expr::Index {object, ..} if matches!(object.as_ref(), Expr::TryPropagate(_)))
                && matches!(*right, Expr::TryPropagate(_))));
        assert!(matches!(parse("f()? - 1"), Expr::Binary { left, .. }
            if matches!(*left, Expr::TryPropagate(_))));
        assert!(parse_expr_text("true ? 1 :", &[]).is_err());
        assert!(parse_stmt_block(&["run()?".into(), "ready ? 1 : 2".into()], &[]).is_ok());
    }

    #[test]
    fn interpolation_and_v03_statements() {
        let source = r#"
            var msg = $"{{arcana}} {names[0] == "A" ? "first" : "other"} {$"x={x}"}"
            var a, e = divide()
            int i, j, k = 1, 2, 3
            List<List<int>> list = List<List<int>> [[1], [2]]
            for i, x in list {
                switch x[-1] {
                case 1, 2: list[i][0] *= 2
                default:
                    continue
                }
            }
            for i in 0..=10 { break }
            for (int i = 0; i < n; i += 1) run(i)
            return a, nil
        "#;
        let lines = source.lines().map(str::to_owned).collect::<Vec<_>>();
        let stmts = parse_stmt_block(&lines, &[]).unwrap();
        let Stmt::VarDecl { vars, .. } = &stmts[0] else {
            panic!()
        };
        let Some(Expr::InterpStr(parts)) = &vars[0].1 else {
            panic!()
        };
        assert_eq!(parts[0], InterpPart::Literal("{arcana} ".into()));
        assert!(matches!(parts[1], InterpPart::Expr(Expr::Ternary { .. })));
        assert!(matches!(parts[3], InterpPart::Expr(Expr::InterpStr(_))));
        assert!(
            matches!(&stmts[1], Stmt::MultiVarDecl { names, values, .. } if names.len() == 2 && values.len() == 1)
        );
        assert!(
            matches!(&stmts[2], Stmt::MultiVarDecl { names, values, .. } if names.len() == 3 && values.len() == 3)
        );
        assert!(
            matches!(&stmts[4], Stmt::ForEach { index_var: Some(i), item_var, body, .. }
            if i == "i" && item_var == "x" && matches!(&body[0], Stmt::Switch { cases, default_body, .. }
            if cases[0].0.len() == 2 && matches!(cases[0].1[0], Stmt::Assign { target: LValue::Index(..), .. })
            && default_body == &[Stmt::Continue]))
        );
        assert!(matches!(
            &stmts[5],
            Stmt::ForRange {
                inclusive: true,
                ..
            }
        ));
        assert!(matches!(&stmts[6], Stmt::For { .. }));
        assert!(matches!(&stmts[7], Stmt::Return(values) if values.len() == 2));
        for line in [
            "if cond {",
            "} else if cond {",
            "} else {",
            "for i, x in list {",
            "switch x {",
            "case X:",
            "default:",
            "}",
        ] {
            assert!(try_encode_line_text(line, &[]).is_ok(), "{line}");
        }
    }

    #[test]
    fn recovers_only_broken_lines_and_keeps_later_methods() {
        let src = "// editor buffer\n@trace\nfunc (Student s) update() err {\n    /* ignore\n       braces } */\n    if s.grade > 0 {\n        s.grade =\n        s.grade += 1\n    } else {\n        return nil\n    }\n    return nil\n}\ninvalid @@@\nfunc broken(int) { }\nfunc update() int =>\n    2\n";
        let parsed = parse_methods_buffer(src, "Student", PlaneKind::Class, &[]);
        assert_eq!(parsed.methods.len(), 2, "{:?}", parsed.errors);
        assert_eq!(
            parsed.errors.iter().map(|e| e.line).collect::<Vec<_>>(),
            [7, 14, 15]
        );
        let first = &parsed.methods[0];
        assert_eq!(first.source_start_line, 3);
        assert_eq!(first.line_map, [6, 7, 8, 9, 10, 11, 12]);
        assert_eq!(first.parse_errors[0].zone_id, "m:update:L2");
        assert_eq!(parsed.methods[1].id, "m:update_2");
        assert_eq!(parsed.methods[1].line_map, [17]);
        let project = GrimoireProject {
            name: "test".into(),
            entry_class: String::new(),
            files: vec![file("Student", PlaneKind::Class, parsed.methods)],
        };
        let scene = build_class_scene(&project, "Student");
        let errors: Vec<_> = scene
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                DrawCmd::ArcSector {
                    is_error: true,
                    source_line,
                    zone_id,
                    tokens,
                    ..
                } => {
                    assert_eq!(*tokens, encode_word("s.grade ="));
                    Some((zone_id.as_str(), *source_line))
                }
                _ => None,
            })
            .collect();
        assert_eq!(errors, [("m:update:L2", Some(7))]);
        assert!(scene.commands.iter().any(|cmd| matches!(
            cmd,
            DrawCmd::ArcSector {
                is_section_header: true,
                source_line: Some(3),
                ..
            }
        )));
    }

    #[test]
    fn recovers_unclosed_call_and_parameter_list() {
        let src =
            "func first() {\n  f(\n  retry()\n  return\n}\nfunc broken(\nfunc later() => nil\n";
        let parsed = parse_methods_buffer(src, "Example", PlaneKind::Class, &[]);
        assert_eq!(
            parsed
                .methods
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            ["first", "later"]
        );
        assert_eq!(
            parsed.errors.iter().map(|e| e.line).collect::<Vec<_>>(),
            [2, 6]
        );
    }

    #[test]
    fn parses_type_first_receivers_with_optional_space_after_paren() {
        for source in [
            "public func (Student s) updateGrade(int i) err { s.grade = i; return nil }",
            "func (Student s)updateGrade(int i) err { s.grade = i; return nil }",
        ] {
            let parsed = parse_methods_buffer(source, "Student", PlaneKind::Class, &[]);
            assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
            assert_eq!(parsed.methods.len(), 1);
            let cf = file("Student", PlaneKind::Class, parsed.methods);
            assert_eq!(
                format_methods_buffer(&cf).lines().next(),
                Some("public func (Student s) updateGrade(int i) err {")
            );
        }

        let reversed = parse_methods_buffer(
            "func (s Student) updateGrade(int i) err { return nil }",
            "Student",
            PlaneKind::Class,
            &[],
        );
        assert!(reversed.methods.is_empty());
        assert_eq!(reversed.errors.len(), 1);
        assert_eq!(
            reversed.errors[0].message,
            "Expected receiver type Student, found s"
        );

        let interface = parse_methods_buffer(
            "func (Solver s) solve() int",
            "Solver",
            PlaneKind::Interface,
            &[],
        );
        assert!(interface.methods.is_empty());
        assert_eq!(interface.errors.len(), 1);
        assert_eq!(
            interface.errors[0].message,
            "Interface methods omit the receiver"
        );
    }

    #[test]
    fn formats_legacy_receivers_and_renders_plane_kinds() {
        let parsed = parse_methods_buffer(
            "func (Student s) get() int { return this.grade }",
            "Student",
            PlaneKind::Class,
            &[],
        );
        assert!(parsed.errors.is_empty());
        let mut cf = file("Student", PlaneKind::Class, parsed.methods);
        cf.methods[0].receiver_name = None;
        assert!(format_methods_buffer(&cf).contains("public func (Student this) get()"));
        cf.methods_source = Some(" `raw` \n".into());
        assert_eq!(format_methods_buffer(&cf), " `raw` \n");

        let invalid =
            parse_methods_buffer("func solve() int {}", "Solver", PlaneKind::Interface, &[]);
        assert_eq!(invalid.errors.len(), 1);
        assert_eq!(invalid.errors[0].line, 1);
        let solver = parse_methods_buffer("func solve() int", "Solver", PlaneKind::Interface, &[]);
        assert!(solver.errors.is_empty());
        assert!(!solver.methods[0].is_static);
        let mut direction = file("Direction", PlaneKind::Enum, Vec::new());
        direction.enum_variants = vec!["North".into(), "East".into()];
        let project = GrimoireProject {
            name: "test".into(),
            entry_class: String::new(),
            files: vec![
                direction,
                file("Solver", PlaneKind::Interface, solver.methods),
            ],
        };
        let scene = build_class_scene(&project, "Solver");
        assert_eq!(scene.plane_kind, PlaneKind::Interface);
        assert!(scene.commands.iter().any(|cmd| matches!(cmd,
            DrawCmd::Ring { id, style: RingStyle::Dotted, fill_core: false, .. } if id == "core:shell")));
        assert_eq!(
            scene
                .commands
                .iter()
                .filter(|cmd| matches!(cmd, DrawCmd::ArcSector { .. }))
                .count(),
            1
        );
        let scene = build_class_scene(&project, "Direction");
        assert_eq!(scene.plane_kind, PlaneKind::Enum);
        assert_eq!(
            scene
                .commands
                .iter()
                .filter(|cmd| matches!(cmd,
            DrawCmd::ArcSector { plain_text, .. } if plain_text == "North" || plain_text == "East"))
                .count(),
            2
        );
    }
}
