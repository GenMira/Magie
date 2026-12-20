pub mod c_gen;
pub mod check;
pub mod deploy;
pub mod interp;
pub mod ir;
pub mod layout;
pub mod parser;
pub mod presets;
pub mod rune;
pub mod scene;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_presets_compile_with_clang_and_match_interpreter() {
        use std::process::Command;
        let has_clang = Command::new("clang").arg("--version").output().is_ok();
        let dir = std::env::temp_dir().join(format!("magie_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        for preset in presets::builtin_project_presets() {
            let diags = check::check_project(&preset.project);
            assert!(
                diags.is_empty(),
                "Preset {} has diagnostics: {:?}",
                preset.id,
                diags
            );

            // Scene generation for every class plane in the project
            for file in &preset.project.files {
                let sc = layout::build_class_scene(&preset.project, &file.id);
                assert!(!sc.commands.is_empty());
                assert!(!sc.zones.is_empty());
            }

            // Interpreter execution
            let interp_res = interp::interpret_project(&preset.project, 50_000);
            assert!(
                interp_res.error.is_none(),
                "Interpreter failed for {}: {:?}",
                preset.id,
                interp_res.error
            );
            assert_eq!(interp_res.exit_code, 0);

            // C99 codegen & native Apple clang verification
            let c_code = c_gen::generate_project_c(&preset.project);
            assert!(c_code.contains("int main(void)"));
            if has_clang {
                let src = dir.join(format!("{}.c", preset.id));
                let bin = dir.join(format!("{}_bin", preset.id));
                std::fs::write(&src, &c_code).unwrap();
                let comp = Command::new("clang")
                    .args(["-std=c99", "-O2"])
                    .arg(&src)
                    .arg("-o")
                    .arg(&bin)
                    .output()
                    .unwrap();
                assert!(
                    comp.status.success(),
                    "clang failed for {}:\n{}\nstderr: {}",
                    preset.id,
                    c_code,
                    String::from_utf8_lossy(&comp.stderr)
                );
                let run = Command::new(&bin).output().unwrap();
                assert!(run.status.success());
                let native_out = String::from_utf8_lossy(&run.stdout).to_string();
                assert_eq!(
                    native_out, interp_res.stdout,
                    "Native clang output != interpreter output for {}",
                    preset.id
                );
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_student_invariant_violation_is_caught() {
        let mut proj = presets::builtin_project_presets()
            .into_iter()
            .find(|p| p.id == "school_student")
            .unwrap()
            .project;
        // Mutate Main to violate Student's invariant (grade <= 4)
        let main_file = proj
            .files
            .iter_mut()
            .find(|f| f.class_name == "Main")
            .unwrap();
        main_file.methods[0].body[2] = "s.updateGrade(9)".into();

        let res = interp::interpret_project(&proj, 10_000);
        assert!(res.invariant_violation.is_some());
        assert!(res.error.unwrap().contains("Invariant Violation"));
    }

    #[test]
    fn test_delimiter_packed_layout_invariants() {
        use scene::DrawCmd;
        use std::collections::HashMap;

        for preset in presets::builtin_project_presets() {
            for file in &preset.project.files {
                let sc = layout::build_class_scene(&preset.project, &file.id);
                let mut major_delims = 0usize;
                let mut stmt_delims = 0usize;
                let mut tracks: HashMap<(i64, i64, i64), Vec<(f64, f64)>> = HashMap::new();

                for cmd in &sc.commands {
                    match cmd {
                        DrawCmd::CoreEmblem { name_tokens, .. } => {
                            assert!(!name_tokens.is_empty(), "CoreEmblem must have rune tokens");
                        }
                        DrawCmd::ConstructorCircle { seal_tokens, .. } => {
                            assert!(!seal_tokens.is_empty(), "ConstructorCircle must have rune seal tokens");
                        }
                        DrawCmd::DelimiterGlyph { is_major, glyph_key, .. } => {
                            if *is_major {
                                major_delims += 1;
                                assert_eq!(glyph_key, "sep.section");
                            } else {
                                stmt_delims += 1;
                                assert_eq!(glyph_key, "sep.stmt");
                            }
                        }
                        DrawCmd::ArcSector {
                            cx,
                            cy,
                            r_inner,
                            start_angle,
                            end_angle,
                            font_size,
                            ..
                        } => {
                            assert!(end_angle > start_angle, "ArcSector must advance clockwise");
                            assert!(*font_size > 0.0, "ArcSector must carry packed font_size");
                            let key = (cx.round() as i64, cy.round() as i64, r_inner.round() as i64);
                            tracks.entry(key).or_default().push((*start_angle, *end_angle));
                        }
                        _ => {}
                    }
                }

                assert_eq!(
                    major_delims,
                    file.methods.len(),
                    "Every method in {} should start with a major section delimiter",
                    file.id
                );
                assert!(stmt_delims > 0, "{} should have statement/field delimiters", file.id);

                // Ensure no two packed ArcSectors overlap on the same concentric track
                for ((_x, _y, _r), mut segs) in tracks {
                    segs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                    for w in segs.windows(2) {
                        assert!(
                            w[1].0 + 1e-6 >= w[0].1,
                            "Overlapping packed ArcSectors in {}: {:?} vs {:?}",
                            file.id,
                            w[0],
                            w[1]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn test_no_runes_collide_with_circle_obstacles() {
        use scene::DrawCmd;

        let mut presets = presets::builtin_project_presets();
        // Also stress-test Student with 8 fields + 2 moon structs so Sub-ring wraps around BOTH moons and Constructor!
        let mut stress = presets[0].project.clone();
        if let Some(st_file) = stress.files.iter_mut().find(|f| f.class_name == "Student") {
            for k in 1..=4 {
                st_file.fields.push(ir::FieldDef {
                    id: format!("fld:extra{}", k),
                    name: format!("extra{}", k),
                    ty: "int".into(),
                    visibility: ir::Visibility::Private,
                    default_expr: Some(format!("{}", k)),
                });
            }
            st_file.structs.push(ir::StructDef {
                id: "moon:Badge".into(),
                name: "Badge".into(),
                members: vec![ir::StructMember {
                    name: "rank".into(),
                    ty: "int".into(),
                    default_expr: Some("1".into()),
                }],
            });
        }
        presets.push(presets::ProjectPreset {
            id: "stress_dense_wrap".into(),
            title: "Stress".into(),
            description: "Stress".into(),
            project: stress,
        });

        for preset in presets {
            for file in &preset.project.files {
                let sc = layout::build_class_scene(&preset.project, &file.id);

                // Collect all MoonStruct & ConstructorCircle obstacles on this plane
                let mut obstacles: Vec<(String, f64, f64, f64)> = Vec::new();
                for cmd in &sc.commands {
                    match cmd {
                        DrawCmd::MoonStruct { id, cx, cy, r, .. } => {
                            obstacles.push((id.clone(), *cx, *cy, *r));
                        }
                        DrawCmd::ConstructorCircle { id, cx, cy, r, .. } => {
                            obstacles.push((id.clone(), *cx, *cy, *r));
                            // Constructor must be tangent to Main Circle (r_core = 196) & Outermost Ring (434)
                            let d_core = (cx - sc.center_x).hypot(cy - sc.center_y);
                            assert!(
                                (d_core - r - 196.0).abs() < 1e-4,
                                "Constructor inner edge must kiss main core (196.0) in {}: got {}",
                                file.id,
                                d_core - r
                            );
                            assert!(
                                (d_core + r - 434.0).abs() < 1e-4,
                                "Constructor outer edge must kiss outer ring (434.0) in {}: got {}",
                                file.id,
                                d_core + r
                            );
                        }
                        _ => {}
                    }
                }

                // Check every ArcSector & DelimiterGlyph centered at main center (Sub-ring & Outermost Ring)
                for cmd in &sc.commands {
                    match cmd {
                        DrawCmd::ArcSector {
                            id,
                            cx,
                            cy,
                            r_inner,
                            r_outer,
                            start_angle,
                            end_angle,
                            ..
                        } if (*cx - sc.center_x).abs() < 1.0 && (*cy - sc.center_y).abs() < 1.0 => {
                            let mid_r = 0.5 * (r_inner + r_outer);
                            for step in 0..=8 {
                                let t = (step as f64) / 8.0;
                                let a = start_angle + t * (end_angle - start_angle);
                                let px = cx + mid_r * a.cos();
                                let py = cy + mid_r * a.sin();
                                for (oid, ox, oy, orad) in &obstacles {
                                    let dist = (px - ox).hypot(py - oy);
                                    assert!(
                                        dist >= *orad,
                                        "ArcSector {} collides with obstacle {} in {} (dist={:.1} < r={:.1})",
                                        id,
                                        oid,
                                        file.id,
                                        dist,
                                        orad
                                    );
                                }
                            }
                        }
                        DrawCmd::DelimiterGlyph {
                            id,
                            cx,
                            cy,
                            r_inner,
                            r_outer,
                            angle,
                            ..
                        } if (*cx - sc.center_x).abs() < 1.0 && (*cy - sc.center_y).abs() < 1.0 => {
                            let mid_r = 0.5 * (r_inner + r_outer);
                            let px = cx + mid_r * angle.cos();
                            let py = cy + mid_r * angle.sin();
                            for (oid, ox, oy, orad) in &obstacles {
                                let dist = (px - ox).hypot(py - oy);
                                assert!(
                                    dist >= *orad,
                                    "DelimiterGlyph {} collides with obstacle {} in {} (dist={:.1} < r={:.1})",
                                    id,
                                    oid,
                                    file.id,
                                    dist,
                                    orad
                                );
                            }
                        }
                        DrawCmd::HexEdge {
                            id,
                            x1,
                            y1,
                            x2,
                            y2,
                            tokens,
                            text_t_start,
                            text_t_end,
                            ..
                        } if !tokens.is_empty() => {
                            for step in 0..=8 {
                                let t = text_t_start + ((step as f64) / 8.0) * (text_t_end - text_t_start);
                                let px = x1 + t * (x2 - x1);
                                let py = y1 + t * (y2 - y1);
                                for (oid, ox, oy, orad) in &obstacles {
                                    let dist = (px - ox).hypot(py - oy);
                                    assert!(
                                        dist >= *orad,
                                        "HexEdge {} text collides with obstacle {} in {} (dist={:.1} < r={:.1})",
                                        id,
                                        oid,
                                        file.id,
                                        dist,
                                        orad
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn test_exact_sacred_geometry_tangencies() {
        use scene::DrawCmd;

        let proj = presets::builtin_project_presets()
            .into_iter()
            .find(|p| p.id == "school_student")
            .unwrap()
            .project;
        let sc = layout::build_class_scene(&proj, "school/Student.magie");
        let cx = sc.center_x;
        let cy = sc.center_y;

        let mut r_core = 0.0;
        let mut r_outer_in = 0.0;
        let mut r_sub_in = 0.0;
        let mut r_sub_out = 0.0;
        let mut hex_edges = Vec::new();
        let mut moons = Vec::new();

        for cmd in &sc.commands {
            match cmd {
                DrawCmd::Ring { id, r, .. } if id == "core:shell" => r_core = *r,
                DrawCmd::Ring { id, r, .. } if id == "outer:border_inner" => r_outer_in = *r,
                DrawCmd::Ring { id, r, .. } if id == "sub:inner" => r_sub_in = *r,
                DrawCmd::Ring { id, r, .. } if id == "sub:outer" => r_sub_out = *r,
                DrawCmd::HexEdge {
                    outer_x1,
                    outer_y1,
                    outer_x2,
                    outer_y2,
                    inner_x1,
                    inner_y1,
                    inner_x2,
                    inner_y2,
                    ..
                } => hex_edges.push((
                    *outer_x1, *outer_y1, *outer_x2, *outer_y2, *inner_x1, *inner_y1, *inner_x2,
                    *inner_y2,
                )),
                DrawCmd::MoonStruct { cx: mx, cy: my, r, .. } => moons.push((*mx, *my, *r)),
                _ => {}
            }
        }

        assert_eq!(hex_edges.len(), 6);
        assert!(!moons.is_empty());

        // Helper: perpendicular distance from point (px, py) to infinite line (x1, y1)-(x2, y2)
        let line_dist = |px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64| -> f64 {
            let num = ((y2 - y1) * px - (x2 - x1) * py + x2 * y1 - y2 * x1).abs();
            let den = (y2 - y1).hypot(x2 - x1);
            num / den
        };

        // 1. ALL 6 inner hexagram edges are EXACTLY tangent to Main Circle `r_core`,
        //    and ALL 6 outer hexagram vertices lie EXACTLY on Outermost Ring `r_outer_in`!
        for &(ox1, oy1, ox2, oy2, ix1, iy1, ix2, iy2) in &hex_edges {
            let d_inner = line_dist(cx, cy, ix1, iy1, ix2, iy2);
            assert!(
                (d_inner - r_core).abs() < 1e-4,
                "Hex inner edge must be tangent to r_core ({}): got {}",
                r_core,
                d_inner
            );
            let d_v1 = (ox1 - cx).hypot(oy1 - cy);
            let d_v2 = (ox2 - cx).hypot(oy2 - cy);
            assert!(
                (d_v1 - r_outer_in).abs() < 1e-4 && (d_v2 - r_outer_in).abs() < 1e-4,
                "Hex outer vertices must lie on r_outer_in ({}): got {}, {}",
                r_outer_in,
                d_v1,
                d_v2
            );
        }

        // 2. Every Moon Struct sits EXACTLY centered on Intermediate Ring `r_sub_mid` AND
        //    is tangent to BOTH enclosing inner hexagram edges!
        let r_sub_mid = 0.5 * (r_sub_in + r_sub_out);
        for &(mx, my, mr) in &moons {
            let d_mid = (mx - cx).hypot(my - cy);
            assert!(
                (d_mid - r_sub_mid).abs() < 1e-4,
                "Moon must sit on r_sub_mid ({}): got {}",
                r_sub_mid,
                d_mid
            );
            let mut tangent_count = 0;
            for &(_, _, _, _, ix1, iy1, ix2, iy2) in &hex_edges {
                let d_edge = line_dist(mx, my, ix1, iy1, ix2, iy2);
                if (d_edge - mr).abs() < 1e-4 {
                    tangent_count += 1;
                }
            }
            assert_eq!(
                tangent_count, 2,
                "Moon struct must be tangent to exactly 2 enclosing inner hexagram edges"
            );
        }
    }

    #[test]
    fn test_deployment_scene_symmetry_and_no_node_overlap() {
        for preset in presets::builtin_project_presets() {
            let dep = deploy::build_deployment_scene(&preset.project);
            assert_eq!(dep.nodes.len(), preset.project.files.len());
            assert!(dep.grand_r_outer > dep.grand_r_inner);

            // Verify every pair of embedded class magic circles is cleanly separated (zero overlap!)
            for i in 0..dep.nodes.len() {
                for j in (i + 1)..dep.nodes.len() {
                    let a = &dep.nodes[i];
                    let b = &dep.nodes[j];
                    let dist = (a.cx - b.cx).hypot(a.cy - b.cy);
                    assert!(
                        dist >= a.radius + b.radius - 1.0,
                        "Deploy nodes {} and {} overlap in {} (dist={:.1} < {:.1})",
                        a.class_name,
                        b.class_name,
                        preset.id,
                        dist,
                        a.radius + b.radius
                    );
                }
            }
        }
    }

    #[test]
    fn test_oop_labyrinth_5_matches_sample1_0_output() {
        let proj = presets::builtin_project_presets()
            .into_iter()
            .find(|p| p.id == "oop_labyrinth_5")
            .unwrap()
            .project;
        assert_eq!(proj.files.len(), 12);
        let res = interp::interpret_project(&proj, 50_000);
        assert!(res.error.is_none(), "Error: {:?}", res.error);
        let expected = "\
route 5 E E E E E
step 0
player 1 1
minotaur 3 1
step 1
player 1 2
minotaur 3 2
step 2
player 1 3
minotaur 3 3
step 3
player 1 4
minotaur 2 3
step 4
player 1 5
minotaur 1 3
step 5
player 1 6
minotaur 1 4
escaped 5
";
        assert_eq!(res.stdout, expected);
    }
}
