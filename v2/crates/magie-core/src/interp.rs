use crate::c_gen::{collect_all_types, resolve_all_fields, resolve_method_owner};
use crate::ir::{BinOp, ClassFile, Expr, GrimoireProject, LValue, Stmt, UnaryOp};
use crate::parser::{parse_expr_text, parse_stmt_line};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub step: usize,
    pub file_id: String,
    pub zone_id: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecResult {
    pub stdout: String,
    pub exit_code: i32,
    pub mana_used: usize,
    pub trace: Vec<TraceStep>,
    pub invariant_violation: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
enum Value {
    Int(i64),
    Double(f64),
    Str(String),
    Bool(bool),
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
            Value::Bool(b) => *b,
            Value::Str(s) => !s.is_empty(),
            Value::Object { .. } => true,
            Value::Void => false,
        }
    }

    fn as_i64(&self) -> Result<i64, String> {
        match self {
            Value::Int(i) => Ok(*i),
            Value::Double(d) => Ok(*d as i64),
            Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
            _ => Err(format!("Expected int, got {:?}", self)),
        }
    }

    fn as_f64(&self) -> Result<f64, String> {
        match self {
            Value::Int(i) => Ok(*i as f64),
            Value::Double(d) => Ok(*d),
            _ => Err(format!("Expected number, got {:?}", self)),
        }
    }
}

enum Flow {
    Next,
    Return(Value),
}

struct Runtime<'a> {
    project: &'a GrimoireProject,
    known_types: Vec<String>,
    stdout: String,
    mana_used: usize,
    mana_limit: usize,
    trace: Vec<TraceStep>,
    invariant_violation: Option<String>,
}

impl<'a> Runtime<'a> {
    fn new(project: &'a GrimoireProject, mana_limit: usize) -> Self {
        Self {
            project,
            known_types: collect_all_types(project),
            stdout: String::new(),
            mana_used: 0,
            mana_limit,
            trace: Vec::new(),
            invariant_violation: None,
        }
    }

    fn tick(&mut self, file_id: &str, zone_id: &str, note: impl Into<String>) -> Result<(), String> {
        self.mana_used += 1;
        if self.mana_used > self.mana_limit {
            return Err(format!("魔力枯渇（{} steps超過）", self.mana_limit));
        }
        if self.trace.len() < 240 {
            self.trace.push(TraceStep {
                step: self.mana_used,
                file_id: file_id.to_string(),
                zone_id: zone_id.to_string(),
                note: note.into(),
            });
        }
        Ok(())
    }

