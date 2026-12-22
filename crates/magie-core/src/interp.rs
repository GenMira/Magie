use crate::backend::*;
use crate::c_gen::{collect_all_types, resolve_all_fields};
use crate::ir::{
    BinOp, ClassFile, Expr, GrimoireProject, InterpPart, LValue, MethodDef, PlaneKind, Stmt,
    UnaryOp,
};
use crate::parser::parse_expr_text;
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

use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Int(i64),
    Double(f64),
    Str(String),
    Bool(bool),
    Nil,
    Enum(String, usize),
    Object(usize),
    Interface(usize),
    Collection(usize),
    Tuple(Vec<Value>),
    Void,
}

impl Value {
    fn truth(&self) -> bool {
        match self {
            Self::Int(i) => *i != 0,
            Self::Double(d) => *d != 0.0,
            Self::Bool(b) => *b,
            Self::Enum(_, i) => *i != 0,
            Self::Nil | Self::Void => false,
            _ => true,
        }
    }

    fn int(&self) -> Result<i64, Fault> {
        match self {
            Self::Int(i) => Ok(*i),
            Self::Double(d) => Ok(*d as i64),
            Self::Bool(b) => Ok(i64::from(*b)),
            Self::Enum(_, i) => Ok(*i as i64),
            _ => Err(format!("Expected int, got {self:?}").into()),
        }
    }

    fn double(&self) -> Result<f64, Fault> {
        match self {
            Self::Double(d) => Ok(*d),
            _ => Ok(self.int()? as f64),
        }
    }

    fn object(&self) -> Result<usize, Fault> {
        match self {
            Self::Object(id) | Self::Interface(id) => Ok(*id),
            _ => Err("Expected object".into()),
        }
    }

    fn collection(&self) -> Result<usize, Fault> {
        match self {
            Self::Collection(id) => Ok(*id),
            _ => Err("Expected collection".into()),
        }
    }
}

#[derive(Debug)]
enum Fault {
    Runtime(String),
    Propagate(Value),
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Self::Runtime(message)
    }
}

impl From<&str> for Fault {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

enum Flow {
    Next,
    Return(Value),
    Break,
    Continue,
}

struct Object {
    ty: String,
    fields: HashMap<String, Value>,
}

struct Collection {
    ty: String,
    values: VecDeque<Value>,
}

struct Frame<'a> {
    scope: Scope<'a>,
    receiver: Option<usize>,
    locals: Vec<HashMap<String, Value>>,
    ret: String,
    zone: &'a str,
    source: &'a [String],
}

impl<'a> Frame<'a> {
    fn new(
        project: &'a GrimoireProject,
        file: &'a ClassFile,
        receiver: Option<usize>,
        method: Option<&'a MethodDef>,
    ) -> Self {
        Self {
            scope: Scope::new(
                project,
                file,
                receiver.is_some(),
                method.and_then(|m| m.receiver_name.as_deref()),
            ),
            receiver,
            locals: vec![HashMap::new()],
            ret: method.map_or_else(|| "void".into(), return_type),
            zone: method.map_or(&file.id, |m| &m.id),
            source: method.map_or(&[], |m| m.body.as_slice()),
        }
    }

    fn bind(&mut self, name: &str, ty: String, value: Value) {
        self.scope.locals.insert(name.into(), ty);
        self.locals.last_mut().unwrap().insert(name.into(), value);
    }

    fn local(&self, name: &str) -> Option<&Value> {
        self.locals.iter().rev().find_map(|scope| scope.get(name))
    }
}

type MethodKey<'a> = (&'a str, &'a str);

struct Runtime<'a> {
    project: &'a GrimoireProject,
    known_types: Vec<String>,
    objects: Vec<Object>,
    collections: Vec<Collection>,
    bodies: HashMap<MethodKey<'a>, Rc<Vec<Stmt>>>,
    memo: HashMap<(MethodKey<'a>, Vec<String>), Value>,
    bench_depth: HashMap<MethodKey<'a>, usize>,
    mana_limit: usize,
    result: ExecResult,
}

impl<'a> Runtime<'a> {
    fn tick(&mut self, file: &str, zone: &str, note: &str) -> Result<(), Fault> {
        self.result.mana_used += 1;
        if self.result.mana_used > self.mana_limit {
            return Err(format!("魔力枯渇（{} steps超過）", self.mana_limit).into());
        }
        if self.result.trace.len() < 240 {
            self.result.trace.push(TraceStep {
                step: self.result.mana_used,
                file_id: file.into(),
                zone_id: zone.into(),
                note: note.into(),
            });
        }
        Ok(())
    }

    fn object(&mut self, ty: &str, fields: HashMap<String, Value>) -> Value {
        let handle = self.objects.len();
        self.objects.push(Object {
            ty: ty.into(),
            fields,
        });
        Value::Object(handle)
    }

    fn collection(&mut self, ty: &str) -> Value {
        let handle = self.collections.len();
        self.collections.push(Collection {
            ty: ty.into(),
            values: VecDeque::new(),
        });
        Value::Collection(handle)
    }

