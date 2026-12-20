use crate::ir::GrimoireProject;
use crate::layout::build_class_scene;
use crate::rune::{encode_word, GlyphToken};
use crate::scene::ClassScene;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployClassNode {
    pub file_id: String,
    pub class_name: String,
    pub package: String,
    pub is_entry: bool,
    /// 0 = Main entry, 1 = Base classes, 2 = 1st-gen subclasses, 3+ = deeper inheritance
    pub depth: usize,
    pub cx: f64,
    pub cy: f64,
    /// Outer visual radius of this embedded class circle in the grand deployment canvas
    pub radius: f64,
    /// Uniform scale factor mapping `scene` (center `scene.center_x`, `scene.center_y`) to `radius`
    pub scale: f64,
    pub angle: f64,
    pub scene: ClassScene,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployAuxOrb {
    pub id: String,
    pub label: String,
    pub tokens: Vec<GlyphToken>,
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub filled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployPolygonEdge {
    pub id: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub is_star_backbone: bool,
    pub is_thick: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployLink {
    pub id: String,
    pub from_file_id: String,
    pub to_file_id: String,
    /// "extends" (radial double beam) or "uses" (sweeping astrolabe orbital arc)
    pub kind: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    /// Control point for quadratic Bezier sweeping arc (used when kind == "uses")
    pub ctrl_x: f64,
    pub ctrl_y: f64,
    pub tokens: Vec<GlyphToken>,
    pub plain_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployOrbitRing {
    pub id: String,
    pub r: f64,
    pub stroke_width: f64,
    pub dashed: bool,
    pub opacity: f64,
}

/// Local satellite arch ("衛星冠アーチ") framing only the protruding subclasses of a parent class
/// outside the tight Grand Outer Ring (eliminating empty 360° outer voids!).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeployCrownArc {
    pub id: String,
    pub cx: f64,
    pub cy: f64,
    pub orbit_r: f64,
    pub outer_r: f64,
    pub anchor_r: f64,
    pub start_angle: f64,
    pub end_angle: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentScene {
    pub width: f64,
    pub height: f64,
    pub center_x: f64,
    pub center_y: f64,
    pub project_name: String,
    pub grand_r_inner: f64,
    pub grand_r_outer: f64,
    pub grand_banner_tokens: Vec<GlyphToken>,
    pub grand_banner_plain: String,
    pub grand_rim_angles: Vec<f64>,
    pub orbit_rings: Vec<DeployOrbitRing>,
    pub crown_arcs: Vec<DeployCrownArc>,
    pub polygon_edges: Vec<DeployPolygonEdge>,
    pub links: Vec<DeployLink>,
    pub nodes: Vec<DeployClassNode>,
    pub aux_orbs: Vec<DeployAuxOrb>,
}

/// Computes inheritance tree depth for a class (`0` = entry, `1` = base class, `2` = child, ...).
fn inheritance_depth(project: &GrimoireProject, class_name: &str) -> usize {
    if class_name == project.entry_class {
        return 0;
    }
    let mut depth = 1;
    let mut visited = HashSet::new();
    visited.insert(class_name.to_string());
    let mut cur = project
        .files
        .iter()
        .find(|f| f.class_name == class_name)
        .and_then(|f| f.extends.clone());

    while let Some(parent) = cur {
        if !visited.insert(parent.clone()) {
            break;
        }
        if parent == project.entry_class {
            break;
        }
        if let Some(pf) = project.files.iter().find(|f| f.class_name == parent) {
            depth += 1;
            cur = pf.extends.clone();
        } else {
            break;
        }
    }
    depth
}

/// Chooses the star-polygon step `k` (`1 <= k < n/2`) so a `{n/k}` polygon circumscribed
/// around `r_in` has a clean symmetric vertex radius `r_in / cos(k*pi/n)` with ample room for
/// satellite circles!
fn choose_star_step(n: usize) -> usize {
    if n <= 4 {
        return 1;
    }
    let mut best_k = 1;
    let mut best_score = f64::INFINITY;
    for k in 1..=(n - 1) / 2 {
        let ratio = 1.0 / ((k as f64) * PI / (n as f64)).cos();
        let score = (ratio - 2.15).abs();
        if score < best_score {
            best_score = score;
            best_k = k;
        }
    }
    best_k
}

/// Estimates the outer structural radius of a single-class scene (including its outer rim medallions).
fn scene_visual_radius(scene: &ClassScene) -> f64 {
    (scene.width * 0.5 - 78.0).max(460.0)
}

/// Builds the Symmetric + Inheritance-Tree-Ordered "術式展開 (Grand Spell Deployment)" scene:
/// - Layer 0 (center): Entry class (`Main`)
/// - Layer 1 (base classes): Symmetric vertices of a regular polygon / star-polygon `{N/k}`
///   strictly circumscribed around `Main`
/// - Grand Outer Ring ("大外郭結界"): Hugs Layer 1 tightly with ZERO empty outer ring void!
/// - Layer 2+ (subclasses): Sprout radially OUTWARD past the Grand Outer Ring from their parent
///   class only, framed by a local celestial crown arch ("衛星冠アーチ") instead of a barren 360° ring!
pub fn build_deployment_scene(project: &GrimoireProject) -> DeploymentScene {
    let mut scenes_by_id: HashMap<String, ClassScene> = HashMap::new();
    for cf in &project.files {
        scenes_by_id.insert(cf.id.clone(), build_class_scene(project, &cf.id));
    }

    let entry_file = project
        .files
        .iter()
        .find(|f| f.class_name == project.entry_class || f.is_entry)
        .or_else(|| project.files.first())
        .expect("Project must contain at least one ClassFile");

    let entry_scene = scenes_by_id.get(&entry_file.id).unwrap();
    let entry_raw_r = scene_visual_radius(entry_scene);
    let r_main = 250.0;
    let entry_scale = r_main / entry_raw_r;

    let mut by_depth: HashMap<usize, Vec<usize>> = HashMap::new();
    for (idx, cf) in project.files.iter().enumerate() {
        if cf.id == entry_file.id {
            continue;
        }
        let d = inheritance_depth(project, &cf.class_name);
        by_depth.entry(d).or_default().push(idx);
    }

    let layer1_indices = by_depth.get(&1).cloned().unwrap_or_default();
    let n_base = layer1_indices.len();

    let mut stdlibs: Vec<String> = Vec::new();
    for cf in &project.files {
        for imp in &cf.imports {
            if imp.is_stdlib && !stdlibs.contains(&imp.target) {
                stdlibs.push(imp.target.clone());
            }
        }
    }
    if stdlibs.is_empty() {
        stdlibs.push("<stdio.h>".into());
    }

    let n_poly = if n_base == 0 {
        0
    } else if n_base < 3 {
        3
    } else {
        n_base
    };

    struct RelNode {
        file_idx: usize,
        depth: usize,
        dx: f64,
        dy: f64,
        radius: f64,
        angle: f64,
    }
    let mut rel_nodes: Vec<RelNode> = Vec::new();
    let mut node_pos_by_class: HashMap<String, (f64, f64, f64, f64, String)> = HashMap::new();

    let entry_idx = project
        .files
        .iter()
        .position(|f| f.id == entry_file.id)
        .unwrap_or(0);
    rel_nodes.push(RelNode {
        file_idx: entry_idx,
        depth: 0,
        dx: 0.0,
        dy: 0.0,
        radius: r_main,
        angle: -PI * 0.5,
    });
    node_pos_by_class.insert(
        entry_file.class_name.clone(),
        (0.0, 0.0, r_main, -PI * 0.5, entry_file.id.clone()),
    );

    let mut orbit_rings: Vec<DeployOrbitRing> = Vec::new();
    let mut rel_crown_arcs: Vec<DeployCrownArc> = Vec::new();
    let mut rel_poly_edges: Vec<DeployPolygonEdge> = Vec::new();
    let mut rel_aux_orbs: Vec<DeployAuxOrb> = Vec::new();

    // Track Layer 1's tight outer radius separately so the Grand Outer Ring hugs Layer 1 directly!
    let mut layer1_max_extent = r_main + 40.0;
    let grand_rim_angles: Vec<f64>;
    let sat1_base_r = if n_poly == 4 {
        106.0
    } else if n_poly >= 6 {
        112.0
    } else {
        126.0
    };

    if n_poly >= 3 {
        let star_k = choose_star_step(n_poly);
        let raw_poly_v = r_main / ((star_k as f64) * PI / (n_poly as f64)).cos();
        let r_poly_v = raw_poly_v.max(r_main + sat1_base_r + 36.0);

        let vertex_angles: Vec<f64> = (0..n_poly)
            .map(|i| -PI * 0.5 + (i as f64) * (2.0 * PI / (n_poly as f64)))
            .collect();
        grand_rim_angles = vertex_angles.clone();

        orbit_rings.push(DeployOrbitRing {
            id: "deploy:orbit:1".into(),
            r: r_poly_v,
            stroke_width: 1.5,
            dashed: false,
            opacity: 0.72,
        });
        orbit_rings.push(DeployOrbitRing {
            id: "deploy:orbit:1_inner".into(),
            r: r_main + 18.0,
            stroke_width: 0.9,
            dashed: true,
            opacity: 0.48,
        });

        for i in 0..n_poly {
            let j = (i + star_k) % n_poly;
            let a1 = vertex_angles[i];
            let a2 = vertex_angles[j];
            rel_poly_edges.push(DeployPolygonEdge {
                id: format!("poly:star:{}", i),
                x1: r_poly_v * a1.cos(),
                y1: r_poly_v * a1.sin(),
                x2: r_poly_v * a2.cos(),
                y2: r_poly_v * a2.sin(),
                is_star_backbone: true,
                is_thick: true,
            });
            if star_k > 1 {
                let next = (i + 1) % n_poly;
                let an = vertex_angles[next];
                rel_poly_edges.push(DeployPolygonEdge {
                    id: format!("poly:hull:{}", i),
                    x1: r_poly_v * a1.cos(),
                    y1: r_poly_v * a1.sin(),
                    x2: r_poly_v * an.cos(),
                    y2: r_poly_v * an.sin(),
                    is_star_backbone: false,
                    is_thick: false,
                });
            }
        }

        let slot_map: Vec<usize> = match n_base {
            1 => vec![0],
            2 => vec![1, 2],
            _ => (0..n_base).collect(),
        };

        let mut used_slots = HashSet::new();
        for (k, &file_idx) in layer1_indices.iter().enumerate() {
            let slot = slot_map[k];
            used_slots.insert(slot);
            let cf = &project.files[file_idx];
            let a = vertex_angles[slot];
            let richness = (cf.methods.len() + cf.fields.len()).min(10) as f64;
            let rad = sat1_base_r + richness * 1.8;
            let dx = r_poly_v * a.cos();
            let dy = r_poly_v * a.sin();
            rel_nodes.push(RelNode {
                file_idx,
                depth: 1,
                dx,
                dy,
                radius: rad,
                angle: a,
            });
            node_pos_by_class.insert(
                cf.class_name.clone(),
                (dx, dy, rad, a, cf.id.clone()),
            );
            layer1_max_extent = layer1_max_extent.max(r_poly_v + rad);
        }

        let mut std_idx = 0usize;
        for slot in 0..n_poly {
            if !used_slots.contains(&slot) {
                let a = vertex_angles[slot];
                let lbl = stdlibs
                    .get(std_idx)
                    .cloned()
                    .unwrap_or_else(|| "SEAL".to_string());
                std_idx += 1;
                let orb_r = 42.0;
                rel_aux_orbs.push(DeployAuxOrb {
                    id: format!("aux:vertex:{}", slot),
                    label: lbl.clone(),
                    tokens: encode_word(&lbl.replace(['<', '>'], "")),
                    cx: r_poly_v * a.cos(),
                    cy: r_poly_v * a.sin(),
                    r: orb_r,
                    filled: true,
                });
                layer1_max_extent = layer1_max_extent.max(r_poly_v + orb_r);
            }
        }
    } else {
        grand_rim_angles = (0..6).map(|i| -PI * 0.5 + (i as f64) * (PI / 3.0)).collect();
    }

    // =========================================================================
    // TIGHT GRAND OUTER BOUNDARY SEAL ("密着大外郭結界") — hugs Layer 1 directly!
    // =========================================================================
    let grand_r_inner = layer1_max_extent + 36.0;
    let grand_r_outer = grand_r_inner + 44.0;

    // Track exact relative bounding box around Main = (0, 0) including any protruding subclass crowns!
    let grand_decor_outer = grand_r_outer + 26.0;
    let mut min_x = -grand_decor_outer;
    let mut max_x = grand_decor_outer;
    let mut min_y = -grand_decor_outer;
    let mut max_y = grand_decor_outer;

    let mut include_circle_bounds = |dx: f64, dy: f64, r: f64| {
        min_x = min_x.min(dx - r);
        max_x = max_x.max(dx + r);
        min_y = min_y.min(dy - r);
        max_y = max_y.max(dy + r);
    };

    // =========================================================================
    // LAYER 2+ (PROTRUDING INHERITANCE SPROUTS — NO FULL RING!)
    // Subclasses pierce past `grand_r_outer` directly from their parent class,
    // framed by a compact local Crown Arch ("衛星冠アーチ")!
    // =========================================================================
    let max_depth = by_depth.keys().copied().max().unwrap_or(1);
    let mut prev_crown_outer = grand_r_outer;

    for depth in 2..=max_depth {
        let Some(indices) = by_depth.get(&depth) else {
            continue;
        };
        if indices.is_empty() {
            continue;
        }
        let sat_r = (sat1_base_r * 0.84_f64.powi((depth - 1) as i32)).max(88.0);
        // Place protruding subclasses cleanly outside the Grand Outer Ring (or previous sibling layer)
        let crown_orbit_r = prev_crown_outer + sat_r + 50.0;

        let mut by_parent: HashMap<String, Vec<usize>> = HashMap::new();
        for &fi in indices {
            let p = project.files[fi]
                .extends
                .clone()
                .unwrap_or_else(|| entry_file.class_name.clone());
            by_parent.entry(p).or_default().push(fi);
        }

        // Deterministic ordering by parent name
        let mut parent_entries: Vec<(String, Vec<usize>)> = by_parent.into_iter().collect();
        parent_entries.sort_by(|a, b| a.0.cmp(&b.0));

        for (parent_name, child_indices) in parent_entries {
            let parent_angle = node_pos_by_class
                .get(&parent_name)
                .map(|p| p.3)
                .unwrap_or(-PI * 0.5);
            let m = child_indices.len();
            let fan_step = ((sat_r * 2.38) / crown_orbit_r).clamp(0.22, 0.44);

            let mut min_child_a = f64::INFINITY;
            let mut max_child_a = f64::NEG_INFINITY;

            for (ci, file_idx) in child_indices.into_iter().enumerate() {
                let cf = &project.files[file_idx];
                let offset = (ci as f64 - (m as f64 - 1.0) * 0.5) * fan_step;
                let a = parent_angle + offset;
                min_child_a = min_child_a.min(a);
                max_child_a = max_child_a.max(a);

                let dx = crown_orbit_r * a.cos();
                let dy = crown_orbit_r * a.sin();
                rel_nodes.push(RelNode {
                    file_idx,
                    depth,
                    dx,
                    dy,
                    radius: sat_r,
                    angle: a,
                });
                node_pos_by_class.insert(
                    cf.class_name.clone(),
                    (dx, dy, sat_r, a, cf.id.clone()),
                );
                include_circle_bounds(dx, dy, sat_r + 28.0);
            }

            // Only emit a clean dashed sibling arc when 2+ subclasses share this parent!
            if m >= 2 {
                rel_crown_arcs.push(DeployCrownArc {
                    id: format!("crown:{}:{}", depth, parent_name),
                    cx: 0.0,
                    cy: 0.0,
                    orbit_r: crown_orbit_r,
                    outer_r: crown_orbit_r,
                    anchor_r: prev_crown_outer,
                    start_angle: min_child_a,
                    end_angle: max_child_a,
                });
            }
        }

        prev_crown_outer = crown_orbit_r + sat_r;
    }

    // Center the canvas tightly around the true bounding box (Main + tight Grand Ring + local Crowns!)
    let pad = 64.0;
    let width = ((max_x - min_x) + pad * 2.0).max(1280.0);
    let height = ((max_y - min_y) + pad * 2.0).max(1280.0);
    let cx = -min_x + pad + (width - ((max_x - min_x) + pad * 2.0)) * 0.5;
    let cy = -min_y + pad + (height - ((max_y - min_y) + pad * 2.0)) * 0.5;

    // Build dependency & inheritance links
    let mut links: Vec<DeployLink> = Vec::new();
    let mut seen_use_pairs: HashSet<(String, String)> = HashSet::new();

    for cf in &project.files {
        let Some(&(fx, fy, fr, _, ref f_id)) = node_pos_by_class.get(&cf.class_name) else {
            continue;
        };

        // Inheritance link (`extends`): crisp radial double beam piercing from Parent -> Child
        if let Some(parent_name) = &cf.extends {
            if let Some(&(px, py, pr, _, ref p_id)) = node_pos_by_class.get(parent_name) {
                let vx = fx - px;
                let vy = fy - py;
                let dist = vx.hypot(vy).max(1.0);
                let ux = vx / dist;
                let uy = vy / dist;
                let sx = cx + px + ux * pr;
                let sy = cy + py + uy * pr;
                let ex = cx + fx - ux * fr;
                let ey = cy + fy - uy * fr;
                let label = format!("extends {}", parent_name);
                links.push(DeployLink {
                    id: format!("link:extends:{}:{}", cf.class_name, parent_name),
                    from_file_id: p_id.clone(),
                    to_file_id: f_id.clone(),
                    kind: "extends".into(),
                    x1: sx,
                    y1: sy,
                    x2: ex,
                    y2: ey,
                    ctrl_x: 0.5 * (sx + ex),
                    ctrl_y: 0.5 * (sy + ey),
                    tokens: encode_word(&label),
                    plain_label: label,
                });
            }
        }

        // Import / usage links: symmetric sweeping astrolabe arcs
        for imp in &cf.imports {
            if imp.is_stdlib {
                continue;
            }
            let target_cls = imp.target.rsplit('.').next().unwrap_or(&imp.target);
            if target_cls == cf.class_name {
                continue;
            }
            if cf.extends.as_deref() == Some(target_cls) {
                continue;
            }
            if let Some(&(tx, ty, tr, _, ref t_id)) = node_pos_by_class.get(target_cls) {
                let pair_key = (f_id.clone(), t_id.clone());
                if !seen_use_pairs.insert(pair_key) {
                    continue;
                }
                let vx = tx - fx;
                let vy = ty - fy;
                let dist = vx.hypot(vy).max(1.0);
                let ux = vx / dist;
                let uy = vy / dist;
                let sx = cx + fx + ux * fr;
                let sy = cy + fy + uy * fr;
                let ex = cx + tx - ux * tr;
                let ey = cy + ty - uy * tr;
                let mid_x = 0.5 * (sx + ex);
                let mid_y = 0.5 * (sy + ey);
                let arch = (dist * 0.14).clamp(28.0, 110.0);
                let nx = -uy;
                let ny = ux;
                let label = format!("invoke {}", target_cls);
                links.push(DeployLink {
                    id: format!("link:uses:{}:{}", cf.class_name, target_cls),
                    from_file_id: f_id.clone(),
                    to_file_id: t_id.clone(),
                    kind: "uses".into(),
                    x1: sx,
                    y1: sy,
                    x2: ex,
                    y2: ey,
                    ctrl_x: mid_x + nx * arch,
                    ctrl_y: mid_y + ny * arch,
                    tokens: encode_word(&label),
                    plain_label: label,
                });
            }
        }
    }

    let nodes: Vec<DeployClassNode> = rel_nodes
        .into_iter()
        .map(|rn| {
            let cf = &project.files[rn.file_idx];
            let sc = scenes_by_id.remove(&cf.id).unwrap();
            let raw_r = scene_visual_radius(&sc);
            let scale = if rn.depth == 0 {
                entry_scale
            } else {
                rn.radius / raw_r
            };
            DeployClassNode {
                file_id: cf.id.clone(),
                class_name: cf.class_name.clone(),
                package: cf.package.clone(),
                is_entry: rn.depth == 0,
                depth: rn.depth,
                cx: cx + rn.dx,
                cy: cy + rn.dy,
                radius: rn.radius,
                scale,
                angle: rn.angle,
                scene: sc,
            }
        })
        .collect();

    let polygon_edges: Vec<DeployPolygonEdge> = rel_poly_edges
        .into_iter()
        .map(|e| DeployPolygonEdge {
            x1: cx + e.x1,
            y1: cy + e.y1,
            x2: cx + e.x2,
            y2: cy + e.y2,
            ..e
        })
        .collect();

    let aux_orbs: Vec<DeployAuxOrb> = rel_aux_orbs
        .into_iter()
        .map(|o| DeployAuxOrb {
            cx: cx + o.cx,
            cy: cy + o.cy,
            ..o
        })
        .collect();

    let crown_arcs: Vec<DeployCrownArc> = rel_crown_arcs
        .into_iter()
        .map(|ca| DeployCrownArc { cx, cy, ..ca })
        .collect();

    let total_invariants: usize = project.files.iter().map(|f| f.invariants.len()).sum();
    let total_methods: usize = project.files.iter().map(|f| f.methods.len()).sum();
    let grand_banner_plain = format!(
        "MAGIE {}   ENTRY {}   CLASSES {}   METHODS {}   CONTRACTS {}",
        project.name,
        project.entry_class,
        project.files.len(),
        total_methods,
        total_invariants
    );
    let grand_banner_tokens = encode_word(&grand_banner_plain);

    DeploymentScene {
        width,
        height,
        center_x: cx,
        center_y: cy,
        project_name: project.name.clone(),
        grand_r_inner,
        grand_r_outer,
        grand_banner_tokens,
        grand_banner_plain,
        grand_rim_angles,
        orbit_rings,
        crown_arcs,
        polygon_edges,
        links,
        nodes,
        aux_orbs,
    }
}
