use crate::ir::{Expr, LValue, Program, Stmt, TypeName};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub place_id: String,
    pub severity: String,
    pub message: String,
}

/// Validates Bigraph link & symbol integrity ("術式破綻" detection).
pub fn check_program(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let mut funcs: HashSet<String> = program.functions.iter().map(|f| f.name.clone()).collect();
    funcs.insert("printf".to_string());

    let mut classes: HashMap<String, (HashSet<String>, HashSet<String>)> = HashMap::new();
    for c in &program.classes {
        let flds = c.fields.iter().map(|f| f.name.clone()).collect();
        let mths = c.methods.iter().map(|m| m.name.clone()).collect();
        classes.insert(c.name.clone(), (flds, mths));
    }

    if !program.functions.iter().any(|f| f.name == "main") {
        diags.push(Diagnostic {
            place_id: "program".into(),
            severity: "error".into(),
            message: "中心核となる main 関数が存在しません（起動点欠如）".into(),
        });
    }

    for f in &program.functions {
        let mut scope: HashMap<String, TypeName> = HashMap::new();
        for p in &f.params {
            scope.insert(p.name.clone(), p.ty.clone());
        }
        check_stmts(&f.body, None, &mut scope, &funcs, &classes, &mut diags);
    }

    for c in &program.classes {
        for m in &c.methods {
            let mut scope: HashMap<String, TypeName> = HashMap::new();
            scope.insert("self".into(), TypeName::Class(c.name.clone()));
            for fld in &c.fields {
                scope.insert(fld.name.clone(), fld.ty.clone());
            }
            for p in &m.params {
                scope.insert(p.name.clone(), p.ty.clone());
            }
            check_stmts(&m.body, Some(&c.name), &mut scope, &funcs, &classes, &mut diags);
        }
    }

    diags
}

fn check_stmts(
    stmts: &[Stmt],
    current_class: Option<&str>,
    scope: &mut HashMap<String, TypeName>,
    funcs: &HashSet<String>,
    classes: &HashMap<String, (HashSet<String>, HashSet<String>)>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::VarDecl { id, name, ty, init } => {
                if let TypeName::Class(cn) = ty {
                    if !classes.contains_key(cn) {
                        diags.push(Diagnostic {
                            place_id: id.clone(),
                            severity: "error".into(),
                            message: format!("未定義の魔導具クラス `{}`", cn),
                        });
                    }
                }
                if let Some(e) = init {
                    check_expr(e, id, current_class, scope, funcs, classes, diags);
                }
                scope.insert(name.clone(), ty.clone());
            }
            Stmt::VarDeclGroup { vars, .. } => {
                for item in vars {
                    if let TypeName::Class(cn) = &item.ty {
                        if !classes.contains_key(cn) {
                            diags.push(Diagnostic {
                                place_id: item.id.clone(),
                                severity: "error".into(),
                                message: format!("未定義の魔導具クラス `{}`", cn),
                            });
                        }
                    }
                    if let Some(e) = &item.init {
                        check_expr(e, &item.id, current_class, scope, funcs, classes, diags);
                    }
                    scope.insert(item.name.clone(), item.ty.clone());
                }
            }
            Stmt::Assign { id, target, expr } => {
                check_expr(expr, id, current_class, scope, funcs, classes, diags);
                match target {
                    LValue::Var { name } => {
                        if !scope.contains_key(name) {
                            diags.push(Diagnostic {
                                place_id: id.clone(),
                                severity: "error".into(),
                                message: format!("未定義の変数 `{}` への代入（リンク断絶）", name),
                            });
                        }
                    }
                    LValue::Field { object, field } => {
                        if let Some(TypeName::Class(cn)) = scope.get(object) {
                            if let Some((flds, _)) = classes.get(cn) {
                                if !flds.contains(field) {
                                    diags.push(Diagnostic {
                                        place_id: id.clone(),
                                        severity: "error".into(),
                                        message: format!("クラス `{}` にフィールド `{}` がありません", cn, field),
                                    });
                                }
                            }
                        } else if !scope.contains_key(object) {
                            diags.push(Diagnostic {
                                place_id: id.clone(),
                                severity: "error".into(),
                                message: format!("未定義のインスタンス `{}`", object),
                            });
                        }
                    }
                    LValue::Index { array, index } => {
                        if !scope.contains_key(array) {
                            diags.push(Diagnostic {
                                place_id: id.clone(),
                                severity: "error".into(),
                                message: format!("未定義の配列 `{}`", array),
                            });
                        }
                        check_expr(index, id, current_class, scope, funcs, classes, diags);
                    }
                }
            }
            Stmt::ExprStmt { id, expr } => {
                check_expr(expr, id, current_class, scope, funcs, classes, diags);
            }
            Stmt::If {
                id,
                cond,
                then_body,
                else_body,
            } => {
                check_expr(cond, id, current_class, scope, funcs, classes, diags);
                let mut s1 = scope.clone();
                check_stmts(then_body, current_class, &mut s1, funcs, classes, diags);
                let mut s2 = scope.clone();
                check_stmts(else_body, current_class, &mut s2, funcs, classes, diags);
            }
            Stmt::While { id, cond, body } => {
                check_expr(cond, id, current_class, scope, funcs, classes, diags);
                let mut s1 = scope.clone();
                check_stmts(body, current_class, &mut s1, funcs, classes, diags);
            }
            Stmt::For {
                id,
                init,
                cond,
                step,
                body,
            } => {
                let mut s1 = scope.clone();
                if let Some(i) = init {
                    check_stmts(std::slice::from_ref(i.as_ref()), current_class, &mut s1, funcs, classes, diags);
                }
                if let Some(c) = cond {
                    check_expr(c, id, current_class, &s1, funcs, classes, diags);
                }
                if let Some(st) = step {
                    check_stmts(std::slice::from_ref(st.as_ref()), current_class, &mut s1, funcs, classes, diags);
                }
                check_stmts(body, current_class, &mut s1, funcs, classes, diags);
            }
            Stmt::Return { id, expr } => {
                if let Some(e) = expr {
                    check_expr(e, id, current_class, scope, funcs, classes, diags);
                }
            }
            Stmt::Empty { .. } => {}
            Stmt::MultiStmt { stmts, .. } => {
                check_stmts(stmts, current_class, scope, funcs, classes, diags);
            }
        }
    }
}

