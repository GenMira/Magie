pub mod c_gen;
pub mod check;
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
        let dir = std::env::temp_dir().join(format!("grimoire_v2_test_{}", std::process::id()));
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
}
