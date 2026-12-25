use magie_core::c_gen::{collect_all_types, generate_project_c};
use magie_core::check::check_project;
use magie_core::deploy::build_deployment_scene;
use magie_core::interp::interpret_project;
use magie_core::ir::{ClassFile, GrimoireProject};
use magie_core::layout::build_class_scene;
use magie_core::parser::{format_methods_buffer, parse_methods_buffer};
use magie_core::rune::{encode_word, try_encode_line_text, GlyphToken};
use magie_core::svg_render::{
    extract_svg_payload, render_class_scene_svg_with_payload,
    render_deployment_scene_svg_with_payload,
};
use serde::{Deserialize, Serialize};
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

#[derive(Deserialize)]
struct SourceInput {
    id: String,
    source: String,
}

#[wasm_bindgen]
pub fn load_project_from_sources_json(name: &str, files_json: &str) -> Result<String, JsValue> {
    let inputs: Vec<SourceInput> = serde_json::from_str(files_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid source files JSON: {e}")))?;
    let pairs: Vec<(String, String)> = inputs
        .into_iter()
        .map(|item| (item.id, item.source))
        .collect();
    let loaded = magie_core::source::load_project_from_sources(name, &pairs);
    serde_json::to_string(&loaded).map_err(|e| JsValue::from_str(&e.to_string()))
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
pub fn export_project_svg(project_json: &str, light: bool) -> Result<String, JsValue> {
    let project = parse_project(project_json)?;
    if project.files.is_empty() {
        return Err(JsValue::from_str("術式に描画できるクラスがありません"));
    }
    let scene = build_deployment_scene(&project);
    render_deployment_scene_svg_with_payload(&scene, &project, light, None)
        .map_err(|err| JsValue::from_str(&err))
}

#[wasm_bindgen]
pub fn export_class_svg(project_json: &str, file_id: &str, light: bool) -> Result<String, JsValue> {
    let project = parse_project(project_json)?;
    let file = find_file(&project, file_id)?;
    let scene = build_class_scene(&project, file_id);
    render_class_scene_svg_with_payload(&scene, file, light, None)
        .map_err(|err| JsValue::from_str(&err))
}

#[wasm_bindgen]
pub fn parse_magie_svg_json(svg_text: &str) -> Result<String, JsValue> {
    let payload = extract_svg_payload(svg_text).map_err(|err| JsValue::from_str(&err))?;
    serde_json::to_string(&payload).map_err(|err| JsValue::from_str(&err.to_string()))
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

fn find_file<'a>(project: &'a GrimoireProject, file_id: &str) -> Result<&'a ClassFile, JsValue> {
    project
        .files
        .iter()
        .find(|file| file.id == file_id)
        .ok_or_else(|| JsValue::from_str(&format!("Unknown file ID: {file_id}")))
}

#[wasm_bindgen]
pub fn parse_methods_buffer_json(
    project_json: &str,
    file_id: &str,
    source: &str,
) -> Result<String, JsValue> {
    let project = parse_project(project_json)?;
    let file = find_file(&project, file_id)?;
    let result = parse_methods_buffer(
        source,
        &file.class_name,
        file.kind,
        &collect_all_types(&project),
    );
    serde_json::to_string(&result).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn format_methods_buffer_json(project_json: &str, file_id: &str) -> Result<String, JsValue> {
    let project = parse_project(project_json)?;
    let file = find_file(&project, file_id)?;
    Ok(format_methods_buffer(file))
}

#[wasm_bindgen]
pub fn preview_line_tokens_json(project_json: &str, line: &str) -> String {
    let known_types = parse_project(project_json)
        .map(|p| collect_all_types(&p))
        .unwrap_or_default();
    let preview = match try_encode_line_text(line, &known_types) {
        Ok(tokens) => LinePreview {
            ok: true,
            tokens,
            error: None,
        },
        Err(error) => LinePreview {
            ok: false,
            tokens: encode_word(line.trim()),
            error: Some(error),
        },
    };
    serde_json::to_string(&preview).unwrap()
}
