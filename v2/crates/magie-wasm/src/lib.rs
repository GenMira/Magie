use magie_core::c_gen::{collect_all_types, generate_project_c};
use magie_core::check::check_project;
use magie_core::deploy::build_deployment_scene;
use magie_core::interp::interpret_project;
use magie_core::ir::GrimoireProject;
use magie_core::layout::build_class_scene;
use magie_core::parser::parse_stmt_line;
use magie_core::presets::builtin_project_presets;
use magie_core::rune::{encode_stmt, encode_word, GlyphToken};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct LinePreview {
    ok: bool,
    tokens: Vec<GlyphToken>,
    error: Option<String>,
}

fn parse_project(json: &str) -> Result<GrimoireProject, JsValue> {
    serde_json::from_str::<GrimoireProject>(json)
        .map_err(|e| JsValue::from_str(&format!("Invalid GrimoireProject JSON: {}", e)))
}

#[wasm_bindgen]
pub fn get_project_presets_json() -> String {
    serde_json::to_string(&builtin_project_presets()).unwrap_or_else(|_| "[]".into())
}

#[wasm_bindgen]
pub fn build_class_scene_json(project_json: &str, file_id: &str) -> Result<String, JsValue> {
    let proj = parse_project(project_json)?;
    let scene = build_class_scene(&proj, file_id);
    serde_json::to_string(&scene).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn build_deployment_scene_json(project_json: &str) -> Result<String, JsValue> {
    let proj = parse_project(project_json)?;
    let scene = build_deployment_scene(&proj);
    serde_json::to_string(&scene).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn generate_project_c_code(project_json: &str) -> Result<String, JsValue> {
    let proj = parse_project(project_json)?;
    Ok(generate_project_c(&proj))
}

#[wasm_bindgen]
pub fn check_project_json(project_json: &str) -> Result<String, JsValue> {
    let proj = parse_project(project_json)?;
    let diags = check_project(&proj);
    serde_json::to_string(&diags).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn interpret_project_json(project_json: &str, mana_limit: usize) -> Result<String, JsValue> {
    let proj = parse_project(project_json)?;
    let res = interpret_project(&proj, mana_limit);
    serde_json::to_string(&res).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn preview_line_tokens_json(project_json: &str, line: &str) -> String {
    let known_types = parse_project(project_json)
        .map(|p| collect_all_types(&p))
        .unwrap_or_default();
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return serde_json::to_string(&LinePreview {
            ok: true,
            tokens: Vec::new(),
            error: None,
        })
        .unwrap();
    }
    match parse_stmt_line(trimmed, &known_types) {
        Ok(stmt) => serde_json::to_string(&LinePreview {
            ok: true,
            tokens: encode_stmt(&stmt),
            error: None,
        })
        .unwrap(),
        Err(err) => serde_json::to_string(&LinePreview {
            ok: false,
            tokens: encode_word(trimmed),
            error: Some(err),
        })
        .unwrap(),
    }
}
