use crate::ir::GrimoireProject;
use crate::source::load_project_from_sources;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPreset {
    pub id: String,
    pub title: String,
    pub description: String,
    pub project: GrimoireProject,
}

#[derive(Deserialize)]
pub(crate) struct PresetManifest {
    version: String,
    pub(crate) presets: Vec<PresetManifestEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PresetManifestEntry {
    id: String,
    title: String,
    description: String,
    project_name: String,
    pub(crate) dir: String,
    files: Vec<String>,
}

impl PresetManifest {
    pub(crate) fn read(examples_dir: &Path) -> Result<Self, String> {
        let path = examples_dir.join("manifest.json");
        let source = read_text(&path)?;
        let manifest: Self = serde_json::from_str(&source)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if manifest.version != "1" {
            return Err(format!(
                "{}: unsupported manifest version {:?}",
                path.display(),
                manifest.version
            ));
        }
        Ok(manifest)
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_presets_from_dir(examples_dir: &Path) -> Result<Vec<ProjectPreset>, String> {
    PresetManifest::read(examples_dir)?
        .presets
        .into_iter()
        .map(|entry| {
            let dir = examples_dir.join(&entry.dir);
            let sources = entry
                .files
                .into_iter()
                .map(|id| read_text(&dir.join(&id)).map(|source| (id, source)))
                .collect::<Result<Vec<_>, _>>()?;
            let loaded = load_project_from_sources(&entry.project_name, &sources);
            if !loaded.diagnostics.is_empty() {
                let messages = loaded
                    .diagnostics
                    .iter()
                    .map(|diagnostic| {
                        let path = dir.join(&diagnostic.file_id);
                        if let Some(line) = diagnostic.line {
                            format!("{}:{line}: {}", path.display(), diagnostic.message)
                        } else {
                            format!("{}: {}", path.display(), diagnostic.message)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(messages);
            }
            Ok(ProjectPreset {
                id: entry.id,
                title: entry.title,
                description: entry.description,
                project: loaded.project,
            })
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn builtin_project_presets() -> Vec<ProjectPreset> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    load_presets_from_dir(&dir).expect("built-in example projects should load")
}

#[cfg(target_arch = "wasm32")]
pub fn builtin_project_presets() -> Vec<ProjectPreset> {
    Vec::new()
}
