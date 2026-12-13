pub mod c_gen;
pub mod c_parse;
pub mod check;
pub mod interp;
pub mod ir;
pub mod layout;
pub mod layout_dense;
pub mod layout_radial;
pub mod presets;
pub mod rune;
pub mod scene;

use crate::ir::{PlaceId, Program, Stmt};
use std::collections::HashSet;

fn collect_all_ids(program: &Program) -> HashSet<String> {
    let mut ids = HashSet::new();
    for f in &program.functions {
        ids.insert(f.id.clone());
        collect_stmt_ids(&f.body, &mut ids);
    }
    for c in &program.classes {
        ids.insert(c.id.clone());
        for fld in &c.fields {
            ids.insert(fld.id.clone());
        }
        for m in &c.methods {
            ids.insert(m.id.clone());
            collect_stmt_ids(&m.body, &mut ids);
        }
    }
    ids
}

fn collect_stmt_ids(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        out.insert(s.id().to_string());
        match s {
            Stmt::VarDeclGroup { vars, .. } => {
                for v in vars {
                    out.insert(v.id.clone());
                }
            }
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_stmt_ids(then_body, out);
                collect_stmt_ids(else_body, out);
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                collect_stmt_ids(body, out);
            }
            _ => {}
        }
    }
}

pub fn allocate_fresh_id(program: &Program, prefix: &str) -> PlaceId {
    let existing = collect_all_ids(program);
    let mut n = existing.len() + 1;
    loop {
        let candidate = format!("{}:{}", prefix, n);
        if !existing.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Inserts an `Stmt::Empty` concentric ring immediately after (`after = true`, Enter)
/// or before (`after = false`, Shift+Enter) `anchor_id`.
/// Returns the newly created PlaceId so the editor can focus it immediately.
pub fn insert_empty_relative(program: &mut Program, anchor_id: &str, after: bool) -> Option<PlaceId> {
    let new_id = allocate_fresh_id(program, "ring");
    let empty_stmt = Stmt::Empty { id: new_id.clone() };

    let mut inserted = false;
    for f in &mut program.functions {
        if f.id == anchor_id {
            if after {
                f.body.insert(0, empty_stmt.clone());
            } else {
                f.body.push(empty_stmt.clone());
            }
            inserted = true;
            break;
        }
        if insert_in_list(&mut f.body, anchor_id, after, &empty_stmt) {
            inserted = true;
            break;
        }
    }
    if !inserted {
        for c in &mut program.classes {
            for m in &mut c.methods {
                if m.id == anchor_id {
                    if after {
                        m.body.insert(0, empty_stmt.clone());
                    } else {
                        m.body.push(empty_stmt.clone());
                    }
                    inserted = true;
                    break;
                }
                if insert_in_list(&mut m.body, anchor_id, after, &empty_stmt) {
                    inserted = true;
                    break;
                }
            }
            if inserted {
                break;
            }
        }
    }

    if inserted {
        program.rebuild_links();
        Some(new_id)
    } else {
        None
    }
}

fn insert_in_list(list: &mut Vec<Stmt>, anchor_id: &str, after: bool, new_stmt: &Stmt) -> bool {
    for idx in 0..list.len() {
        if list[idx].id() == anchor_id {
            // If pressing Enter on an empty For/While/If header, insert inside its body so typing flows naturally!
            if after {
                match &mut list[idx] {
                    Stmt::For { body, .. } | Stmt::While { body, .. } if body.is_empty() => {
                        body.push(new_stmt.clone());
                        return true;
                    }
                    Stmt::If { then_body, .. } if then_body.is_empty() => {
                        then_body.push(new_stmt.clone());
                        return true;
                    }
                    _ => {}
                }
            }
            let pos = if after { idx + 1 } else { idx };
            list.insert(pos, new_stmt.clone());
            return true;
        }
        match &mut list[idx] {
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if insert_in_list(then_body, anchor_id, after, new_stmt)
                    || insert_in_list(else_body, anchor_id, after, new_stmt)
                {
                    return true;
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                if insert_in_list(body, anchor_id, after, new_stmt) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Deletes a statement ring anywhere in the Program tree by its PlaceId.
pub fn delete_stmt_by_id(program: &mut Program, target_id: &str) -> bool {
    let mut removed = false;
    for f in &mut program.functions {
        if remove_from_list(&mut f.body, target_id) {
            removed = true;
            break;
        }
    }
    if !removed {
        for c in &mut program.classes {
            for m in &mut c.methods {
                if remove_from_list(&mut m.body, target_id) {
                    removed = true;
                    break;
                }
            }
            if removed {
                break;
            }
        }
    }
    if removed {
        program.rebuild_links();
    }
    removed
}

fn remove_from_list(list: &mut Vec<Stmt>, target_id: &str) -> bool {
    if let Some(pos) = list.iter().position(|s| s.id() == target_id) {
        list.remove(pos);
        return true;
    }
    for s in list.iter_mut() {
        match s {
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if remove_from_list(then_body, target_id) || remove_from_list(else_body, target_id) {
                    return true;
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                if remove_from_list(body, target_id) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Replaces a statement anywhere in the Program tree by its PlaceId, then rebuilds Bigraph links.
pub fn update_stmt_by_id(program: &mut Program, target_id: &str, new_stmt: Stmt) -> bool {
    let mut updated = false;
    for f in &mut program.functions {
        if replace_in_list(&mut f.body, target_id, &new_stmt) {
            updated = true;
            break;
        }
    }
    if !updated {
        for c in &mut program.classes {
            for m in &mut c.methods {
                if replace_in_list(&mut m.body, target_id, &new_stmt) {
                    updated = true;
                    break;
                }
            }
            if updated {
                break;
            }
        }
    }
    if updated {
        program.rebuild_links();
    }
    updated
}

/// Updates a ring from raw text typed in the Ring Inspector.
/// Supports `else if (...) ...` and `else ...` seamlessly when typed on a ring right after an `if`!
pub fn update_ring_from_code(
    program: &mut Program,
    target_id: &str,
    raw_code: &str,
) -> Result<PlaceId, String> {
    let trimmed = raw_code.trim();
    let classes: Vec<String> = program.classes.iter().map(|c| c.name.clone()).collect();

    // Handle `else if ...` or `else ...` typed directly onto a ring immediately following an `if`
    if let Some(rest) = trimmed.strip_prefix("else") {
        let rest_trim = rest.trim();
        let next_first_char = rest.chars().next();
        if next_first_char.is_none() || next_first_char.is_some_and(|c| c.is_whitespace() || c == '{') {
            let new_branch_id = allocate_fresh_id(program, "branch");
            let branch_stmt = if rest_trim.is_empty() {
                Stmt::Empty {
                    id: new_branch_id.clone(),
                }
            } else {
                c_parse::parse_single_stmt(rest_trim, &new_branch_id, &classes)?
            };
            if attach_else_branch(program, target_id, branch_stmt) {
                program.rebuild_links();
                return Ok(new_branch_id);
            }
        }
    }

    let new_stmt = c_parse::parse_single_stmt(trimmed, target_id, &classes)?;
    if !update_stmt_by_id(program, target_id, new_stmt) {
        return Err(format!("Target place '{}' not found", target_id));
    }
    Ok(target_id.to_string())
}

fn attach_else_branch(program: &mut Program, empty_or_ring_id: &str, branch: Stmt) -> bool {
    for f in &mut program.functions {
        if attach_else_in_list(&mut f.body, empty_or_ring_id, &branch) {
            return true;
        }
    }
    for c in &mut program.classes {
        for m in &mut c.methods {
            if attach_else_in_list(&mut m.body, empty_or_ring_id, &branch) {
                return true;
            }
        }
    }
    false
}

fn attach_else_in_list(list: &mut Vec<Stmt>, target_id: &str, branch: &Stmt) -> bool {
    if let Some(pos) = list.iter().position(|s| s.id() == target_id) {
        if pos > 0 {
            if let Stmt::If { .. } = &list[pos - 1] {
                list.remove(pos);
                push_to_else_tail(&mut list[pos - 1], branch.clone());
                return true;
            }
        }
    }
    for s in list.iter_mut() {
        match s {
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if attach_else_in_list(then_body, target_id, branch)
                    || attach_else_in_list(else_body, target_id, branch)
                {
                    return true;
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                if attach_else_in_list(body, target_id, branch) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn push_to_else_tail(if_stmt: &mut Stmt, branch: Stmt) {
    if let Stmt::If { else_body, .. } = if_stmt {
        if else_body.len() == 1 && matches!(else_body[0], Stmt::If { .. }) {
            push_to_else_tail(&mut else_body[0], branch);
        } else {
            else_body.push(branch);
        }
    }
}

fn replace_in_list(list: &mut Vec<Stmt>, target_id: &str, new_stmt: &Stmt) -> bool {
    for slot in list.iter_mut() {
        if slot.id() == target_id {
            // Preserve nested bodies only when the replacement provides an empty body (header-only edit)
            let preserved = match (slot.clone(), new_stmt.clone()) {
                (
                    Stmt::If {
                        then_body: old_then,
                        else_body: old_else,
                        ..
                    },
                    Stmt::If {
                        id,
                        cond,
                        then_body: new_then,
                        else_body: new_else,
                    },
                ) => Stmt::If {
                    id,
                    cond,
                    then_body: if new_then.is_empty() { old_then } else { new_then },
                    else_body: if new_else.is_empty() { old_else } else { new_else },
                },
                (
                    Stmt::While { body: old_body, .. },
                    Stmt::While {
                        id,
                        cond,
                        body: new_body,
                    },
                ) => Stmt::While {
                    id,
                    cond,
                    body: if new_body.is_empty() { old_body } else { new_body },
                },
                (
                    Stmt::For { body: old_body, .. },
                    Stmt::For {
                        id,
                        init,
                        cond,
                        step,
                        body: new_body,
                    },
                ) => Stmt::For {
                    id,
                    init,
                    cond,
                    step,
                    body: if new_body.is_empty() { old_body } else { new_body },
                },
                (_, replacement) => replacement,
            };
            *slot = preserved;
            return true;
        }
        match slot {
            Stmt::If {
                then_body,
                else_body,
                ..
            } => {
                if replace_in_list(then_body, target_id, new_stmt)
                    || replace_in_list(else_body, target_id, new_stmt)
                {
                    return true;
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => {
                if replace_in_list(body, target_id, new_stmt) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_presets_execute_and_roundtrip_c() {
        for preset in presets::builtin_presets() {
            let res1 = interp::interpret(&preset.program, 50_000);
            assert!(
                res1.error.is_none(),
                "Preset {} failed: {:?}",
                preset.id,
                res1.error
            );
            assert_eq!(res1.exit_code, 0);

            let c_code = c_gen::generate_c(&preset.program);
            assert!(c_code.contains("int main()"), "Generated C missing main:\n{}", c_code);

            let reparsed = c_parse::parse_c_program(&c_code)
                .unwrap_or_else(|e| panic!("Roundtrip parse failed for {}:\n{}\nError: {}", preset.id, c_code, e));
            let res2 = interp::interpret(&reparsed, 50_000);
            assert!(
                res2.error.is_none(),
                "Roundtrip exec failed for {}: {:?}",
                preset.id,
                res2.error
            );
            assert_eq!(
                res1.stdout, res2.stdout,
                "Roundtrip stdout mismatch for {}",
                preset.id
            );

            let diags = check::check_program(&preset.program);
            assert!(diags.is_empty(), "Unexpected diags for {}: {:?}", preset.id, diags);
            let sc = layout::build_scene(&preset.program);
            assert!(!sc.commands.is_empty());
            assert!(!sc.hitboxes.is_empty());
        }
    }

    #[test]
    fn test_oop_mage_output_and_c_struct_generation() {
        let preset = presets::builtin_presets()
            .into_iter()
            .find(|p| p.id == "oop_mage")
            .unwrap();
        let c_code = c_gen::generate_c(&preset.program);
        assert!(c_code.contains("typedef struct Mage"));
        assert!(c_code.contains("void Mage_cast(Mage* self, int cost)"));
        assert!(c_code.contains("Mage_cast(&aria, 25)"));

        let res = interp::interpret(&preset.program, 10_000);
        assert_eq!(
            res.stdout,
            "Cast Astral Ray! remaining mana=35\nMana depleted! (35 < 40)\nMeditate +30 -> mana=65\nCast Astral Ray! remaining mana=25\n"
        );
    }

    #[test]
    fn test_ring_line_insert_and_else_if_attach() {
        let mut prog = presets::builtin_presets()
            .into_iter()
            .find(|p| p.id == "hello")
            .unwrap()
            .program;
        let first_id = prog.functions[0].body[0].id().to_string();
        // Insert blank ring immediately after line 1
        let blank_id = insert_empty_relative(&mut prog, &first_id, true).unwrap();
        // Edit blank ring into `int calc = power + 8`
        update_ring_from_code(&mut prog, &blank_id, "int calc = power + 8").unwrap();
        // Insert another blank ring after calc and turn into `if (calc > 40) printf("ok\n")`
        let if_id = insert_empty_relative(&mut prog, &blank_id, true).unwrap();
        update_ring_from_code(&mut prog, &if_id, "if (calc > 40) printf(\"ok\\n\")").unwrap();
        // Press Enter after if and type `else printf("no\n")`
        let else_slot = insert_empty_relative(&mut prog, &if_id, true).unwrap();
        update_ring_from_code(&mut prog, &else_slot, "else printf(\"no\\n\")").unwrap();

        let res = interp::interpret(&prog, 10_000);
        assert!(res.error.is_none());
        assert!(res.stdout.contains("ok\n"));
        // Verify link from power -> calc exists
        assert!(prog.links.iter().any(|l| l.label == "power" && l.to == blank_id));
    }

    #[test]
    fn test_multi_var_c99_and_python_tuple_style() {
        let src = r#"#include <stdio.h>
int main() {
    int a, b, c = 1, 2, 3;
    int x = 10, y = 20;
    printf("%d\n", a + b + c + x + y);
    return 0;
}
"#;
        let prog = c_parse::parse_c_program(src).unwrap();
        let c_out = c_gen::generate_c(&prog);
        assert!(c_out.contains("int a = 1, b = 2, c = 3;"), "Generated C:\n{}", c_out);
        assert!(c_out.contains("int x = 10, y = 20;"));

        let res = interp::interpret(&prog, 10_000);
        assert!(res.error.is_none());
        assert_eq!(res.stdout, "36\n");

        // Round-trip generated C99 back into IR
        let prog2 = c_parse::parse_c_program(&c_out).unwrap();
        let res2 = interp::interpret(&prog2, 10_000);
        assert_eq!(res2.stdout, "36\n");
    }

    #[test]
    fn test_semicolon_multi_stmt_and_dense_scene() {
        let mut prog = presets::builtin_presets()
            .into_iter()
            .find(|p| p.id == "hello")
            .unwrap()
            .program;
        let first_id = prog.functions[0].body[0].id().to_string();
        let blank_id = insert_empty_relative(&mut prog, &first_id, true).unwrap();
        update_ring_from_code(
            &mut prog,
            &blank_id,
            "int x = 3; int y = 4; printf(\"sum=%d\\n\", x + y)",
        )
        .unwrap();

        let res = interp::interpret(&prog, 10_000);
        assert!(res.error.is_none());
        assert!(res.stdout.contains("sum=7\n"));

        let dense_scene = layout_dense::build_scene_dense(&prog);
        assert!(dense_scene
            .commands
            .iter()
            .any(|c| matches!(c, scene::DrawCmd::ArcDecor { .. })));

        // Also verify V3 inner-to-outer proportional-split radial layout
        let fb = presets::builtin_presets()
            .into_iter()
            .find(|p| p.id == "fizzbuzz")
            .unwrap()
            .program;
        let v3_scene = layout_radial::build_scene_radial(&fb);
        assert!(v3_scene
            .commands
            .iter()
            .any(|c| matches!(c, scene::DrawCmd::ArcSlot { .. })));
    }

    #[test]
    fn test_generated_c_compiles_and_matches_native_clang() {
        use std::process::Command;
        if Command::new("clang").arg("--version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("magic_clang_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for preset in presets::builtin_presets() {
            let c_code = c_gen::generate_c(&preset.program);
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
            let interp_out = interp::interpret(&preset.program, 50_000).stdout;
            assert_eq!(
                native_out, interp_out,
                "Native clang stdout != interpreter stdout for {}",
                preset.id
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