    fn zero(&mut self, name: &str) -> Value {
        match name {
            "int" | "char" => Value::Int(0),
            "double" => Value::Double(0.0),
            "bool" => Value::Bool(false),
            "void" => Value::Void,
            "nil" | "string" | "err" => Value::Nil,
            _ if collection(name).is_some() || root(self.project, name).is_some() => Value::Nil,
            _ => {
                if let Some(parts) = tuple(name) {
                    return Value::Tuple(parts.iter().map(|part| self.zero(part)).collect());
                }
                if let Some(file) = class(self.project, name) {
                    match file.kind {
                        PlaneKind::Enum => return Value::Enum(name.into(), 0),
                        PlaneKind::Interface => return Value::Nil,
                        PlaneKind::Class => {}
                    }
                }
                self.zero_object(name)
            }
        }
    }

    fn zero_object(&mut self, name: &str) -> Value {
        let fields = if let Some(record) = self
            .project
            .files
            .iter()
            .flat_map(|file| &file.structs)
            .find(|record| record.name == name)
        {
            record
                .members
                .iter()
                .map(|field| (field.name.clone(), self.zero(&ty(&field.ty))))
                .collect()
        } else {
            resolve_all_fields(self.project, name)
                .iter()
                .map(|field| (field.name.clone(), self.zero(&ty(&field.ty))))
                .collect()
        };
        self.object(name, fields)
    }

    fn copy_value(&mut self, value: Value) -> Value {
        match value {
            Value::Object(id) if root(self.project, &self.objects[id].ty).is_none() => {
                let Object { ty, fields } = &self.objects[id];
                let ty = ty.clone();
                let fields = fields
                    .clone()
                    .into_iter()
                    .map(|(name, value)| (name, self.copy_value(value)))
                    .collect();
                self.object(&ty, fields)
            }
            Value::Tuple(values) => Value::Tuple(
                values
                    .into_iter()
                    .map(|value| self.copy_value(value))
                    .collect(),
            ),
            value => value,
        }
    }

    fn convert(&mut self, value: Value, expected: &str) -> Result<Value, Fault> {
        Ok(match expected {
            "double" => Value::Double(value.double()?),
            "bool" => Value::Bool(value.truth()),
            "int" | "char" => Value::Int(value.int()?),
            _ if class(self.project, expected)
                .is_some_and(|file| file.kind == PlaneKind::Interface) =>
            {
                match value {
                    Value::Object(id)
                        if implements(self.project, &self.objects[id].ty, expected) =>
                    {
                        Value::Interface(self.copy_value(Value::Object(id)).object()?)
                    }
                    Value::Interface(_) | Value::Nil => value,
                    _ => return Err(format!("Value does not implement {expected}").into()),
                }
            }
            _ => self.copy_value(value),
        })
    }

