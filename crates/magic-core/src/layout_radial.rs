use crate::ir::{ClassDef, FuncDef, LinkKind, PlaceId, Program, Stmt};
use crate::rune::{
    encode_expr, encode_stmt_header, encode_word, format_expr_plain, format_stmt_plain, kw_token,
    GlyphToken,
};
use crate::scene::{
    ArcDecorStyle, DrawCmd, LinkStyle, MedallionKind, NodeHitbox, RingStyle, Scene,
};
use std::collections::HashMap;
use std::f64::consts::PI;

struct PlacedCircle {
    cx: f64,
    cy: f64,
    r: f64,
}

#[derive(Clone)]
struct SlotItem {
    place_id: PlaceId,
    alias_ids: Vec<PlaceId>,
    tokens: Vec<GlyphToken>,
    plain_code: String,
    role_badge: String,
    kind: MedallionKind,
    var_nodes: Vec<(PlaceId, String)>,
    is_loop_gate: bool,
    is_for: bool,
    is_empty: bool,
}

/// Flattens statements into uniform 1-item = 1-slot units (V3):
/// - `if (cond)` = 1 slot, its `then` statements = 1 slot each,
/// - `else if (cond)` = 1 slot, its `then` statements = 1 slot each,
/// - `else` statements = 1 slot each (prefixed with `else` badge),
/// - `for` / `while` = 1 Loop Gate circle slot, followed by its body slots.
fn flatten_to_slots(stmts: &[Stmt], out: &mut Vec<SlotItem>) {
    for stmt in stmts {
        match stmt {
            Stmt::Empty { id } => {
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: Vec::new(),
                    plain_code: String::new(),
                    role_badge: "空スロット".into(),
                    kind: MedallionKind::EmptySlot,
                    var_nodes: Vec::new(),
                    is_loop_gate: false,
                    is_for: false,
                    is_empty: true,
                });
            }
            Stmt::VarDecl { id, name, .. } => {
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: "VAR".into(),
                    kind: MedallionKind::VariableCore,
                    var_nodes: vec![(id.clone(), name.clone())],
                    is_loop_gate: false,
                    is_for: false,
                    is_empty: false,
                });
            }
            Stmt::VarDeclGroup { id, vars, .. } => {
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: vars.iter().map(|v| v.id.clone()).collect(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: format!("VARS×{}", vars.len()),
                    kind: MedallionKind::VariableCore,
                    var_nodes: vars
                        .iter()
                        .map(|v| (v.id.clone(), v.name.clone()))
                        .collect(),
                    is_loop_gate: false,
                    is_for: false,
                    is_empty: false,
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
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: badge.into(),
                    kind: MedallionKind::StatementNode,
                    var_nodes: Vec::new(),
                    is_loop_gate: false,
                    is_for: false,
                    is_empty: false,
                });
            }
            Stmt::If { .. } => {
                flatten_if_slots(stmt, false, out);
            }
            Stmt::For {
                id,
                init,
                body,
                ..
            } => {
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: init.as_ref().map(|s| s.id().to_string()).into_iter().collect(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: "FOR".into(),
                    kind: MedallionKind::ControlFor,
                    var_nodes: Vec::new(),
                    is_loop_gate: true,
                    is_for: true,
                    is_empty: false,
                });
                flatten_to_slots(body, out);
            }
            Stmt::While { id, body, .. } => {
                out.push(SlotItem {
                    place_id: id.clone(),
                    alias_ids: Vec::new(),
                    tokens: encode_stmt_header(stmt),
                    plain_code: format_stmt_plain(stmt),
                    role_badge: "WHILE".into(),
                    kind: MedallionKind::ControlWhile,
                    var_nodes: Vec::new(),
                    is_loop_gate: true,
                    is_for: false,
                    is_empty: false,
                });
                flatten_to_slots(body, out);
            }
        }
    }
}