fn check_expr(
    expr: &Expr,
    owner_id: &str,
    current_class: Option<&str>,
    scope: &HashMap<String, TypeName>,
    funcs: &HashSet<String>,
    classes: &HashMap<String, (HashSet<String>, HashSet<String>)>,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        Expr::IntLit { .. }
        | Expr::DoubleLit { .. }
        | Expr::CharLit { .. }
        | Expr::StrLit { .. } => {}
        Expr::Var { name } => {
            if !scope.contains_key(name) {
                diags.push(Diagnostic {
                    place_id: owner_id.to_string(),
                    severity: "error".into(),
                    message: format!("未定義の変数 `{}` を参照しています", name),
                });
            }
        }
        Expr::FieldAccess { object, field } => {
            check_expr(object, owner_id, current_class, scope, funcs, classes, diags);
            if let Expr::Var { name } = object.as_ref() {
                if let Some(TypeName::Class(cn)) = scope.get(name) {
                    if let Some((flds, _)) = classes.get(cn) {
                        if !flds.contains(field) {
                            diags.push(Diagnostic {
                                place_id: owner_id.to_string(),
                                severity: "error".into(),
                                message: format!("クラス `{}` にフィールド `{}` がありません", cn, field),
                            });
                        }
                    }
                }
            }
        }
        Expr::Index { array, index } => {
            check_expr(array, owner_id, current_class, scope, funcs, classes, diags);
            check_expr(index, owner_id, current_class, scope, funcs, classes, diags);
        }
        Expr::Unary { expr, .. } => {
            check_expr(expr, owner_id, current_class, scope, funcs, classes, diags);
        }
        Expr::Binary { left, right, .. } => {
            check_expr(left, owner_id, current_class, scope, funcs, classes, diags);
            check_expr(right, owner_id, current_class, scope, funcs, classes, diags);
        }
        Expr::Call { name, args } => {
            let is_own_method = current_class
                .and_then(|cn| classes.get(cn))
                .is_some_and(|(_, mths)| mths.contains(name));
            if !funcs.contains(name) && !is_own_method {
                diags.push(Diagnostic {
                    place_id: owner_id.to_string(),
                    severity: "error".into(),
                    message: format!("未定義の術式（関数） `{}` の呼び出し", name),
                });
            }
            for a in args {
                check_expr(a, owner_id, current_class, scope, funcs, classes, diags);
            }
        }
        Expr::MethodCall {
            receiver,
            method,
            args,
        } => {
            check_expr(receiver, owner_id, current_class, scope, funcs, classes, diags);
            if let Expr::Var { name } = receiver.as_ref() {
                if let Some(TypeName::Class(cn)) = scope.get(name) {
                    if let Some((_, mths)) = classes.get(cn) {
                        if !mths.contains(method) {
                            diags.push(Diagnostic {
                                place_id: owner_id.to_string(),
                                severity: "error".into(),
                                message: format!("クラス `{}` にメソッド `{}` がありません", cn, method),
                            });
                        }
                    }
                }
            }
            for a in args {
                check_expr(a, owner_id, current_class, scope, funcs, classes, diags);
            }
        }
        Expr::StructInit { fields } => {
            for (_, v) in fields {
                check_expr(v, owner_id, current_class, scope, funcs, classes, diags);
            }
        }
    }
}
