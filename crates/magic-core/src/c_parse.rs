use crate::ir::{
    BinOp, ClassDef, Expr, FieldDef, FuncDef, LValue, ParamDef, Program, Stmt, TypeName, UnaryOp,
    VarDeclItem,
};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Int(i64),
    Double(f64),
    Char(char),
    Str(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Dot,
    Arrow,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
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
    PlusPlus,
    MinusMinus,
    Eof,
}

struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    _src: &'a str,
    pub includes: Vec<String>,
    pub notes: Vec<String>,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            chars: src.chars().collect(),
            pos: 0,
            _src: src,
            includes: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek2(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn tokenize(&mut self) -> Result<Vec<Tok>, String> {
        let mut out = Vec::new();
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.bump();
                continue;
            }
            // Preprocessor directive (#include ...)
            if ch == '#' {
                let mut line = String::new();
                while let Some(c) = self.bump() {
                    if c == '\n' {
                        break;
                    }
                    line.push(c);
                }
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("#include") {
                    let inc = rest.trim().to_string();
                    if !inc.is_empty() {
                        self.includes.push(inc);
                    }
                }
                continue;
            }
            // Line comment
            if ch == '/' && self.peek2() == Some('/') {
                self.bump();
                self.bump();
                let mut text = String::new();
                while let Some(c) = self.bump() {
                    if c == '\n' {
                        break;
                    }
                    text.push(c);
                }
                let t = text.trim().to_string();
                if !t.is_empty() && !t.starts_with("@class") {
                    self.notes.push(t);
                }
                continue;
            }
            // Block comment
            if ch == '/' && self.peek2() == Some('*') {
                self.bump();
                self.bump();
                let mut text = String::new();
                while let Some(c) = self.bump() {
                    if c == '*' && self.peek() == Some('/') {
                        self.bump();
                        break;
                    }
                    text.push(c);
                }
                let t = text.trim().to_string();
                if !t.is_empty() && !t.starts_with("@class") {
                    self.notes.push(t);
                }
                continue;
            }
            // String literal
            if ch == '"' {
                self.bump();
                let mut s = String::new();
                while let Some(c) = self.bump() {
                    if c == '"' {
                        break;
                    }
                    if c == '\\' {
                        if let Some(esc) = self.bump() {
                            match esc {
                                'n' => s.push('\n'),
                                't' => s.push('\t'),
                                'r' => s.push('\r'),
                                '\\' => s.push('\\'),
                                '"' => s.push('"'),
                                other => {
                                    s.push('\\');
                                    s.push(other);
                                }
                            }
                        }
                    } else {
                        s.push(c);
                    }
                }
                out.push(Tok::Str(s));
                continue;
            }
            // Char literal
            if ch == '\'' {
                self.bump();
                let c = match self.bump() {
                    Some('\\') => match self.bump() {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some(other) => other,
                        None => return Err("Unterminated char literal".into()),
                    },
                    Some(x) => x,
                    None => return Err("Unterminated char literal".into()),
                };
                if self.bump() != Some('\'') {
                    return Err("Expected closing single quote".into());
                }
                out.push(Tok::Char(c));
                continue;
            }
            // Numbers
            if ch.is_ascii_digit() {
                let mut s = String::new();
                let mut is_float = false;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        s.push(c);
                        self.bump();
                    } else if c == '.' && !is_float && self.peek2().is_some_and(|n| n.is_ascii_digit()) {
                        is_float = true;
                        s.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
                if is_float {
                    let v: f64 = s.parse().map_err(|_| format!("Invalid float: {}", s))?;
                    out.push(Tok::Double(v));
                } else {
                    let v: i64 = s.parse().map_err(|_| format!("Invalid int: {}", s))?;
                    out.push(Tok::Int(v));
                }
                continue;
            }
            // Identifiers
            if ch.is_ascii_alphabetic() || ch == '_' {
                let mut s = String::new();
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        s.push(c);
                        self.bump();
                    } else {
                        break;
                    }
                }
                out.push(Tok::Ident(s));
                continue;
            }
            // Two-char operators
            let two = (ch, self.peek2());
            match two {
                ('=', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Eq);
                    continue;
                }
                ('!', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Neq);
                    continue;
                }
                ('<', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Lte);
                    continue;
                }
                ('>', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Gte);
                    continue;
                }
                ('&', Some('&')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::And);
                    continue;
                }
                ('|', Some('|')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Or);
                    continue;
                }
                ('-', Some('>')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::Arrow);
                    continue;
                }
                ('+', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::PlusAssign);
                    continue;
                }
                ('-', Some('=')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::MinusAssign);
                    continue;
                }
                ('+', Some('+')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::PlusPlus);
                    continue;
                }
                ('-', Some('-')) => {
                    self.bump();
                    self.bump();
                    out.push(Tok::MinusMinus);
                    continue;
                }
                _ => {}
            }
            // Single-char punctuation/ops
            self.bump();
            let tok = match ch {
                '(' => Tok::LParen,
                ')' => Tok::RParen,
                '{' => Tok::LBrace,
                '}' => Tok::RBrace,
                '[' => Tok::LBracket,
                ']' => Tok::RBracket,
                ';' => Tok::Semi,
                ',' => Tok::Comma,
                '.' => Tok::Dot,
                '=' => Tok::Assign,
                '+' => Tok::Plus,
                '-' => Tok::Minus,
                '*' => Tok::Star,
                '/' => Tok::Slash,
                '%' => Tok::Percent,
                '&' => Tok::Amp,
                '<' => Tok::Lt,
                '>' => Tok::Gt,
                '!' => Tok::Bang,
                other => return Err(format!("Unexpected character: '{}'", other)),
            };
            out.push(tok);
        }
        out.push(Tok::Eof);
        Ok(out)
    }
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
    next_id: usize,
    known_classes: HashSet<String>,
}