fn flatten_if_slots(stmt: &Stmt, is_else_if: bool, out: &mut Vec<SlotItem>) {
    let Stmt::If {
        id,
        cond,
        then_body,
        else_body,
    } = stmt
    else {
        return;
    };

    // 1 slot for the `if` / `else if` condition
    let mut cond_tokens = vec![kw_token("kw.if", if is_else_if { "else if" } else { "if" })];
    cond_tokens.push(GlyphToken {
        key: "sym.space".into(),
        kind: crate::rune::GlyphKind::Space,
        plain: " ".into(),
        uppercase: false,
    });
    cond_tokens.extend(encode_expr(cond));

    out.push(SlotItem {
        place_id: id.clone(),
        alias_ids: Vec::new(),
        tokens: cond_tokens,
        plain_code: format!(
            "{}if ({})",
            if is_else_if { "else " } else { "" },
            format_expr_plain(cond)
        ),
        role_badge: if is_else_if { "ELSE IF" } else { "IF" }.into(),
        kind: MedallionKind::ControlIf,
        var_nodes: Vec::new(),
        is_loop_gate: false,
        is_for: false,
        is_empty: false,
    });

    // 1 slot per statement in the `then` body
    flatten_to_slots(then_body, out);

    // Cascade `else if` or `else`
    if !else_body.is_empty() {
        if else_body.len() == 1 && matches!(else_body[0], Stmt::If { .. }) {
            flatten_if_slots(&else_body[0], true, out);
        } else {
            let start = out.len();
            flatten_to_slots(else_body, out);
            if out.len() > start {
                out[start].role_badge = format!("ELSE · {}", out[start].role_badge);
            }
        }
    }
}

/// Number of angular slots on concentric ring `k` (inner -> outer), proportional to circumference 2πr.
fn ring_splits(ring_idx: usize, r: f64) -> usize {
    match ring_idx {
        0 => 1,
        1 | 2 => 2,
        3 | 4 => 3,
        _ => ((2.0 * PI * r) / 560.0).round().max(4.0) as usize,
    }
}

struct GateCircle {
    gx: f64,
    gy: f64,
    gr: f64,
}

struct AssignedSlot {
    ring_idx: usize,
    slot_idx: usize,
    #[allow(dead_code)]
    splits: usize,
    r: f64,
    start_angle: f64,
    end_angle: f64,
    item: SlotItem,
    gate: Option<GateCircle>,
}

fn slot_collides_with_gates(
    r: f64,
    start_a: f64,
    end_a: f64,
    gates: &[GateCircle],
) -> bool {
    if gates.is_empty() {
        return false;
    }
    for t in [0.12_f64, 0.31, 0.50, 0.69, 0.88] {
        let a = start_a + (end_a - start_a) * t;
        let px = r * a.cos();
        let py = r * a.sin();
        for g in gates {
            let d = (px - g.gx).hypot(py - g.gy);
            if d < g.gr + 8.0 {
                return true;
            }
        }
    }
    false
}

