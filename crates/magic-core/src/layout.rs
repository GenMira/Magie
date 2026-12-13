use crate::ir::{ClassDef, FuncDef, LinkKind, PlaceId, Program, Stmt};
use crate::rune::{
    encode_expr, encode_stmt_header, encode_word, format_expr_plain, format_stmt_plain, kw_token,
    op_token, GlyphToken,
};
use crate::scene::{
    BridgeStyle, DrawCmd, LinkStyle, MedallionKind, NodeHitbox, RingStyle, Scene,
};
use std::collections::HashMap;
use std::f64::consts::PI;

struct PlacedCircle {
    cx: f64,
    cy: f64,
    r: f64,
}

#[derive(Clone)]
struct LoopGateInfo {
    loop_id: PlaceId,
    is_for: bool,
    header_tokens: Vec<GlyphToken>,
    plain_header: String,
    init_id: Option<PlaceId>,
    end_row_idx: usize,
    depth: usize,
}

#[derive(Clone)]
struct RingRowPlan {
    place_id: PlaceId,
    alias_ids: Vec<PlaceId>,
    tokens: Vec<GlyphToken>,
    plain_code: String,
    role_badge: String,
    kind: MedallionKind,
    /// One or more variable cores placed directly onto this concentric ring.
    var_nodes: Vec<(PlaceId, String)>,
    /// Optional loop gate circle centered on a point of this ring's circumference.
    loop_gate: Option<LoopGateInfo>,
    /// Optional radial bridge coming DOWN from the immediately outer ring.
    incoming_bridge: Option<(BridgeStyle, String)>,
    is_empty: bool,
    #[allow(dead_code)]
    depth: usize,
}

fn is_simple_inline_stmt(stmt: &Stmt) -> bool {
    matches!(
        stmt,
        Stmt::VarDecl { .. }
            | Stmt::VarDeclGroup { .. }
            | Stmt::Assign { .. }
            | Stmt::ExprStmt { .. }
            | Stmt::Return { .. }
    )
}

fn combine_tokens_with_arrow(
    mut head: Vec<GlyphToken>,
    tail: Vec<GlyphToken>,
) -> Vec<GlyphToken> {
    head.push(GlyphToken {
        key: "sym.space".into(),
        kind: crate::rune::GlyphKind::Space,
        plain: " ".into(),
        uppercase: false,
    });
    head.push(op_token("op.assign", "=>"));
    head.push(GlyphToken {
        key: "sym.space".into(),
        kind: crate::rune::GlyphKind::Space,
        plain: " ".into(),
        uppercase: false,
    });
    head.extend(tail);
    head
}