impl Parser {
    fn new(tokens: Vec<Tok>, known_classes: HashSet<String>) -> Self {
        Self {
            tokens,
            pos: 0,
            next_id: 1,
            known_classes,
        }
    }

    fn gen_id(&mut self, prefix: &str) -> String {
        let id = format!("{}:{}", prefix, self.next_id);
        self.next_id += 1;
        id
    }

    fn peek(&self) -> &Tok {
        self.tokens.get(self.pos).unwrap_or(&Tok::Eof)
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        self.tokens.get(self.pos + offset).unwrap_or(&Tok::Eof)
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

    fn is_type_start(&self) -> bool {
        match self.peek() {
            Tok::Ident(s) => {
                matches!(s.as_str(), "int" | "double" | "float" | "char" | "void")
                    || self.known_classes.contains(s)
            }
            _ => false,
        }
    }

    fn parse_base_type(&mut self) -> Result<TypeName, String> {
        let name = self.expect_ident()?;
        Ok(match name.as_str() {
            "int" => TypeName::Int,
            "double" | "float" => TypeName::Double,
            "char" => TypeName::Char,
            "void" => TypeName::Void,
            other => TypeName::Class(other.to_string()),
        })
    }

    fn parse_program(&mut self, includes: Vec<String>, notes: Vec<String>) -> Result<Program, String> {
        let mut classes: Vec<ClassDef> = Vec::new();
        let mut class_idx: HashMap<String, usize> = HashMap::new();
        let mut functions: Vec<FuncDef> = Vec::new();

        while !matches!(self.peek(), Tok::Eof) {
            // `typedef struct Name { ... } Name;`
            if matches!(self.peek(), Tok::Ident(s) if s == "typedef") {
                let cls = self.parse_typedef_struct()?;
                self.known_classes.insert(cls.name.clone());
                class_idx.insert(cls.name.clone(), classes.len());
                classes.push(cls);
                continue;
            }
            // `class Name { ... }` sugar
            if matches!(self.peek(), Tok::Ident(s) if s == "class") {
                let cls = self.parse_class_sugar()?;
                self.known_classes.insert(cls.name.clone());
                class_idx.insert(cls.name.clone(), classes.len());
                classes.push(cls);
                continue;
            }
            // Function or forward declaration
            let ret_ty = self.parse_base_type()?;
            let name = self.expect_ident()?;
            self.expect(&Tok::LParen)?;
            let mut raw_params: Vec<(TypeName, bool, String)> = Vec::new();
            if !matches!(self.peek(), Tok::RParen) {
                loop {
                    let pty = self.parse_base_type()?;
                    let mut is_ptr = false;
                    if matches!(self.peek(), Tok::Star) {
                        self.bump();
                        is_ptr = true;
                    }
                    let pname = self.expect_ident()?;
                    let mut full_ty = pty;
                    if matches!(self.peek(), Tok::LBracket) {
                        self.bump();
                        let len = if let Tok::Int(n) = self.peek().clone() {
                            self.bump();
                            n as usize
                        } else {
                            0
                        };
                        self.expect(&Tok::RBracket)?;
                        full_ty = TypeName::Array {
                            elem: Box::new(full_ty),
                            len,
                        };
                    }
                    raw_params.push((full_ty, is_ptr, pname));
                    if matches!(self.peek(), Tok::Comma) {
                        self.bump();
                    } else {
                        break;
                    }
                }
            }
            self.expect(&Tok::RParen)?;

            // Forward declaration?
            if matches!(self.peek(), Tok::Semi) {
                self.bump();
                continue;
            }

            let body = self.parse_block()?;

            // Detect Class_method(Class* self, ...) pattern to reconstruct OOP ClassCircle methods
            let matched_class_method = if let Some((TypeName::Class(cls_name), true, first_name)) =
                raw_params.first()
            {
                if first_name == "self" {
                    let prefix = format!("{}_", cls_name);
                    if let Some(method_name) = name.strip_prefix(&prefix) {
                        class_idx
                            .get(cls_name)
                            .copied()
                            .map(|idx| (cls_name.clone(), method_name.to_string(), idx))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            if let Some((cls_name, method_name, idx)) = matched_class_method {
                let params = raw_params[1..]
                    .iter()
                    .map(|(ty, _, pname)| ParamDef {
                        id: self.gen_id("param"),
                        name: pname.clone(),
                        ty: ty.clone(),
                    })
                    .collect();
                let normalized_body =
                    normalize_self_method_body(body, &classes[idx], &self.known_classes);
                let method = FuncDef {
                    id: format!("cls:{}:fn:{}", cls_name, method_name),
                    name: method_name,
                    return_type: ret_ty.clone(),
                    params,
                    body: normalized_body,
                };
                classes[idx].methods.push(method);
            } else {
                let params = raw_params
                    .into_iter()
                    .map(|(ty, _, pname)| ParamDef {
                        id: self.gen_id("param"),
                        name: pname,
                        ty,
                    })
                    .collect();
                let normalized_body = rewrite_c_method_calls_in_stmts(body, &self.known_classes);
                functions.push(FuncDef {
                    id: format!("fn:{}", name),
                    name,
                    return_type: ret_ty,
                    params,
                    body: normalized_body,
                });
            }
        }

        let mut prog = Program {
            name: "Imported Circle".to_string(),
            includes: if includes.is_empty() {
                vec!["<stdio.h>".to_string()]
            } else {
                includes
            },
            notes,
            classes,
            functions,
            links: Vec::new(),
            placements: HashMap::new(),
        };
        prog.rebuild_links();
        Ok(prog)
    }

    fn parse_typedef_struct(&mut self) -> Result<ClassDef, String> {
        self.expect(&Tok::Ident("typedef".into()))?;
        self.expect(&Tok::Ident("struct".into()))?;
        let struct_name = if let Tok::Ident(s) = self.peek().clone() {
            self.bump();
            Some(s)
        } else {
            None
        };
        self.expect(&Tok::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
            let mut ty = self.parse_base_type()?;
            let fname = self.expect_ident()?;
            if matches!(self.peek(), Tok::LBracket) {
                self.bump();
                let len = match self.bump() {
                    Tok::Int(n) => n as usize,
                    other => return Err(format!("Expected array length, found {:?}", other)),
                };
                self.expect(&Tok::RBracket)?;
                ty = TypeName::Array {
                    elem: Box::new(ty),
                    len,
                };
            }
            self.expect(&Tok::Semi)?;
            fields.push(FieldDef {
                id: String::new(),
                name: fname,
                ty,
                default_init: None,
            });
        }
        self.expect(&Tok::RBrace)?;
        let alias = self.expect_ident()?;
        self.expect(&Tok::Semi)?;
        let name = struct_name.unwrap_or(alias);
        for f in &mut fields {
            f.id = format!("cls:{}:fld:{}", name, f.name);
        }
        Ok(ClassDef {
            id: format!("cls:{}", name),
            name,
            fields,
            methods: Vec::new(),
        })
    }

    fn parse_class_sugar(&mut self) -> Result<ClassDef, String> {
        self.expect(&Tok::Ident("class".into()))?;
        let name = self.expect_ident()?;
        self.known_classes.insert(name.clone());
        self.expect(&Tok::LBrace)?;
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
            let mut ty = self.parse_base_type()?;
            let member_name = self.expect_ident()?;
            if matches!(self.peek(), Tok::LParen) {
                self.bump();
                let mut params = Vec::new();
                if !matches!(self.peek(), Tok::RParen) {
                    loop {
                        let pty = self.parse_base_type()?;
                        let pname = self.expect_ident()?;
                        params.push(ParamDef {
                            id: self.gen_id("param"),
                            name: pname,
                            ty: pty,
                        });
                        if matches!(self.peek(), Tok::Comma) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&Tok::RParen)?;
                let body = self.parse_block()?;
                methods.push(FuncDef {
                    id: format!("cls:{}:fn:{}", name, member_name),
                    name: member_name,
                    return_type: ty,
                    params,
                    body,
                });
            } else {
                if matches!(self.peek(), Tok::LBracket) {
                    self.bump();
                    let len = match self.bump() {
                        Tok::Int(n) => n as usize,
                        other => return Err(format!("Expected array length, found {:?}", other)),
                    };
                    self.expect(&Tok::RBracket)?;
                    ty = TypeName::Array {
                        elem: Box::new(ty),
                        len,
                    };
                }
                let default_init = if matches!(self.peek(), Tok::Assign) {
                    self.bump();
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect(&Tok::Semi)?;
                fields.push(FieldDef {
                    id: format!("cls:{}:fld:{}", name, member_name),
                    name: member_name,
                    ty,
                    default_init,
                });
            }
        }
        self.expect(&Tok::RBrace)?;
        if matches!(self.peek(), Tok::Semi) {
            self.bump();
        }
        Ok(ClassDef {
            id: format!("cls:{}", name),
            name,
            fields,
            methods,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&Tok::LBrace)?;
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
            stmts.push(self.parse_stmt(true)?);
        }
        self.expect(&Tok::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self, require_semi: bool) -> Result<Stmt, String> {
        match self.peek() {
            Tok::Ident(s) if s == "if" => {
                self.bump();
                self.expect(&Tok::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Tok::RParen)?;
                let then_body = if matches!(self.peek(), Tok::LBrace) {
                    self.parse_block()?
                } else if matches!(self.peek(), Tok::Eof) {
                    Vec::new()
                } else {
                    vec![self.parse_stmt(require_semi)?]
                };
                let else_body = if matches!(self.peek(), Tok::Ident(e) if e == "else") {
                    self.bump();
                    if matches!(self.peek(), Tok::LBrace) {
                        self.parse_block()?
                    } else if matches!(self.peek(), Tok::Eof) {
                        Vec::new()
                    } else {
                        vec![self.parse_stmt(require_semi)?]
                    }
                } else {
                    Vec::new()
                };
                Ok(Stmt::If {
                    id: self.gen_id("if"),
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
                let body = if matches!(self.peek(), Tok::LBrace) {
                    self.parse_block()?
                } else if matches!(self.peek(), Tok::Eof) {
                    Vec::new()
                } else {
                    vec![self.parse_stmt(require_semi)?]
                };
                Ok(Stmt::While {
                    id: self.gen_id("while"),
                    cond,
                    body,
                })
            }
            Tok::Ident(s) if s == "for" => {
                self.bump();
                self.expect(&Tok::LParen)?;
                let init = if matches!(self.peek(), Tok::Semi) {
                    None
                } else {
                    Some(Box::new(self.parse_stmt(false)?))
                };
                self.expect(&Tok::Semi)?;
                let cond = if matches!(self.peek(), Tok::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect(&Tok::Semi)?;
                let step = if matches!(self.peek(), Tok::RParen) {
                    None
                } else {
                    Some(Box::new(self.parse_stmt(false)?))
                };
                self.expect(&Tok::RParen)?;
                let body = if matches!(self.peek(), Tok::LBrace) {
                    self.parse_block()?
                } else if matches!(self.peek(), Tok::Eof) {
                    Vec::new()
                } else {
                    vec![self.parse_stmt(require_semi)?]
                };
                Ok(Stmt::For {
                    id: self.gen_id("for"),
                    init,
                    cond,
                    step,
                    body,
                })
            }
            Tok::Ident(s) if s == "return" => {
                self.bump();
                let expr = if matches!(self.peek(), Tok::Semi | Tok::Eof | Tok::RBrace) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                if require_semi && matches!(self.peek(), Tok::Semi) {
                    self.bump();
                }
                Ok(Stmt::Return {
                    id: self.gen_id("ret"),
                    expr,
                })
            }
            _ => {
                // Variable declaration (supports single, C99 multi `int a = 1, b = 2;`, and Python-style `int a, b, c = 1, 2, 3;`)
                if self.is_type_start() && matches!(self.peek_at(1), Tok::Ident(_)) {
                    let base_ty = self.parse_base_type()?;
                    let mut items: Vec<VarDeclItem> = Vec::new();
                    let mut had_any_init = false;
                    let mut python_tuple_values: Option<Vec<Expr>> = None;

                    loop {
                        let name = self.expect_ident()?;
                        let mut item_ty = base_ty.clone();
                        if matches!(self.peek(), Tok::LBracket) {
                            self.bump();
                            let len = match self.bump() {
                                Tok::Int(n) => n as usize,
                                other => {
                                    return Err(format!("Expected array length, found {:?}", other))
                                }
                            };
                            self.expect(&Tok::RBracket)?;
                            item_ty = TypeName::Array {
                                elem: Box::new(item_ty),
                                len,
                            };
                        }
                        let mut init = None;
                        if matches!(self.peek(), Tok::Assign) {
                            self.bump();
                            let first_val = if matches!(self.peek(), Tok::LBrace) {
                                self.parse_struct_init()?
                            } else {
                                self.parse_expr()?
                            };
                            // Detect Python-style `int a, b, c = 1, 2, 3`:
                            // If prior items had no initializers, we are on >= 2nd item, and next is `,` followed by non-decl-assign exprs
                            if !had_any_init
                                && !items.is_empty()
                                && matches!(self.peek(), Tok::Comma)
                                && !matches!(self.peek_at(2), Tok::Assign)
                            {
                                let mut vals = vec![first_val];
                                while matches!(self.peek(), Tok::Comma) {
                                    self.bump();
                                    let v = if matches!(self.peek(), Tok::LBrace) {
                                        self.parse_struct_init()?
                                    } else {
                                        self.parse_expr()?
                                    };
                                    vals.push(v);
                                }
                                items.push(VarDeclItem {
                                    id: self.gen_id("var"),
                                    name,
                                    ty: item_ty,
                                    init: None,
                                });
                                python_tuple_values = Some(vals);
                                break;
                            }
                            had_any_init = true;
                            init = Some(first_val);
                        }
                        items.push(VarDeclItem {
                            id: self.gen_id("var"),
                            name,
                            ty: item_ty,
                            init,
                        });
                        if matches!(self.peek(), Tok::Comma) {
                            self.bump();
                        } else {
                            break;
                        }
                    }

                    if let Some(vals) = python_tuple_values {
                        if vals.len() != items.len() {
                            return Err(format!(
                                "Tuple initialization count mismatch: {} variables vs {} values",
                                items.len(),
                                vals.len()
                            ));
                        }
                        for (item, val) in items.iter_mut().zip(vals.into_iter()) {
                            item.init = Some(val);
                        }
                    }

                    if require_semi && matches!(self.peek(), Tok::Semi) {
                        self.bump();
                    }
                    if items.len() == 1 {
                        let one = items.into_iter().next().unwrap();
                        return Ok(Stmt::VarDecl {
                            id: one.id,
                            name: one.name,
                            ty: one.ty,
                            init: one.init,
                        });
                    }
                    return Ok(Stmt::VarDeclGroup {
                        id: self.gen_id("vargroup"),
                        base_ty,
                        vars: items,
                    });
                }

                // Assignment, compound assignment, ++/--, or expression statement
                let expr = self.parse_expr()?;
                match self.peek() {
                    Tok::Assign => {
                        self.bump();
                        let rhs = self.parse_expr()?;
                        if require_semi && matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        let target = expr_to_lvalue(&expr)?;
                        Ok(Stmt::Assign {
                            id: self.gen_id("stmt"),
                            target,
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
                        if require_semi && matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        let target = expr_to_lvalue(&expr)?;
                        Ok(Stmt::Assign {
                            id: self.gen_id("stmt"),
                            target,
                            expr: Expr::Binary {
                                op,
                                left: Box::new(expr),
                                right: Box::new(rhs),
                            },
                        })
                    }
                    Tok::PlusPlus | Tok::MinusMinus => {
                        let op = if matches!(self.bump(), Tok::PlusPlus) {
                            BinOp::Add
                        } else {
                            BinOp::Sub
                        };
                        if require_semi && matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        let target = expr_to_lvalue(&expr)?;
                        Ok(Stmt::Assign {
                            id: self.gen_id("stmt"),
                            target,
                            expr: Expr::Binary {
                                op,
                                left: Box::new(expr),
                                right: Box::new(Expr::IntLit { value: 1 }),
                            },
                        })
                    }
                    _ => {
                        if require_semi && matches!(self.peek(), Tok::Semi) {
                            self.bump();
                        }
                        Ok(Stmt::ExprStmt {
                            id: self.gen_id("stmt"),
                            expr,
                        })
                    }
                }
            }
        }
    }

    fn parse_struct_init(&mut self) -> Result<Expr, String> {
        self.expect(&Tok::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Tok::RBrace | Tok::Eof) {
            if matches!(self.peek(), Tok::Dot) {
                self.bump();
            }
            let fname = self.expect_ident()?;
            self.expect(&Tok::Assign)?;
            let val = self.parse_expr()?;
            fields.push((fname, val));
            if matches!(self.peek(), Tok::Comma) {
                self.bump();
            } else {
                break;
            }
        }
        self.expect(&Tok::RBrace)?;
        Ok(Expr::StructInit { fields })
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
            Tok::Amp => {
                // Address-of `&obj` used in C method calls `Class_method(&obj, ...)`
                self.bump();
                self.parse_unary()
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek() {
                Tok::Dot | Tok::Arrow => {
                    self.bump();
                    let member = self.expect_ident()?;
                    if matches!(self.peek(), Tok::LParen) {
                        let args = self.parse_arg_list()?;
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
                }
                Tok::LBracket => {
                    self.bump();
                    let idx = self.parse_expr()?;
                    self.expect(&Tok::RBracket)?;
                    expr = Expr::Index {
                        array: Box::new(expr),
                        index: Box::new(idx),
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, String> {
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
            Tok::Int(v) => Ok(Expr::IntLit { value: v }),
            Tok::Double(v) => Ok(Expr::DoubleLit { value: v }),
            Tok::Char(c) => Ok(Expr::CharLit { value: c }),
            Tok::Str(s) => Ok(Expr::StrLit { value: s }),
            Tok::Ident(name) => {
                if matches!(self.peek(), Tok::LParen) {
                    let args = self.parse_arg_list()?;
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Var { name })
                }
            }
            Tok::LParen => {
                let inner = self.parse_expr()?;
                self.expect(&Tok::RParen)?;
                Ok(inner)
            }
            other => Err(format!("Unexpected token in expression: {:?}", other)),
        }
    }
}

fn expr_to_lvalue(expr: &Expr) -> Result<LValue, String> {
    match expr {
        Expr::Var { name } => Ok(LValue::Var { name: name.clone() }),
        Expr::FieldAccess { object, field } => {
            if let Expr::Var { name } = object.as_ref() {
                Ok(LValue::Field {
                    object: name.clone(),
                    field: field.clone(),
                })
            } else {
                Err("Nested field assignment target is not supported in MVP".into())
            }
        }
        Expr::Index { array, index } => {
            if let Expr::Var { name } = array.as_ref() {
                Ok(LValue::Index {
                    array: name.clone(),
                    index: index.clone(),
                })
            } else {
                Err("Nested array assignment target is not supported in MVP".into())
            }
        }
        _ => Err("Invalid assignment target".into()),
    }
}

fn normalize_self_method_body(
    stmts: Vec<Stmt>,
    cls: &ClassDef,
    known_classes: &HashSet<String>,
) -> Vec<Stmt> {
    let fields: HashSet<String> = cls.fields.iter().map(|f| f.name.clone()).collect();
    stmts
        .into_iter()
        .map(|s| normalize_stmt_self(s, &fields, known_classes))
        .collect()
}

fn normalize_stmt_self(
    stmt: Stmt,
    fields: &HashSet<String>,
    known_classes: &HashSet<String>,
) -> Stmt {
    match stmt {
        Stmt::VarDecl { id, name, ty, init } => Stmt::VarDecl {
            id,
            name,
            ty,
            init: init.map(|e| normalize_expr_self(e, fields, known_classes)),
        },
        Stmt::VarDeclGroup { id, base_ty, vars } => Stmt::VarDeclGroup {
            id,
            base_ty,
            vars: vars
                .into_iter()
                .map(|mut item| {
                    item.init = item
                        .init
                        .map(|e| normalize_expr_self(e, fields, known_classes));
                    item
                })
                .collect(),
        },
        Stmt::Assign { id, target, expr } => {
            let norm_target = match target {
                LValue::Field { object, field } if object == "self" && fields.contains(&field) => {
                    LValue::Var { name: field }
                }
                other => other,
            };
            Stmt::Assign {
                id,
                target: norm_target,
                expr: normalize_expr_self(expr, fields, known_classes),
            }
        }
        Stmt::ExprStmt { id, expr } => Stmt::ExprStmt {
            id,
            expr: normalize_expr_self(expr, fields, known_classes),
        },
        Stmt::If {
            id,
            cond,
            then_body,
            else_body,
        } => Stmt::If {
            id,
            cond: normalize_expr_self(cond, fields, known_classes),
            then_body: then_body
                .into_iter()
                .map(|s| normalize_stmt_self(s, fields, known_classes))
                .collect(),
            else_body: else_body
                .into_iter()
                .map(|s| normalize_stmt_self(s, fields, known_classes))
                .collect(),
        },
        Stmt::While { id, cond, body } => Stmt::While {
            id,
            cond: normalize_expr_self(cond, fields, known_classes),
            body: body
                .into_iter()
                .map(|s| normalize_stmt_self(s, fields, known_classes))
                .collect(),
        },
        Stmt::For {
            id,
            init,
            cond,
            step,
            body,
        } => Stmt::For {
            id,
            init: init.map(|s| Box::new(normalize_stmt_self(*s, fields, known_classes))),
            cond: cond.map(|e| normalize_expr_self(e, fields, known_classes)),
            step: step.map(|s| Box::new(normalize_stmt_self(*s, fields, known_classes))),
            body: body
                .into_iter()
                .map(|s| normalize_stmt_self(s, fields, known_classes))
                .collect(),
        },
        Stmt::Return { id, expr } => Stmt::Return {
            id,
            expr: expr.map(|e| normalize_expr_self(e, fields, known_classes)),
        },
        Stmt::Empty { id } => Stmt::Empty { id },
        Stmt::MultiStmt { id, stmts } => Stmt::MultiStmt {
            id,
            stmts: stmts
                .into_iter()
                .map(|s| normalize_stmt_self(s, fields, known_classes))
                .collect(),
        },
    }
}

fn normalize_expr_self(
    expr: Expr,
    fields: &HashSet<String>,
    known_classes: &HashSet<String>,
) -> Expr {
    match expr {
        Expr::FieldAccess { object, field } => {
            if matches!(object.as_ref(), Expr::Var { name } if name == "self")
                && fields.contains(&field)
            {
                Expr::Var { name: field }
            } else {
                Expr::FieldAccess {
                    object: Box::new(normalize_expr_self(*object, fields, known_classes)),
                    field,
                }
            }
        }
        other => rewrite_c_method_call_expr(other, known_classes, Some(fields)),
    }
}

fn rewrite_c_method_calls_in_stmts(stmts: Vec<Stmt>, known_classes: &HashSet<String>) -> Vec<Stmt> {
    stmts
        .into_iter()
        .map(|s| rewrite_c_method_calls_in_stmt(s, known_classes))
        .collect()
}

fn rewrite_c_method_calls_in_stmt(stmt: Stmt, known_classes: &HashSet<String>) -> Stmt {
    match stmt {
        Stmt::VarDecl { id, name, ty, init } => Stmt::VarDecl {
            id,
            name,
            ty,
            init: init.map(|e| rewrite_c_method_call_expr(e, known_classes, None)),
        },
        Stmt::VarDeclGroup { id, base_ty, vars } => Stmt::VarDeclGroup {
            id,
            base_ty,
            vars: vars
                .into_iter()
                .map(|mut item| {
                    item.init = item
                        .init
                        .map(|e| rewrite_c_method_call_expr(e, known_classes, None));
                    item
                })
                .collect(),
        },
        Stmt::Assign { id, target, expr } => Stmt::Assign {
            id,
            target,
            expr: rewrite_c_method_call_expr(expr, known_classes, None),
        },
        Stmt::ExprStmt { id, expr } => Stmt::ExprStmt {
            id,
            expr: rewrite_c_method_call_expr(expr, known_classes, None),
        },
        Stmt::If {
            id,
            cond,
            then_body,
            else_body,
        } => Stmt::If {
            id,
            cond: rewrite_c_method_call_expr(cond, known_classes, None),
            then_body: rewrite_c_method_calls_in_stmts(then_body, known_classes),
            else_body: rewrite_c_method_calls_in_stmts(else_body, known_classes),
        },
        Stmt::While { id, cond, body } => Stmt::While {
            id,
            cond: rewrite_c_method_call_expr(cond, known_classes, None),
            body: rewrite_c_method_calls_in_stmts(body, known_classes),
        },
        Stmt::For {
            id,
            init,
            cond,
            step,
            body,
        } => Stmt::For {
            id,
            init: init.map(|s| Box::new(rewrite_c_method_calls_in_stmt(*s, known_classes))),
            cond: cond.map(|e| rewrite_c_method_call_expr(e, known_classes, None)),
            step: step.map(|s| Box::new(rewrite_c_method_calls_in_stmt(*s, known_classes))),
            body: rewrite_c_method_calls_in_stmts(body, known_classes),
        },
        Stmt::Return { id, expr } => Stmt::Return {
            id,
            expr: expr.map(|e| rewrite_c_method_call_expr(e, known_classes, None)),
        },
        Stmt::Empty { id } => Stmt::Empty { id },
        Stmt::MultiStmt { id, stmts } => Stmt::MultiStmt {
            id,
            stmts: rewrite_c_method_calls_in_stmts(stmts, known_classes),
        },
    }
}

fn rewrite_c_method_call_expr(
    expr: Expr,
    known_classes: &HashSet<String>,
    self_fields: Option<&HashSet<String>>,
) -> Expr {
    let map_child = |e: Expr| {
        if let Some(f) = self_fields {
            normalize_expr_self(e, f, known_classes)
        } else {
            rewrite_c_method_call_expr(e, known_classes, None)
        }
    };
    match expr {
        Expr::Call { name, args } => {
            let mapped_args: Vec<Expr> = args.into_iter().map(&map_child).collect();
            if let Some((prefix, method)) = name.split_once('_') {
                if known_classes.contains(prefix) && !mapped_args.is_empty() {
                    let mut iter = mapped_args.into_iter();
                    let recv = iter.next().unwrap();
                    let rest: Vec<Expr> = iter.collect();
                    return Expr::MethodCall {
                        receiver: Box::new(recv),
                        method: method.to_string(),
                        args: rest,
                    };
                }
            }
            Expr::Call {
                name,
                args: mapped_args,
            }
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => Expr::MethodCall {
            receiver: Box::new(map_child(*receiver)),
            method,
            args: args.into_iter().map(map_child).collect(),
        },
        Expr::Binary { op, left, right } => Expr::Binary {
            op,
            left: Box::new(map_child(*left)),
            right: Box::new(map_child(*right)),
        },
        Expr::Unary { op, expr } => Expr::Unary {
            op,
            expr: Box::new(map_child(*expr)),
        },
        Expr::Index { array, index } => Expr::Index {
            array: Box::new(map_child(*array)),
            index: Box::new(map_child(*index)),
        },
        Expr::FieldAccess { object, field } => Expr::FieldAccess {
            object: Box::new(map_child(*object)),
            field,
        },
        leaf => leaf,
    }
}

/// Parses a full C (or C+OOP class sugar) program into Bigraph IR.
pub fn parse_c_program(src: &str) -> Result<Program, String> {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens, HashSet::new());
    parser.parse_program(lexer.includes, lexer.notes)
}

/// Parses a single statement — or multiple `;`-separated statements on one concentric ring!
pub fn parse_single_stmt(
    src: &str,
    stmt_id: &str,
    known_classes: &[String],
) -> Result<Stmt, String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Ok(Stmt::Empty {
            id: stmt_id.to_string(),
        });
    }
    let mut lexer = Lexer::new(trimmed);
    let tokens = lexer.tokenize()?;
    let cls_set: HashSet<String> = known_classes.iter().cloned().collect();
    let mut parser = Parser::new(tokens, cls_set);

    let mut stmts = Vec::new();
    while !matches!(parser.peek(), Tok::Eof) {
        let s = parser.parse_stmt(true)?;
        stmts.push(s);
        while matches!(parser.peek(), Tok::Semi) {
            parser.bump();
        }
    }
    if stmts.is_empty() {
        return Ok(Stmt::Empty {
            id: stmt_id.to_string(),
        });
    }
    if stmts.len() == 1 {
        let mut stmt = stmts.into_iter().next().unwrap();
        assign_stmt_id(&mut stmt, stmt_id);
        return Ok(stmt);
    }
    for (idx, s) in stmts.iter_mut().enumerate() {
        assign_stmt_id(s, &format!("{}:s{}", stmt_id, idx));
    }
    Ok(Stmt::MultiStmt {
        id: stmt_id.to_string(),
        stmts,
    })
}

fn assign_stmt_id(stmt: &mut Stmt, new_id: &str) {
    match stmt {
        Stmt::VarDecl { id, .. }
        | Stmt::Assign { id, .. }
        | Stmt::ExprStmt { id, .. }
        | Stmt::If { id, .. }
        | Stmt::While { id, .. }
        | Stmt::For { id, .. }
        | Stmt::Return { id, .. }
        | Stmt::Empty { id }
        | Stmt::MultiStmt { id, .. } => {
            *id = new_id.to_string();
        }
        Stmt::VarDeclGroup { id, vars, .. } => {
            *id = new_id.to_string();
            for (idx, item) in vars.iter_mut().enumerate() {
                item.id = format!("{}:v{}", new_id, idx);
            }
        }
    }
}

/// Parses a single expression (used for updating `if`/`while` conditions or live token preview).
pub fn parse_single_expr(src: &str, known_classes: &[String]) -> Result<Expr, String> {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize()?;
    let cls_set: HashSet<String> = known_classes.iter().cloned().collect();
    let mut parser = Parser::new(tokens, cls_set);
    parser.parse_expr()
}