    fn show(&self, value: &Value) -> String {
        match value {
            Value::Int(i) => i.to_string(),
            Value::Double(d) => format_double(*d),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Nil => "nil".into(),
            Value::Enum(name, variant) => class(self.project, name)
                .and_then(|file| file.enum_variants.get(*variant))
                .cloned()
                .unwrap_or_else(|| "?".into()),
            Value::Object(_) | Value::Interface(_) | Value::Collection(_) => "<object>".into(),
            Value::Tuple(values) => format!(
                "({})",
                values
                    .iter()
                    .map(|value| self.show(value))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::Void => "void".into(),
        }
    }

    fn equal(&self, a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Object(a), Value::Object(b)) => {
                let (x, y) = (&self.objects[*a], &self.objects[*b]);
                if root(self.project, &x.ty).is_some() || root(self.project, &y.ty).is_some() {
                    return a == b;
                }
                x.ty == y.ty
                    && x.fields
                        .iter()
                        .all(|(name, value)| self.equal(value, &y.fields[name]))
            }
            (Value::Tuple(a), Value::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.equal(a, b))
            }
            (Value::Double(_), Value::Int(_) | Value::Bool(_))
            | (Value::Int(_) | Value::Bool(_), Value::Double(_)) => {
                a.double().ok() == b.double().ok()
            }
            (Value::Int(_), Value::Bool(_)) | (Value::Bool(_), Value::Int(_)) => {
                a.int().ok() == b.int().ok()
            }
            _ => a == b,
        }
    }

    fn init_record(&mut self, name: &str, frame: &mut Frame<'a>) -> Result<Value, Fault> {
        let value = self.zero(name);
        let Some(record) = self
            .project
            .files
            .iter()
            .flat_map(|file| &file.structs)
            .find(|record| record.name == name)
        else {
            return Ok(value);
        };
        let id = value.object()?;
        for member in &record.members {
            let member_ty = ty(&member.ty);
            let value = if let Some(source) = &member.default_expr {
                let expr = parse_expr_text(source, &self.known_types)?;
                self.eval_as(&expr, &member_ty, frame)?
            } else {
                self.init_record(&member_ty, frame)?
            };
            self.objects[id].fields.insert(member.name.clone(), value);
        }
        Ok(value)
    }

    fn construct(&mut self, name: &str, args: Vec<Value>) -> Result<Value, Fault> {
        let file = class(self.project, name).ok_or_else(|| format!("Unknown class {name}"))?;
        let object = self.zero_object(name);
        let id = object.object()?;
        let mut frame = Frame::new(self.project, file, Some(id), None);
        for field in resolve_all_fields(self.project, name) {
            let field_ty = ty(&field.ty);
            let value = if let Some(source) = field.default_expr {
                let expr = parse_expr_text(&source, &self.known_types)?;
                self.eval_as(&expr, &field_ty, &mut frame)?
            } else {
                self.init_record(&field_ty, &mut frame)?
            };
            self.objects[id].fields.insert(field.name, value);
        }
        if let Some(ctor) = &file.constructor {
            self.tick(&file.id, &ctor.id, "constructor")?;
            frame.zone = &ctor.id;
            frame.source = &ctor.body;
            for (param, value) in ctor.params.iter().zip(args) {
                frame.bind(&param.name, ty(&param.ty), value);
            }
            let body = statements(&ctor.body, &self.known_types)?;
            self.run(&body, &mut frame)?;
        }
        self.invariants(id)?;
        Ok(object)
    }

    fn invariants(&mut self, id: usize) -> Result<(), Fault> {
        for file in lineage(self.project, &self.objects[id].ty)
            .into_iter()
            .rev()
        {
            let mut frame = Frame::new(self.project, file, Some(id), None);
            for inv in &file.invariants {
                if inv.expr.trim().is_empty() {
                    continue;
                }
                self.tick(&file.id, &inv.id, &inv.expr)?;
                let expr = parse_expr_text(&inv.expr, &self.known_types)?;
                if !self.eval(&expr, None, &mut frame)?.truth() {
                    let message = format!(
                        "[契約違反 / Invariant Violation] {}::{} ({})",
                        file.class_name, inv.message, inv.expr
                    );
                    self.result.invariant_violation = Some(message.clone());
                    return Err(message.into());
                }
            }
        }
        Ok(())
    }

    fn invoke(
        &mut self,
        file: &'a ClassFile,
        method: &'a MethodDef,
        receiver: Option<usize>,
        args: Vec<Value>,
    ) -> Result<Value, Fault> {
        let label = format!("{}.{}", file.class_name, method.name);
        self.tick(&file.id, &method.id, &label)?;
        let trace = annotated(method, "trace");
        let bench = annotated(method, "bench");
        let key = (file.id.as_str(), method.id.as_str());
        let started = if bench {
            let depth = self.bench_depth.entry(key).or_default();
            *depth += 1;
            (*depth == 1).then(now_ms)
        } else {
            None
        };
        if trace {
            let args = args
                .iter()
                .map(|value| self.show(value))
                .collect::<Vec<_>>()
                .join(", ");
            self.result
                .stdout
                .push_str(&format!("[trace] -> {label}({args})\n"));
        }
        let cache_key = (cacheable(self.project, method)
            && !args
                .iter()
                .any(|value| matches!(value, Value::Double(d) if d.is_nan())))
        .then(|| {
            (
                key,
                args.iter()
                    .map(|value| match value {
                        Value::Double(d) => {
                            format!("{:x}", if *d == 0.0 { 0 } else { d.to_bits() })
                        }
                        Value::Nil => "nil".into(),
                        Value::Str(s) => format!("s{s}"),
                        value => self.show(value),
                    })
                    .collect(),
            )
        });
        let mut frame = Frame::new(self.project, file, receiver, Some(method));
        let cached = cache_key
            .as_ref()
            .and_then(|key| self.memo.get(key))
            .cloned();
        let result = (|| {
            let value = if let Some(value) = cached {
                value
            } else {
                for (param, value) in method.params.iter().zip(args) {
                    frame.bind(&param.name, ty(&param.ty), value);
                }
                let body = if let Some(body) = self.bodies.get(&key) {
                    Rc::clone(body)
                } else {
                    let body = Rc::new(statements(&method.body, &self.known_types)?);
                    self.bodies.insert(key, Rc::clone(&body));
                    body
                };
                match self.run(&body, &mut frame) {
                    Ok(Flow::Return(value)) => value,
                    Ok(Flow::Next) => self.zero(&frame.ret),
                    Ok(_) => return Err("Loop control outside loop or switch".into()),
                    Err(Fault::Propagate(error)) => self.propagate(&frame.ret, error)?,
                    Err(error) => return Err(error),
                }
            };
            let error = match error_slot(&frame.ret) {
                Some(None) => value != Value::Nil,
                Some(Some(index)) => {
                    matches!(&value, Value::Tuple(parts) if parts[index] != Value::Nil)
                }
                None => false,
            };
            if let Some(id) = receiver.filter(|_| !error) {
                self.invariants(id)?;
            }
            if let Some(key) = cache_key {
                if !self.memo.contains_key(&key) {
                    let copy = self.copy_value(value.clone());
                    self.memo.insert(key, copy);
                }
            }
            if trace {
                let output = self.show(&value);
                self.result
                    .stdout
                    .push_str(&format!("[trace] <- {label}() = {output}\n"));
            }
            Ok(self.copy_value(value))
        })();
        if bench {
            *self.bench_depth.get_mut(&key).unwrap() -= 1;
            if let Some(start) = started.filter(|_| result.is_ok()) {
                self.result.stdout.push_str(&format!(
                    "[bench] {label}(): {:.2} ms\n",
                    (now_ms() - start).max(0.0)
                ));
            }
        }
        result
    }

    fn propagate(&mut self, ret: &str, error: Value) -> Result<Value, Fault> {
        match error_slot(ret) {
            Some(None) => Ok(error),
            Some(Some(index)) => {
                let mut parts = tuple(ret).unwrap()[..index]
                    .iter()
                    .map(|part| self.zero(part))
                    .collect::<Vec<_>>();
                parts.push(error);
                Ok(Value::Tuple(parts))
            }
            None => Err("Cannot propagate error from this method".into()),
        }
    }

    fn run(&mut self, body: &[Stmt], frame: &mut Frame<'a>) -> Result<Flow, Fault> {
        for (i, stmt) in body.iter().enumerate() {
            let source = if body.len() == frame.source.len() {
                &frame.source[i]
            } else {
                "statement"
            };
            self.tick(
                &frame.scope.file.id,
                &format!("{}:L{}", frame.zone, i + 1),
                source,
            )?;
            match self.exec(stmt, frame)? {
                Flow::Next => {}
                flow => return Ok(flow),
            }
        }
        Ok(Flow::Next)
    }

    fn block<T>(
        &mut self,
        frame: &mut Frame<'a>,
        action: impl FnOnce(&mut Self, &mut Frame<'a>) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let types = frame.scope.locals.clone();
        frame.locals.push(HashMap::new());
        let result = action(self, frame);
        frame.locals.pop();
        frame.scope.locals = types;
        result
    }

    fn exec(&mut self, stmt: &Stmt, frame: &mut Frame<'a>) -> Result<Flow, Fault> {
        match stmt {
            Stmt::Empty => {}
            Stmt::VarDecl { ty: declared, vars } => {
                for (name, expr) in vars {
                    let actual = if declared == "var" {
                        expr.as_ref()
                            .map_or_else(|| "int".into(), |e| frame.scope.expr_type(e, None))
                    } else {
                        ty(declared)
                    };
                    let value = if let Some(expr) = expr {
                        self.eval_as(expr, &actual, frame)?
                    } else {
                        self.init_record(&actual, frame)?
                    };
                    frame.bind(name, actual, value);
                }
            }
            Stmt::MultiVarDecl {
                ty: declared,
                names,
                values,
            } => {
                let inferred = values
                    .iter()
                    .map(|expr| frame.scope.expr_type(expr, None))
                    .collect::<Vec<_>>();
                let (types, values) = if values.len() == 1 && tuple(&inferred[0]).is_some() {
                    let Value::Tuple(values) = self.eval(&values[0], None, frame)? else {
                        return Err("Expected multi-return".into());
                    };
                    let types = tuple(&inferred[0])
                        .unwrap()
                        .into_iter()
                        .map(str::to_owned)
                        .collect();
                    (types, values)
                } else {
                    let types = if declared == "var" {
                        inferred
                    } else {
                        vec![ty(declared); values.len()]
                    };
                    let values = self.args(values, &types, frame)?;
                    (types, values)
                };
                if names.len() != values.len() {
                    return Err(
                        "Parallel declaration has different numbers of names and values".into(),
                    );
                }
                for ((name, ty), value) in names.iter().zip(types).zip(values) {
                    let value = self.convert(value, &ty)?;
                    frame.bind(name, ty, value);
                }
            }
            Stmt::Assign { target, expr } => match target {
                LValue::Var(name) => {
                    let ty = frame
                        .scope
                        .var_type(name)
                        .ok_or_else(|| format!("Undefined variable {name}"))?;
                    let value = self.eval_as(expr, &ty, frame)?;
                    if let Some(slot) = frame
                        .locals
                        .iter_mut()
                        .rev()
                        .find_map(|scope| scope.get_mut(name))
                    {
                        *slot = value;
                    } else if let Some(id) = frame.receiver {
                        self.objects[id].fields.insert(name.clone(), value);
                    }
                }
                LValue::Field(receiver, field) => {
                    let object = self.eval(receiver, None, frame)?.object()?;
                    let target = frame.scope.expr_type(receiver, None);
                    let ty = field_type(self.project, &target, field)
                        .ok_or_else(|| format!("Unknown field {field}"))?;
                    let value = self.eval_as(expr, &ty, frame)?;
                    self.objects[object].fields.insert(field.clone(), value);
                }
                LValue::Index(iter, index) => {
                    let id = self.eval(iter, None, frame)?.collection()?;
                    let index = self.eval(index, None, frame)?.int()?;
                    let elem = collection(&self.collections[id].ty).unwrap().1.to_string();
                    let value = self.eval_as(expr, &elem, frame)?;
                    let index = self.index(id, index)?;
                    self.collections[id].values[index] = value;
                }
            },
            Stmt::ExprStmt(expr) => {
                self.eval(expr, None, frame)?;
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => {
                let branch = if self.eval(cond, None, frame)?.truth() {
                    then_body
                } else {
                    else_body
                };
                return self.block(frame, |rt, frame| rt.run(branch, frame));
            }
            Stmt::While { cond, body } => {
                return self.loop_body(None, Some(cond), None, body, frame)
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                return self.loop_body(init.as_deref(), cond.as_ref(), step.as_deref(), body, frame)
            }
            Stmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
            } => {
                let start = self.eval(start, None, frame)?.int()?;
                let end = self.eval(end, None, frame)?.int()?;
                for i in start..=end {
                    if !inclusive && i == end {
                        break;
                    }
                    self.tick(&frame.scope.file.id, frame.zone, "range iteration")?;
                    match self.block(frame, |rt, frame| {
                        frame.bind(var, "int".into(), Value::Int(i));
                        rt.run(body, frame)
                    })? {
                        Flow::Break => break,
                        flow @ Flow::Return(_) => return Ok(flow),
                        _ => {}
                    }
                }
            }
            Stmt::ForEach {
                index_var,
                item_var,
                iter,
                body,
            } => {
                let id = self.eval(iter, None, frame)?.collection()?;
                let elem = collection(&self.collections[id].ty).unwrap().1.to_string();
                let mut i = 0;
                while let Some(value) = self.collections[id].values.get(i).cloned() {
                    self.tick(&frame.scope.file.id, frame.zone, "collection iteration")?;
                    let value = self.copy_value(value);
                    match self.block(frame, |rt, frame| {
                        if let Some(index) = index_var {
                            frame.bind(index, "int".into(), Value::Int(i as i64));
                        }
                        frame.bind(item_var, elem.clone(), value);
                        rt.run(body, frame)
                    })? {
                        Flow::Break => break,
                        flow @ Flow::Return(_) => return Ok(flow),
                        _ => {}
                    }
                    i += 1;
                }
            }
            Stmt::Switch {
                expr,
                cases,
                default_body,
            } => {
                let value = self.eval(expr, None, frame)?;
                let mut branch = default_body;
                'select: for (candidates, body) in cases {
                    for candidate in candidates {
                        let candidate = self.eval(candidate, None, frame)?;
                        if self.equal(&value, &candidate) {
                            branch = body;
                            break 'select;
                        }
                    }
                }
                return match self.block(frame, |rt, frame| rt.run(branch, frame))? {
                    Flow::Break => Ok(Flow::Next),
                    flow => Ok(flow),
                };
            }
            Stmt::Break => return Ok(Flow::Break),
            Stmt::Continue => return Ok(Flow::Continue),
            Stmt::Return(values) => {
                let ret = frame.ret.clone();
                let value = match values.as_slice() {
                    [] => self.zero(&ret),
                    [expr] => self.eval_as(expr, &ret, frame)?,
                    _ => {
                        let parts = tuple(&ret).ok_or("Expected tuple return type")?;
                        let types = parts
                            .iter()
                            .map(|part| part.to_string())
                            .collect::<Vec<_>>();
                        Value::Tuple(self.args(values, &types, frame)?)
                    }
                };
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Next)
    }

    fn loop_body(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        step: Option<&Stmt>,
        body: &[Stmt],
        frame: &mut Frame<'a>,
    ) -> Result<Flow, Fault> {
        self.block(frame, |rt, frame| {
            if let Some(init) = init {
                rt.exec(init, frame)?;
            }
            loop {
                rt.tick(&frame.scope.file.id, frame.zone, "loop iteration")?;
                if let Some(cond) = cond {
                    if !rt.eval(cond, None, frame)?.truth() {
                        break;
                    }
                }
                match rt.block(frame, |rt, frame| rt.run(body, frame))? {
                    Flow::Break => break,
                    flow @ Flow::Return(_) => return Ok(flow),
                    _ => {}
                }
                if let Some(step) = step {
                    rt.exec(step, frame)?;
                }
            }
            Ok(Flow::Next)
        })
    }

    fn args(
        &mut self,
        args: &[Expr],
        types: &[String],
        frame: &mut Frame<'a>,
    ) -> Result<Vec<Value>, Fault> {
        if args.len() != types.len() {
            return Err(format!(
                "Expected {} arguments or values, got {}",
                types.len(),
                args.len()
            )
            .into());
        }
        args.iter()
            .zip(types)
            .map(|(arg, ty)| self.eval_as(arg, ty, frame))
            .collect()
    }

    fn eval_as(
        &mut self,
        expr: &Expr,
        expected: &str,
        frame: &mut Frame<'a>,
    ) -> Result<Value, Fault> {
        let value = self.eval(expr, Some(expected), frame)?;
        self.convert(value, expected)
    }

    fn eval(
        &mut self,
        expr: &Expr,
        expected: Option<&str>,
        frame: &mut Frame<'a>,
    ) -> Result<Value, Fault> {
        Ok(match expr {
            Expr::IntLit(i) => Value::Int(*i),
            Expr::DoubleLit(d) => Value::Double(*d),
            Expr::StrLit(s) => Value::Str(s.clone()),
            Expr::BoolLit(b) => Value::Bool(*b),
            Expr::Nil => Value::Nil,
            Expr::InterpStr(parts) => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        InterpPart::Literal(s) => text.push_str(s),
                        InterpPart::Expr(expr) => {
                            let value = self.eval(expr, None, frame)?;
                            text.push_str(&self.show(&value));
                        }
                    }
                }
                Value::Str(text)
            }
            Expr::Var(name) if frame.scope.is_self(name) => Value::Object(frame.receiver.unwrap()),
            Expr::Var(name) => frame
                .local(name)
                .or_else(|| {
                    frame
                        .receiver
                        .and_then(|id| self.objects[id].fields.get(name))
                })
                .cloned()
                .ok_or_else(|| format!("Undefined variable {name}"))?,
            Expr::New { args, .. } => {
                let name = frame.scope.expr_type(expr, None);
                if collection(&name).is_some() {
                    self.collection(&name)
                } else {
                    let file = class(self.project, &name)
                        .ok_or_else(|| format!("Unknown class {name}"))?;
                    let types = file
                        .constructor
                        .as_ref()
                        .map(|ctor| ctor.params.iter().map(|p| ty(&p.ty)).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let args = self.args(args, &types, frame)?;
                    self.construct(&name, args)?
                }
            }
            Expr::FieldAccess { object, field } => {
                let name = frame.scope.expr_type(object, None);
                if let Some(file) =
                    class(self.project, &name).filter(|file| file.kind == PlaneKind::Enum)
                {
                    let variant = file
                        .enum_variants
                        .iter()
                        .position(|name| name == field)
                        .ok_or_else(|| format!("Unknown enum variant {name}.{field}"))?;
                    Value::Enum(name, variant)
                } else {
                    let id = self.eval(object, None, frame)?.object()?;
                    self.objects[id]
                        .fields
                        .get(field)
                        .cloned()
                        .ok_or_else(|| format!("Unknown field {field}"))?
                }
            }
            Expr::ListLit { items, .. } => {
                let name = frame.scope.expr_type(expr, expected);
                let elem = collection(&name).unwrap().1;
                let values = items
                    .iter()
                    .map(|item| self.eval_as(item, elem, frame))
                    .collect::<Result<_, _>>()?;
                let handle = self.collection(&name);
                self.collections[handle.collection()?].values = values;
                handle
            }
            Expr::Index { object, index } => {
                let id = self.eval(object, None, frame)?.collection()?;
                let index = self.eval(index, None, frame)?.int()?;
                let index = self.index(id, index)?;
                self.copy_value(self.collections[id].values[index].clone())
            }
            Expr::Unary { op, expr } => {
                let value = self.eval(expr, None, frame)?;
                match (op, value) {
                    (UnaryOp::Not, value) => Value::Bool(!value.truth()),
                    (UnaryOp::Neg, Value::Double(d)) => Value::Double(-d),
                    (UnaryOp::Neg, value) => Value::Int(-value.int()?),
                }
            }
            Expr::Binary { op, left, right } => {
                let a = self.eval(left, None, frame)?;
                let a = self.copy_value(a);
                match op {
                    BinOp::And if !a.truth() => Value::Bool(false),
                    BinOp::Or if a.truth() => Value::Bool(true),
                    _ => {
                        let b = self.eval(right, None, frame)?;
                        self.binary(*op, a, b)?
                    }
                }
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let branch = if self.eval(cond, None, frame)?.truth() {
                    then_expr
                } else {
                    else_expr
                };
                let name = frame.scope.expr_type(expr, expected);
                self.eval_as(branch, &name, frame)?
            }
            Expr::TryPropagate(expr) => {
                let value = self.eval(expr, None, frame)?;
                let (success, error) = match value {
                    Value::Tuple(mut values) => {
                        let error = values.pop().ok_or("Expected error return")?;
                        (
                            values.into_iter().next().ok_or("Expected success value")?,
                            error,
                        )
                    }
                    error => (Value::Void, error),
                };
                if error != Value::Nil {
                    return Err(Fault::Propagate(error));
                }
                success
            }
            Expr::Call { name, args } => match name.as_str() {
                "err" => self.eval_as(&args[0], "string", frame)?,
                "println" => {
                    let value = self.eval(&args[0], None, frame)?;
                    self.result.stdout.push_str(&self.show(&value));
                    self.result.stdout.push('\n');
                    Value::Void
                }
                "printf" => {
                    let values = args
                        .iter()
                        .map(|expr| self.eval(expr, None, frame))
                        .collect::<Result<Vec<_>, _>>()?;
                    let text = self.printf(&values)?;
                    let len = text.len();
                    self.result.stdout.push_str(&text);
                    Value::Int(len as i64)
                }
                _ => self.dispatch(
                    &frame.scope.file.class_name,
                    frame.receiver,
                    name,
                    args,
                    frame,
                )?,
            },
            Expr::MethodCall {
                receiver,
                method: member,
                args,
            } => {
                let name = frame.scope.expr_type(receiver, None);
                if let Some((ret, types)) = collection_method(&name, member) {
                    let id = self.eval(receiver, None, frame)?.collection()?;
                    let args = self.args(args, &types, frame)?;
                    self.collection_call(id, member, &ret, args)?
                } else {
                    let (_, signature) = method(self.project, &name, member)
                        .ok_or_else(|| format!("Unknown method {name}.{member}"))?;
                    let id = if signature.is_static {
                        None
                    } else {
                        Some(self.eval(receiver, None, frame)?.object()?)
                    };
                    self.dispatch(&name, id, member, args, frame)?
                }
            }
        })
    }

    fn dispatch(
        &mut self,
        name: &str,
        id: Option<usize>,
        member: &str,
        args: &[Expr],
        frame: &mut Frame<'a>,
    ) -> Result<Value, Fault> {
        let (file, signature) = method(self.project, name, member)
            .ok_or_else(|| format!("Unknown method {name}.{member}"))?;
        let (owner, target, id) = if signature.is_static {
            (file, signature, None)
        } else {
            let id = id.ok_or("Method requires a receiver")?;
            let (owner, target) = method(self.project, &self.objects[id].ty, member)
                .ok_or_else(|| format!("Unknown virtual method {member}"))?;
            (owner, target, Some(id))
        };
        let types = signature
            .params
            .iter()
            .map(|p| ty(&p.ty))
            .collect::<Vec<_>>();
        let args = self.args(args, &types, frame)?;
        self.invoke(owner, target, id, args)
    }

    fn index(&self, id: usize, index: i64) -> Result<usize, Fault> {
        let len = self.collections[id].values.len() as i64;
        let index = if index < 0 { len + index } else { index };
        if (0..len).contains(&index) {
            Ok(index as usize)
        } else {
            Err("List index out of bounds".into())
        }
    }

    fn collection_call(
        &mut self,
        id: usize,
        member: &str,
        ret: &str,
        mut args: Vec<Value>,
    ) -> Result<Value, Fault> {
        let kind = collection(&self.collections[id].ty).unwrap().0.to_owned();
        Ok(match member {
            "add" | "push" => {
                self.collections[id].values.push_back(args.pop().unwrap());
                Value::Void
            }
            "len" => Value::Int(self.collections[id].values.len() as i64),
            "isEmpty" => Value::Bool(self.collections[id].values.is_empty()),
            "reverse" => {
                self.collections[id].values.make_contiguous().reverse();
                Value::Void
            }
            "contains" => Value::Bool(
                self.collections[id]
                    .values
                    .iter()
                    .any(|value| self.equal(value, &args[0])),
            ),
            "get" | "set" => {
                let index = self.index(id, args[0].int()?)?;
                if member == "set" {
                    self.collections[id].values[index] = args.pop().unwrap();
                    Value::Void
                } else {
                    self.copy_value(self.collections[id].values[index].clone())
                }
            }
            "pop" | "peek" => {
                let values = &mut self.collections[id].values;
                let value = match (kind.as_str(), member) {
                    ("Queue", "pop") => values.pop_front(),
                    ("Queue", _) => values.front().cloned(),
                    (_, "pop") => values.pop_back(),
                    _ => values.back().cloned(),
                };
                if let Some(value) = value {
                    Value::Tuple(vec![self.copy_value(value), Value::Nil])
                } else {
                    let element = tuple(ret).unwrap()[0];
                    Value::Tuple(vec![
                        self.zero(element),
                        Value::Str(format!("empty {kind}")),
                    ])
                }
            }
            _ => return Err(format!("Unknown collection operation {member}").into()),
        })
    }

    fn binary(&self, op: BinOp, a: Value, b: Value) -> Result<Value, Fault> {
        match op {
            BinOp::Eq => return Ok(Value::Bool(self.equal(&a, &b))),
            BinOp::Neq => return Ok(Value::Bool(!self.equal(&a, &b))),
            BinOp::And | BinOp::Or => return Ok(Value::Bool(b.truth())),
            _ => {}
        }
        if matches!(a, Value::Double(_)) || matches!(b, Value::Double(_)) {
            let (a, b) = (a.double()?, b.double()?);
            return Ok(match op {
                BinOp::Add => Value::Double(a + b),
                BinOp::Sub => Value::Double(a - b),
                BinOp::Mul => Value::Double(a * b),
                BinOp::Div => Value::Double(a / b),
                BinOp::Mod => Value::Double(a % b),
                BinOp::Lt => Value::Bool(a < b),
                BinOp::Lte => Value::Bool(a <= b),
                BinOp::Gt => Value::Bool(a > b),
                BinOp::Gte => Value::Bool(a >= b),
                _ => unreachable!(),
            });
        }
        let (a, b) = (a.int()?, b.int()?);
        Ok(match op {
            BinOp::Add => Value::Int(a.wrapping_add(b)),
            BinOp::Sub => Value::Int(a.wrapping_sub(b)),
            BinOp::Mul => Value::Int(a.wrapping_mul(b)),
            BinOp::Div => Value::Int(a.checked_div(b).ok_or("Invalid integer division")?),
            BinOp::Mod => Value::Int(a.checked_rem(b).ok_or("Invalid integer remainder")?),
            BinOp::Lt => Value::Bool(a < b),
            BinOp::Lte => Value::Bool(a <= b),
            BinOp::Gt => Value::Bool(a > b),
            BinOp::Gte => Value::Bool(a >= b),
            _ => unreachable!(),
        })
    }

    fn printf(&self, args: &[Value]) -> Result<String, Fault> {
        let Some(Value::Str(format)) = args.first() else {
            return Err("printf expects a format string".into());
        };
        let mut text = String::new();
        let mut chars = format.chars().peekable();
        let mut args = args[1..].iter();
        while let Some(ch) = chars.next() {
            if ch != '%' {
                text.push(ch);
                continue;
            }
            if chars.peek() == Some(&'%') {
                chars.next();
                text.push('%');
                continue;
            }
            let value = args.next().ok_or("Missing printf argument")?;
            let mut precision = None;
            if chars.peek() == Some(&'.') {
                chars.next();
                let digits: String =
                    std::iter::from_fn(|| chars.next_if(char::is_ascii_digit)).collect();
                precision = digits.parse::<usize>().ok();
            }
            while chars.next_if(|ch| matches!(ch, 'l' | 'h')).is_some() {}
            match chars.next() {
                Some('d' | 'i') => text.push_str(&value.int()?.to_string()),
                Some('f') => {
                    text.push_str(&format!("{:.*}", precision.unwrap_or(6), value.double()?))
                }
                Some('g') => text.push_str(&format_double(value.double()?)),
                Some('s') => text.push_str(&self.show(value)),
                _ => return Err("Unsupported printf format".into()),
            }
        }
        Ok(text)
    }
}