fn flatten_stmts_to_rows(stmts: &[Stmt], depth: usize, out: &mut Vec<RingRowPlan>) {
    for stmt in stmts {
        match stmt {
            Stmt::Empty { id } => {
                out.push(RingRowPlan {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: Vec::new(),
                    plain_code: String::new(),
                    role_badge: "空円周".into(),
                    kind: MedallionKind::EmptySlot,
                    var_nodes: Vec::new(),
                    loop_gate: None,
                    incoming_bridge: None,
                    is_empty: true,
                    depth,
                });
            }
            Stmt::VarDecl { id, name, .. } => {
                out.push(RingRowPlan {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: "VAR".into(),
                    kind: MedallionKind::VariableCore,
                    var_nodes: vec![(id.clone(), name.clone())],
                    loop_gate: None,
                    incoming_bridge: None,
                    is_empty: false,
                    depth,
                });
            }
            Stmt::VarDeclGroup { id, vars, .. } => {
                let var_nodes: Vec<(PlaceId, String)> = vars
                    .iter()
                    .map(|v| (v.id.clone(), v.name.clone()))
                    .collect();
                let alias_ids: Vec<PlaceId> = vars.iter().map(|v| v.id.clone()).collect();
                out.push(RingRowPlan {
                    place_id: id.clone(),
                    alias_ids,
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: format!("VARS×{}", vars.len()),
                    kind: MedallionKind::VariableCore,
                    var_nodes,
                    loop_gate: None,
                    incoming_bridge: None,
                    is_empty: false,
                    depth,
                });
            }
            Stmt::Assign { id, .. }
            | Stmt::ExprStmt { id, .. }
            | Stmt::Return { id, .. }
            | Stmt::MultiStmt { id, .. } => {
                let badge = match stmt {
                    Stmt::Return { .. } => "RET",
                    Stmt::Assign { .. } => "SET",
                    Stmt::MultiStmt { .. } => "MULTI",
                    _ => "CALL",
                };
                out.push(RingRowPlan {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: badge.into(),
                    kind: MedallionKind::StatementNode,
                    var_nodes: Vec::new(),
                    loop_gate: None,
                    incoming_bridge: None,
                    is_empty: false,
                    depth,
                });
            }
            Stmt::If { .. } => {
                flatten_if_chain(stmt, depth, false, out);
            }
            Stmt::For {
                id,
                init,
                body,
                ..
            } => {
                let header_tokens = encode_stmt_header(stmt);
                let plain_header = format_stmt_plain(stmt);
                let init_id = init.as_ref().map(|s| s.id().to_string());
                let start_idx = out.len();

                if body.is_empty() {
                    out.push(RingRowPlan {
                        place_id: id.clone(),
                        alias_ids: init_id.clone().into_iter().collect(),
                        tokens: Vec::new(),
                        plain_code: plain_header.clone(),
                        role_badge: "FOR".into(),
                        kind: MedallionKind::ControlFor,
                        var_nodes: Vec::new(),
                        loop_gate: Some(LoopGateInfo {
                            loop_id: id.clone(),
                            is_for: true,
                            header_tokens,
                            plain_header,
                            init_id,
                            end_row_idx: start_idx,
                            depth,
                        }),
                        incoming_bridge: None,
                        is_empty: false,
                        depth,
                    });
                } else {
                    let mut body_rows = Vec::new();
                    flatten_stmts_to_rows(body, depth + 1, &mut body_rows);
                    if body_rows.first().is_some_and(|r| r.loop_gate.is_none()) {
                        let end_idx = start_idx + body_rows.len() - 1;
                        body_rows[0].loop_gate = Some(LoopGateInfo {
                            loop_id: id.clone(),
                            is_for: true,
                            header_tokens,
                            plain_header,
                            init_id,
                            end_row_idx: end_idx,
                            depth,
                        });
                        out.extend(body_rows);
                    } else {
                        let end_idx = start_idx + body_rows.len();
                        out.push(RingRowPlan {
                            place_id: id.clone(),
                            alias_ids: init_id.clone().into_iter().collect(),
                            tokens: Vec::new(),
                            plain_code: plain_header.clone(),
                            role_badge: "FOR".into(),
                            kind: MedallionKind::ControlFor,
                            var_nodes: Vec::new(),
                            loop_gate: Some(LoopGateInfo {
                                loop_id: id.clone(),
                                is_for: true,
                                header_tokens,
                                plain_header,
                                init_id,
                                end_row_idx: end_idx,
                                depth,
                            }),
                            incoming_bridge: None,
                            is_empty: false,
                            depth,
                        });
                        out.extend(body_rows);
                    }
                }
            }
            Stmt::While { id, body, .. } => {
                let header_tokens = encode_stmt_header(stmt);
                let plain_header = format_stmt_plain(stmt);
                let start_idx = out.len();

                if body.is_empty() {
                    out.push(RingRowPlan {
                        place_id: id.clone(),
                        alias_ids: Vec::new(),
                        tokens: Vec::new(),
                        plain_code: plain_header.clone(),
                        role_badge: "WHILE".into(),
                        kind: MedallionKind::ControlWhile,
                        var_nodes: Vec::new(),
                        loop_gate: Some(LoopGateInfo {
                            loop_id: id.clone(),
                            is_for: false,
                            header_tokens,
                            plain_header,
                            init_id: None,
                            end_row_idx: start_idx,
                            depth,
                        }),
                        incoming_bridge: None,
                        is_empty: false,
                        depth,
                    });
                } else {
                    let mut body_rows = Vec::new();
                    flatten_stmts_to_rows(body, depth + 1, &mut body_rows);
                    if body_rows.first().is_some_and(|r| r.loop_gate.is_none()) {
                        let end_idx = start_idx + body_rows.len() - 1;
                        body_rows[0].loop_gate = Some(LoopGateInfo {
                            loop_id: id.clone(),
                            is_for: false,
                            header_tokens,
                            plain_header,
                            init_id: None,
                            end_row_idx: end_idx,
                            depth,
                        });
                        out.extend(body_rows);
                    } else {
                        let end_idx = start_idx + body_rows.len();
                        out.push(RingRowPlan {
                            place_id: id.clone(),
                            alias_ids: Vec::new(),
                            tokens: Vec::new(),
                            plain_code: plain_header.clone(),
                            role_badge: "WHILE".into(),
                            kind: MedallionKind::ControlWhile,
                            var_nodes: Vec::new(),
                            loop_gate: Some(LoopGateInfo {
                                loop_id: id.clone(),
                                is_for: false,
                                header_tokens,
                                plain_header,
                                init_id: None,
                                end_row_idx: end_idx,
                                depth,
                            }),
                            incoming_bridge: None,
                            is_empty: false,
                            depth,
                        });
                        out.extend(body_rows);
                    }
                }
            }
        }
    }
}

fn flatten_if_chain(stmt: &Stmt, depth: usize, is_else_if: bool, out: &mut Vec<RingRowPlan>) {
    let Stmt::If {
        id,
        cond,
        then_body,
        else_body,
    } = stmt
    else {
        return;
    };

    let incoming = if is_else_if {
        Some((BridgeStyle::FalseJump, "else if".to_string()))
    } else {
        None
    };

    let badge = if is_else_if { "ELSE IF" } else { "IF" };
    let mut cond_tokens = vec![kw_token("kw.if", if is_else_if { "else if" } else { "if" })];
    cond_tokens.push(GlyphToken {
        key: "sym.space".into(),
        kind: crate::rune::GlyphKind::Space,
        plain: " ".into(),
        uppercase: false,
    });
    cond_tokens.extend(encode_expr(cond));

    if then_body.len() == 1 && is_simple_inline_stmt(&then_body[0]) {
        let action = &then_body[0];
        let combined_tokens = combine_tokens_with_arrow(cond_tokens, encode_stmt_header(action));
        let plain = format!(
            "{}if ({}) {}",
            if is_else_if { "else " } else { "" },
            format_expr_plain(cond),
            format_stmt_plain(action)
        );
        out.push(RingRowPlan {
            place_id: id.clone(),
            alias_ids: vec![action.id().to_string()],
            tokens: combined_tokens,
            plain_code: plain,
            role_badge: badge.into(),
            kind: MedallionKind::ControlIf,
            var_nodes: Vec::new(),
            loop_gate: None,
            incoming_bridge: incoming,
            is_empty: false,
            depth,
        });
    } else {
        let plain = format!(
            "{}if ({})",
            if is_else_if { "else " } else { "" },
            format_expr_plain(cond)
        );
        out.push(RingRowPlan {
            place_id: id.clone(),
            alias_ids: Vec::new(),
            tokens: cond_tokens,
            plain_code: plain,
            role_badge: badge.into(),
            kind: MedallionKind::ControlIf,
            var_nodes: Vec::new(),
            loop_gate: None,
            incoming_bridge: incoming,
            is_empty: false,
            depth,
        });
        let child_start = out.len();
        flatten_stmts_to_rows(then_body, depth + 1, out);
        if out.len() > child_start && out[child_start].incoming_bridge.is_none() {
            out[child_start].incoming_bridge = Some((BridgeStyle::TrueNest, "then".into()));
        }
    }

    if !else_body.is_empty() {
        if else_body.len() == 1 && matches!(else_body[0], Stmt::If { .. }) {
            flatten_if_chain(&else_body[0], depth, true, out);
        } else if else_body.len() == 1 && is_simple_inline_stmt(&else_body[0]) {
            let action = &else_body[0];
            let mut else_tokens = vec![kw_token("kw.if", "else")];
            else_tokens = combine_tokens_with_arrow(else_tokens, encode_stmt_header(action));
            out.push(RingRowPlan {
                place_id: action.id().to_string(),
                alias_ids: Vec::new(),
                tokens: else_tokens,
                plain_code: format!("else {}", format_stmt_plain(action)),
                role_badge: "ELSE".into(),
                kind: MedallionKind::ControlIf,
                var_nodes: Vec::new(),
                loop_gate: None,
                incoming_bridge: Some((BridgeStyle::FalseJump, "else".into())),
                is_empty: false,
                depth,
            });
        } else {
            let else_start = out.len();
            flatten_stmts_to_rows(else_body, depth + 1, out);
            if out.len() > else_start {
                out[else_start].incoming_bridge = Some((BridgeStyle::FalseJump, "else".into()));
                if out[else_start].role_badge != "ELSE IF" {
                    out[else_start].role_badge = format!("ELSE · {}", out[else_start].role_badge);
                }
            }
        }
    }
}

