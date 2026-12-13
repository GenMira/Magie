use magic_core::c_gen::generate_c;
use magic_core::c_parse::{parse_c_program, parse_single_stmt};
use magic_core::check::check_program;
use magic_core::interp::interpret;
use magic_core::ir::{ClassDef, Expr, FieldDef, FuncDef, Program, Stmt, TypeName};
use magic_core::layout::build_scene;
use magic_core::layout_dense::build_scene_dense;
use magic_core::layout_radial::build_scene_radial;
use magic_core::presets::builtin_presets;
use magic_core::rune::{encode_stmt_header, encode_word, GlyphToken};
use magic_core::{
    delete_stmt_by_id, insert_empty_relative, update_ring_from_code, update_stmt_by_id,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct ChantPreview {
    ok: bool,
    tokens: Vec<GlyphToken>,
    error: Option<String>,
}

#[derive(Serialize)]
struct RingEditResult {
    program: Program,
    place_id: String,
}

fn parse_program_arg(json: &str) -> Result<Program, JsValue> {
    serde_json::from_str::<Program>(json).map_err(|e| JsValue::from_str(&format!("Invalid Program JSON: {}", e)))
}

#[wasm_bindgen]
pub fn get_presets_json() -> String {
    serde_json::to_string(&builtin_presets()).unwrap_or_else(|_| "[]".into())
}

#[wasm_bindgen]
pub fn build_scene_json(program_json: &str) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    prog.rebuild_links();
    let scene = build_scene(&prog);
    serde_json::to_string(&scene).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn build_scene_dense_json(program_json: &str) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    prog.rebuild_links();
    let scene = build_scene_dense(&prog);
    serde_json::to_string(&scene).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn build_scene_radial_json(program_json: &str) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    prog.rebuild_links();
    let scene = build_scene_radial(&prog);
    serde_json::to_string(&scene).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn generate_c_code(program_json: &str) -> Result<String, JsValue> {
    let prog = parse_program_arg(program_json)?;
    Ok(generate_c(&prog))
}

#[wasm_bindgen]
pub fn parse_c_to_program_json(c_code: &str) -> Result<String, JsValue> {
    let prog = parse_c_program(c_code).map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn check_program_json(program_json: &str) -> Result<String, JsValue> {
    let prog = parse_program_arg(program_json)?;
    let diags = check_program(&prog);
    serde_json::to_string(&diags).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn interpret_program_json(program_json: &str, mana_limit: usize) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    prog.rebuild_links();
    let res = interpret(&prog, mana_limit);
    serde_json::to_string(&res).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn preview_chant_tokens_json(code: &str, known_classes_json: &str) -> String {
    let classes: Vec<String> = serde_json::from_str(known_classes_json).unwrap_or_default();
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return serde_json::to_string(&ChantPreview {
            ok: true,
            tokens: Vec::new(),
            error: None,
        })
        .unwrap();
    }
    // Support previewing `else if (...) ...` and `else ...` seamlessly
    let effective = if let Some(rest) = trimmed.strip_prefix("else") {
        let rt = rest.trim();
        if rt.is_empty() {
            return serde_json::to_string(&ChantPreview {
                ok: true,
                tokens: encode_word("else"),
                error: None,
            })
            .unwrap();
        }
        rt
    } else {
        trimmed
    };
    match parse_single_stmt(effective, "preview", &classes) {
        Ok(stmt) => serde_json::to_string(&ChantPreview {
            ok: true,
            tokens: encode_stmt_header(&stmt),
            error: None,
        })
        .unwrap(),
        Err(err) => serde_json::to_string(&ChantPreview {
            ok: false,
            tokens: encode_word(trimmed),
            error: Some(err),
        })
        .unwrap(),
    }
}

#[wasm_bindgen]
pub fn insert_empty_ring_json(
    program_json: &str,
    anchor_id: &str,
    after: bool,
) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let new_id = insert_empty_relative(&mut prog, anchor_id, after)
        .ok_or_else(|| JsValue::from_str(&format!("Anchor '{}' not found", anchor_id)))?;
    serde_json::to_string(&RingEditResult {
        program: prog,
        place_id: new_id,
    })
    .map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn delete_ring_json(program_json: &str, place_id: &str) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    if !delete_stmt_by_id(&mut prog, place_id) {
        return Err(JsValue::from_str(&format!(
            "Target ring '{}' not found",
            place_id
        )));
    }
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn update_ring_code_json(
    program_json: &str,
    place_id: &str,
    code: &str,
) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let final_id = update_ring_from_code(&mut prog, place_id, code)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_json::to_string(&RingEditResult {
        program: prog,
        place_id: final_id,
    })
    .map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn update_statement_json(
    program_json: &str,
    place_id: &str,
    code: &str,
) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let classes: Vec<String> = prog.classes.iter().map(|c| c.name.clone()).collect();
    let new_stmt = parse_single_stmt(code.trim(), place_id, &classes)
        .map_err(|e| JsValue::from_str(&e))?;
    if !update_stmt_by_id(&mut prog, place_id, new_stmt) {
        return Err(JsValue::from_str(&format!(
            "Target place '{}' not found",
            place_id
        )));
    }
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn append_statement_json(
    program_json: &str,
    parent_id: &str,
    code: &str,
) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let classes: Vec<String> = prog.classes.iter().map(|c| c.name.clone()).collect();
    let new_id = format!("stmt:custom:{}", prog.links.len() + count_all_stmts(&prog) + 1);
    let stmt = parse_single_stmt(code.trim(), &new_id, &classes)
        .map_err(|e| JsValue::from_str(&e))?;

    let mut appended = false;
    for f in &mut prog.functions {
        if f.id == parent_id {
            insert_before_return(&mut f.body, stmt.clone());
            appended = true;
            break;
        }
        if append_to_block(&mut f.body, parent_id, &stmt) {
            appended = true;
            break;
        }
    }
    if !appended {
        for c in &mut prog.classes {
            for m in &mut c.methods {
                if m.id == parent_id {
                    insert_before_return(&mut m.body, stmt.clone());
                    appended = true;
                    break;
                }
                if append_to_block(&mut m.body, parent_id, &stmt) {
                    appended = true;
                    break;
                }
            }
        }
    }
    if !appended {
        // Default to main
        if let Some(main_fn) = prog.functions.iter_mut().find(|f| f.name == "main") {
            insert_before_return(&mut main_fn.body, stmt);
        }
    }
    prog.rebuild_links();
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn add_function_json(
    program_json: &str,
    name: &str,
    ret_type: &str,
) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(JsValue::from_str("Function name cannot be empty"));
    }
    let ty = match ret_type.trim() {
        "void" => TypeName::Void,
        "double" => TypeName::Double,
        "char" => TypeName::Char,
        _ => TypeName::Int,
    };
    let id = format!("fn:{}", clean_name);
    let default_body = if ty == TypeName::Void {
        vec![Stmt::ExprStmt {
            id: format!("stmt:{}:1", clean_name),
            expr: Expr::Call {
                name: "printf".into(),
                args: vec![Expr::StrLit {
                    value: format!("[{}] invoked\\n", clean_name),
                }],
            },
        }]
    } else {
        vec![Stmt::Return {
            id: format!("ret:{}:1", clean_name),
            expr: Some(Expr::IntLit { value: 0 }),
        }]
    };
    prog.functions.push(FuncDef {
        id,
        name: clean_name.to_string(),
        return_type: ty,
        params: Vec::new(),
        body: default_body,
    });
    prog.rebuild_links();
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn add_class_json(program_json: &str, name: &str) -> Result<String, JsValue> {
    let mut prog = parse_program_arg(program_json)?;
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(JsValue::from_str("Class name cannot be empty"));
    }
    prog.classes.push(ClassDef {
        id: format!("cls:{}", clean_name),
        name: clean_name.to_string(),
        fields: vec![FieldDef {
            id: format!("cls:{}:fld:power", clean_name),
            name: "power".into(),
            ty: TypeName::Int,
            default_init: Some(Expr::IntLit { value: 10 }),
        }],
        methods: vec![FuncDef {
            id: format!("cls:{}:fn:invoke", clean_name),
            name: "invoke".into(),
            return_type: TypeName::Void,
            params: Vec::new(),
            body: vec![Stmt::ExprStmt {
                id: format!("cls:{}:stmt:1", clean_name),
                expr: Expr::Call {
                    name: "printf".into(),
                    args: vec![
                        Expr::StrLit {
                            value: format!("{} power=%d\n", clean_name),
                        },
                        Expr::Var {
                            name: "power".into(),
                        },
                    ],
                },
            }],
        }],
    });
    prog.rebuild_links();
    serde_json::to_string(&prog).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn insert_before_return(body: &mut Vec<Stmt>, stmt: Stmt) {
    if matches!(body.last(), Some(Stmt::Return { .. })) {
        let idx = body.len() - 1;
        body.insert(idx, stmt);
    } else {
        body.push(stmt);
    }
}

fn append_to_block(list: &mut Vec<Stmt>, parent_id: &str, stmt: &Stmt) -> bool {
    for s in list.iter_mut() {
        if s.id() == parent_id {
            match s {
                Stmt::If { then_body, .. } => {
                    then_body.push(stmt.clone());
                    return true;
                }
                Stmt::While { body, .. } | Stmt::For { body, .. } => {
                    body.push(stmt.clone());
                    return true;
                }
                _ => return false,
            }
        }
        match s {
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if append_to_block(then_body, parent_id, stmt)
                    || append_to_block(else_body, parent_id, stmt)
                {
                    return true;
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                if append_to_block(body, parent_id, stmt) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn count_all_stmts(prog: &Program) -> usize {
    let mut n = 0;
    for f in &prog.functions {
        n += f.body.len();
    }
    for c in &prog.classes {
        for m in &c.methods {
            n += m.body.len();
        }
    }
    n
}
