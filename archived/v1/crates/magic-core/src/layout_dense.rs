use crate::ir::Program;
use crate::layout::build_scene;
use crate::rune::encode_word;
use crate::scene::{ArcDecorStyle, DrawCmd, RingStyle, Scene};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Approach 2 (Dense Ring Filling):
/// Preserves the exact 1-ring = 1-line structure from `layout::build_scene` (V1),
/// and enriches every concentric code ring so no 360° orbit ever feels sparse:
/// 1. Encloses each code ring in delicate double parallel spell-track rails (`DoubleTrackRails`).
/// 2. Computes the spare arc remaining after inscribing actual code runes.
/// 3. Fills spare arcs with semantic metadata runes (scope / layer / role) plus alternating
///    astrolabe degree-scale ticks (`HatchedArc`) and celestial orbital beads (`BeadedArc`).
pub fn build_scene_dense(program: &Program) -> Scene {
    let mut scene = build_scene(program);

    // Map place_id -> hitbox metadata (role_badge, line_index, parent_fn_id)
    let mut meta_map: HashMap<String, (usize, String, String)> = HashMap::new();
    for hb in &scene.hitboxes {
        if hb.ring_r.is_some() {
            meta_map.insert(
                hb.place_id.clone(),
                (hb.line_index, hb.role_badge.clone(), hb.parent_fn_id.clone()),
            );
        }
    }

    // Collect existing arc bands on main concentric rows so we know how much arc each statement uses
    struct BandSpan {
        cx: f64,
        cy: f64,
        r: f64,
        start_angle: f64,
        end_angle: f64,
        used_span: f64,
    }
    let mut row_bands: HashMap<String, BandSpan> = HashMap::new();
    for cmd in &scene.commands {
        if let DrawCmd::ArcBand {
            owner_id,
            cx,
            cy,
            r,
            start_angle,
            end_angle,
            tokens,
            ..
        } = cmd
        {
            if *r >= 85.0 && !owner_id.starts_with("program") {
                let total_arc = (end_angle - start_angle).abs();
                let arc_len = total_arc * r;
                let base_size = (arc_len / (tokens.len() as f64 * 1.15).max(9.0)).clamp(8.5, 13.8);
                let total_w: f64 = tokens
                    .iter()
                    .map(|t| match t.kind {
                        crate::rune::GlyphKind::Space => 0.55,
                        crate::rune::GlyphKind::Operator | crate::rune::GlyphKind::Keyword => 1.85,
                        _ => 1.0,
                    })
                    .sum();
                let used_span = ((total_w * base_size * 1.22) / r).min(total_arc);
                row_bands.insert(
                    owner_id.clone(),
                    BandSpan {
                        cx: *cx,
                        cy: *cy,
                        r: *r,
                        start_angle: *start_angle,
                        end_angle: *end_angle,
                        used_span,
                    },
                );
            }
        }
    }

    let mut decor_behind: Vec<DrawCmd> = Vec::new();
    let mut extra_meta_arcs: Vec<DrawCmd> = Vec::new();

    // Subtle astrolabe cross-hairs & diagonal sighting axes behind the main concentric layers
    let main_outer_r = scene
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Ring { id, r, .. } if id == "frame:include_inner" => Some(*r),
            _ => None,
        })
        .next()
        .unwrap_or(320.0);

    for i in 0..8 {
        let angle = (i as f64) * (PI / 4.0) + PI / 8.0;
        decor_behind.push(DrawCmd::ArcDecor {
            id: format!("dense:compass_axis:{}", i),
            owner_id: "program:decor".into(),
            cx: scene.center_x,
            cy: scene.center_y,
            r: main_outer_r,
            start_angle: angle,
            end_angle: angle,
            style: ArcDecorStyle::BeadedArc,
            opacity: 0.14,
        });
    }

    // Compute spacing between adjacent main concentric rows so each row's ruled band fits cleanly
    let mut main_row_radii: Vec<f64> = scene
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Ring { r, style, .. }
                if matches!(*style, RingStyle::CodeRow | RingStyle::EmptyRow) && *r >= 85.0 =>
            {
                Some(*r)
            }
            _ => None,
        })
        .collect();
    main_row_radii.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let row_pitch = if main_row_radii.len() >= 2 {
        (main_row_radii[1] - main_row_radii[0]).abs()
    } else {
        46.0
    };
    let band_half = (row_pitch * 0.44).clamp(15.0, 20.0);

    // Enrich every clickable main concentric CodeRow ring
    for cmd in &scene.commands {
        if let DrawCmd::Ring {
            id,
            owner_id,
            cx,
            cy,
            r,
            style,
            line_number,
            ..
        } = cmd
        {
            if !matches!(*style, RingStyle::CodeRow | RingStyle::EmptyRow) || *r < 85.0 {
                continue;
            }
            let ln = line_number.unwrap_or(1);

            // 1. Ruled-notebook boundary rings framing ABOVE (outer) and BELOW (inner) the text lane
            // Store `band_half` in `end_angle` so the renderer draws crisp top/bottom rule lines at r ± band_half
            decor_behind.push(DrawCmd::ArcDecor {
                id: format!("dense:rails:{}", id),
                owner_id: owner_id.clone(),
                cx: *cx,
                cy: *cy,
                r: *r,
                start_angle: 0.0,
                end_angle: band_half,
                style: ArcDecorStyle::DoubleTrackRails,
                opacity: 0.78,
            });

            // 2. Compute spare arc outside the statement's rune span and fill it richly!
            if let Some(span) = row_bands.get(owner_id) {
                let total_arc = span.end_angle - span.start_angle;
                let dir = if total_arc >= 0.0 { 1.0 } else { -1.0 };
                let mid = (span.start_angle + span.end_angle) * 0.5;
                let half_used = span.used_span * 0.5 + 0.14;
                let code_start = mid - dir * half_used;
                let code_end = mid + dir * half_used;

                // Left spare arc: from span.start_angle to code_start
                let spare_left = (code_start - span.start_angle) * dir;
                if spare_left > 0.24 {
                    decor_behind.push(DrawCmd::ArcDecor {
                        id: format!("dense:fill_l:{}", id),
                        owner_id: owner_id.clone(),
                        cx: span.cx,
                        cy: span.cy,
                        r: span.r,
                        start_angle: span.start_angle + dir * 0.05,
                        end_angle: code_start - dir * 0.05,
                        style: if ln % 2 == 0 {
                            ArcDecorStyle::HatchedArc
                        } else {
                            ArcDecorStyle::BeadedArc
                        },
                        opacity: 0.52,
                    });
                }

                // Right spare arc: from code_end to span.end_angle
                let spare_right = (span.end_angle - code_end) * dir;
                if spare_right > 0.24 {
                    if spare_right > 0.95 {
                        // Inscribe subtle semantic metadata runes (layer / scope / role) along the wide spare arc!
                        let (l_idx, badge, parent_fn) = meta_map
                            .get(owner_id)
                            .cloned()
                            .unwrap_or((ln, "STMT".into(), "main".into()));
                        let fn_short = parent_fn.strip_prefix("fn:").unwrap_or(&parent_fn);
                        let meta_text = format!(
                            "LAYER {:02} :: {} :: {}",
                            l_idx,
                            fn_short.to_uppercase(),
                            badge
                        );
                        extra_meta_arcs.push(DrawCmd::ArcBand {
                            id: format!("dense:meta_arc:{}", id),
                            owner_id: "program:decor".into(),
                            cx: span.cx,
                            cy: span.cy,
                            r: span.r,
                            start_angle: code_end + dir * 0.12,
                            end_angle: span.end_angle - dir * 0.12,
                            tokens: encode_word(&meta_text),
                            plain_text: meta_text,
                        });
                        // Subtle micro-ticks along the outer rule edge of the metadata zone (never colliding with runes!)
                        decor_behind.push(DrawCmd::ArcDecor {
                            id: format!("dense:fill_r_rail:{}", id),
                            owner_id: owner_id.clone(),
                            cx: span.cx,
                            cy: span.cy,
                            r: span.r + band_half - 2.5,
                            start_angle: code_end + dir * 0.08,
                            end_angle: span.end_angle - dir * 0.08,
                            style: ArcDecorStyle::HatchedArc,
                            opacity: 0.34,
                        });
                    } else {
                        decor_behind.push(DrawCmd::ArcDecor {
                            id: format!("dense:fill_r:{}", id),
                            owner_id: owner_id.clone(),
                            cx: span.cx,
                            cy: span.cy,
                            r: span.r,
                            start_angle: code_end + dir * 0.05,
                            end_angle: span.end_angle - dir * 0.05,
                            style: if ln % 2 == 1 {
                                ArcDecorStyle::HatchedArc
                            } else {
                                ArcDecorStyle::BeadedArc
                            },
                            opacity: 0.52,
                        });
                    }
                }
            }
        }
    }

    // Splice decorative fills behind rings/medallions and metadata arcs softly alongside arcs
    let mut final_cmds =
        Vec::with_capacity(decor_behind.len() + scene.commands.len() + extra_meta_arcs.len());
    final_cmds.extend(decor_behind);
    final_cmds.extend(extra_meta_arcs);
    final_cmds.extend(scene.commands);
    scene.commands = final_cmds;
    scene
}
