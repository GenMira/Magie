use crate::c_gen::collect_all_types;
use crate::ir::{ClassFile, GrimoireProject, Visibility};
use crate::rune::{encode_line_text, encode_word, kw_token, op_token, GlyphToken};
use crate::scene::{ClassScene, DrawCmd, RingStyle, ZoneHitbox, ZoneKind};
use std::f64::consts::PI;

fn hash_class_seed(name: &str, fields: usize, methods: usize) -> u32 {
    let mut h: u32 = 2166136261;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h ^ ((fields as u32) << 8) ^ (methods as u32)
}

/// Builds the SKIMA-inspired 1-Plane = 1-Class magic circle scene:
/// - Central Main Circle (`R_core = 144`): Class identity, generated sigil & invariants (Design by Contract)
/// - Intermediate Ring ("副円", `r = 168..224`): Member fields + Moon medallions for nested structs
/// - Circumscribed / Inscribed Hexagram (`R_in = 224`, `R_out = 448` exact 1:2 geometry!):
///   - Downward thick-ribbon triangle (3 edges): `package` & `import` statements
///   - Upward fine double-line triangle (3 edges): `extends` & `implements`
/// - Spanning Off-Center Circle ("小円"): Constructor bridging from inner zone to outermost ring
/// - Outermost Ring ("最外円環", `r = 448..524+`): Methods with outer rim medallions & multi-layer ruled slots
pub fn build_class_scene(project: &GrimoireProject, file_id: &str) -> ClassScene {
    let cf = project
        .files
        .iter()
        .find(|f| f.id == file_id || f.class_name == file_id)
        .or_else(|| project.files.first())
        .expect("Project must contain at least one ClassFile");

    let known_types = collect_all_types(project);

    let r_core = 142.0;
    let r_sub_in = 166.0;
    let r_sub_out = 224.0;
    let r_hex_in = r_sub_out; // Exact tangent radius for the hexagram!
    let r_hex_out = r_hex_in * 2.0; // Exact circumradius = 448.0!

    // Determine how many radial sub-layers the outermost method ring needs
    let max_method_lines = cf
        .methods
        .iter()
        .map(|m| m.body.len().max(1))
        .max()
        .unwrap_or(1);
    let method_layers = if max_method_lines <= 2 {
        1
    } else if max_method_lines <= 5 {
        2
    } else {
        3
    };
    let layer_thickness = 40.0;
    let r_outer_in = r_hex_out;
    let r_outer_out = r_outer_in + (method_layers as f64) * layer_thickness + 24.0;

    let canvas_dim = ((r_outer_out + 115.0) * 2.0).max(1280.0);
    let cx = canvas_dim / 2.0;
    let cy = canvas_dim / 2.0;

    let mut cmds: Vec<DrawCmd> = Vec::new();
    let mut zones: Vec<ZoneHitbox> = Vec::new();

    // =========================================================================
    // 1. OUTERMOST RING SHELL ("最外円環") — Methods Container
    // =========================================================================
    cmds.push(DrawCmd::Ring {
        id: "outer:rim_scale".into(),
        zone_id: "zone:methods".into(),
        cx,
        cy,
        r: r_outer_out + 12.0,
        stroke_width: 1.0,
        style: RingStyle::HatchedScale,
        opacity: 0.72,
        fill_core: false,
    });
    cmds.push(DrawCmd::Ring {
        id: "outer:border_outer".into(),
        zone_id: "zone:methods".into(),
        cx,
        cy,
        r: r_outer_out,
        stroke_width: 3.0,
        style: RingStyle::Double,
        opacity: 0.95,
        fill_core: false,
    });
    cmds.push(DrawCmd::Ring {
        id: "outer:border_inner".into(),
        zone_id: "zone:methods".into(),
        cx,
        cy,
        r: r_outer_in,
        stroke_width: 1.8,
        style: RingStyle::Double,
        opacity: 0.9,
        fill_core: false,
    });

    // Layout methods around the Outermost Ring
    layout_methods_ring(
        cf,
        cx,
        cy,
        r_outer_in,
        r_outer_out,
        method_layers,
        &known_types,
        &mut cmds,
        &mut zones,
    );

    // =========================================================================
    // 2. HEXAGRAM ("芒星") — Circumscribed around Sub-ring, Inscribed in Outer Ring
    // =========================================================================
    // Downward triangle vertices (10 o'clock, 2 o'clock, 6 o'clock): thick script ribbons -> package & imports
    let down_angles = [-5.0 * PI / 6.0, -PI / 6.0, PI / 2.0];
    let down_pts: Vec<(f64, f64)> = down_angles
        .iter()
        .map(|a| (cx + r_hex_out * a.cos(), cy + r_hex_out * a.sin()))
        .collect();

    // Upward triangle vertices (12 o'clock, 4 o'clock, 8 o'clock): fine double edges -> extends & implements
    let up_angles = [-PI / 2.0, PI / 6.0, 5.0 * PI / 6.0];
    let up_pts: Vec<(f64, f64)> = up_angles
        .iter()
        .map(|a| (cx + r_hex_out * a.cos(), cy + r_hex_out * a.sin()))
        .collect();

    // Distribute package + imports across the 3 downward-triangle ribbon edges
    let mut down_edges_data: Vec<(String, String, Option<String>, ZoneKind)> = vec![(
        format!("{}:package", cf.id),
        format!("package {}", cf.package),
        None,
        ZoneKind::HexPackage,
    )];
    for imp in &cf.imports {
        let jump = if imp.is_stdlib {
            None
        } else {
            Some(imp.target.rsplit('.').next().unwrap_or(&imp.target).to_string())
        };
        down_edges_data.push((
            imp.id.clone(),
            format!("import {}", imp.target),
            jump,
            ZoneKind::HexImport,
        ));
    }

    for edge_idx in 0..3 {
        let (x1, y1) = down_pts[edge_idx];
        let (x2, y2) = down_pts[(edge_idx + 1) % 3];
        let (zone_id, text, jump_class, zkind) = if let Some(d) = down_edges_data.get(edge_idx) {
            d.clone()
        } else {
            (
                format!("{}:import_slot:{}", cf.id, edge_idx),
                String::new(),
                None,
                ZoneKind::HexImport,
            )
        };
        // If there are more than 2 imports, join remaining onto edge 2
        let full_text = if edge_idx == 2 && down_edges_data.len() > 3 {
            down_edges_data[2..]
                .iter()
                .map(|x| x.1.as_str())
                .collect::<Vec<_>>()
                .join("  ::  ")
        } else {
            text
        };

        let tokens = if full_text.is_empty() {
            Vec::new()
        } else {
            encode_word(&full_text)
        };
        cmds.push(DrawCmd::HexEdge {
            id: format!("hex:down:{}", edge_idx),
            zone_id: zone_id.clone(),
            x1,
            y1,
            x2,
            y2,
            ribbon_half_width: 11.5,
            is_thick_ribbon: true,
            tokens,
            plain_text: full_text.clone(),
            jump_class: jump_class.clone(),
        });
        zones.push(ZoneHitbox {
            zone_id,
            kind: zkind,
            label: if full_text.is_empty() {
                format!("Import 辺 #{}", edge_idx + 1)
            } else {
                full_text.clone()
            },
            plain_code: full_text,
            jump_class,
        });
    }

    // Upward triangle edges: `extends` and `implements`
    let mut up_edges_data: Vec<(String, String, Option<String>)> = Vec::new();
    if let Some(parent) = &cf.extends {
        up_edges_data.push((
            format!("{}:extends", cf.id),
            format!("extends {}", parent),
            Some(parent.clone()),
        ));
    }
    for (i, imp_iface) in cf.implements.iter().enumerate() {
        up_edges_data.push((
            format!("{}:implements:{}", cf.id, i),
            format!("implements {}", imp_iface),
            None,
        ));
    }
    for edge_idx in 0..3 {
        let (x1, y1) = up_pts[edge_idx];
        let (x2, y2) = up_pts[(edge_idx + 1) % 3];
        let (zone_id, text, jump_class) = up_edges_data
            .get(edge_idx)
            .cloned()
            .unwrap_or_else(|| (format!("{}:extends", cf.id), String::new(), None));
        let tokens = if text.is_empty() {
            Vec::new()
        } else {
            encode_word(&text)
        };
        cmds.push(DrawCmd::HexEdge {
            id: format!("hex:up:{}", edge_idx),
            zone_id: zone_id.clone(),
            x1,
            y1,
            x2,
            y2,
            ribbon_half_width: 6.0,
            is_thick_ribbon: false,
            tokens,
            plain_text: text.clone(),
            jump_class: jump_class.clone(),
        });
        if !text.is_empty() {
            zones.push(ZoneHitbox {
                zone_id,
                kind: ZoneKind::HexExtends,
                label: text.clone(),
                plain_code: text,
                jump_class,
            });
        }
    }

    // Hexagram 6 inner intersections (at radius r_hex_in / cos(30°) = r_hex_out / sqrt(3))
    let r_inter = r_hex_out / 3.0_f64.sqrt();
    for i in 0..6 {
        let a = (i as f64) * (PI / 3.0);
        cmds.push(DrawCmd::DotNode {
            id: format!("hex:inter:{}", i),
            zone_id: "program:decor".into(),
            cx: cx + r_inter * a.cos(),
            cy: cy + r_inter * a.sin(),
            r: 4.5,
            filled: true,
            label: String::new(),
        });
    }
    // Hexagram 6 outer vertex seals
    for (i, &(vx, vy)) in down_pts.iter().chain(up_pts.iter()).enumerate() {
        cmds.push(DrawCmd::DotNode {
            id: format!("hex:vertex:{}", i),
            zone_id: "program:decor".into(),
            cx: vx,
            cy: vy,
            r: 12.0,
            filled: false,
            label: String::new(),
        });
    }

    // =========================================================================
    // 3. INTERMEDIATE RING ("副円") — Member Fields + Moon Structs ("副円の月")
    // =========================================================================
    cmds.push(DrawCmd::Ring {
        id: "sub:outer".into(),
        zone_id: "zone:fields".into(),
        cx,
        cy,
        r: r_sub_out,
        stroke_width: 2.2,
        style: RingStyle::Double,
        opacity: 0.94,
        fill_core: false,
    });
    cmds.push(DrawCmd::Ring {
        id: "sub:inner".into(),
        zone_id: "zone:fields".into(),
        cx,
        cy,
        r: r_sub_in,
        stroke_width: 1.5,
        style: RingStyle::Solid,
        opacity: 0.9,
        fill_core: false,
    });

    if !cf.fields.is_empty() {
        let f_count = cf.fields.len();
        let span = (2.0 * PI) / (f_count as f64);
        for (i, fld) in cf.fields.iter().enumerate() {
            let sa = -PI * 0.72 + (i as f64) * span;
            let ea = sa + span;
            let vis = if fld.visibility == Visibility::Private {
                "private"
            } else {
                "public"
            };
            let plain = if let Some(def) = &fld.default_expr {
                format!("{} {} {} = {}", vis, fld.ty, fld.name, def)
            } else {
                format!("{} {} {}", vis, fld.ty, fld.name)
            };
            let mut tokens = encode_word(&fld.ty);
            tokens.push(GlyphToken {
                key: "sym.space".into(),
                kind: crate::rune::GlyphKind::Space,
                plain: " ".into(),
                uppercase: false,
            });
            tokens.extend(encode_word(&fld.name));
            if let Some(def) = &fld.default_expr {
                tokens.push(GlyphToken {
                    key: "sym.space".into(),
                    kind: crate::rune::GlyphKind::Space,
                    plain: " ".into(),
                    uppercase: false,
                });
                tokens.push(op_token("op.assign", "="));
                tokens.push(GlyphToken {
                    key: "sym.space".into(),
                    kind: crate::rune::GlyphKind::Space,
                    plain: " ".into(),
                    uppercase: false,
                });
                tokens.extend(encode_word(def));
            }
            cmds.push(DrawCmd::ArcSector {
                id: format!("field:{}", fld.id),
                zone_id: fld.id.clone(),
                cx,
                cy,
                r_inner: r_sub_in,
                r_outer: r_sub_out,
                start_angle: sa,
                end_angle: ea,
                tokens,
                plain_text: plain.clone(),
                badge: if fld.visibility == Visibility::Private {
                    "PRIV".into()
                } else {
                    "PUB".into()
                },
            });
            zones.push(ZoneHitbox {
                zone_id: fld.id.clone(),
                kind: ZoneKind::Field,
                label: format!("副円 · {} {}", fld.ty, fld.name),
                plain_code: plain,
                jump_class: None,
            });
        }
    }

    // Moon Struct medallions sitting directly ON the Intermediate Ring ("副円の月")!
    let moon_angles = [-PI * 0.22, PI * 0.78, -PI * 0.78, PI * 0.22];
    for (i, st) in cf.structs.iter().enumerate() {
        let ma = moon_angles[i % moon_angles.len()];
        let r_moon_orbit = (r_sub_in + r_sub_out) * 0.5 + 14.0;
        let mx = cx + r_moon_orbit * ma.cos();
        let my = cy + r_moon_orbit * ma.sin();
        let mr = 46.0;
        let member_lines: Vec<Vec<GlyphToken>> = st
            .members
            .iter()
            .map(|m| encode_word(&format!("{} {}", m.ty, m.name)))
            .collect();
        let summary = format!(
            "struct {} {{ {} }}",
            st.name,
            st.members
                .iter()
                .map(|m| format!("{} {}", m.ty, m.name))
                .collect::<Vec<_>>()
                .join("; ")
        );
        cmds.push(DrawCmd::MoonStruct {
            id: format!("moon:{}", st.id),
            zone_id: st.id.clone(),
            cx: mx,
            cy: my,
            r: mr,
            name: st.name.clone(),
            title_tokens: encode_word(&st.name),
            member_lines,
            plain_summary: summary.clone(),
        });
        zones.push(ZoneHitbox {
            zone_id: st.id.clone(),
            kind: ZoneKind::MoonStruct,
            label: format!("副円の月 · struct {}", st.name),
            plain_code: summary,
            jump_class: None,
        });
    }

    // =========================================================================
    // 4. SPANNING OFF-CENTER CIRCLE ("小円") — Constructor
    //    Bridges from the Main/Intermediate zone all the way to the Outermost Ring!
    // =========================================================================
    if let Some(ctor) = &cf.constructor {
        let ctor_angle = PI * 0.34; // ~4 o'clock (like SKIMA's lower-right spanning circle)
        let r_ctor = (r_outer_in - r_core) * 0.46; // Spans cleanly across core/sub -> hexagram -> outermost!
        let dist = r_core + r_ctor * 0.92;
        let kx = cx + dist * ctor_angle.cos();
        let ky = cy + dist * ctor_angle.sin();

        let params_str = ctor
            .params
            .iter()
            .map(|p| format!("{} {}", p.ty, p.name))
            .collect::<Vec<_>>()
            .join(", ");
        let plain_sig = format!("new {}({})", cf.class_name, params_str);

        let line_arcs: Vec<(String, Vec<GlyphToken>, String)> = ctor
            .body
            .iter()
            .enumerate()
            .map(|(idx, line)| {
                (
                    format!("{}:L{}", ctor.id, idx + 1),
                    encode_line_text(line, &known_types),
                    line.clone(),
                )
            })
            .collect();

        cmds.push(DrawCmd::ConstructorCircle {
            id: format!("ctor_circle:{}", ctor.id),
            zone_id: ctor.id.clone(),
            cx: kx,
            cy: ky,
            r: r_ctor,
            header_tokens: encode_word(&plain_sig),
            line_arcs,
            plain_sig: plain_sig.clone(),
        });
        zones.push(ZoneHitbox {
            zone_id: ctor.id.clone(),
            kind: ZoneKind::Constructor,
            label: format!("小円 · Constructor {}", cf.class_name),
            plain_code: plain_sig,
            jump_class: None,
        });
    }

    // =========================================================================
    // 5. CENTRAL MAIN CIRCLE ("中央の主円") — Class Identity + Sigil + Invariants
    // =========================================================================
    let core_zone_id = format!("{}:core", cf.id);
    cmds.push(DrawCmd::Ring {
        id: "core:shell".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core,
        stroke_width: 2.6,
        style: RingStyle::Double,
        opacity: 0.98,
        fill_core: true,
    });
    cmds.push(DrawCmd::Ring {
        id: "core:dotted_inner".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core - 16.0,
        stroke_width: 1.3,
        style: RingStyle::Dotted,
        opacity: 0.85,
        fill_core: false,
    });
    cmds.push(DrawCmd::CoreEmblem {
        id: "core:emblem".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core - 26.0,
        class_name: cf.class_name.clone(),
        summary: cf.summary.clone(),
        seed: hash_class_seed(&cf.class_name, cf.fields.len(), cf.methods.len()),
        has_invariants: !cf.invariants.is_empty(),
    });
    // Class title inscribed along upper rim of core
    let core_title = if cf.is_entry {
        format!("ENTRY CLASS {}", cf.class_name)
    } else {
        format!("CLASS {}", cf.class_name)
    };
    cmds.push(DrawCmd::ArcRunes {
        id: "core:title_arc".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core - 8.5,
        start_angle: -PI * 0.85,
        end_angle: -PI * 0.15,
        tokens: encode_word(&core_title),
        plain_text: core_title,
    });

    zones.push(ZoneHitbox {
        zone_id: core_zone_id,
        kind: ZoneKind::CoreClass,
        label: format!("主円 · class {}", cf.class_name),
        plain_code: format!(
            "class {} ({} invariants)",
            cf.class_name,
            cf.invariants.len()
        ),
        jump_class: None,
    });

    // Inscribe Design-by-Contract Invariants around the lower half of the central core!
    for (i, inv) in cf.invariants.iter().enumerate() {
        let mut tokens = vec![kw_token("kw.if", "inv")];
        tokens.push(GlyphToken {
            key: "sym.space".into(),
            kind: crate::rune::GlyphKind::Space,
            plain: " ".into(),
            uppercase: false,
        });
        tokens.extend(encode_line_text(&inv.expr, &known_types));
        let plain = format!("invariant: {}", inv.expr);
        cmds.push(DrawCmd::ArcRunes {
            id: format!("core:inv:{}", inv.id),
            zone_id: inv.id.clone(),
            cx,
            cy,
            r: r_core - 26.0 - (i as f64) * 16.0,
            start_angle: PI * 0.12,
            end_angle: PI * 0.88,
            tokens,
            plain_text: plain.clone(),
        });
        zones.push(ZoneHitbox {
            zone_id: inv.id.clone(),
            kind: ZoneKind::Invariant,
            label: format!("主円 不変条件 · {}", inv.message),
            plain_code: inv.expr.clone(),
            jump_class: None,
        });
    }

    ClassScene {
        width: canvas_dim,
        height: canvas_dim,
        center_x: cx,
        center_y: cy,
        class_name: cf.class_name.clone(),
        package: cf.package.clone(),
        commands: cmds,
        zones,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_methods_ring(
    cf: &ClassFile,
    cx: f64,
    cy: f64,
    r_in: f64,
    r_out: f64,
    layers: usize,
    known_types: &[String],
    cmds: &mut Vec<DrawCmd>,
    zones: &mut Vec<ZoneHitbox>,
) {
    if cf.methods.is_empty() {
        return;
    }

    // Weight each method's angular span gently by its line count so complex methods get more room
    let weights: Vec<f64> = cf
        .methods
        .iter()
        .map(|m| (m.body.len().max(1) as f64).sqrt() + 0.65)
        .collect();
    let total_w: f64 = weights.iter().sum();

    let mut cur_a = -PI * 0.5;
    let total_thickness = r_out - r_in;
    let layer_h = total_thickness / (layers as f64);

    // Draw intermediate dividing rings between method layers if layers > 1
    for l in 1..layers {
        cmds.push(DrawCmd::Ring {
            id: format!("outer:sub_rule:{}", l),
            zone_id: "zone:methods".into(),
            cx,
            cy,
            r: r_in + (l as f64) * layer_h,
            stroke_width: 0.85,
            style: RingStyle::Solid,
            opacity: 0.62,
            fill_core: false,
        });
    }

    for (mi, method) in cf.methods.iter().enumerate() {
        let span = (weights[mi] / total_w) * 2.0 * PI;
        let sa = cur_a;
        let ea = cur_a + span;
        cur_a = ea;

        let mid_a = (sa + ea) * 0.5;
        let params_s = method
            .params
            .iter()
            .map(|p| format!("{} {}", p.ty, p.name))
            .collect::<Vec<_>>()
            .join(", ");
        let sig = format!("{} {}({})", method.return_type, method.name, params_s);

        // SKIMA-signature outer-rim small medallion marking each method's API port!
        let med_r = 22.0;
        let mx = cx + (r_out + med_r + 6.0) * mid_a.cos();
        let my = cy + (r_out + med_r + 6.0) * mid_a.sin();
        cmds.push(DrawCmd::RimMedallion {
            id: format!("rim_med:{}", method.id),
            zone_id: method.id.clone(),
            cx: mx,
            cy: my,
            r: med_r,
            tokens: encode_word(&method.name),
            plain_label: sig.clone(),
            is_public: method.visibility == Visibility::Public,
        });
        zones.push(ZoneHitbox {
            zone_id: method.id.clone(),
            kind: ZoneKind::Method,
            label: format!("最外円環 · {}()", method.name),
            plain_code: sig.clone(),
            jump_class: None,
        });

        // Pack method body lines into ruled sub-sectors inside this method's angular sector (inner -> outer)
        let lines = if method.body.is_empty() {
            vec![String::new()]
        } else {
            method.body.clone()
        };
        let per_layer = ((lines.len() + layers - 1) / layers).max(1);

        for (li, line) in lines.iter().enumerate() {
            let layer_idx = (li / per_layer).min(layers - 1);
            let slot_in_layer = li % per_layer;
            let count_in_this_layer = if layer_idx + 1 < layers {
                per_layer
            } else {
                lines.len().saturating_sub(layer_idx * per_layer).max(1)
            };
            let sub_span = span / (count_in_this_layer as f64);
            let l_sa = sa + (slot_in_layer as f64) * sub_span;
            let l_ea = l_sa + sub_span;
            let lr_in = r_in + (layer_idx as f64) * layer_h;
            let lr_out = lr_in + layer_h;

            let line_zone_id = format!("{}:L{}", method.id, li + 1);
            let tokens = if line.trim().is_empty() {
                Vec::new()
            } else {
                encode_line_text(line, known_types)
            };
            cmds.push(DrawCmd::ArcSector {
                id: format!("m_slot:{}:{}", method.id, li),
                zone_id: line_zone_id.clone(),
                cx,
                cy,
                r_inner: lr_in,
                r_outer: lr_out,
                start_angle: l_sa,
                end_angle: l_ea,
                tokens,
                plain_text: if line.is_empty() {
                    format!("{} (空行)", method.name)
                } else {
                    line.clone()
                },
                badge: format!("{}:L{}", method.name, li + 1),
            });
            zones.push(ZoneHitbox {
                zone_id: line_zone_id,
                kind: ZoneKind::MethodLine,
                label: format!("{} L{}", method.name, li + 1),
                plain_code: line.clone(),
                jump_class: None,
            });
        }
    }
}