/// V3 Layout:
/// - Execution flows INNER -> OUTER from the central `main` core, clockwise within each ring.
/// - Circumference splits scale with radius (1 -> 2 -> 3 -> 4 ... slots per ring) so arc density stays constant.
/// - `if` condition = 1 slot, body = 1 slot, `else if` condition = 1 slot, etc.
/// - `for` / `while` loop ring diameter spans from previous ring to next ring (`radius = row_step`),
///   and any slot overlapping a placed loop ring is automatically skipped!
/// - Unoccupied slots on the outermost ring render as clickable dashed spare slots (Option A).
pub fn build_scene_radial(program: &Program) -> Scene {
    let core_r = 52.0;
    let row_step = 48.0;
    let band_half = 21.5;
    let innermost_r = core_r + 52.0;

    let ring_r = |k: usize| innermost_r + (k as f64) * row_step;

    let main_fn = program.functions.iter().find(|f| f.name == "main");
    let mut raw_items = Vec::new();
    if let Some(mf) = main_fn {
        flatten_to_slots(&mf.body, &mut raw_items);
    }

    // 1. Place items sequentially into rings (k = 0, 1, 2...) clockwise, skipping slots occluded by loop rings!
    let mut placed_gates: Vec<GateCircle> = Vec::new();
    let mut assigned: Vec<AssignedSlot> = Vec::new();
    let mut cur_ring = 0usize;
    let mut cur_slot = 0usize;

    let advance = |ring: &mut usize, slot: &mut usize| {
        let sp = ring_splits(*ring, ring_r(*ring));
        *slot += 1;
        if *slot >= sp {
            *ring += 1;
            *slot = 0;
        }
    };

    for item in raw_items {
        // Find next non-occluded slot (with generous safety cap)
        let mut guard = 0usize;
        loop {
            let r = ring_r(cur_ring);
            let sp = ring_splits(cur_ring, r);
            let span = (2.0 * PI) / (sp as f64);
            let start_a = -PI / 2.0 + (cur_slot as f64) * span;
            let end_a = start_a + span;

            if !slot_collides_with_gates(r, start_a, end_a, &placed_gates) || guard > 64 {
                let gate = if item.is_loop_gate {
                    let mid_a = (start_a + end_a) * 0.5;
                    // Loop ring diameter spans from previous ring to next ring -> radius = row_step!
                    let gr = if cur_ring == 0 {
                        (row_step * 0.88).min(r - core_r - 4.0)
                    } else {
                        row_step
                    };
                    let g = GateCircle {
                        gx: r * mid_a.cos(),
                        gy: r * mid_a.sin(),
                        gr,
                    };
                    placed_gates.push(GateCircle {
                        gx: g.gx,
                        gy: g.gy,
                        gr: g.gr,
                    });
                    Some(g)
                } else {
                    None
                };

                assigned.push(AssignedSlot {
                    ring_idx: cur_ring,
                    slot_idx: cur_slot,
                    splits: sp,
                    r,
                    start_angle: start_a,
                    end_angle: end_a,
                    item,
                    gate,
                });
                advance(&mut cur_ring, &mut cur_slot);
                break;
            }
            advance(&mut cur_ring, &mut cur_slot);
            guard += 1;
        }
    }

    let max_ring_idx = assigned.iter().map(|a| a.ring_idx).max().unwrap_or(0);
    // Account for any loop gate on the outermost ring extending outward by `row_step`
    let has_outer_gate = assigned
        .iter()
        .any(|a| a.ring_idx == max_ring_idx && a.gate.is_some());
    let outermost_r = ring_r(max_ring_idx);
    let include_inner_r = outermost_r + band_half + if has_outer_gate { 34.0 } else { 18.0 };
    let include_mid_r = include_inner_r + 18.0;
    let outer_r = include_inner_r + 36.0;
    let outer_rim_r = outer_r + 12.0;

    let has_satellites =
        !program.classes.is_empty() || program.functions.iter().any(|f| f.name != "main");
    let extra_margin = if has_satellites { 295.0 } else { 150.0 };
    let canvas_dim = ((outer_rim_r + extra_margin) * 2.0).max(1220.0);
    let cx = canvas_dim / 2.0;
    let cy = canvas_dim / 2.0;

    let mut cmds: Vec<DrawCmd> = Vec::new();
    let mut hitboxes: Vec<NodeHitbox> = Vec::new();
    let mut coords: HashMap<PlaceId, PlacedCircle> = HashMap::new();

    // 2. Outermost `#include` perimeter ring system & crests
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

    let lower_rim_text = if program.notes.is_empty() {
        format!("{} :: {} SLOTS", program.name, assigned.len())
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

    // Subtle 8-way compass sighting lines behind the concentric ruled lanes
    for i in 0..8 {
        let a = (i as f64) * (PI / 4.0) + PI / 8.0;
        cmds.push(DrawCmd::ArcDecor {
            id: format!("v3:compass:{}", i),
            owner_id: "program:decor".into(),
            cx,
            cy,
            r: include_inner_r,
            start_angle: a,
            end_angle: a,
            style: ArcDecorStyle::BeadedArc,
            opacity: 0.12,
        });
    }

    // 3. Central `main` core medallion
    if let Some(mf) = main_fn {
        coords.insert(mf.id.clone(), PlacedCircle { cx, cy, r: core_r });
        cmds.push(DrawCmd::Medallion {
            id: format!("{}:core", mf.id),
            owner_id: mf.id.clone(),
            cx,
            cy,
            r: core_r,
            kind: MedallionKind::MainFunction,
            title_tokens: encode_word(&mf.name),
            plain_title: mf.name.clone(),
            plain_code: "int main()".into(),
        });
        hitboxes.push(NodeHitbox {
            place_id: mf.id.clone(),
            kind: MedallionKind::MainFunction,
            cx,
            cy,
            r: core_r,
            ring_cx: None,
            ring_cy: None,
            ring_r: None,
            line_index: 0,
            parent_fn_id: mf.id.clone(),
            is_empty: false,
            role_badge: "MAIN".into(),
            label: "main".into(),
            plain_code: "int main()".into(),
            draggable: false,
        });
    }

    let main_id = main_fn.map(|f| f.id.clone()).unwrap_or_else(|| "fn:main".into());

    // 4. Emit ruled boundary circles for every active ring (k = 0..=max_ring_idx)
    for k in 0..=max_ring_idx {
        let rk = ring_r(k);
        cmds.push(DrawCmd::Ring {
            id: format!("v3:rule_outer:{}", k),
            owner_id: "program:rule".into(),
            cx,
            cy,
            r: rk + band_half,
            stroke_width: 0.95,
            style: RingStyle::Solid,
            opacity: 0.72,
            clickable: false,
            line_number: None,
        });
        cmds.push(DrawCmd::Ring {
            id: format!("v3:rule_inner:{}", k),
            owner_id: "program:rule".into(),
            cx,
            cy,
            r: rk - band_half,
            stroke_width: 0.95,
            style: RingStyle::Solid,
            opacity: 0.72,
            clickable: false,
            line_number: None,
        });
    }

    // 5. Emit each assigned slot (ArcSlot + runes/operators OR Loop Gate circle)
    let mut gate_foreground: Vec<DrawCmd> = Vec::new();

    for (seq_idx, slot) in assigned.iter().enumerate() {
        let mid_a = (slot.start_angle + slot.end_angle) * 0.5;

        if let Some(ref g) = slot.gate {
            // Loop Gate circle spanning from previous ring to next ring (`gr = row_step`)!
            let gx = cx + g.gx;
            let gy = cy + g.gy;
            let gate_kind = if slot.item.is_for {
                MedallionKind::ControlFor
            } else {
                MedallionKind::ControlWhile
            };
            coords.insert(
                slot.item.place_id.clone(),
                PlacedCircle {
                    cx: gx,
                    cy: gy,
                    r: g.gr,
                },
            );
            for alias in &slot.item.alias_ids {
                coords.insert(
                    alias.clone(),
                    PlacedCircle {
                        cx: gx,
                        cy: gy,
                        r: g.gr * 0.5,
                    },
                );
            }

            gate_foreground.push(DrawCmd::Medallion {
                id: format!("v3:gate:{}:med", slot.item.place_id),
                owner_id: slot.item.place_id.clone(),
                cx: gx,
                cy: gy,
                r: g.gr,
                kind: gate_kind,
                title_tokens: vec![kw_token(
                    if slot.item.is_for { "kw.for" } else { "kw.while" },
                    if slot.item.is_for { "for" } else { "while" },
                )],
                plain_title: if slot.item.is_for { "for" } else { "while" }.into(),
                plain_code: slot.item.plain_code.clone(),
            });
            gate_foreground.push(DrawCmd::ArcBand {
                id: format!("v3:gate:{}:cond", slot.item.place_id),
                owner_id: slot.item.place_id.clone(),
                cx: gx,
                cy: gy,
                r: g.gr - 10.5,
                start_angle: -PI * 0.88,
                end_angle: PI * 0.88,
                tokens: slot.item.tokens.clone(),
                plain_text: slot.item.plain_code.clone(),
            });
            gate_foreground.push(DrawCmd::Glyph {
                id: format!("v3:gate:{}:sigil", slot.item.place_id),
                owner_id: slot.item.place_id.clone(),
                key: if slot.item.is_for { "kw.for" } else { "kw.while" }.into(),
                x: gx,
                y: gy,
                size: 24.0,
                angle: 0.0,
                plain_label: if slot.item.is_for { "for" } else { "while" }.into(),
            });

            hitboxes.push(NodeHitbox {
                place_id: slot.item.place_id.clone(),
                kind: gate_kind,
                cx: gx,
                cy: gy,
                r: g.gr,
                ring_cx: Some(cx),
                ring_cy: Some(cy),
                ring_r: Some(slot.r),
                line_index: seq_idx + 1,
                parent_fn_id: main_id.clone(),
                is_empty: false,
                role_badge: if slot.item.is_for { "FOR 環" } else { "WHILE 環" }.into(),
                label: format!("L{} {}", seq_idx + 1, slot.item.role_badge),
                plain_code: slot.item.plain_code.clone(),
                draggable: false,
            });
            continue;
        }

        // Normal ruled arc slot!
        cmds.push(DrawCmd::ArcSlot {
            id: format!("v3:slot:{}:{}", slot.item.place_id, seq_idx),
            owner_id: slot.item.place_id.clone(),
            cx,
            cy,
            r: slot.r,
            band_half,
            start_angle: slot.start_angle,
            end_angle: slot.end_angle,
            slot_number: Some(seq_idx + 1),
            is_empty: slot.item.is_empty,
            is_tail_spare: false,
            append_anchor_id: None,
        });

        let nx = cx + slot.r * mid_a.cos();
        let ny = cy + slot.r * mid_a.sin();
        let mut text_start = slot.start_angle + 0.09;
        let text_end = slot.end_angle - 0.09;

        if !slot.item.var_nodes.is_empty() {
            // Place compact variable core medallion(s) at the start of the slot, leaving the rest clear for runes
            let vc = slot.item.var_nodes.len();
            let node_r = 12.5;
            let step_a = (node_r * 2.25) / slot.r.max(50.0);
            for (vi, (vid, vname)) in slot.item.var_nodes.iter().enumerate() {
                let va = slot.start_angle + 0.12 + (vi as f64 + 0.5) * step_a;
                let vx = cx + slot.r * va.cos();
                let vy = cy + slot.r * va.sin();
                coords.insert(
                    vid.clone(),
                    PlacedCircle {
                        cx: vx,
                        cy: vy,
                        r: node_r,
                    },
                );
                cmds.push(DrawCmd::Medallion {
                    id: format!("v3:var:{}:{}", vid, vi),
                    owner_id: slot.item.place_id.clone(),
                    cx: vx,
                    cy: vy,
                    r: node_r,
                    kind: MedallionKind::VariableCore,
                    title_tokens: encode_word(vname),
                    plain_title: vname.clone(),
                    plain_code: slot.item.plain_code.clone(),
                });
            }
            coords.insert(
                slot.item.place_id.clone(),
                PlacedCircle {
                    cx: nx,
                    cy: ny,
                    r: node_r,
                },
            );
            text_start = slot.start_angle + 0.14 + (vc as f64) * step_a + 0.04;
        } else {
            coords.insert(
                slot.item.place_id.clone(),
                PlacedCircle {
                    cx: nx,
                    cy: ny,
                    r: 12.0,
                },
            );
            for alias in &slot.item.alias_ids {
                coords.insert(
                    alias.clone(),
                    PlacedCircle {
                        cx: nx,
                        cy: ny,
                        r: 12.0,
                    },
                );
            }
        }

        if !slot.item.tokens.is_empty() && text_end > text_start + 0.08 {
            cmds.push(DrawCmd::ArcBand {
                id: format!("v3:arc:{}:{}", slot.item.place_id, seq_idx),
                owner_id: slot.item.place_id.clone(),
                cx,
                cy,
                r: slot.r,
                start_angle: text_start,
                end_angle: text_end,
                tokens: slot.item.tokens.clone(),
                plain_text: slot.item.plain_code.clone(),
            });
        }

        hitboxes.push(NodeHitbox {
            place_id: slot.item.place_id.clone(),
            kind: slot.item.kind,
            cx: nx,
            cy: ny,
            r: 14.0,
            ring_cx: Some(cx),
            ring_cy: Some(cy),
            ring_r: Some(slot.r),
            line_index: seq_idx + 1,
            parent_fn_id: main_id.clone(),
            is_empty: slot.item.is_empty,
            role_badge: slot.item.role_badge.clone(),
            label: format!("L{} {}", seq_idx + 1, slot.item.role_badge),
            plain_code: slot.item.plain_code.clone(),
            draggable: false,
        });
    }

    // 6. Option A: Emit unoccupied tail slots on the outermost ring as clickable dashed spare slots!
    let last_anchor = assigned
        .last()
        .map(|a| a.item.place_id.clone())
        .unwrap_or_else(|| main_id.clone());
    let outer_splits = ring_splits(max_ring_idx, outermost_r);
    let occupied_outer: std::collections::HashSet<usize> = assigned
        .iter()
        .filter(|a| a.ring_idx == max_ring_idx)
        .map(|a| a.slot_idx)
        .collect();
    let outer_span = (2.0 * PI) / (outer_splits as f64);
    for s in 0..outer_splits {
        if occupied_outer.contains(&s) {
            continue;
        }
        let sa = -PI / 2.0 + (s as f64) * outer_span;
        let ea = sa + outer_span;
        if slot_collides_with_gates(outermost_r, sa, ea, &placed_gates) {
            continue;
        }
        cmds.push(DrawCmd::ArcSlot {
            id: format!("v3:spare:{}:{}", max_ring_idx, s),
            owner_id: format!("spare:{}:{}", max_ring_idx, s),
            cx,
            cy,
            r: outermost_r,
            band_half,
            start_angle: sa,
            end_angle: ea,
            slot_number: None,
            is_empty: true,
            is_tail_spare: true,
            append_anchor_id: Some(last_anchor.clone()),
        });
    }

    // 7. Tangent-mounted satellite OOP Classes & Free Functions outside the `#include` rim
    let satellite_angles: [f64; 8] = [-0.52, 0.52, 2.62, -2.62, 0.0, PI, -0.98, 2.16];
    let mut sat_idx = 0usize;

    for cls in &program.classes {
        let base_angle = satellite_angles[sat_idx % satellite_angles.len()];
        sat_idx += 1;
        let cls_r = 114.0;
        let tangent_dist = outer_rim_r + cls_r + 10.0;
        let offset = program.placements.get(&cls.id);
        let ccx = cx + tangent_dist * base_angle.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let ccy = cy + tangent_dist * base_angle.sin() + offset.map(|o| o.dy).unwrap_or(0.0);

        if offset.is_none() {
            cmds.push(DrawCmd::Ring {
                id: format!("tangent_seal:{}", cls.id),
                owner_id: cls.id.clone(),
                cx: cx + outer_rim_r * base_angle.cos(),
                cy: cy + outer_rim_r * base_angle.sin(),
                r: 7.0,
                stroke_width: 1.2,
                style: RingStyle::Double,
                opacity: 0.92,
                clickable: false,
                line_number: None,
            });
        }
        layout_class_sat(cls, ccx, ccy, cls_r, program, &mut cmds, &mut hitboxes, &mut coords);
    }

    for func in program.functions.iter().filter(|f| f.name != "main") {
        let base_angle = satellite_angles[sat_idx % satellite_angles.len()];
        sat_idx += 1;
        let mut f_slots = Vec::new();
        flatten_to_slots(&func.body, &mut f_slots);
        let sat_r = (104.0 + (f_slots.len().saturating_sub(2) as f64) * 11.0).min(150.0);
        let tangent_dist = outer_rim_r + sat_r;
        let offset = program.placements.get(&func.id);
        let fcx = cx + tangent_dist * base_angle.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let fcy = cy + tangent_dist * base_angle.sin() + offset.map(|o| o.dy).unwrap_or(0.0);

        if offset.is_none() {
            cmds.push(DrawCmd::Ring {
                id: format!("tangent_seal:{}", func.id),
                owner_id: func.id.clone(),
                cx: cx + outer_rim_r * base_angle.cos(),
                cy: cy + outer_rim_r * base_angle.sin(),
                r: 7.0,
                stroke_width: 1.2,
                style: RingStyle::Double,
                opacity: 0.92,
                clickable: false,
                line_number: None,
            });
        }
        layout_func_sat(
            func,
            &f_slots,
            fcx,
            fcy,
            sat_r,
            MedallionKind::SatelliteFunction,
            &mut cmds,
            &mut hitboxes,
            &mut coords,
        );
    }

    // 8. Bigraph Link Graph edges (V-tangent rays & double beams)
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

    // Layer order: decor -> ruled slots & rings -> Bigraph links -> regular medallions/arcs -> Loop Gates on top!
    let mut bg = Vec::new();
    let mut mid = Vec::new();
    let mut fg = Vec::new();
    for c in cmds {
        match c {
            DrawCmd::ArcDecor { .. } => bg.push(c),
            DrawCmd::Ring { .. } | DrawCmd::ArcSlot { .. } => mid.push(c),
            other => fg.push(other),
        }
    }
    let mut ordered =
        Vec::with_capacity(bg.len() + mid.len() + link_cmds.len() + fg.len() + gate_foreground.len());
    ordered.extend(bg);
    ordered.extend(mid);
    ordered.extend(link_cmds);
    ordered.extend(fg);
    ordered.extend(gate_foreground);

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
fn layout_class_sat(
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
        let fx = cx + 46.0 * a.cos();
        let fy = cy + 46.0 * a.sin();
        let nr = 17.0;
        coords.insert(fld.id.clone(), PlacedCircle { cx: fx, cy: fy, r: nr });
        let code = fld.ty.format_decl(&fld.name);
        cmds.push(DrawCmd::Medallion {
            id: format!("{}:med", fld.id),
            owner_id: fld.id.clone(),
            cx: fx,
            cy: fy,
            r: nr,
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
            r: nr,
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

    let m_count = cls.methods.len().max(1);
    for (i, method) in cls.methods.iter().enumerate() {
        let ma = -PI * 0.55 + (i as f64 / m_count as f64) * PI * 1.15;
        let mut m_slots = Vec::new();
        flatten_to_slots(&method.body, &mut m_slots);
        let mr = (62.0 + (m_slots.len().saturating_sub(2) as f64) * 8.0).min(96.0);
        let tangent_dist = (r + 10.0) + mr;
        let offset = program.placements.get(&method.id);
        let mx = cx + tangent_dist * ma.cos() + offset.map(|o| o.dx).unwrap_or(0.0);
        let my = cy + tangent_dist * ma.sin() + offset.map(|o| o.dy).unwrap_or(0.0);
        layout_func_sat(
            method,
            &m_slots,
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
fn layout_func_sat(
    func: &FuncDef,
    slots: &[SlotItem],
    cx: f64,
    cy: f64,
    radius: f64,
    kind: MedallionKind,
    cmds: &mut Vec<DrawCmd>,
    hitboxes: &mut Vec<NodeHitbox>,
    coords: &mut HashMap<PlaceId, PlacedCircle>,
) {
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
        coords.insert(
            param.id.clone(),
            PlacedCircle {
                cx: cx + pr * a.cos(),
                cy: cy + pr * a.sin(),
                r: 10.0,
            },
        );
    }

    // Inner -> outer rings inside satellite function too!
    let n = slots.len().max(1);
    let inner_min = (radius * 0.34).max(20.0);
    let outer_max = radius - 24.0;
    for (idx, item) in slots.iter().enumerate() {
        let t = if n <= 1 {
            0.0
        } else {
            idx as f64 / (n - 1) as f64
        };
        let rr = inner_min + t * (outer_max - inner_min);
        let a = -PI * 0.2 + (idx as f64) * 1.15;
        let nx = cx + rr * a.cos();
        let ny = cy + rr * a.sin();
        coords.insert(item.place_id.clone(), PlacedCircle { cx: nx, cy: ny, r: 9.0 });
        for alias in &item.alias_ids {
            coords.insert(alias.clone(), PlacedCircle { cx: nx, cy: ny, r: 9.0 });
        }

        cmds.push(DrawCmd::Ring {
            id: format!("sat_row:{}:{}", item.place_id, idx),
            owner_id: item.place_id.clone(),
            cx,
            cy,
            r: rr,
            stroke_width: 0.85,
            style: if item.is_empty {
                RingStyle::EmptyRow
            } else {
                RingStyle::CodeRow
            },
            opacity: 0.72,
            clickable: true,
            line_number: Some(idx + 1),
        });
        if !item.tokens.is_empty() {
            cmds.push(DrawCmd::ArcBand {
                id: format!("sat_arc:{}:{}", item.place_id, idx),
                owner_id: item.place_id.clone(),
                cx,
                cy,
                r: rr,
                start_angle: -PI * 0.15,
                end_angle: PI * 1.15,
                tokens: item.tokens.clone(),
                plain_text: item.plain_code.clone(),
            });
        }
        hitboxes.push(NodeHitbox {
            place_id: item.place_id.clone(),
            kind: item.kind,
            cx: nx,
            cy: ny,
            r: 9.0,
            ring_cx: Some(cx),
            ring_cy: Some(cy),
            ring_r: Some(rr),
            line_index: idx + 1,
            parent_fn_id: func.id.clone(),
            is_empty: item.is_empty,
            role_badge: item.role_badge.clone(),
            label: format!("{} L{}", func.name, idx + 1),
            plain_code: item.plain_code.clone(),
            draggable: false,
        });
    }
}