fn format_double(value: f64) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if !value.is_finite() {
        return if value.is_sign_negative() {
            "-inf"
        } else {
            "inf"
        }
        .into();
    }
    // Match C99 %g's six significant digits and its choice of fixed or scientific notation.
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    let exponent = exponent.parse::<i32>().unwrap();
    let trim = |s: &str| s.trim_end_matches('0').trim_end_matches('.').to_string();
    if !(-4..6).contains(&exponent) {
        format!("{}e{:+03}", trim(mantissa), exponent)
    } else {
        let places = (5 - exponent) as usize;
        let fixed = format!("{value:.places$}");
        if places == 0 {
            fixed
        } else {
            trim(&fixed)
        }
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
fn now_ms() -> f64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use browser_clock::now_ms;

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
mod browser_clock {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen(
        inline_js = "export function magie_now_ms() { return globalThis.performance.now(); }"
    )]
    extern "C" {
        #[wasm_bindgen(js_name = magie_now_ms)]
        pub fn now_ms() -> f64;
    }
}

pub fn interpret_project(project: &GrimoireProject, mana_limit: usize) -> ExecResult {
    let mut runtime = Runtime {
        project,
        known_types: collect_all_types(project),
        objects: Vec::new(),
        collections: Vec::new(),
        bodies: HashMap::new(),
        memo: HashMap::new(),
        bench_depth: HashMap::new(),
        mana_limit,
        result: ExecResult {
            stdout: String::new(),
            exit_code: 0,
            mana_used: 0,
            trace: Vec::new(),
            invariant_violation: None,
            error: None,
        },
    };
    let result = (|| {
        let file = project
            .files
            .iter()
            .find(|f| f.class_name == project.entry_class && f.is_entry)
            .or_else(|| {
                project
                    .files
                    .iter()
                    .find(|f| f.class_name == project.entry_class || f.is_entry)
            })
            .ok_or("エントリクラスが見つかりません")?;
        let main = file
            .methods
            .iter()
            .find(|m| m.name == "main")
            .ok_or("エントリクラスに main メソッドがありません")?;
        let value = runtime.invoke(file, main, None, Vec::new())?;
        Ok::<_, Fault>(value.int().unwrap_or(0) as i32)
    })();
    match result {
        Ok(code) => runtime.result.exit_code = code,
        Err(fault) => {
            runtime.result.exit_code = 1;
            runtime.result.error = Some(match fault {
                Fault::Runtime(error) => error,
                Fault::Propagate(_) => "Unhandled error propagation".into(),
            });
        }
    }
    runtime.result
}
