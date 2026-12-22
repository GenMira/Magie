use crate::c_gen::collect_all_types;
use crate::ir::{GrimoireProject, PlaneKind, Visibility};
use crate::parser::format_method_signature;
use crate::rune::{encode_line_text, encode_word, kw_token, op_token, GlyphKind, GlyphToken};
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

/// Circular obstacle (Moon Struct or Constructor Small Circle) expressed relative to the
/// main magic circle center `(0, 0)` so ring text & hexagram runes wrap cleanly around it.
#[derive(Debug, Clone, Copy)]
struct ObstacleCircle {
    dx: f64,
    dy: f64,
    r: f64,
}

/// Computes merged forbidden angular intervals inside `[start_angle, start_angle + 2π]`
/// where any circular obstacle intersects the concentric ring band `[r_in, r_out]`.
fn compute_blocked_intervals(
    obstacles: &[ObstacleCircle],
    r_in: f64,
    r_out: f64,
    start_angle: f64,
) -> Vec<(f64, f64)> {
    let end_limit = start_angle + 2.0 * PI;
    let mut raw: Vec<(f64, f64)> = Vec::new();
    let r_mid = 0.5 * (r_in + r_out);

    for obs in obstacles {
        let d = obs.dx.hypot(obs.dy);
        if d < 1e-6 {
            continue;
        }
        let alpha = obs.dy.atan2(obs.dx);
        let r_tan = (d * d - obs.r * obs.r).max(0.0).sqrt().clamp(r_in, r_out);
        let mut delta_max = 0.0_f64;

        for r in [r_in, r_mid, r_out, r_tan] {
            if d + r <= obs.r {
                delta_max = PI;
                break;
            }
            if (d - r).abs() >= obs.r {
                continue;
            }
            let cos_val = ((r * r + d * d - obs.r * obs.r) / (2.0 * r * d)).clamp(-1.0, 1.0);
            delta_max = delta_max.max(cos_val.acos());
        }

        if delta_max <= 1e-5 {
            continue;
        }
        if delta_max >= PI - 1e-4 {
            return vec![(start_angle, end_limit)];
        }

        let s = start_angle + (alpha - delta_max - start_angle).rem_euclid(2.0 * PI);
        let e = s + 2.0 * delta_max;
        if e <= end_limit {
            raw.push((s, e));
        } else {
            raw.push((s, end_limit));
            raw.push((start_angle, e - 2.0 * PI));
        }
    }

    if raw.is_empty() {
        return raw;
    }
    raw.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(raw.len());
    for (s, e) in raw {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 + 0.015 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

/// Subtracts sorted blocked intervals from `[lo, hi]` to return all obstacle-free sub-intervals.
fn subtract_blocked(lo: f64, hi: f64, blocked: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if hi <= lo {
        return Vec::new();
    }
    let mut cur = lo;
    let mut out = Vec::new();
    for &(bs, be) in blocked {
        if be <= cur {
            continue;
        }
        if bs >= hi {
            break;
        }
        if bs > cur {
            out.push((cur, bs.min(hi)));
        }
        cur = cur.max(be);
        if cur >= hi {
            break;
        }
    }
    if cur < hi {
        out.push((cur, hi));
    }
    out
}

/// Finds the longest obstacle-free parameter interval `[t_start, t_end]` along a line segment
/// `P(t) = P1 + t * (P2 - P1)` within `[0.13, 0.87]`, avoiding all circular obstacles.
fn best_free_line_interval(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    obstacles: &[ObstacleCircle],
) -> (f64, f64) {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let a = vx * vx + vy * vy;
    if a < 1e-6 {
        return (0.15, 0.85);
    }

    let mut blocked: Vec<(f64, f64)> = Vec::new();
    for obs in obstacles {
        let fx = x1 - obs.dx;
        let fy = y1 - obs.dy;
        let b = 2.0 * (fx * vx + fy * vy);
        let c = fx * fx + fy * fy - obs.r * obs.r;
        let disc = b * b - 4.0 * a * c;
        if disc > 0.0 {
            let sq = disc.sqrt();
            let t0 = (-b - sq) / (2.0 * a);
            let t1 = (-b + sq) / (2.0 * a);
            if t1 > 0.0 && t0 < 1.0 {
                blocked.push((t0.clamp(0.0, 1.0), t1.clamp(0.0, 1.0)));
            }
        }
    }
    blocked.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));

    let free = subtract_blocked(0.13, 0.87, &blocked);
    free.into_iter()
        .max_by(|p, q| {
            (p.1 - p.0)
                .partial_cmp(&(q.1 - q.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or((0.15, 0.85))
}

fn token_weight(tok: &GlyphToken) -> f64 {
    match tok.kind {
        GlyphKind::Space => 0.46,
        GlyphKind::Operator | GlyphKind::Keyword => 1.72,
        GlyphKind::Punct => 0.82,
        GlyphKind::Rune | GlyphKind::Digit | GlyphKind::StringBody => 0.96,
    }
}

fn tokens_weight_sum(tokens: &[GlyphToken]) -> f64 {
    if tokens.is_empty() {
        return 3.4; // Crisp clickable width for a newly inserted blank slot (◇)
    }
    let body: f64 = tokens.iter().map(token_weight).sum();
    body * 1.12 + 1.15 // Include symmetric breathing room around neighboring delimiters
}

enum StreamItem {
    Delimiter {
        id: String,
        zone_id: String,
        glyph_key: String,
        is_major: bool,
        anchor_method_idx: Option<usize>,
    },
    Segment {
        id: String,
        zone_id: String,
        tokens: Vec<GlyphToken>,
        plain_text: String,
        badge: String,
        is_section_header: bool,
        is_error: bool,
        source_line: Option<usize>,
    },
}

impl StreamItem {
    fn weight_units(&self) -> f64 {
        match self {
            StreamItem::Delimiter { is_major, .. } => {
                if *is_major {
                    2.65
                } else {
                    1.65
                }
            }
            StreamItem::Segment { tokens, .. } => tokens_weight_sum(tokens),
        }
    }
}

/// Atomic group of stream items (e.g. `[❖, MethodName]` or `[◈, Statement]`) that wraps as
/// a single indivisible unit around circular obstacles and track boundaries (typographic orphan prevention).
struct StreamGroup {
    items: Vec<StreamItem>,
}

impl StreamGroup {
    fn weight_units(&self) -> f64 {
        self.items.iter().map(|i| i.weight_units()).sum()
    }
}

enum PlacedItem {
    Delimiter {
        track: usize,
        angle: f64,
        id: String,
        zone_id: String,
        glyph_key: String,
        is_major: bool,
    },
    Segment {
        track: usize,
        start_angle: f64,
        end_angle: f64,
        id: String,
        zone_id: String,
        tokens: Vec<GlyphToken>,
        plain_text: String,
        badge: String,
        is_section_header: bool,
        is_error: bool,
        source_line: Option<usize>,
    },
    Tail {
        track: usize,
        start_angle: f64,
        end_angle: f64,
    },
}

struct PackedRingPlan {
    num_tracks: usize,
    font_size: f64,
    placed: Vec<PlacedItem>,
    method_anchor_angles: Vec<Option<f64>>,
}

/// Hybrid continuous ring packer with circular obstacle text-wrap:
/// 1. Computes obstacle-free angular arcs on each concentric track via exact circle-circle intersection.
/// 2. Gently auto-sizes font within `[min_font, max_font]` based on actual usable (unblocked) circumference.
/// 3. Automatically skips across obstacles (like text wrapping around an image in a document!) and
///    wraps onto the next concentric track when a track fills up.
/// 4. Fills remaining unobstructed tail gaps with `TailArc` astronomical ornaments.
#[allow(clippy::too_many_arguments)]
fn plan_packed_ring(
    groups: Vec<StreamGroup>,
    track_radii: impl Fn(usize) -> (f64, f64),
    obstacles: &[ObstacleCircle],
    start_angle: f64,
    min_font: f64,
    base_font: f64,
    max_font: f64,
    max_tracks: usize,
    method_count: usize,
) -> PackedRingPlan {
    let end_limit = start_angle + 2.0 * PI;
    let (r0_in, r0_out) = track_radii(0);
    let r0_mid = 0.5 * (r0_in + r0_out);
    let blocked0 = compute_blocked_intervals(obstacles, r0_in, r0_out, start_angle);

    if groups.is_empty() {
        let mut placed = Vec::new();
        for (fs, fe) in subtract_blocked(start_angle, end_limit, &blocked0) {
            if fe - fs > 0.05 {
                placed.push(PlacedItem::Tail {
                    track: 0,
                    start_angle: fs,
                    end_angle: fe,
                });
            }
        }
        return PackedRingPlan {
            num_tracks: 1,
            font_size: base_font,
            placed,
            method_anchor_angles: vec![None; method_count],
        };
    }

    let total_units: f64 = groups.iter().map(|g| g.weight_units()).sum();
    let blocked0_angle: f64 = blocked0.iter().map(|(s, e)| e - s).sum();
    let usable0_angle = (2.0 * PI - blocked0_angle).max(0.6);
    let track0_usable_px = usable0_angle * r0_mid * 0.94;

    // Also compute total usable capacity across all `max_tracks` so dense rings (e.g. a 5-line Constructor)
    // automatically scale down slightly rather than ever overflowing the final track!
    let mut total_cap_px = 0.0;
    for t in 0..max_tracks {
        let (ri, ro) = track_radii(t);
        let rm = (0.5 * (ri + ro)).max(24.0);
        let bl = compute_blocked_intervals(obstacles, ri, ro, start_angle);
        let bl_a: f64 = bl.iter().map(|(s, e)| e - s).sum();
        total_cap_px += (2.0 * PI - bl_a).max(0.4) * rm * 0.84;
    }

    let ideal_single_ring_font = track0_usable_px / total_units.max(1.0);
    let multi_track_fit_font = total_cap_px / total_units.max(1.0);
    let font_size = if ideal_single_ring_font >= min_font {
        ideal_single_ring_font.min(max_font)
    } else {
        base_font.min(multi_track_fit_font.max(4.6))
    };

    let mut placed: Vec<PlacedItem> = Vec::new();
    let mut method_anchor_angles: Vec<Option<f64>> = vec![None; method_count];
    let mut track: usize = 0;
    let mut cur_a = start_angle;
    let max_a = end_limit - 0.02;

    let mut cur_blocked = blocked0;

    let advance_past_obstacles =
        |cur: &mut f64, span: f64, blocked: &[(f64, f64)], tr: usize, out: &mut Vec<PlacedItem>| {
            loop {
                let mut jumped = false;
                for &(bs, be) in blocked {
                    // Overlap check between [*cur, *cur + span] and [bs, be]
                    if *cur < be && (*cur + span) > bs {
                        if bs - *cur > 0.06 {
                            out.push(PlacedItem::Tail {
                                track: tr,
                                start_angle: *cur,
                                end_angle: bs,
                            });
                        }
                        *cur = be + 0.01;
                        jumped = true;
                        break;
                    }
                }
                if !jumped {
                    break;
                }
            }
        };

    for group in groups {
        let mut r_mid = {
            let (ri, ro) = track_radii(track);
            (0.5 * (ri + ro)).max(26.0)
        };
        let mut group_span = (group.weight_units() * font_size) / r_mid;

        // First wrap/skip across any obstacle that intersects this group on the current track
        advance_past_obstacles(&mut cur_a, group_span, &cur_blocked, track, &mut placed);

        // If skipping pushed us past 360°, wrap seamlessly to the next concentric track!
        if cur_a + group_span > max_a && track + 1 < max_tracks {
            for (fs, fe) in subtract_blocked(cur_a, end_limit, &cur_blocked) {
                if fe - fs > 0.06 {
                    placed.push(PlacedItem::Tail {
                        track,
                        start_angle: fs,
                        end_angle: fe,
                    });
                }
            }
            track += 1;
            cur_a = start_angle;
            let (ri, ro) = track_radii(track);
            r_mid = (0.5 * (ri + ro)).max(26.0);
            cur_blocked = compute_blocked_intervals(obstacles, ri, ro, start_angle);
            group_span = (group.weight_units() * font_size) / r_mid;
            advance_past_obstacles(&mut cur_a, group_span, &cur_blocked, track, &mut placed);
        }

        // Compute scale factor only if this single group is wider than the remaining free gap
        let next_obstacle_start = cur_blocked
            .iter()
            .find(|&&(bs, _)| bs > cur_a)
            .map(|&(bs, _)| bs)
            .unwrap_or(max_a);
        let available_span = (next_obstacle_start - cur_a).max(0.05);
        let compress = if group_span > available_span {
            available_span / group_span
        } else {
            1.0
        };

        for item in group.items {
            let span = ((item.weight_units() * font_size) / r_mid) * compress;
            let item_start = cur_a;
            let item_end = (cur_a + span).min(end_limit - 0.01);
            cur_a = item_end;

            match item {
                StreamItem::Delimiter {
                    id,
                    zone_id,
                    glyph_key,
                    is_major,
                    anchor_method_idx,
                } => {
                    let mid = 0.5 * (item_start + item_end);
                    if let Some(mi) = anchor_method_idx {
                        if mi < method_anchor_angles.len() && method_anchor_angles[mi].is_none() {
                            method_anchor_angles[mi] = Some(mid);
                        }
                    }
                    placed.push(PlacedItem::Delimiter {
                        track,
                        angle: mid,
                        id,
                        zone_id,
                        glyph_key,
                        is_major,
                    });
                }
                StreamItem::Segment {
                    id,
                    zone_id,
                    tokens,
                    plain_text,
                    badge,
                    is_section_header,
                    is_error,
                    source_line,
                } => {
                    placed.push(PlacedItem::Segment {
                        track,
                        start_angle: item_start,
                        end_angle: item_end,
                        id,
                        zone_id,
                        tokens,
                        plain_text,
                        badge,
                        is_section_header,
                        is_error,
                        source_line,
                    });
                }
            }
        }
    }

    // Fill unused unobstructed tail arc(s) on the final active track
    for (fs, fe) in subtract_blocked(cur_a, end_limit, &cur_blocked) {
        if fe - fs > 0.06 {
            placed.push(PlacedItem::Tail {
                track,
                start_angle: fs,
                end_angle: fe,
            });
        }
    }

    PackedRingPlan {
        num_tracks: track + 1,
        font_size,
        placed,
        method_anchor_angles,
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_packed_ring(
    plan: PackedRingPlan,
    prefix: &str,
    zone_fallback: &str,
    cx: f64,
    cy: f64,
    track_radii: impl Fn(usize) -> (f64, f64),
    cmds: &mut Vec<DrawCmd>,
) {
    for (idx, item) in plan.placed.into_iter().enumerate() {
        match item {
            PlacedItem::Tail {
                track,
                start_angle,
                end_angle,
            } => {
                let (r_in, r_out) = track_radii(track);
                cmds.push(DrawCmd::TailArc {
                    id: format!("{}:tail:{}:{}", prefix, track, idx),
                    zone_id: zone_fallback.to_string(),
                    cx,
                    cy,
                    r_inner: r_in,
                    r_outer: r_out,
                    start_angle,
                    end_angle,
                });
            }
            PlacedItem::Delimiter {
                track,
                angle,
                id,
                zone_id,
                glyph_key,
                is_major,
            } => {
                let (r_in, r_out) = track_radii(track);
                cmds.push(DrawCmd::DelimiterGlyph {
                    id,
                    zone_id,
                    cx,
                    cy,
                    r_inner: r_in,
                    r_outer: r_out,
                    angle,
                    glyph_key,
                    is_major,
                    size: if is_major {
                        plan.font_size * 1.45
                    } else {
                        plan.font_size * 1.05
                    },
                });
            }
            PlacedItem::Segment {
                track,
                start_angle,
                end_angle,
                id,
                zone_id,
                tokens,
                plain_text,
                badge,
                is_section_header,
                is_error,
                source_line,
            } => {
                let (r_in, r_out) = track_radii(track);
                cmds.push(DrawCmd::ArcSector {
                    id,
                    zone_id,
                    cx,
                    cy,
                    r_inner: r_in,
                    r_outer: r_out,
                    start_angle,
                    end_angle,
                    tokens,
                    plain_text,
                    badge,
                    font_size: plan.font_size,
                    is_section_header,
                    is_error,
                    source_line,
                    draw_start_divider: false,
                });
            }
        }
    }
}

/// Builds the SKIMA-inspired 1-Plane = 1-Class magic circle scene with continuous
/// delimiter-packed rune streams AND automatic text-wrap around Moon Structs & Constructor!
pub fn build_class_scene(project: &GrimoireProject, file_id: &str) -> ClassScene {
    let cf = project
        .files
        .iter()
        .find(|f| f.id == file_id || f.class_name == file_id)
        .or_else(|| project.files.first())
        .expect("Project must contain at least one ClassFile");

    let known_types = collect_all_types(project);

    // =========================================================================
    // EXACT SACRED GEOMETRY CONSTANTS (0.00px tangency error!)
    // - Main Circle (`r_core = 196.0`): ALL 6 inner hexagram edges are tangent!
    // - Hexagram ribbon (`w = 10.5`):
    //     Inner mitered triangles: inradius = 196.0, vertex radius = 392.0
    //     Centerline triangles:    inradius = 206.5, vertex radius = 413.0
    //     Outer mitered triangles: inradius = 217.0, vertex radius = 434.0
    // - Outermost Ring inner border (`r_outer_in = 434.0`): ALL 6 outer hexagram tips kiss it!
    // - Intermediate Ring ("副円", `r_sub_in = 280.0`, `r_sub_out = 328.0`, exact mid = `304.0`):
    //     Sits halfway between Main Circle & Outermost Ring.
    // - Moon Struct ("副円の月"): centered ON `r_sub_mid = 304.0` along the 60° hexagram axes,
    //     with exact radius `r_moon = (392.0 - 304.0) * sin(30°) = 44.0` so it is simultaneously
    //     centered on the Intermediate Ring AND tangent to both enclosing inner hexagram edges!
    // - Constructor Small Circle ("小円"): centered at `dist = (196.0 + 434.0)/2 = 315.0`,
    //     radius `r_ctor = (434.0 - 196.0)/2 = 119.0`, simultaneously tangent to BOTH `r_core`
    //     and `r_outer_in`!
    // =========================================================================
    let r_core = 196.0;
    let hex_half_w = 10.5;
    let r_hex_inner_v = r_core * 2.0; // 392.0 (inradius = 196.0 = r_core!)
    let r_hex_mid_v = (r_core + hex_half_w) * 2.0; // 413.0 (centerline for runes)
    let r_hex_outer_v = (r_core + 2.0 * hex_half_w) * 2.0; // 434.0 (outer tips!)
    let r_outer_in = r_hex_outer_v; // Exact 0.00px coincidence with hexagram vertices!

    let r_sub_in = 280.0;
    let r_sub_out = 328.0;
    let r_sub_mid = 0.5 * (r_sub_in + r_sub_out); // 304.0

    // =========================================================================
    // 0. PRE-COMPUTE OBSTACLE CIRCLES (Moon Structs + Constructor Small Circle)
    //    so EVERY concentric ring & hexagram edge wraps text cleanly around them!
    // =========================================================================
    // Moon Structs sit directly ON the 60° hexagram vertex axes (avoiding PI/3 where Constructor sits)
    let moon_angles = [
        -5.0 * PI / 6.0,
        -PI / 6.0,
        -PI / 2.0,
        5.0 * PI / 6.0,
        PI / 2.0,
    ];
    let r_moon_orbit = r_sub_mid; // 304.0 (centered cleanly ON the Intermediate Ring!)
    let r_moon = (r_hex_inner_v - r_moon_orbit) * 0.5; // 44.0 (exact tangency to both hexagram sides!)

    let mut moon_positions: Vec<(f64, f64)> = Vec::with_capacity(cf.structs.len());
    let mut ring_obstacles: Vec<ObstacleCircle> = Vec::new();
    let mut hex_obstacles: Vec<ObstacleCircle> = Vec::new();

    for i in 0..cf.structs.len() {
        let ma = moon_angles[i % moon_angles.len()];
        let dx = r_moon_orbit * ma.cos();
        let dy = r_moon_orbit * ma.sin();
        moon_positions.push((dx, dy));
        ring_obstacles.push(ObstacleCircle {
            dx,
            dy,
            r: r_moon + 12.0,
        });
        // Moon is already tangent to inner hexagram edge (`44px`), 10.5px clear of centerline (`54.5px`)
        hex_obstacles.push(ObstacleCircle {
            dx,
            dy,
            r: r_moon + 3.0,
        });
    }

    // Constructor small circle ("小円"): exact tangency to BOTH Main Circle (196) and Outermost Ring (434)!
    let ctor_geom = cf.constructor.as_ref().map(|_| {
        let ctor_angle = PI / 3.0; // Exact 5 o'clock hexagram symmetry axis (60°)
        let r_ctor = 0.5 * (r_outer_in - r_core); // 119.0
        let dist = 0.5 * (r_outer_in + r_core); // 315.0 (inner = 196.0, outer = 434.0!)
        let dx = dist * ctor_angle.cos();
        let dy = dist * ctor_angle.sin();
        ring_obstacles.push(ObstacleCircle {
            dx,
            dy,
            r: r_ctor + 12.0,
        });
        hex_obstacles.push(ObstacleCircle {
            dx,
            dy,
            r: r_ctor + 10.0,
        });
        (dx, dy, r_ctor)
    });

    // Pre-plan the Outermost Methods Ring (with obstacle avoidance!) so we know exact canvas size
    let outer_track_h = 38.0;
    let mut method_groups: Vec<StreamGroup> = Vec::new();
    let mut method_sigs: Vec<String> = Vec::with_capacity(cf.methods.len());
    let mut pending_method_zones: Vec<ZoneHitbox> = Vec::new();

    for (mi, method) in cf.methods.iter().enumerate() {
        let params_s = method
            .params
            .iter()
            .map(|p| format!("{} {}", p.ty, p.name))
            .collect::<Vec<_>>()
            .join(", ");
        let sig = if cf.kind == PlaneKind::Interface || method.source_start_line != 0 {
            format_method_signature(cf, method)
        } else {
            format!("{} {}({})", method.return_type, method.name, params_s)
        };
        method_sigs.push(sig.clone());
        let header_error = method
            .parse_errors
            .iter()
            .find(|e| e.body_index == usize::MAX);

        // Atomic group: `[❖ MajorDelimiter, MethodNameHeader]`
        method_groups.push(StreamGroup {
            items: vec![
                StreamItem::Delimiter {
                    id: format!("m_sep_major:{}", method.id),
                    zone_id: method.id.clone(),
                    glyph_key: "sep.section".into(),
                    is_major: true,
                    anchor_method_idx: Some(mi),
                },
                StreamItem::Segment {
                    id: format!("m_hdr:{}", method.id),
                    zone_id: method.id.clone(),
                    tokens: if let Some(error) = header_error {
                        encode_word(&error.text)
                    } else if cf.kind == PlaneKind::Interface {
                        encode_word(&sig)
                    } else {
                        encode_word(&method.name)
                    },
                    plain_text: sig.clone(),
                    badge: method.name.clone(),
                    is_section_header: true,
                    is_error: header_error.is_some(),
                    source_line: (method.source_start_line != 0)
                        .then_some(method.source_start_line),
                },
            ],
        });
        pending_method_zones.push(ZoneHitbox {
            zone_id: method.id.clone(),
            kind: ZoneKind::Method,
            label: format!("最外円環 · {}()", method.name),
            plain_code: sig,
            jump_class: None,
        });

        if cf.kind == PlaneKind::Interface {
            continue;
        }
        let lines = if method.body.is_empty() {
            vec![String::new()]
        } else {
            method.body.clone()
        };
        for (li, line) in lines.iter().enumerate() {
            let line_zone_id = format!("{}:L{}", method.id, li + 1);
            let is_error = method.parse_errors.iter().any(|e| e.body_index == li);
            let tokens = if is_error {
                encode_word(line)
            } else if line.trim().is_empty() {
                Vec::new()
            } else {
                encode_line_text(line, &known_types)
            };
            // Atomic group: `[◈ StmtDelimiter, StatementSegment]`
            method_groups.push(StreamGroup {
                items: vec![
                    StreamItem::Delimiter {
                        id: format!("m_sep_stmt:{}:{}", method.id, li),
                        zone_id: line_zone_id.clone(),
                        glyph_key: "sep.stmt".into(),
                        is_major: false,
                        anchor_method_idx: None,
                    },
                    StreamItem::Segment {
                        id: format!("m_slot:{}:{}", method.id, li),
                        zone_id: line_zone_id.clone(),
                        tokens,
                        plain_text: if line.is_empty() {
                            format!("{} (空行)", method.name)
                        } else {
                            line.clone()
                        },
                        badge: format!("{}:L{}", method.name, li + 1),
                        is_section_header: false,
                        is_error,
                        source_line: method.line_map.get(li).copied().filter(|&line| line != 0),
                    },
                ],
            });
            pending_method_zones.push(ZoneHitbox {
                zone_id: line_zone_id,
                kind: ZoneKind::MethodLine,
                label: format!("{} L{}", method.name, li + 1),
                plain_code: line.clone(),
                jump_class: None,
            });
        }
    }

    let outer_track_radii = |track: usize| {
        let r_in = r_outer_in + (track as f64) * outer_track_h;
        (r_in, r_in + outer_track_h)
    };
    let outer_plan = plan_packed_ring(
        method_groups,
        outer_track_radii,
        &ring_obstacles,
        -PI * 0.5,
        10.2,
        11.6,
        13.6,
        6,
        cf.methods.len(),
    );
    let outer_tracks = outer_plan.num_tracks;
    let r_outer_out = r_outer_in + (outer_tracks as f64) * outer_track_h;

    let canvas_dim = ((r_outer_out + 115.0) * 2.0).max(1280.0);
    let cx = canvas_dim / 2.0;
    let cy = canvas_dim / 2.0;

    let mut cmds: Vec<DrawCmd> = Vec::new();
    let mut zones: Vec<ZoneHitbox> = Vec::new();

    // =========================================================================
    // 1. OUTERMOST RING SHELL ("最外円環") — Obstacle-Aware Packed Methods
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
        stroke_width: 2.2,
        style: RingStyle::Solid,
        opacity: 0.94,
        fill_core: false,
    });
    for l in 1..outer_tracks {
        cmds.push(DrawCmd::Ring {
            id: format!("outer:sub_rule:{}", l),
            zone_id: "zone:methods".into(),
            cx,
            cy,
            r: r_outer_in + (l as f64) * outer_track_h,
            stroke_width: 0.9,
            style: RingStyle::Solid,
            opacity: 0.65,
            fill_core: false,
        });
    }

    let mut used_med_angles: Vec<f64> = Vec::new();
    for (mi, method) in cf.methods.iter().enumerate() {
        let mut a = outer_plan
            .method_anchor_angles
            .get(mi)
            .and_then(|x| *x)
            .unwrap_or(-PI * 0.5 + (mi as f64) * 0.4);
        for _ in 0..8 {
            if used_med_angles.iter().any(|&prev| {
                let d = (a - prev).rem_euclid(2.0 * PI);
                d.min(2.0 * PI - d) < 0.13
            }) {
                a += 0.14;
            } else {
                break;
            }
        }
        used_med_angles.push(a);
        let med_r = 22.0;
        let mx = cx + (r_outer_out + med_r + 6.0) * a.cos();
        let my = cy + (r_outer_out + med_r + 6.0) * a.sin();
        cmds.push(DrawCmd::RimMedallion {
            id: format!("rim_med:{}", method.id),
            zone_id: method.id.clone(),
            cx: mx,
            cy: my,
            r: med_r,
            tokens: encode_word(&method.name),
            plain_label: method_sigs[mi].clone(),
            is_public: method.visibility == Visibility::Public,
        });
    }

    emit_packed_ring(
        outer_plan,
        "outer",
        "zone:methods",
        cx,
        cy,
        outer_track_radii,
        &mut cmds,
    );
    zones.extend(pending_method_zones);

    // =========================================================================
    // 2. HEXAGRAM ("芒星") — Exact Mitered Triangles Tangent to `r_core` & Inscribed in `r_outer_in`!
    // =========================================================================
    let down_angles = [-5.0 * PI / 6.0, -PI / 6.0, PI / 2.0];
    let down_mid_rel: Vec<(f64, f64)> = down_angles
        .iter()
        .map(|a| (r_hex_mid_v * a.cos(), r_hex_mid_v * a.sin()))
        .collect();
    let down_outer_rel: Vec<(f64, f64)> = down_angles
        .iter()
        .map(|a| (r_hex_outer_v * a.cos(), r_hex_outer_v * a.sin()))
        .collect();
    let down_inner_rel: Vec<(f64, f64)> = down_angles
        .iter()
        .map(|a| (r_hex_inner_v * a.cos(), r_hex_inner_v * a.sin()))
        .collect();

    let up_angles = [-PI / 2.0, PI / 6.0, 5.0 * PI / 6.0];
    let up_mid_rel: Vec<(f64, f64)> = up_angles
        .iter()
        .map(|a| (r_hex_mid_v * a.cos(), r_hex_mid_v * a.sin()))
        .collect();
    let up_outer_rel: Vec<(f64, f64)> = up_angles
        .iter()
        .map(|a| (r_hex_outer_v * a.cos(), r_hex_outer_v * a.sin()))
        .collect();
    let up_inner_rel: Vec<(f64, f64)> = up_angles
        .iter()
        .map(|a| (r_hex_inner_v * a.cos(), r_hex_inner_v * a.sin()))
        .collect();

    // Compute obstacle-free text span on each downward edge, then prioritize cleanest edges first!
    let down_free: Vec<(usize, (f64, f64))> = (0..3)
        .map(|ei| {
            let (rx1, ry1) = down_mid_rel[ei];
            let (rx2, ry2) = down_mid_rel[(ei + 1) % 3];
            (
                ei,
                best_free_line_interval(rx1, ry1, rx2, ry2, &hex_obstacles),
            )
        })
        .collect();
    let mut down_priority = down_free.clone();
    down_priority.sort_by(|a, b| {
        (b.1 .1 - b.1 .0)
            .partial_cmp(&(a.1 .1 - a.1 .0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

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
            Some(
                imp.target
                    .rsplit('.')
                    .next()
                    .unwrap_or(&imp.target)
                    .to_string(),
            )
        };
        down_edges_data.push((
            imp.id.clone(),
            format!("import {}", imp.target),
            jump,
            ZoneKind::HexImport,
        ));
    }

    type HexDownEdge = (String, String, Option<String>, ZoneKind);
    let mut down_assigned: Vec<Option<HexDownEdge>> = vec![None; 3];
    for (rank, &(edge_idx, _)) in down_priority.iter().enumerate() {
        if let Some(d) = down_edges_data.get(rank) {
            let mut item = d.clone();
            if rank == 2 && down_edges_data.len() > 3 {
                item.1 = down_edges_data[2..]
                    .iter()
                    .map(|x| x.1.as_str())
                    .collect::<Vec<_>>()
                    .join("  ::  ");
            }
            down_assigned[edge_idx] = Some(item);
        }
    }

    for edge_idx in 0..3 {
        let next_idx = (edge_idx + 1) % 3;
        let (rx1, ry1) = down_mid_rel[edge_idx];
        let (rx2, ry2) = down_mid_rel[next_idx];
        let (ox1, oy1) = down_outer_rel[edge_idx];
        let (ox2, oy2) = down_outer_rel[next_idx];
        let (ix1, iy1) = down_inner_rel[edge_idx];
        let (ix2, iy2) = down_inner_rel[next_idx];
        let (ts, te) = down_free[edge_idx].1;

        let (zone_id, full_text, jump_class, zkind) =
            down_assigned[edge_idx].clone().unwrap_or_else(|| {
                (
                    format!("{}:import_slot:{}", cf.id, edge_idx),
                    String::new(),
                    None,
                    ZoneKind::HexImport,
                )
            });

        let tokens = if full_text.is_empty() {
            Vec::new()
        } else {
            encode_word(&full_text)
        };
        cmds.push(DrawCmd::HexEdge {
            id: format!("hex:down:{}", edge_idx),
            zone_id: zone_id.clone(),
            x1: cx + rx1,
            y1: cy + ry1,
            x2: cx + rx2,
            y2: cy + ry2,
            outer_x1: cx + ox1,
            outer_y1: cy + oy1,
            outer_x2: cx + ox2,
            outer_y2: cy + oy2,
            inner_x1: cx + ix1,
            inner_y1: cy + iy1,
            inner_x2: cx + ix2,
            inner_y2: cy + iy2,
            ribbon_half_width: hex_half_w,
            is_thick_ribbon: true,
            tokens,
            plain_text: full_text.clone(),
            jump_class: jump_class.clone(),
            text_t_start: ts,
            text_t_end: te,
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

    // Upward triangle edges (`extends` & `implements`) — exact same tangency & vertex circle!
    let up_free: Vec<(usize, (f64, f64))> = (0..3)
        .map(|ei| {
            let (rx1, ry1) = up_mid_rel[ei];
            let (rx2, ry2) = up_mid_rel[(ei + 1) % 3];
            (
                ei,
                best_free_line_interval(rx1, ry1, rx2, ry2, &hex_obstacles),
            )
        })
        .collect();
    let mut up_priority = up_free.clone();
    up_priority.sort_by(|a, b| {
        (b.1 .1 - b.1 .0)
            .partial_cmp(&(a.1 .1 - a.1 .0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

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
    let mut up_assigned: Vec<Option<(String, String, Option<String>)>> = vec![None; 3];
    for (rank, &(edge_idx, _)) in up_priority.iter().enumerate() {
        if let Some(d) = up_edges_data.get(rank) {
            up_assigned[edge_idx] = Some(d.clone());
        }
    }

    for edge_idx in 0..3 {
        let next_idx = (edge_idx + 1) % 3;
        let (rx1, ry1) = up_mid_rel[edge_idx];
        let (rx2, ry2) = up_mid_rel[next_idx];
        let (ox1, oy1) = up_outer_rel[edge_idx];
        let (ox2, oy2) = up_outer_rel[next_idx];
        let (ix1, iy1) = up_inner_rel[edge_idx];
        let (ix2, iy2) = up_inner_rel[next_idx];
        let (ts, te) = up_free[edge_idx].1;

        let (zone_id, text, jump_class) = up_assigned[edge_idx]
            .clone()
            .unwrap_or_else(|| (format!("{}:extends", cf.id), String::new(), None));
        let tokens = if text.is_empty() {
            Vec::new()
        } else {
            encode_word(&text)
        };
        cmds.push(DrawCmd::HexEdge {
            id: format!("hex:up:{}", edge_idx),
            zone_id: zone_id.clone(),
            x1: cx + rx1,
            y1: cy + ry1,
            x2: cx + rx2,
            y2: cy + ry2,
            outer_x1: cx + ox1,
            outer_y1: cy + oy1,
            outer_x2: cx + ox2,
            outer_y2: cy + oy2,
            inner_x1: cx + ix1,
            inner_y1: cy + iy1,
            inner_x2: cx + ix2,
            inner_y2: cy + iy2,
            ribbon_half_width: hex_half_w,
            is_thick_ribbon: false,
            tokens,
            plain_text: text.clone(),
            jump_class: jump_class.clone(),
            text_t_start: ts,
            text_t_end: te,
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

    // Exact 6 inner intersections of the two centerline triangles (`r_hex_mid_v / sqrt(3)`)
    let r_inter = r_hex_mid_v / 3.0_f64.sqrt();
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
    // Exact 6 outer vertices where the Hexagram meets `r_outer_in`!
    for (i, &(rx, ry)) in down_outer_rel.iter().chain(up_outer_rel.iter()).enumerate() {
        cmds.push(DrawCmd::DotNode {
            id: format!("hex:vertex:{}", i),
            zone_id: "program:decor".into(),
            cx: cx + rx,
            cy: cy + ry,
            r: 7.5,
            filled: false,
            label: String::new(),
        });
    }

    // =========================================================================
    // 3. INTERMEDIATE RING ("副円") — Fields Wrapping Cleanly Around Moons & Constructor!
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

    let mut field_groups: Vec<StreamGroup> = Vec::new();
    for fld in cf.fields.iter().filter(|_| cf.kind == PlaneKind::Class) {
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
            kind: GlyphKind::Space,
            plain: " ".into(),
            uppercase: false,
        });
        tokens.extend(encode_word(&fld.name));
        if let Some(def) = &fld.default_expr {
            tokens.push(GlyphToken {
                key: "sym.space".into(),
                kind: GlyphKind::Space,
                plain: " ".into(),
                uppercase: false,
            });
            tokens.push(op_token("op.assign", "="));
            tokens.push(GlyphToken {
                key: "sym.space".into(),
                kind: GlyphKind::Space,
                plain: " ".into(),
                uppercase: false,
            });
            tokens.extend(encode_word(def));
        }
        field_groups.push(StreamGroup {
            items: vec![
                StreamItem::Delimiter {
                    id: format!("field_sep:{}", fld.id),
                    zone_id: fld.id.clone(),
                    glyph_key: "sep.stmt".into(),
                    is_major: false,
                    anchor_method_idx: None,
                },
                StreamItem::Segment {
                    id: format!("field:{}", fld.id),
                    zone_id: fld.id.clone(),
                    tokens,
                    plain_text: plain.clone(),
                    badge: if fld.visibility == Visibility::Private {
                        "PRIV".into()
                    } else {
                        "PUB".into()
                    },
                    is_section_header: false,
                    is_error: false,
                    source_line: None,
                },
            ],
        });
        zones.push(ZoneHitbox {
            zone_id: fld.id.clone(),
            kind: ZoneKind::Field,
            label: format!("副円 · {} {}", fld.ty, fld.name),
            plain_code: plain,
            jump_class: None,
        });
    }

    if cf.kind == PlaneKind::Enum {
        for (i, variant) in cf.enum_variants.iter().enumerate() {
            let zone_id = format!("{}:variant:{i}", cf.id);
            field_groups.push(StreamGroup {
                items: vec![
                    StreamItem::Delimiter {
                        id: format!("{zone_id}:sep"),
                        zone_id: zone_id.clone(),
                        glyph_key: "sep.stmt".into(),
                        is_major: false,
                        anchor_method_idx: None,
                    },
                    StreamItem::Segment {
                        id: zone_id.clone(),
                        zone_id: zone_id.clone(),
                        tokens: encode_word(variant),
                        plain_text: variant.clone(),
                        badge: variant.clone(),
                        is_section_header: false,
                        is_error: false,
                        source_line: None,
                    },
                ],
            });
            zones.push(ZoneHitbox {
                zone_id,
                kind: ZoneKind::Field,
                label: variant.clone(),
                plain_code: variant.clone(),
                jump_class: None,
            });
        }
    }

    // Check unobstructed arc capacity on 1 single Sub-ring track; automatically split into 2
    // concentric sub-tracks inside `[r_sub_in, r_sub_out]` if fields don't fit on 1 track!
    let sub_mid_single = 0.5 * (r_sub_in + r_sub_out);
    let sub_blocked_single =
        compute_blocked_intervals(&ring_obstacles, r_sub_in, r_sub_out, -PI * 0.5);
    let sub_blocked_angle: f64 = sub_blocked_single.iter().map(|(s, e)| e - s).sum();
    let sub_free_arc_px = (2.0 * PI - sub_blocked_angle).max(0.5) * sub_mid_single * 0.92;
    let field_units: f64 = field_groups.iter().map(|g| g.weight_units()).sum();
    let needs_two_sub_tracks = field_units * 8.6 > sub_free_arc_px;

    if needs_two_sub_tracks {
        let sub_track_h = (r_sub_out - r_sub_in) * 0.5;
        cmds.push(DrawCmd::Ring {
            id: "sub:mid_rule".into(),
            zone_id: "zone:fields".into(),
            cx,
            cy,
            r: r_sub_in + sub_track_h,
            stroke_width: 0.75,
            style: RingStyle::Solid,
            opacity: 0.55,
            fill_core: false,
        });
        let sub_radii = |track: usize| {
            let ri = r_sub_in + (track as f64) * sub_track_h;
            (ri, ri + sub_track_h)
        };
        let sub_plan = plan_packed_ring(
            field_groups,
            sub_radii,
            &ring_obstacles,
            -PI * 0.5,
            8.0,
            9.0,
            10.2,
            2,
            0,
        );
        emit_packed_ring(sub_plan, "sub", "zone:fields", cx, cy, sub_radii, &mut cmds);
    } else {
        let sub_radii = |_: usize| (r_sub_in, r_sub_out);
        let sub_plan = plan_packed_ring(
            field_groups,
            sub_radii,
            &ring_obstacles,
            -PI * 0.5,
            8.6,
            10.2,
            12.0,
            1,
            0,
        );
        emit_packed_ring(sub_plan, "sub", "zone:fields", cx, cy, sub_radii, &mut cmds);
    }

    // Moon Struct medallions ("副円の月")
    for (i, st) in cf.structs.iter().enumerate() {
        let (dx, dy) = moon_positions[i];
        let mx = cx + dx;
        let my = cy + dy;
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
            r: r_moon,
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
    // =========================================================================
    if let (Some(ctor), Some((cdx, cdy, r_ctor))) = (&cf.constructor, ctor_geom) {
        let kx = cx + cdx;
        let ky = cy + cdy;

        let params_str = ctor
            .params
            .iter()
            .map(|p| format!("{} {}", p.ty, p.name))
            .collect::<Vec<_>>()
            .join(", ");
        let plain_sig = format!("new {}({})", cf.class_name, params_str);

        cmds.push(DrawCmd::ConstructorCircle {
            id: format!("ctor_circle:{}", ctor.id),
            zone_id: ctor.id.clone(),
            cx: kx,
            cy: ky,
            r: r_ctor,
            seal_tokens: encode_word("init"),
            header_tokens: encode_word(&plain_sig),
            line_arcs: Vec::new(),
            plain_sig: plain_sig.clone(),
        });
        zones.push(ZoneHitbox {
            zone_id: ctor.id.clone(),
            kind: ZoneKind::Constructor,
            label: format!("小円 · Constructor {}", cf.class_name),
            plain_code: plain_sig,
            jump_class: None,
        });

        let mut ctor_groups: Vec<StreamGroup> = Vec::new();
        for (idx, line) in ctor.body.iter().enumerate() {
            let lid = format!("{}:L{}", ctor.id, idx + 1);
            let tokens = if line.trim().is_empty() {
                Vec::new()
            } else {
                encode_line_text(line, &known_types)
            };
            ctor_groups.push(StreamGroup {
                items: vec![
                    StreamItem::Delimiter {
                        id: format!("ctor_sep:{}:{}", ctor.id, idx),
                        zone_id: lid.clone(),
                        glyph_key: "sep.stmt".into(),
                        is_major: false,
                        anchor_method_idx: None,
                    },
                    StreamItem::Segment {
                        id: format!("ctor_slot:{}:{}", ctor.id, idx),
                        zone_id: lid.clone(),
                        tokens,
                        plain_text: if line.is_empty() {
                            format!("init L{} (空行)", idx + 1)
                        } else {
                            line.clone()
                        },
                        badge: format!("L{}", idx + 1),
                        is_section_header: false,
                        is_error: false,
                        source_line: None,
                    },
                ],
            });
            zones.push(ZoneHitbox {
                zone_id: lid,
                kind: ZoneKind::Constructor,
                label: format!("小円 · Constructor L{}", idx + 1),
                plain_code: line.clone(),
                jump_class: None,
            });
        }

        // Convert Moon Structs into Constructor-relative obstacles in case any Moon sits near the Constructor!
        let ctor_obstacles: Vec<ObstacleCircle> = moon_positions
            .iter()
            .map(|&(mdx, mdy)| ObstacleCircle {
                dx: mdx - cdx,
                dy: mdy - cdy,
                r: r_moon + 10.0,
            })
            .collect();

        let ctor_track_outer = r_ctor - 23.0;
        let ctor_track_h = 22.0;
        let ctor_radii = |track: usize| {
            let ro = (ctor_track_outer - (track as f64) * ctor_track_h).max(26.0);
            let ri = (ro - ctor_track_h).max(22.0);
            (ri, ro)
        };
        let ctor_plan = plan_packed_ring(
            ctor_groups,
            ctor_radii,
            &ctor_obstacles,
            -PI * 0.5,
            6.8,
            7.8,
            9.0,
            3,
            0,
        );
        for t in 1..ctor_plan.num_tracks {
            let r_div = ctor_track_outer - (t as f64) * ctor_track_h;
            if r_div > 24.0 {
                cmds.push(DrawCmd::Ring {
                    id: format!("ctor:sub_rule:{}", t),
                    zone_id: ctor.id.clone(),
                    cx: kx,
                    cy: ky,
                    r: r_div,
                    stroke_width: 0.65,
                    style: RingStyle::Solid,
                    opacity: 0.45,
                    fill_core: false,
                });
            }
        }
        emit_packed_ring(ctor_plan, "ctor", &ctor.id, kx, ky, ctor_radii, &mut cmds);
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
        style: if cf.kind == PlaneKind::Interface {
            RingStyle::Dotted
        } else {
            RingStyle::Double
        },
        opacity: 0.98,
        fill_core: cf.kind != PlaneKind::Interface,
    });
    cmds.push(DrawCmd::Ring {
        id: "core:dotted_inner".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core - 22.0,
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
        r: r_core - 36.0,
        class_name: cf.class_name.clone(),
        plane_kind: cf.kind,
        name_tokens: encode_word(&cf.class_name),
        summary: cf.summary.clone(),
        seed: hash_class_seed(&cf.class_name, cf.fields.len(), cf.methods.len()),
        has_invariants: !cf.invariants.is_empty(),
    });
    let kind_name = match cf.kind {
        PlaneKind::Class => "class",
        PlaneKind::Interface => "interface",
        PlaneKind::Enum => "enum",
    };
    let title = if cf.is_entry && cf.kind == PlaneKind::Class {
        "ENTRY CLASS".into()
    } else {
        kind_name.to_uppercase()
    };
    let core_title = format!("{title} {}", cf.class_name);
    cmds.push(DrawCmd::ArcRunes {
        id: "core:title_arc".into(),
        zone_id: core_zone_id.clone(),
        cx,
        cy,
        r: r_core - 11.5,
        start_angle: -PI * 0.85,
        end_angle: -PI * 0.15,
        tokens: encode_word(&core_title),
        plain_text: core_title,
    });

    zones.push(ZoneHitbox {
        zone_id: core_zone_id,
        kind: ZoneKind::CoreClass,
        label: format!("主円 · {kind_name} {}", cf.class_name),
        plain_code: format!(
            "{kind_name} {} ({} invariants)",
            cf.class_name,
            cf.invariants.len()
        ),
        jump_class: None,
    });

    for (i, inv) in cf.invariants.iter().enumerate() {
        let mut tokens = vec![kw_token("kw.if", "inv")];
        tokens.push(GlyphToken {
            key: "sym.space".into(),
            kind: GlyphKind::Space,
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
            r: r_core - 34.0 - (i as f64) * 18.0,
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
        plane_kind: cf.kind,
        package: cf.package.clone(),
        commands: cmds,
        zones,
    }
}
