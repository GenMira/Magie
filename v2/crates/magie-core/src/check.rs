use crate::c_gen::collect_all_types;
use crate::ir::GrimoireProject;
use crate::parser::{parse_expr_text, parse_stmt_line};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub file_id: String,
    pub zone_id: String,
    pub severity: String,
    pub message: String,
}

/// Validates cross-file imports, inheritance parents, invariant expressions, and method syntax.
pub fn check_project(project: &GrimoireProject) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let known_types = collect_all_types(project);
    let class_names: HashSet<String> = project.files.iter().map(|f| f.class_name.clone()).collect();

    for cf in &project.files {
        // Check imports
        for imp in &cf.imports {
            if imp.target.trim().is_empty() {
                continue;
            }
            if !imp.is_stdlib {
                let short = imp.target.rsplit('.').next().unwrap_or(&imp.target);
                if !class_names.contains(short) {
                    diags.push(Diagnostic {
                        file_id: cf.id.clone(),
                        zone_id: imp.id.clone(),
                        severity: "error".into(),
                        message: format!("未解決の import `{}`（対象クラス平面が存在しません）", imp.target),
                    });
                }
            }
        }
        // Check extends parent
        if let Some(parent) = &cf.extends {
            if !class_names.contains(parent) {
                diags.push(Diagnostic {
                    file_id: cf.id.clone(),
                    zone_id: format!("{}:extends", cf.id),
                    severity: "error".into(),
                    message: format!("継承元クラス `{}` が見つかりません", parent),
                });
            }
        }
        // Check invariants
        for inv in &cf.invariants {
            if inv.expr.trim().is_empty() {
                continue;
            }
            if let Err(e) = parse_expr_text(&inv.expr, &known_types) {
                diags.push(Diagnostic {
                    file_id: cf.id.clone(),
                    zone_id: inv.id.clone(),
                    severity: "error".into(),
                    message: format!("不変条件の構文エラー: {}", e),
                });
            }
        }
        // Check constructor statements
        if let Some(ctor) = &cf.constructor {
            for (i, line) in ctor.body.iter().enumerate() {
                if let Err(e) = parse_stmt_line(line, &known_types) {
                    diags.push(Diagnostic {
                        file_id: cf.id.clone(),
                        zone_id: format!("{}:L{}", ctor.id, i + 1),
                        severity: "error".into(),
                        message: format!("コンストラクタ L{} 構文エラー: {}", i + 1, e),
                    });
                }
            }
        }
        // Check method statements
        for m in &cf.methods {
            for (i, line) in m.body.iter().enumerate() {
                if let Err(e) = parse_stmt_line(line, &known_types) {
                    diags.push(Diagnostic {
                        file_id: cf.id.clone(),
                        zone_id: format!("{}:L{}", m.id, i + 1),
                        severity: "error".into(),
                        message: format!("メソッド {} L{} 構文エラー: {}", m.name, i + 1, e),
                    });
                }
            }
        }
    }

    diags
}