fn compute_satellite_radius(func: &FuncDef, base_radius: f64) -> (Vec<RingRowPlan>, f64) {
    let mut rows = Vec::new();
    flatten_stmts_to_rows(&func.body, 0, &mut rows);
    let n = rows.len().max(1);
    let step = if n <= 3 { 20.0 } else { 16.0 };
    let radius = (base_radius + ((n.saturating_sub(2)) as f64) * step * 0.75).min(155.0);
    (rows, radius)
}

/// Computes the multi-layered concentric astrolabe magic circle layout:
/// - `main` grows concentrically (1 line = 1 concentric ring, multi-variable decls share 1 ring).
/// - `#include` directives and program notes are inscribed directly along the outermost perimeter ring.
/// - Independent satellite function & OOP class circles are mounted externally TANGENT to the `#include` rim!
pub fn build_scene(program: &Program) -> Scene {
    let main_fn = program.functions.iter().find(|f| f.name == "main");
    let mut main_rows = Vec::new();
    if let Some(mf) = main_fn {
        flatten_stmts_to_rows(&mf.body, 0, &mut main_rows);
    }

    let core_r = 52.0;
    let n_rows = main_rows.len().max(1);
    let row_step = if n_rows <= 5 {
        50.0
    } else if n_rows <= 9 {
        44.0
    } else {
        38.0
    };
    let innermost_r = core_r + 50.0;
    let outermost_row_r = innermost_r + ((n_rows - 1) as f64) * row_step;

    // Outermost `#include` perimeter band sits right outside the outermost code row
    let include_inner_r = (outermost_row_r + 36.0).max(246.0);
    let include_mid_r = include_inner_r + 18.0;
    let outer_r = include_inner_r + 36.0;
    let outer_rim_r = outer_r + 12.0;

    let has_satellites =
        !program.classes.is_empty() || program.functions.iter().any(|f| f.name != "main");
    let extra_margin = if has_satellites { 300.0 } else { 150.0 };
    let canvas_dim = ((outer_rim_r + extra_margin) * 2.0).max(1220.0);
    let cx = canvas_dim / 2.0;
    let cy = canvas_dim / 2.0;

    let mut cmds: Vec<DrawCmd> = Vec::new();
    let mut hitboxes: Vec<NodeHitbox> = Vec::new();
    let mut coords: HashMap<PlaceId, PlacedCircle> = HashMap::new();

    // 1. Outermost `#include` perimeter ring system
    cmds.push(DrawCmd::Ring {
        id: "frame:outer_hatched".into(),
        owner_id: "program:includes".into(),
        cx,
        cy,
        r: outer_rim_r,
        stroke_width: 1.0,
        style: RingStyle::HatchedScale,
        opacity: 0.75,
        clickable: false,
        line_number: None,
    });
    cmds.push(DrawCmd::Ring {
        id: "frame:include_outer".into(),
        owner_id: "program:includes".into(),
        cx,
        cy,
        r: outer_r,
        stroke_width: 1.5,
        style: RingStyle::Double,
        opacity: 0.94,
        clickable: false,
        line_number: None,
    });
    cmds.push(DrawCmd::Ring {
        id: "frame:include_inner".into(),
        owner_id: "program:includes".into(),
        cx,
        cy,
        r: include_inner_r,
        stroke_width: 1.15,
        style: RingStyle::Solid,
        opacity: 0.86,
        clickable: false,
        line_number: None,
    });
    cmds.push(DrawCmd::Ring {
        id: "frame:core_scale".into(),
        owner_id: "program".into(),
        cx,
        cy,
        r: core_r + 22.0,
        stroke_width: 0.85,
        style: RingStyle::HatchedScale,
        opacity: 0.58,
        clickable: false,
        line_number: None,
    });

    // Top and bottom ornamental crests
    cmds.push(DrawCmd::Glyph {
        id: "ornament:crest_top".into(),
        owner_id: "program".into(),
        key: "ornament.crest_top".into(),
        x: cx,
        y: cy - outer_rim_r - 52.0,
        size: 360.0,
        angle: 0.0,
        plain_label: program.name.clone(),
    });
    cmds.push(DrawCmd::Glyph {
        id: "ornament:crest_bottom".into(),
        owner_id: "program".into(),
        key: "ornament.crest_bottom".into(),
        x: cx,
        y: cy + outer_rim_r + 52.0,
        size: 360.0,
        angle: 0.0,
        plain_label: String::new(),
    });

    // Inscribe `#include` directives directly around the outermost perimeter ring!
    let include_text = if program.includes.is_empty() {
        format!("{} :: ASTRAL CIRCLE", program.name)
    } else {
        program
            .includes
            .iter()
            .map(|inc| format!("#include {}", inc))
            .collect::<Vec<_>>()
            .join("  ::  ")
    };
    cmds.push(DrawCmd::ArcBand {
        id: "frame:include_belt_top".into(),
        owner_id: "program:includes".into(),
        cx,
        cy,
        r: include_mid_r,
        start_angle: -PI * 0.86,
        end_angle: -PI * 0.14,
        tokens: encode_word(&include_text),
        plain_text: include_text,
    });

    // Optional program title & notes inscribed cleanly along the lower half of the outermost perimeter ring
    let lower_rim_text = if program.notes.is_empty() {
        format!("{} :: {} LAYERS", program.name, main_rows.len())
    } else {
        format!("{} :: {}", program.name, program.notes.join(" / "))
    };
    cmds.push(DrawCmd::ArcBand {
        id: "frame:include_belt_bottom".into(),
        owner_id: "program:notes".into(),
        cx,
        cy,
        r: include_mid_r,
        start_angle: PI * 0.14,
        end_angle: PI * 0.86,
        tokens: encode_word(&lower_rim_text),
        plain_text: lower_rim_text,
    });

    // 2. Layout Main Function as a multi-layered concentric ring system
    if let Some(mf) = main_fn {
        let offset = program.placements.get(&mf.id);
        let mcx = cx + offset.map(|o| o.dx).unwrap_or(0.0);
        let mcy = cy + offset.map(|o| o.dy).unwrap_or(0.0);
        layout_layered_main(
            mf,
            &main_rows,
            mcx,
            mcy,
            core_r,
            innermost_r,
            row_step,
            &mut cmds,
            &mut hitboxes,
            &mut coords,
        );
    }

    // 3. Satellite OOP Classes & Free Functions mounted TANGENT to the outside of the `#include` rim!
    // Chosen angles avoid the 12 o'clock and 6 o'clock decorative crests.
    let satellite_angles: [f64; 8] = [
        -0.52, // upper-right (~2:00)
        0.52,  // lower-right (~4:00)
        2.62,  // lower-left (~8:00)
        -2.62, // upper-left (~10:00)
        0.0,   // right (3:00)
        PI,    // left (9:00)
        -0.98, // upper-right-high
        2.16,  // lower-left-low
    ];
    let mut sat_idx = 0usize;

    for cls in &program.classes {
        let base_angle = satellite_angles[sat_idx % satellite_angles.len()];
        sat_idx += 1;
        let cls_r = 114.0;
        let cls_outer_r = cls_r + 10.0;
        // Externally tangent to `outer_rim_r`!
        let tangent_dist = outer_rim_r + cls_outer_r;
        let offset = program.placements.get(&cls.id);
        let ccx = cx + tangent_dist * base_angle.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let ccy = cy + tangent_dist * base_angle.sin() + offset.map(|o| o.dy).unwrap_or(0.0);

        // Tangent seal ring marking exact point of contact on the `#include` rim
        if offset.is_none() {
            let tx = cx + outer_rim_r * base_angle.cos();
            let ty = cy + outer_rim_r * base_angle.sin();
            cmds.push(DrawCmd::Ring {
                id: format!("tangent_seal:{}", cls.id),
                owner_id: cls.id.clone(),
                cx: tx,
                cy: ty,
                r: 7.0,
                stroke_width: 1.2,
                style: RingStyle::Double,
                opacity: 0.92,
                clickable: false,
                line_number: None,
            });
        }

        layout_class_circle(cls, ccx, ccy, cls_r, program, &mut cmds, &mut hitboxes, &mut coords);
    }

    for func in program.functions.iter().filter(|f| f.name != "main") {
        let base_angle = satellite_angles[sat_idx % satellite_angles.len()];
        sat_idx += 1;
        let (rows, sat_r) = compute_satellite_radius(func, 108.0);
        // Externally tangent to `outer_rim_r`!
        let tangent_dist = outer_rim_r + sat_r;
        let offset = program.placements.get(&func.id);
        let fcx = cx + tangent_dist * base_angle.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let fcy = cy + tangent_dist * base_angle.sin() + offset.map(|o| o.dy).unwrap_or(0.0);

        // Tangent seal ring marking exact contact point with `main`'s outer rim
        if offset.is_none() {
            let tx = cx + outer_rim_r * base_angle.cos();
            let ty = cy + outer_rim_r * base_angle.sin();
            cmds.push(DrawCmd::Ring {
                id: format!("tangent_seal:{}", func.id),
                owner_id: func.id.clone(),
                cx: tx,
                cy: ty,
                r: 7.0,
                stroke_width: 1.2,
                style: RingStyle::Double,
                opacity: 0.92,
                clickable: false,
                line_number: None,
            });
        }

        layout_satellite_function(
            func,
            &rows,
            fcx,
            fcy,
            sat_r,
            MedallionKind::SatelliteFunction,
            &mut cmds,
            &mut hitboxes,
            &mut coords,
        );
    }

    // 4. Emit Bigraph Link Graph edges (V-tangent rays & double beams)
    let mut link_cmds: Vec<DrawCmd> = Vec::new();
    for edge in &program.links {
        if let (Some(a), Some(b)) = (coords.get(&edge.from), coords.get(&edge.to)) {
            let style = match edge.kind {
                LinkKind::Call | LinkKind::MethodCall => LinkStyle::TangentV,
                LinkKind::TypeRef => LinkStyle::HatchedStrut,
                LinkKind::DataRef | LinkKind::DataWrite => LinkStyle::DoubleBeam,
            };
            link_cmds.push(DrawCmd::LineLink {
                id: edge.id.clone(),
                from_id: edge.from.clone(),
                to_id: edge.to.clone(),
                x1: a.cx,
                y1: a.cy,
                x2: b.cx,
                y2: b.cy,
                r_from: a.r,
                r_to: b.r,
                style,
                kind: edge.kind,
                label: edge.label.clone(),
            });
        }
    }

    let mut rings = Vec::new();
    let mut bridges = Vec::new();
    let mut foreground = Vec::new();
    for c in cmds {
        match c {
            DrawCmd::Ring { .. } => rings.push(c),
            DrawCmd::RadialBridge { .. } => bridges.push(c),
            other => foreground.push(other),
        }
    }
    let mut ordered =
        Vec::with_capacity(rings.len() + link_cmds.len() + bridges.len() + foreground.len());
    ordered.extend(rings);
    ordered.extend(link_cmds);
    ordered.extend(bridges);
    ordered.extend(foreground);

    Scene {
        width: canvas_dim,
        height: canvas_dim,
        center_x: cx,
        center_y: cy,
        commands: ordered,
        hitboxes,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_layered_main(
    func: &FuncDef,
    rows: &[RingRowPlan],
    cx: f64,
    cy: f64,
    core_r: f64,
    innermost_r: f64,
    row_step: f64,
    cmds: &mut Vec<DrawCmd>,
    hitboxes: &mut Vec<NodeHitbox>,
    coords: &mut HashMap<PlaceId, PlacedCircle>,
) {
    coords.insert(func.id.clone(), PlacedCircle { cx, cy, r: core_r });

    cmds.push(DrawCmd::Medallion {
        id: format!("{}:core", func.id),
        owner_id: func.id.clone(),
        cx,
        cy,
        r: core_r,
        kind: MedallionKind::MainFunction,
        title_tokens: encode_word(&func.name),
        plain_title: func.name.clone(),
        plain_code: "int main()".into(),
    });
    hitboxes.push(NodeHitbox {
        place_id: func.id.clone(),
        kind: MedallionKind::MainFunction,
        cx,
        cy,
        r: core_r,
        ring_cx: None,
        ring_cy: None,
        ring_r: None,
        line_index: 0,
        parent_fn_id: func.id.clone(),
        is_empty: false,
        role_badge: "MAIN".into(),
        label: "main".into(),
        plain_code: "int main()".into(),
        draggable: true,
    });

    let n = rows.len();
    let row_radius = |idx: usize| innermost_r + ((n - 1 - idx) as f64) * row_step;

    let row_angles: [f64; 10] = [
        -2.25, -0.85, 2.55, 0.52, -1.55, 1.42, 3.05, -0.12, 2.05, -2.78,
    ];

    let mut last_jump_angle = -0.35_f64;

    for (idx, row) in rows.iter().enumerate() {
        let r = row_radius(idx);
        let anchor_angle = row_angles[idx % row_angles.len()];

        // 1. Concentric circumference ring (clickable like a text editor row!)
        cmds.push(DrawCmd::Ring {
            id: format!("row_ring:{}:{}", row.place_id, idx),
            owner_id: row.place_id.clone(),
            cx,
            cy,
            r,
            stroke_width: if row.is_empty { 1.1 } else { 1.25 },
            style: if row.is_empty {
                RingStyle::EmptyRow
            } else {
                RingStyle::CodeRow
            },
            opacity: if row.is_empty { 0.55 } else { 0.85 },
            clickable: true,
            line_number: Some(idx + 1),
        });

        // 2. Incoming radial Jump bridge from outer row
        if let Some((bridge_style, ref bridge_label)) = row.incoming_bridge {
            if idx > 0 {
                let r_outer = row_radius(idx - 1);
                if matches!(bridge_style, BridgeStyle::TrueNest) {
                    last_jump_angle = anchor_angle;
                }
                cmds.push(DrawCmd::RadialBridge {
                    id: format!("bridge:{}:{}", row.place_id, idx),
                    owner_id: row.place_id.clone(),
                    cx,
                    cy,
                    r_outer,
                    r_inner: r,
                    angle: last_jump_angle,
                    style: bridge_style,
                    label: bridge_label.clone(),
                });
            }
        } else if row.kind == MedallionKind::ControlIf {
            last_jump_angle = anchor_angle + 0.55;
        }

        // 3. Embedded Loop Gate circle centered right ON this ring's circumference
        let mut arc_start = anchor_angle + 0.28;
        let mut arc_end = anchor_angle + 2.0 * PI - 0.28;

        if let Some(ref gate) = row.loop_gate {
            let gate_angle = -2.35 + (gate.depth as f64) * 0.65;
            let gate_r = (36.0 + (gate.plain_header.len() as f64) * 0.55).clamp(38.0, 52.0);
            let gx = cx + r * gate_angle.cos();
            let gy = cy + r * gate_angle.sin();

            coords.insert(
                gate.loop_id.clone(),
                PlacedCircle {
                    cx: gx,
                    cy: gy,
                    r: gate_r,
                },
            );
            if let Some(ref iid) = gate.init_id {
                coords.insert(
                    iid.clone(),
                    PlacedCircle {
                        cx: gx,
                        cy: gy,
                        r: gate_r * 0.5,
                    },
                );
            }

            let gate_kind = if gate.is_for {
                MedallionKind::ControlFor
            } else {
                MedallionKind::ControlWhile
            };
            cmds.push(DrawCmd::Medallion {
                id: format!("gate:{}:med", gate.loop_id),
                owner_id: gate.loop_id.clone(),
                cx: gx,
                cy: gy,
                r: gate_r,
                kind: gate_kind,
                title_tokens: vec![kw_token(
                    if gate.is_for { "kw.for" } else { "kw.while" },
                    if gate.is_for { "for" } else { "while" },
                )],
                plain_title: if gate.is_for { "for" } else { "while" }.into(),
                plain_code: gate.plain_header.clone(),
            });
            cmds.push(DrawCmd::ArcBand {
                id: format!("gate:{}:cond", gate.loop_id),
                owner_id: gate.loop_id.clone(),
                cx: gx,
                cy: gy,
                r: gate_r - 9.0,
                start_angle: -PI * 0.88,
                end_angle: PI * 0.88,
                tokens: gate.header_tokens.clone(),
                plain_text: gate.plain_header.clone(),
            });
            cmds.push(DrawCmd::Glyph {
                id: format!("gate:{}:sigil", gate.loop_id),
                owner_id: gate.loop_id.clone(),
                key: if gate.is_for { "kw.for" } else { "kw.while" }.into(),
                x: gx,
                y: gy,
                size: 22.0,
                angle: 0.0,
                plain_label: if gate.is_for { "for" } else { "while" }.into(),
            });
            hitboxes.push(NodeHitbox {
                place_id: gate.loop_id.clone(),
                kind: gate_kind,
                cx: gx,
                cy: gy,
                r: gate_r,
                ring_cx: None,
                ring_cy: None,
                ring_r: None,
                line_index: idx + 1,
                parent_fn_id: func.id.clone(),
                is_empty: false,
                role_badge: if gate.is_for { "FOR GATE" } else { "WHILE GATE" }.into(),
                label: if gate.is_for { "for" } else { "while" }.into(),
                plain_code: gate.plain_header.clone(),
                draggable: false,
            });

            if gate.end_row_idx > idx && gate.end_row_idx < rows.len() {
                let r_end = row_radius(gate.end_row_idx);
                cmds.push(DrawCmd::RadialBridge {
                    id: format!("loop_ret:{}:{}", gate.loop_id, idx),
                    owner_id: gate.loop_id.clone(),
                    cx,
                    cy,
                    r_outer: r,
                    r_inner: r_end,
                    angle: gate_angle - 0.36,
                    style: BridgeStyle::LoopReturn,
                    label: "loop".into(),
                });
            }

            let clearance = (gate_r + 16.0) / r.max(40.0);
            arc_start = gate_angle + clearance;
            arc_end = gate_angle + 2.0 * PI - clearance;
        }

        // 4. Multi-variable cores (e.g., `int a = 1, b = 2, c = 3`) OR single statement node on this ring
        let node_angle = if row.loop_gate.is_some() {
            (arc_start + arc_end) * 0.5
        } else {
            anchor_angle
        };
        let nx = cx + r * node_angle.cos();
        let ny = cy + r * node_angle.sin();
        let node_r = if !row.var_nodes.is_empty() {
            18.0
        } else if row.is_empty {
            10.0
        } else {
            13.0
        };

        if row.var_nodes.len() > 1 {
            // Distribute all variable cores from a single multi-decl ring neatly across an upper sector!
            let vc = row.var_nodes.len();
            let cluster_span = (0.34 * (vc as f64 - 1.0)).min(1.45);
            let cluster_start = anchor_angle - cluster_span * 0.5;
            for (vi, (vid, vname)) in row.var_nodes.iter().enumerate() {
                let va = cluster_start + (vi as f64 / (vc - 1) as f64) * cluster_span;
                let vx = cx + r * va.cos();
                let vy = cy + r * va.sin();
                coords.insert(
                    vid.clone(),
                    PlacedCircle {
                        cx: vx,
                        cy: vy,
                        r: node_r,
                    },
                );
                cmds.push(DrawCmd::Medallion {
                    id: format!("row_var:{}:{}", vid, vi),
                    owner_id: row.place_id.clone(),
                    cx: vx,
                    cy: vy,
                    r: node_r,
                    kind: MedallionKind::VariableCore,
                    title_tokens: encode_word(vname),
                    plain_title: vname.clone(),
                    plain_code: row.plain_code.clone(),
                });
            }
            coords.insert(
                row.place_id.clone(),
                PlacedCircle {
                    cx: nx,
                    cy: ny,
                    r: node_r,
                },
            );
            arc_start = anchor_angle + cluster_span * 0.5 + (node_r + 14.0) / r.max(40.0);
            arc_end = anchor_angle - cluster_span * 0.5 + 2.0 * PI - (node_r + 14.0) / r.max(40.0);
        } else {
            if row.place_id != row.loop_gate.as_ref().map(|g| g.loop_id.as_str()).unwrap_or("") {
                coords.insert(
                    row.place_id.clone(),
                    PlacedCircle {
                        cx: nx,
                        cy: ny,
                        r: node_r,
                    },
                );
            }
            for alias in &row.alias_ids {
                coords.insert(
                    alias.clone(),
                    PlacedCircle {
                        cx: nx,
                        cy: ny,
                        r: node_r,
                    },
                );
            }
            if row.loop_gate.as_ref().map(|g| g.loop_id.as_str()) != Some(row.place_id.as_str()) {
                let short_title = if let Some((_, ref vname)) = row.var_nodes.first() {
                    vname.clone()
                } else if row.is_empty {
                    "+".into()
                } else {
                    format!("{}", idx + 1)
                };
                cmds.push(DrawCmd::Medallion {
                    id: format!("row_node:{}:{}", row.place_id, idx),
                    owner_id: row.place_id.clone(),
                    cx: nx,
                    cy: ny,
                    r: node_r,
                    kind: row.kind,
                    title_tokens: encode_word(&short_title),
                    plain_title: short_title,
                    plain_code: if row.is_empty {
                        "(空白の円周 — 右パネルで術式を入力)".into()
                    } else {
                        row.plain_code.clone()
                    },
                });
            }
            if row.loop_gate.is_none() {
                arc_start = node_angle + (node_r + 12.0) / r.max(40.0);
                arc_end = node_angle + 2.0 * PI - (node_r + 12.0) / r.max(40.0);
            }
        }

        // 5. Inscribe statement runes + oversized operator symbols along this ring
        if !row.tokens.is_empty() {
            cmds.push(DrawCmd::ArcBand {
                id: format!("row_arc:{}:{}", row.place_id, idx),
                owner_id: row.place_id.clone(),
                cx,
                cy,
                r,
                start_angle: arc_start,
                end_angle: arc_end,
                tokens: row.tokens.clone(),
                plain_text: row.plain_code.clone(),
            });
        }

        // 6. Full-circumference clickable hitbox
        hitboxes.push(NodeHitbox {
            place_id: row.place_id.clone(),
            kind: row.kind,
            cx: nx,
            cy: ny,
            r: node_r,
            ring_cx: Some(cx),
            ring_cy: Some(cy),
            ring_r: Some(r),
            line_index: idx + 1,
            parent_fn_id: func.id.clone(),
            is_empty: row.is_empty,
            role_badge: row.role_badge.clone(),
            label: if row.is_empty {
                format!("L{} (空白)", idx + 1)
            } else {
                format!("L{} {}", idx + 1, row.role_badge)
            },
            plain_code: row.plain_code.clone(),
            draggable: false,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_class_circle(
    cls: &ClassDef,
    cx: f64,
    cy: f64,
    r: f64,
    program: &Program,
    cmds: &mut Vec<DrawCmd>,
    hitboxes: &mut Vec<NodeHitbox>,
    coords: &mut HashMap<PlaceId, PlacedCircle>,
) {
    coords.insert(cls.id.clone(), PlacedCircle { cx, cy, r });

    cmds.push(DrawCmd::Ring {
        id: format!("{}:outer_scale", cls.id),
        owner_id: cls.id.clone(),
        cx,
        cy,
        r: r + 10.0,
        stroke_width: 1.0,
        style: RingStyle::HatchedScale,
        opacity: 0.78,
        clickable: false,
        line_number: None,
    });
    cmds.push(DrawCmd::Medallion {
        id: format!("{}:medallion", cls.id),
        owner_id: cls.id.clone(),
        cx,
        cy,
        r,
        kind: MedallionKind::ClassCircle,
        title_tokens: encode_word(&cls.name),
        plain_title: format!("class {}", cls.name),
        plain_code: format!(
            "class {} ({} fields, {} methods)",
            cls.name,
            cls.fields.len(),
            cls.methods.len()
        ),
    });
    hitboxes.push(NodeHitbox {
        place_id: cls.id.clone(),
        kind: MedallionKind::ClassCircle,
        cx,
        cy,
        r,
        ring_cx: None,
        ring_cy: None,
        ring_r: None,
        line_index: 0,
        parent_fn_id: cls.id.clone(),
        is_empty: false,
        role_badge: "CLASS".into(),
        label: format!("class {}", cls.name),
        plain_code: format!("class {}", cls.name),
        draggable: true,
    });

    cmds.push(DrawCmd::ArcBand {
        id: format!("{}:title_arc", cls.id),
        owner_id: cls.id.clone(),
        cx,
        cy,
        r: r - 16.0,
        start_angle: -PI * 0.82,
        end_angle: -PI * 0.18,
        tokens: encode_word(&format!("CLASS {}", cls.name)),
        plain_text: format!("class {}", cls.name),
    });

    let f_count = cls.fields.len().max(1);
    for (i, fld) in cls.fields.iter().enumerate() {
        let a = PI * 0.25 + (i as f64 / f_count as f64) * PI * 0.85;
        let fr = 46.0;
        let fx = cx + fr * a.cos();
        let fy = cy + fr * a.sin();
        let node_r = 17.0;
        coords.insert(
            fld.id.clone(),
            PlacedCircle {
                cx: fx,
                cy: fy,
                r: node_r,
            },
        );
        let code = fld.ty.format_decl(&fld.name);
        cmds.push(DrawCmd::Medallion {
            id: format!("{}:med", fld.id),
            owner_id: fld.id.clone(),
            cx: fx,
            cy: fy,
            r: node_r,
            kind: MedallionKind::FieldCore,
            title_tokens: encode_word(&fld.name),
            plain_title: fld.name.clone(),
            plain_code: code.clone(),
        });
        hitboxes.push(NodeHitbox {
            place_id: fld.id.clone(),
            kind: MedallionKind::FieldCore,
            cx: fx,
            cy: fy,
            r: node_r,
            ring_cx: None,
            ring_cy: None,
            ring_r: None,
            line_index: 0,
            parent_fn_id: cls.id.clone(),
            is_empty: false,
            role_badge: "FIELD".into(),
            label: fld.name.clone(),
            plain_code: code,
            draggable: false,
        });
    }

    // Mount method satellites externally tangent to the ClassCircle rim!
    let m_count = cls.methods.len().max(1);
    for (i, method) in cls.methods.iter().enumerate() {
        let ma = -PI * 0.55 + (i as f64 / m_count as f64) * PI * 1.15;
        let (m_rows, mr) = compute_satellite_radius(method, 62.0);
        let tangent_dist = (r + 10.0) + mr;
        let offset = program.placements.get(&method.id);
        let mx = cx + tangent_dist * ma.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let my = cy + tangent_dist * ma.sin() + offset.map(|o| o.dy).unwrap_or(0.0);
        layout_satellite_function(
            method,
            &m_rows,
            mx,
            my,
            mr,
            MedallionKind::MethodCircle,
            cmds,
            hitboxes,
            coords,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_satellite_function(
    func: &FuncDef,
    rows: &[RingRowPlan],
    cx: f64,
    cy: f64,
    radius: f64,
    kind: MedallionKind,
    cmds: &mut Vec<DrawCmd>,
    hitboxes: &mut Vec<NodeHitbox>,
    coords: &mut HashMap<PlaceId, PlacedCircle>,
) {
    let n = rows.len().max(1);
    coords.insert(func.id.clone(), PlacedCircle { cx, cy, r: radius });

    let sig = format!(
        "{} {}({})",
        func.return_type.to_c_type(),
        func.name,
        func.params
            .iter()
            .map(|p| p.ty.format_decl(&p.name))
            .collect::<Vec<_>>()
            .join(", ")
    );
    cmds.push(DrawCmd::Medallion {
        id: format!("{}:shell", func.id),
        owner_id: func.id.clone(),
        cx,
        cy,
        r: radius,
        kind,
        title_tokens: encode_word(&func.name),
        plain_title: func.name.clone(),
        plain_code: sig.clone(),
    });
    hitboxes.push(NodeHitbox {
        place_id: func.id.clone(),
        kind,
        cx,
        cy,
        r: radius,
        ring_cx: None,
        ring_cy: None,
        ring_r: None,
        line_index: 0,
        parent_fn_id: func.id.clone(),
        is_empty: false,
        role_badge: if kind == MedallionKind::MethodCircle {
            "METHOD".into()
        } else {
            "FUNC".into()
        },
        label: func.name.clone(),
        plain_code: sig,
        draggable: true,
    });

    cmds.push(DrawCmd::ArcBand {
        id: format!("{}:title", func.id),
        owner_id: func.id.clone(),
        cx,
        cy,
        r: radius - 11.0,
        start_angle: -PI * 0.75,
        end_angle: -PI * 0.25,
        tokens: encode_word(&func.name),
        plain_text: func.name.clone(),
    });

    for (i, param) in func.params.iter().enumerate() {
        let a = PI * 0.62 + i as f64 * 0.65;
        let pr = radius * 0.28;
        let px = cx + pr * a.cos();
        let py = cy + pr * a.sin();
        coords.insert(
            param.id.clone(),
            PlacedCircle {
                cx: px,
                cy: py,
                r: 10.0,
            },
        );
    }

    let inner_min = (radius * 0.34).max(20.0);
    let outer_max = radius - 22.0;
    for (idx, row) in rows.iter().enumerate() {
        let t = if n <= 1 {
            0.0
        } else {
            idx as f64 / (n - 1) as f64
        };
        let rr = outer_max - t * (outer_max - inner_min);
        let angle = -PI * 0.2 + (idx as f64) * 1.15;
        let nx = cx + rr * angle.cos();
        let ny = cy + rr * angle.sin();

        coords.insert(row.place_id.clone(), PlacedCircle { cx: nx, cy: ny, r: 9.0 });
        for alias in &row.alias_ids {
            coords.insert(alias.clone(), PlacedCircle { cx: nx, cy: ny, r: 9.0 });
        }

        cmds.push(DrawCmd::Ring {
            id: format!("sat_row:{}:{}", row.place_id, idx),
            owner_id: row.place_id.clone(),
            cx,
            cy,
            r: rr,
            stroke_width: 0.9,
            style: if row.is_empty {
                RingStyle::EmptyRow
            } else {
                RingStyle::CodeRow
            },
            opacity: if row.is_empty { 0.55 } else { 0.75 },
            clickable: true,
            line_number: Some(idx + 1),
        });

        if let Some((bridge_style, ref blabel)) = row.incoming_bridge {
            if idx > 0 {
                let prev_t = (idx - 1) as f64 / (n - 1).max(1) as f64;
                let r_outer = outer_max - prev_t * (outer_max - inner_min);
                cmds.push(DrawCmd::RadialBridge {
                    id: format!("sat_bridge:{}:{}", row.place_id, idx),
                    owner_id: row.place_id.clone(),
                    cx,
                    cy,
                    r_outer,
                    r_inner: rr,
                    angle: 0.45,
                    style: bridge_style,
                    label: blabel.clone(),
                });
            }
        }

        if !row.tokens.is_empty() {
            cmds.push(DrawCmd::ArcBand {
                id: format!("sat_arc:{}:{}", row.place_id, idx),
                owner_id: row.place_id.clone(),
                cx,
                cy,
                r: rr,
                start_angle: -PI * 0.15,
                end_angle: PI * 1.15,
                tokens: row.tokens.clone(),
                plain_text: row.plain_code.clone(),
            });
        }

        hitboxes.push(NodeHitbox {
            place_id: row.place_id.clone(),
            kind: row.kind,
            cx: nx,
            cy: ny,
            r: 9.0,
            ring_cx: Some(cx),
            ring_cy: Some(cy),
            ring_r: Some(rr),
            line_index: idx + 1,
            parent_fn_id: func.id.clone(),
            is_empty: row.is_empty,
            role_badge: row.role_badge.clone(),
            label: format!("{} L{}", func.name, idx + 1),
            plain_code: row.plain_code.clone(),
            draggable: false,
        });
    }
}