    fn find_class(&self, name: &str) -> Option<&'a ClassFile> {
        self.project.files.iter().find(|f| f.class_name == name)
    }

    fn default_value(&mut self, ty: &str, current_cf: &'a ClassFile) -> Value {
        self.default_value_depth(ty, current_cf, 0)
    }

    fn default_value_depth(&mut self, ty: &str, current_cf: &'a ClassFile, depth: usize) -> Value {
        if depth > 6 {
            return Value::Int(0);
        }
        match ty {
            "int" => Value::Int(0),
            "double" | "float" => Value::Double(0.0),
            "string" | "String" => Value::Str(String::new()),
            "bool" => Value::Bool(false),
            _ => {
                // Nested moon struct?
                if let Some(st) = current_cf.structs.iter().find(|s| s.name == ty) {
                    let mut fields = HashMap::new();
                    for m in &st.members {
                        let v = if let Some(def) = &m.default_expr {
                            parse_expr_text(def, &self.known_types)
                                .ok()
                                .and_then(|e| {
                                    let mut dummy = HashMap::new();
                                    self.eval_expr(&e, current_cf, None, &mut dummy).ok()
                                })
                                .unwrap_or(Value::Int(0))
                        } else {
                            self.default_value_depth(&m.ty, current_cf, depth + 1)
                        };
                        fields.insert(m.name.clone(), v);
                    }
                    return Value::Object {
                        class_name: st.name.clone(),
                        fields,
                    };
                }
                // Another ClassFile used as a member field type (e.g. `Position player;`)
                if let Some(target_cf) = self.find_class(ty) {
                    let all_f = resolve_all_fields(self.project, ty);
                    let mut fields = HashMap::new();
                    for f in &all_f {
                        let v = self.default_value_depth(&f.ty, target_cf, depth + 1);
                        fields.insert(f.name.clone(), v);
                    }
                    return Value::Object {
                        class_name: ty.to_string(),
                        fields,
                    };
                }
                Value::Int(0)
            }
        }
    }

    fn verify_invariants(
        &mut self,
        class_name: &str,
        self_fields: &HashMap<String, Value>,
    ) -> Result<(), String> {
        // Walk class and ancestors
        let mut cur = Some(class_name.to_string());
        while let Some(cn) = cur {
            let Some(cf) = self.find_class(&cn) else {
                break;
            };
            for inv in &cf.invariants {
                if inv.expr.trim().is_empty() {
                    continue;
                }
                self.tick(&cf.id, &inv.id, format!("check invariant: {}", inv.expr))?;
                let expr = parse_expr_text(&inv.expr, &self.known_types)?;
                let mut locals = HashMap::new();
                let mut fields_copy = self_fields.clone();
                let val = self.eval_expr(&expr, cf, Some(&mut fields_copy), &mut locals)?;
                if !val.is_truthy() {
                    let msg = format!(
                        "[契約違反 / Invariant Violation] {}::{} ({})",
                        cf.class_name, inv.message, inv.expr
                    );
                    self.invariant_violation = Some(msg.clone());
                    return Err(msg);
                }
            }
            cur = cf.extends.clone();
        }
        Ok(())
    }

    fn construct_object(&mut self, class_name: &str, args: Vec<Value>) -> Result<Value, String> {
        let cf = self
            .find_class(class_name)
            .ok_or_else(|| format!("Unknown class '{}'", class_name))?;
        let all_fields = resolve_all_fields(self.project, class_name);
        let mut fields = HashMap::new();
        for f in &all_fields {
            let val = if let Some(def) = &f.default_expr {
                let expr = parse_expr_text(def, &self.known_types)?;
                let mut dummy = HashMap::new();
                self.eval_expr(&expr, cf, Some(&mut fields), &mut dummy)?
            } else {
                self.default_value(&f.ty, cf)
            };
            fields.insert(f.name.clone(), val);
        }

        if let Some(ctor) = &cf.constructor {
            self.tick(&cf.id, &ctor.id, format!("new {}()", class_name))?;
            let mut locals = HashMap::new();
            for (p, v) in ctor.params.iter().zip(args.into_iter()) {
                locals.insert(p.name.clone(), v);
            }
            for (i, line) in ctor.body.iter().enumerate() {
                let stmt = parse_stmt_line(line, &self.known_types)?;
                self.tick(&cf.id, &format!("{}:L{}", ctor.id, i + 1), line)?;
                self.exec_stmt(&stmt, cf, Some(&mut fields), &mut locals)?;
            }
        }

        self.verify_invariants(class_name, &fields)?;
        Ok(Value::Object {
            class_name: class_name.to_string(),
            fields,
        })
    }

    fn call_method(
        &mut self,
        class_name: &str,
        method_name: &str,
        mut self_fields: HashMap<String, Value>,
        args: Vec<Value>,
    ) -> Result<(Value, HashMap<String, Value>), String> {
        let (owner_cf, method) = resolve_method_owner(self.project, class_name, method_name)
            .ok_or_else(|| format!("Unknown method '{}.{}'", class_name, method_name))?;

        self.tick(
            &owner_cf.id,
            &method.id,
            format!("{}.{}()", owner_cf.class_name, method.name),
        )?;

        let mut locals = HashMap::new();
        for (p, v) in method.params.iter().zip(args.into_iter()) {
            locals.insert(p.name.clone(), v);
        }

        let mut ret_val = Value::Void;
        for (i, line) in method.body.iter().enumerate() {
            let stmt = parse_stmt_line(line, &self.known_types)?;
            self.tick(&owner_cf.id, &format!("{}:L{}", method.id, i + 1), line)?;
            if let Flow::Return(v) =
                self.exec_stmt(&stmt, owner_cf, Some(&mut self_fields), &mut locals)?
            {
                ret_val = v;
                break;
            }
        }

        if !method.is_static {
            self.verify_invariants(class_name, &self_fields)?;
        }
        Ok((ret_val, self_fields))
    }

    fn exec_stmt(
        &mut self,
        stmt: &Stmt,
        cf: &'a ClassFile,
        mut self_fields: Option<&mut HashMap<String, Value>>,
        locals: &mut HashMap<String, Value>,
    ) -> Result<Flow, String> {
        match stmt {
            Stmt::Empty => Ok(Flow::Next),
            Stmt::VarDecl { ty, vars } => {
                for (name, init) in vars {
                    let v = if let Some(e) = init {
                        self.eval_expr(e, cf, self_fields.as_deref_mut(), locals)?
                    } else {
                        self.default_value(ty, cf)
                    };
                    locals.insert(name.clone(), v);
                }
                Ok(Flow::Next)
            }
            Stmt::Assign { target, expr } => {
                let val = self.eval_expr(expr, cf, self_fields.as_deref_mut(), locals)?;
                match target {
                    LValue::Var(name) => {
                        if !locals.contains_key(name) {
                            if let Some(sf) = self_fields.as_deref_mut() {
                                if sf.contains_key(name) {
                                    sf.insert(name.clone(), val);
                                    return Ok(Flow::Next);
                                }
                            }
                        }
                        locals.insert(name.clone(), val);
                    }
                    LValue::Field(obj_expr, field) => {
                        if matches!(obj_expr.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                            if let Some(sf) = self_fields.as_deref_mut() {
                                sf.insert(field.clone(), val);
                                return Ok(Flow::Next);
                            }
                        }
                        if let Expr::FieldAccess {
                            object: root,
                            field: outer_field,
                        } = obj_expr.as_ref()
                        {
                            // e.g. `this.profile.age = 20`
                            if matches!(root.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                                if let Some(sf) = self_fields.as_deref_mut() {
                                    if let Some(Value::Object { fields: sub, .. }) =
                                        sf.get_mut(outer_field)
                                    {
                                        sub.insert(field.clone(), val);
                                        return Ok(Flow::Next);
                                    }
                                }
                            }
                        }
                        if let Expr::Var(obj_name) = obj_expr.as_ref() {
                            if let Some(Value::Object { fields, .. }) = locals.get_mut(obj_name) {
                                fields.insert(field.clone(), val);
                                return Ok(Flow::Next);
                            }
                            if let Some(sf) = self_fields.as_deref_mut() {
                                if let Some(Value::Object { fields, .. }) = sf.get_mut(obj_name) {
                                    fields.insert(field.clone(), val);
                                    return Ok(Flow::Next);
                                }
                            }
                        }
                        return Err(format!("Cannot assign field `.{}`", field));
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::ExprStmt(e) => {
                self.eval_expr(e, cf, self_fields, locals)?;
                Ok(Flow::Next)
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let c = self.eval_expr(cond, cf, self_fields.as_deref_mut(), locals)?;
                let branch = if c.is_truthy() { then_body } else { else_body };
                for s in branch {
                    if let Flow::Return(v) =
                        self.exec_stmt(s, cf, self_fields.as_deref_mut(), locals)?
                    {
                        return Ok(Flow::Return(v));
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::While { cond, body } => {
                while self
                    .eval_expr(cond, cf, self_fields.as_deref_mut(), locals)?
                    .is_truthy()
                {
                    for s in body {
                        if let Flow::Return(v) =
                            self.exec_stmt(s, cf, self_fields.as_deref_mut(), locals)?
                        {
                            return Ok(Flow::Return(v));
                        }
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(i) = init {
                    self.exec_stmt(i, cf, self_fields.as_deref_mut(), locals)?;
                }
                loop {
                    if let Some(c) = cond {
                        if !self
                            .eval_expr(c, cf, self_fields.as_deref_mut(), locals)?
                            .is_truthy()
                        {
                            break;
                        }
                    }
                    for s in body {
                        if let Flow::Return(v) =
                            self.exec_stmt(s, cf, self_fields.as_deref_mut(), locals)?
                        {
                            return Ok(Flow::Return(v));
                        }
                    }
                    if let Some(st) = step {
                        self.exec_stmt(st, cf, self_fields.as_deref_mut(), locals)?;
                    }
                }
                Ok(Flow::Next)
            }
            Stmt::Return(e) => {
                let v = if let Some(expr) = e {
                    self.eval_expr(expr, cf, self_fields, locals)?
                } else {
                    Value::Void
                };
                Ok(Flow::Return(v))
            }
        }
    }

    fn eval_expr(
        &mut self,
        expr: &Expr,
        cf: &'a ClassFile,
        mut self_fields: Option<&mut HashMap<String, Value>>,
        locals: &mut HashMap<String, Value>,
    ) -> Result<Value, String> {
        match expr {
            Expr::IntLit(v) => Ok(Value::Int(*v)),
            Expr::DoubleLit(v) => Ok(Value::Double(*v)),
            Expr::StrLit(s) => Ok(Value::Str(s.clone())),
            Expr::BoolLit(b) => Ok(Value::Bool(*b)),
            Expr::Var(name) => {
                if let Some(v) = locals.get(name) {
                    return Ok(v.clone());
                }
                if let Some(sf) = self_fields.as_deref() {
                    if let Some(v) = sf.get(name) {
                        return Ok(v.clone());
                    }
                }
                Err(format!("Undefined variable '{}'", name))
            }
            Expr::New { class_name, args } => {
                let mut evals = Vec::new();
                for a in args {
                    evals.push(self.eval_expr(a, cf, self_fields.as_deref_mut(), locals)?);
                }
                self.construct_object(class_name, evals)
            }
            Expr::FieldAccess { object, field } => {
                if matches!(object.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                    if let Some(sf) = self_fields.as_deref() {
                        return sf
                            .get(field)
                            .cloned()
                            .ok_or_else(|| format!("Unknown field 'this.{}'", field));
                    }
                }
                let obj = self.eval_expr(object, cf, self_fields, locals)?;
                match obj {
                    Value::Object { fields, class_name } => fields
                        .get(field)
                        .cloned()
                        .ok_or_else(|| format!("Unknown field '{}.{}'", class_name, field)),
                    _ => Err(format!("Field `.{}` on non-object", field)),
                }
            }
            Expr::Unary { op, expr } => {
                let v = self.eval_expr(expr, cf, self_fields, locals)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(i) => Ok(Value::Int(-i)),
                        Value::Double(d) => Ok(Value::Double(-d)),
                        _ => Err("Negation requires number".into()),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!v.is_truthy())),
                }
            }
            Expr::Binary { op, left, right } => {
                if *op == BinOp::And {
                    let l = self.eval_expr(left, cf, self_fields.as_deref_mut(), locals)?;
                    if !l.is_truthy() {
                        return Ok(Value::Bool(false));
                    }
                    let r = self.eval_expr(right, cf, self_fields, locals)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }
                if *op == BinOp::Or {
                    let l = self.eval_expr(left, cf, self_fields.as_deref_mut(), locals)?;
                    if l.is_truthy() {
                        return Ok(Value::Bool(true));
                    }
                    let r = self.eval_expr(right, cf, self_fields, locals)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }
                let l = self.eval_expr(left, cf, self_fields.as_deref_mut(), locals)?;
                let r = self.eval_expr(right, cf, self_fields, locals)?;
                eval_bin(*op, l, r)
            }
            Expr::Call { name, args } => {
                let mut evals = Vec::new();
                for a in args {
                    evals.push(self.eval_expr(a, cf, self_fields.as_deref_mut(), locals)?);
                }
                if name == "printf" {
                    let s = format_printf(&evals)?;
                    self.stdout.push_str(&s);
                    return Ok(Value::Int(s.len() as i64));
                }
                if let Some(sf) = self_fields {
                    let (ret, updated) =
                        self.call_method(&cf.class_name, name, sf.clone(), evals)?;
                    *sf = updated;
                    return Ok(ret);
                }
                Err(format!("Unknown call '{}'", name))
            }
            Expr::MethodCall {
                receiver,
                method,
                args,
            } => {
                let mut evals = Vec::new();
                for a in args {
                    evals.push(self.eval_expr(a, cf, self_fields.as_deref_mut(), locals)?);
                }
                if let Expr::Var(recv_name) = receiver.as_ref() {
                    if (recv_name == "this" || recv_name == "self") && self_fields.is_some() {
                        let sf = self_fields.unwrap();
                        let (ret, updated) =
                            self.call_method(&cf.class_name, method, sf.clone(), evals)?;
                        *sf = updated;
                        return Ok(ret);
                    }
                    if let Some(Value::Object { class_name, fields }) = locals.get(recv_name).cloned()
                    {
                        let (ret, updated) = self.call_method(&class_name, method, fields, evals)?;
                        locals.insert(
                            recv_name.clone(),
                            Value::Object {
                                class_name,
                                fields: updated,
                            },
                        );
                        return Ok(ret);
                    }
                    // Field on `this` called directly (e.g. `player.equals(minotaur)`)
                    if let Some(sf) = self_fields.as_deref_mut() {
                        if let Some(Value::Object { class_name, fields }) = sf.get(recv_name).cloned() {
                            let (ret, updated) = self.call_method(&class_name, method, fields, evals)?;
                            sf.insert(
                                recv_name.clone(),
                                Value::Object {
                                    class_name,
                                    fields: updated,
                                },
                            );
                            return Ok(ret);
                        }
                    }
                    // Static method call on a class name (e.g. `ErrorStatement.format()`)
                    if let Some((_, mdef)) = resolve_method_owner(self.project, recv_name, method) {
                        if mdef.is_static {
                            let (ret, _) =
                                self.call_method(recv_name, method, HashMap::new(), evals)?;
                            return Ok(ret);
                        }
                    }
                }
                // `this.field.method(...)` write-back support
                if let Expr::FieldAccess { object, field } = receiver.as_ref() {
                    if matches!(object.as_ref(), Expr::Var(n) if n == "this" || n == "self") {
                        if let Some(sf) = self_fields.as_deref_mut() {
                            if let Some(Value::Object { class_name, fields }) = sf.get(field).cloned() {
                                let (ret, updated) =
                                    self.call_method(&class_name, method, fields, evals)?;
                                sf.insert(
                                    field.clone(),
                                    Value::Object {
                                        class_name,
                                        fields: updated,
                                    },
                                );
                                return Ok(ret);
                            }
                        }
                    }
                }
                let obj = self.eval_expr(receiver, cf, self_fields, locals)?;
                if let Value::Object { class_name, fields } = obj {
                    let (ret, _) = self.call_method(&class_name, method, fields, evals)?;
                    Ok(ret)
                } else {
                    Err(format!("Method `{}` on non-object", method))
                }
            }
        }
    }
}

fn eval_bin(op: BinOp, l: Value, r: Value) -> Result<Value, String> {
    if matches!(l, Value::Double(_)) || matches!(r, Value::Double(_)) {
        let a = l.as_f64()?;
        let b = r.as_f64()?;
        return Ok(match op {
            BinOp::Add => Value::Double(a + b),
            BinOp::Sub => Value::Double(a - b),
            BinOp::Mul => Value::Double(a * b),
            BinOp::Div => Value::Double(a / b),
            BinOp::Mod => Value::Double(a % b),
            BinOp::Eq => Value::Bool((a - b).abs() < 1e-12),
            BinOp::Neq => Value::Bool((a - b).abs() >= 1e-12),
            BinOp::Lt => Value::Bool(a < b),
            BinOp::Lte => Value::Bool(a <= b),
            BinOp::Gt => Value::Bool(a > b),
            BinOp::Gte => Value::Bool(a >= b),
            BinOp::And | BinOp::Or => unreachable!(),
        });
    }
    let a = l.as_i64()?;
    let b = r.as_i64()?;
    Ok(match op {
        BinOp::Add => Value::Int(a + b),
        BinOp::Sub => Value::Int(a - b),
        BinOp::Mul => Value::Int(a * b),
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
        BinOp::Eq => Value::Bool(a == b),
        BinOp::Neq => Value::Bool(a != b),
        BinOp::Lt => Value::Bool(a < b),
        BinOp::Lte => Value::Bool(a <= b),
        BinOp::Gt => Value::Bool(a > b),
        BinOp::Gte => Value::Bool(a >= b),
        BinOp::And | BinOp::Or => unreachable!(),
    })
}

fn format_printf(args: &[Value]) -> Result<String, String> {
    let fmt = match args.first() {
        Some(Value::Str(s)) => s,
        _ => return Err("printf expects format string".into()),
    };
    let mut out = String::new();
    let mut idx = 1usize;
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' && i + 1 < chars.len() {
            i += 1;
            match chars[i] {
                '%' => out.push('%'),
                'd' | 'i' => {
                    let v = args.get(idx).and_then(|x| x.as_i64().ok()).unwrap_or(0);
                    idx += 1;
                    out.push_str(&v.to_string());
                }
                'f' => {
                    let v = args.get(idx).and_then(|x| x.as_f64().ok()).unwrap_or(0.0);
                    idx += 1;
                    out.push_str(&format!("{:.2}", v));
                }
                's' => {
                    let v = match args.get(idx) {
                        Some(Value::Str(s)) => s.clone(),
                        _ => String::new(),
                    };
                    idx += 1;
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

pub fn interpret_project(project: &GrimoireProject, mana_limit: usize) -> ExecResult {
    let mut rt = Runtime::new(project, mana_limit);
    let Some(entry_cf) = project
        .files
        .iter()
        .find(|f| f.class_name == project.entry_class || f.is_entry)
    else {
        return ExecResult {
            stdout: String::new(),
            exit_code: 1,
            mana_used: 0,
            trace: Vec::new(),
            invariant_violation: None,
            error: Some("エントリクラスが見つかりません".into()),
        };
    };
    let Some(main_m) = entry_cf.methods.iter().find(|m| m.name == "main") else {
        return ExecResult {
            stdout: String::new(),
            exit_code: 1,
            mana_used: 0,
            trace: Vec::new(),
            invariant_violation: None,
            error: Some("エントリクラスに main メソッドがありません".into()),
        };
    };

    let mut locals = HashMap::new();
    for (i, line) in main_m.body.iter().enumerate() {
        let stmt = match parse_stmt_line(line, &rt.known_types) {
            Ok(s) => s,
            Err(e) => {
                return ExecResult {
                    stdout: rt.stdout,
                    exit_code: 1,
                    mana_used: rt.mana_used,
                    trace: rt.trace,
                    invariant_violation: rt.invariant_violation,
                    error: Some(e),
                }
            }
        };
        if let Err(e) = rt.tick(&entry_cf.id, &format!("{}:L{}", main_m.id, i + 1), line) {
            return ExecResult {
                stdout: rt.stdout,
                exit_code: 1,
                mana_used: rt.mana_used,
                trace: rt.trace,
                invariant_violation: rt.invariant_violation,
                error: Some(e),
            };
        }
        match rt.exec_stmt(&stmt, entry_cf, None, &mut locals) {
            Ok(Flow::Next) => {}
            Ok(Flow::Return(v)) => {
                let code = v.as_i64().unwrap_or(0) as i32;
                return ExecResult {
                    stdout: rt.stdout,
                    exit_code: code,
                    mana_used: rt.mana_used,
                    trace: rt.trace,
                    invariant_violation: rt.invariant_violation,
                    error: None,
                };
            }
            Err(e) => {
                return ExecResult {
                    stdout: rt.stdout,
                    exit_code: 1,
                    mana_used: rt.mana_used,
                    trace: rt.trace,
                    invariant_violation: rt.invariant_violation,
                    error: Some(e),
                };
            }
        }
    }

    ExecResult {
        stdout: rt.stdout,
        exit_code: 0,
        mana_used: rt.mana_used,
        trace: rt.trace,
        invariant_violation: rt.invariant_violation,
        error: None,
    }
}
