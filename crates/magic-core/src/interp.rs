use crate::ir::{BinOp, ClassDef, Expr, FuncDef, LValue, Program, Stmt, TypeName, UnaryOp};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub step: usize,
    pub place_id: String,
    pub active_links: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecResult {
    pub stdout: String,
    pub exit_code: i32,
    pub mana_used: usize,
    pub trace: Vec<TraceStep>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
enum Value {
    Int(i64),
    Double(f64),
    Char(char),
    Str(String),
    Array(Vec<Value>),
    Object {
        class_name: String,
        fields: HashMap<String, Value>,
    },
    Void,
}

impl Value {
    fn is_truthy(&self) -> bool {
        match self {
            Value::Int(i) => *i != 0,
            Value::Double(d) => *d != 0.0,
            Value::Char(c) => *c != '\0',
            Value::Str(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object { .. } => true,
            Value::Void => false,
        }
    }

    fn as_f64(&self) -> Result<f64, String> {
        match self {
            Value::Int(i) => Ok(*i as f64),
            Value::Double(d) => Ok(*d),
            Value::Char(c) => Ok((*c as u32) as f64),
            _ => Err(format!("Numeric value expected, found {:?}", self)),
        }
    }

    fn as_i64(&self) -> Result<i64, String> {
        match self {
            Value::Int(i) => Ok(*i),
            Value::Double(d) => Ok(*d as i64),
            Value::Char(c) => Ok(*c as i64),
            _ => Err(format!("Integer value expected, found {:?}", self)),
        }
    }

    fn default_for(ty: &TypeName, classes: &HashMap<String, ClassDef>) -> Value {
        match ty {
            TypeName::Int => Value::Int(0),
            TypeName::Double => Value::Double(0.0),
            TypeName::Char => Value::Char('\0'),
            TypeName::Void => Value::Void,
            TypeName::Array { elem, len } => {
                Value::Array(vec![Value::default_for(elem, classes); *len])
            }
            TypeName::Class(cn) => {
                let mut fields = HashMap::new();
                if let Some(cls) = classes.get(cn) {
                    for f in &cls.fields {
                        let v = match &f.default_init {
                            Some(Expr::IntLit { value }) => Value::Int(*value),
                            Some(Expr::DoubleLit { value }) => Value::Double(*value),
                            Some(Expr::CharLit { value }) => Value::Char(*value),
                            _ => Value::default_for(&f.ty, classes),
                        };
                        fields.insert(f.name.clone(), v);
                    }
                }
                Value::Object {
                    class_name: cn.clone(),
                    fields,
                }
            }
        }
    }
}

enum Flow {
    Next,
    Return(Value),
}

struct Runtime<'a> {
    program: &'a Program,
    funcs: HashMap<String, &'a FuncDef>,
    classes: HashMap<String, ClassDef>,
    stdout: String,
    mana_used: usize,
    mana_limit: usize,
    trace: Vec<TraceStep>,
    max_trace: usize,
}

impl<'a> Runtime<'a> {
    fn new(program: &'a Program, mana_limit: usize) -> Self {
        let mut funcs = HashMap::new();
        for f in &program.functions {
            funcs.insert(f.name.clone(), f);
        }
        let mut classes = HashMap::new();
        for c in &program.classes {
            classes.insert(c.name.clone(), c.clone());
        }
        Self {
            program,
            funcs,
            classes,
            stdout: String::new(),
            mana_used: 0,
            mana_limit,
            trace: Vec::new(),
            max_trace: 220,
        }
    }

    fn tick(&mut self, place_id: &str, note: impl Into<String>) -> Result<(), String> {
        self.mana_used += 1;
        if self.mana_used > self.mana_limit {
            return Err(format!(
                "魔力枯渇（実行ステップ上限 {} を超過：無限ループの可能性があります）",
                self.mana_limit
            ));
        }
        if self.trace.len() < self.max_trace {
            let active_links = self
                .program
                .links
                .iter()
                .filter(|l| l.from == place_id || l.to == place_id)
                .map(|l| l.id.clone())
                .collect();
            self.trace.push(TraceStep {
                step: self.mana_used,
                place_id: place_id.to_string(),
                active_links,
                note: note.into(),
            });
        }
        Ok(())
    }

    fn call_function(&mut self, func: &FuncDef, args: Vec<Value>) -> Result<Value, String> {
        self.tick(&func.id, format!("enter {}", func.name))?;
        let mut env: HashMap<String, Value> = HashMap::new();
        for (p, v) in func.params.iter().zip(args.into_iter()) {
            env.insert(p.name.clone(), v);
        }
        match self.exec_block(&func.body, None, &mut env)? {
            Flow::Next => Ok(Value::Void),
            Flow::Return(v) => Ok(v),
        }
    }

    fn call_method(
        &mut self,
        class_name: &str,
        method_name: &str,
        mut self_fields: HashMap<String, Value>,
        args: Vec<Value>,
    ) -> Result<(Value, HashMap<String, Value>), String> {
        let cls = self
            .classes
            .get(class_name)
            .cloned()
            .ok_or_else(|| format!("Unknown class '{}'", class_name))?;
        let method = cls
            .methods
            .iter()
            .find(|m| m.name == method_name)
            .cloned()
            .ok_or_else(|| format!("Unknown method '{}.{}'", class_name, method_name))?;

        self.tick(&method.id, format!("invoke {}.{}", class_name, method_name))?;

        let mut env: HashMap<String, Value> = HashMap::new();
        for (k, v) in &self_fields {
            env.insert(k.clone(), v.clone());
        }
        for (p, v) in method.params.iter().zip(args.into_iter()) {
            env.insert(p.name.clone(), v);
        }
        let field_keys: Vec<String> = cls.fields.iter().map(|f| f.name.clone()).collect();
        let ret = match self.exec_block(&method.body, Some(class_name), &mut env)? {
            Flow::Next => Value::Void,
            Flow::Return(v) => v,
        };
        for k in field_keys {
            if let Some(updated) = env.get(&k) {
                self_fields.insert(k, updated.clone());
            }
        }
        Ok((ret, self_fields))
    }

    fn exec_block(
        &mut self,
        stmts: &[Stmt],
        current_class: Option<&str>,
        env: &mut HashMap<String, Value>,
    ) -> Result<Flow, String> {
        for stmt in stmts {
            match self.exec_stmt(stmt, current_class, env)? {
                Flow::Next => {}
                Flow::Return(v) => return Ok(Flow::Return(v)),
            }
        }
        Ok(Flow::Next)
    }

    fn exec_stmt(
        &mut self,
        stmt: &Stmt,
        current_class: Option<&str>,
        env: &mut HashMap<String, Value>,
    ) -> Result<Flow, String> {
        match stmt {
            Stmt::VarDecl { id, name, ty, init } => {
                self.tick(id, format!("decl {}", name))?;
                let val = if let Some(Expr::StructInit { fields }) = init {
                    let mut base = Value::default_for(ty, &self.classes);
                    if let Value::Object {
                        fields: ref mut map,
                        ..
                    } = base
                    {
                        for (k, v_expr) in fields {
                            let v = self.eval_expr(v_expr, current_class, env)?;
                            map.insert(k.clone(), v);
                        }
                    }
                    base
                } else if let Some(e) = init {
                    self.eval_expr(e, current_class, env)?
                } else {
                    Value::default_for(ty, &self.classes)
                };
                env.insert(name.clone(), val);
                Ok(Flow::Next)
            }
            Stmt::VarDeclGroup { id, vars, .. } => {
                self.tick(id, "decl group")?;
                for item in vars {
                    let val = if let Some(Expr::StructInit { fields }) = &item.init {
                        let mut base = Value::default_for(&item.ty, &self.classes);
                        if let Value::Object {
                            fields: ref mut map,
                            ..
                        } = base
                        {
                            for (k, v_expr) in fields {
                                let v = self.eval_expr(v_expr, current_class, env)?;
                                map.insert(k.clone(), v);
                            }
                        }
                        base
                    } else if let Some(e) = &item.init {
                        self.eval_expr(e, current_class, env)?
                    } else {
                        Value::default_for(&item.ty, &self.classes)
                    };
                    env.insert(item.name.clone(), val);
                }
                Ok(Flow::Next)
            }
            Stmt::Assign { id, target, expr } => {
                self.tick(id, "assign")?;
                let val = self.eval_expr(expr, current_class, env)?;
                match target {
                    LValue::Var { name } => {
                        env.insert(name.clone(), val);
                    }
                    LValue::Field { object, field } => {
                        if object == "self" && current_class.is_some() {
                            env.insert(field.clone(), val);
                        } else if let Some(Value::Object { fields, .. }) = env.get_mut(object) {
                            fields.insert(field.clone(), val);
                        } else {
                            return Err(format!("'{}' is not an object", object));
                        }
                    }
                    LValue::Index { array, index } => {
                        let idx = self.eval_expr(index, current_class, env)?.as_i64()? as usize;
                        if let Some(Value::Array(items)) = env.get_mut(array) {
                            if idx >= items.len() {
                                return Err(format!("Array index {} out of bounds", idx));
                            }
                            items[idx] = val;
                        } else {
                            return Err(format!("'{}' is not an array", array));
                        }
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::ExprStmt { id, expr } => {
                self.tick(id, "expr")?;
                self.eval_expr(expr, current_class, env)?;
                Ok(Flow::Next)
            }
            Stmt::If {
                id,
                cond,
                then_body,
                else_body,
            } => {
                self.tick(id, "if")?;
                let c = self.eval_expr(cond, current_class, env)?;
                if c.is_truthy() {
                    self.exec_block(then_body, current_class, env)
                } else {
                    self.exec_block(else_body, current_class, env)
                }
            }
            Stmt::While { id, cond, body } => {
                loop {
                    self.tick(id, "while")?;
                    if !self.eval_expr(cond, current_class, env)?.is_truthy() {
                        break;
                    }
                    if let Flow::Return(v) = self.exec_block(body, current_class, env)? {
                        return Ok(Flow::Return(v));
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::For {
                id,
                init,
                cond,
                step,
                body,
            } => {
                if let Some(i) = init {
                    self.exec_stmt(i, current_class, env)?;
                }
                loop {
                    self.tick(id, "for")?;
                    if let Some(c) = cond {
                        if !self.eval_expr(c, current_class, env)?.is_truthy() {
                            break;
                        }
                    }
                    if let Flow::Return(v) = self.exec_block(body, current_class, env)? {
                        return Ok(Flow::Return(v));
                    }
                    if let Some(st) = step {
                        self.exec_stmt(st, current_class, env)?;
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Return { id, expr } => {
                self.tick(id, "return")?;
                let val = if let Some(e) = expr {
                    self.eval_expr(e, current_class, env)?
                } else {
                    Value::Void
                };
                Ok(Flow::Return(val))
            }
            Stmt::Empty { .. } => Ok(Flow::Next),
            Stmt::MultiStmt { id, stmts } => {
                self.tick(id, "multi")?;
                self.exec_block(stmts, current_class, env)
            }
        }
    }

    fn eval_expr(
        &mut self,
        expr: &Expr,
        current_class: Option<&str>,
        env: &mut HashMap<String, Value>,
    ) -> Result<Value, String> {
        match expr {
            Expr::IntLit { value } => Ok(Value::Int(*value)),
            Expr::DoubleLit { value } => Ok(Value::Double(*value)),
            Expr::CharLit { value } => Ok(Value::Char(*value)),
            Expr::StrLit { value } => Ok(Value::Str(value.clone())),
            Expr::Var { name } => env
                .get(name)
                .cloned()
                .ok_or_else(|| format!("Undefined variable '{}'", name)),
            Expr::FieldAccess { object, field } => {
                if matches!(object.as_ref(), Expr::Var { name } if name == "self")
                    && current_class.is_some()
                {
                    return env
                        .get(field)
                        .cloned()
                        .ok_or_else(|| format!("Undefined field 'self.{}'", field));
                }
                let obj = self.eval_expr(object, current_class, env)?;
                match obj {
                    Value::Object { fields, class_name } => fields
                        .get(field)
                        .cloned()
                        .ok_or_else(|| format!("Unknown field '{}.{}'", class_name, field)),
                    _ => Err("Field access on non-object value".into()),
                }
            }
            Expr::Index { array, index } => {
                let arr = self.eval_expr(array, current_class, env)?;
                let idx = self.eval_expr(index, current_class, env)?.as_i64()? as usize;
                match arr {
                    Value::Array(items) => items
                        .get(idx)
                        .cloned()
                        .ok_or_else(|| format!("Array index {} out of bounds", idx)),
                    _ => Err("Indexing non-array value".into()),
                }
            }
            Expr::Unary { op, expr } => {
                let v = self.eval_expr(expr, current_class, env)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(i) => Ok(Value::Int(-i)),
                        Value::Double(d) => Ok(Value::Double(-d)),
                        _ => Err("Unary '-' requires numeric operand".into()),
                    },
                    UnaryOp::Not => Ok(Value::Int(if v.is_truthy() { 0 } else { 1 })),
                }
            }
            Expr::Binary { op, left, right } => {
                if matches!(op, BinOp::And) {
                    let l = self.eval_expr(left, current_class, env)?;
                    if !l.is_truthy() {
                        return Ok(Value::Int(0));
                    }
                    let r = self.eval_expr(right, current_class, env)?;
                    return Ok(Value::Int(if r.is_truthy() { 1 } else { 0 }));
                }
                if matches!(op, BinOp::Or) {
                    let l = self.eval_expr(left, current_class, env)?;
                    if l.is_truthy() {
                        return Ok(Value::Int(1));
                    }
                    let r = self.eval_expr(right, current_class, env)?;
                    return Ok(Value::Int(if r.is_truthy() { 1 } else { 0 }));
                }
                let l = self.eval_expr(left, current_class, env)?;
                let r = self.eval_expr(right, current_class, env)?;
                eval_binary(*op, l, r)
            }
            Expr::Call { name, args } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(a, current_class, env)?);
                }
                if name == "printf" {
                    let formatted = format_printf(&evaluated)?;
                    self.stdout.push_str(&formatted);
                    return Ok(Value::Int(formatted.len() as i64));
                }
                if let Some(cn) = current_class {
                    if self
                        .classes
                        .get(cn)
                        .is_some_and(|c| c.methods.iter().any(|m| m.name == *name))
                    {
                        let cls = self.classes.get(cn).unwrap().clone();
                        let mut self_fields = HashMap::new();
                        for f in &cls.fields {
                            if let Some(v) = env.get(&f.name) {
                                self_fields.insert(f.name.clone(), v.clone());
                            }
                        }
                        let (ret, updated) = self.call_method(cn, name, self_fields, evaluated)?;
                        for (k, v) in updated {
                            env.insert(k, v);
                        }
                        return Ok(ret);
                    }
                }
                let func = self
                    .funcs
                    .get(name)
                    .copied()
                    .ok_or_else(|| format!("Undefined function '{}'", name))?;
                self.call_function(func, evaluated)
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                let mut evaluated = Vec::with_capacity(args.len());
                for a in args {
                    evaluated.push(self.eval_expr(a, current_class, env)?);
                }
                if let Expr::Var { name } = receiver.as_ref() {
                    if name == "self" && current_class.is_some() {
                        let cn = current_class.unwrap();
                        let cls = self.classes.get(cn).unwrap().clone();
                        let mut self_fields = HashMap::new();
                        for f in &cls.fields {
                            if let Some(v) = env.get(&f.name) {
                                self_fields.insert(f.name.clone(), v.clone());
                            }
                        }
                        let (ret, updated) = self.call_method(cn, method, self_fields, evaluated)?;
                        for (k, v) in updated {
                            env.insert(k, v);
                        }
                        return Ok(ret);
                    }
                    let obj = env
                        .get(name)
                        .cloned()
                        .ok_or_else(|| format!("Undefined object '{}'", name))?;
                    if let Value::Object { class_name, fields } = obj {
                        let (ret, updated) = self.call_method(&class_name, method, fields, evaluated)?;
                        env.insert(
                            name.clone(),
                            Value::Object {
                                class_name,
                                fields: updated,
                            },
                        );
                        return Ok(ret);
                    }
                    return Err(format!("'{}' is not an object", name));
                }
                let obj = self.eval_expr(receiver, current_class, env)?;
                if let Value::Object { class_name, fields } = obj {
                    let (ret, _) = self.call_method(&class_name, method, fields, evaluated)?;
                    Ok(ret)
                } else {
                    Err("Method call on non-object value".into())
                }
            }
            Expr::StructInit { fields } => {
                let mut map = HashMap::new();
                for (k, v) in fields {
                    map.insert(k.clone(), self.eval_expr(v, current_class, env)?);
                }
                Ok(Value::Object {
                    class_name: "Struct".into(),
                    fields: map,
                })
            }
        }
    }
}

fn eval_binary(op: BinOp, l: Value, r: Value) -> Result<Value, String> {
    let is_float = matches!(l, Value::Double(_)) || matches!(r, Value::Double(_));
    if is_float {
        let a = l.as_f64()?;
        let b = r.as_f64()?;
        return Ok(match op {
            BinOp::Add => Value::Double(a + b),
            BinOp::Sub => Value::Double(a - b),
            BinOp::Mul => Value::Double(a * b),
            BinOp::Div => {
                if b == 0.0 {
                    return Err("Division by zero".into());
                }
                Value::Double(a / b)
            }
            BinOp::Mod => Value::Double(a % b),
            BinOp::Eq => Value::Int(if (a - b).abs() < 1e-12 { 1 } else { 0 }),
            BinOp::Neq => Value::Int(if (a - b).abs() >= 1e-12 { 1 } else { 0 }),
            BinOp::Lt => Value::Int(if a < b { 1 } else { 0 }),
            BinOp::Lte => Value::Int(if a <= b { 1 } else { 0 }),
            BinOp::Gt => Value::Int(if a > b { 1 } else { 0 }),
            BinOp::Gte => Value::Int(if a >= b { 1 } else { 0 }),
            BinOp::And | BinOp::Or => unreachable!(),
        });
    }

    let a = l.as_i64()?;
    let b = r.as_i64()?;
    Ok(match op {
        BinOp::Add => Value::Int(a.wrapping_add(b)),
        BinOp::Sub => Value::Int(a.wrapping_sub(b)),
        BinOp::Mul => Value::Int(a.wrapping_mul(b)),
        BinOp::Div => {
            if b == 0 {
                return Err("Division by zero".into());
            }
            Value::Int(a / b)
        }
        BinOp::Mod => {
            if b == 0 {
                return Err("Modulo by zero".into());
            }
            Value::Int(a % b)
        }
        BinOp::Eq => Value::Int(if a == b { 1 } else { 0 }),
        BinOp::Neq => Value::Int(if a != b { 1 } else { 0 }),
        BinOp::Lt => Value::Int(if a < b { 1 } else { 0 }),
        BinOp::Lte => Value::Int(if a <= b { 1 } else { 0 }),
        BinOp::Gt => Value::Int(if a > b { 1 } else { 0 }),
        BinOp::Gte => Value::Int(if a >= b { 1 } else { 0 }),
        BinOp::And | BinOp::Or => unreachable!(),
    })
}

fn format_printf(args: &[Value]) -> Result<String, String> {
    let fmt = match args.first() {
        Some(Value::Str(s)) => s,
        _ => return Err("printf requires format string as first argument".into()),
    };
    let mut out = String::new();
    let mut arg_idx = 1usize;
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' && i + 1 < chars.len() {
            i += 1;
            // Optional precision like %.2f
            let mut precision: Option<usize> = None;
            if chars[i] == '.' {
                i += 1;
                let mut digits = String::new();
                while i < chars.len() && chars[i].is_ascii_digit() {
                    digits.push(chars[i]);
                    i += 1;
                }
                precision = digits.parse().ok();
            }
            if i >= chars.len() {
                break;
            }
            match chars[i] {
                '%' => out.push('%'),
                'd' | 'i' => {
                    let v = args.get(arg_idx).map(|x| x.as_i64().unwrap_or(0)).unwrap_or(0);
                    arg_idx += 1;
                    out.push_str(&v.to_string());
                }
                'f' => {
                    let v = args.get(arg_idx).map(|x| x.as_f64().unwrap_or(0.0)).unwrap_or(0.0);
                    arg_idx += 1;
                    if let Some(p) = precision {
                        out.push_str(&format!("{:.*}", p, v));
                    } else {
                        out.push_str(&format!("{:.6}", v));
                    }
                }
                'c' => {
                    let v = match args.get(arg_idx) {
                        Some(Value::Char(c)) => *c,
                        Some(Value::Int(n)) => (*n as u8) as char,
                        _ => '?',
                    };
                    arg_idx += 1;
                    out.push(v);
                }
                's' => {
                    let v = match args.get(arg_idx) {
                        Some(Value::Str(s)) => s.clone(),
                        _ => String::new(),
                    };
                    arg_idx += 1;
                    out.push_str(&v);
                }
                other => {
                    out.push('%');
                    out.push(other);
                }
            }
        } else {
            out.push(chars[i]);
        }
        i += 1;
    }
    Ok(out)
}

pub fn interpret(program: &Program, mana_limit: usize) -> ExecResult {
    let mut rt = Runtime::new(program, mana_limit);
    let Some(main_fn) = program.functions.iter().find(|f| f.name == "main") else {
        return ExecResult {
            stdout: String::new(),
            exit_code: 1,
            mana_used: 0,
            trace: Vec::new(),
            error: Some("main 関数が存在しないため発動できません".into()),
        };
    };

    match rt.call_function(main_fn, Vec::new()) {
        Ok(ret) => {
            let exit_code = match ret {
                Value::Int(i) => i as i32,
                _ => 0,
            };
            ExecResult {
                stdout: rt.stdout,
                exit_code,
                mana_used: rt.mana_used,
                trace: rt.trace,
                error: None,
            }
        }
        Err(err) => ExecResult {
            stdout: rt.stdout,
            exit_code: 1,
            mana_used: rt.mana_used,
            trace: rt.trace,
            error: Some(err),
        },
    }
}
