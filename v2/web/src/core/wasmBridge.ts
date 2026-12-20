import init, {
  build_class_scene_json,
  build_deployment_scene_json,
  check_project_json,
  generate_project_c_code,
  get_project_presets_json,
  interpret_project_json,
  preview_line_tokens_json,
} from '../wasm-pkg/magie_wasm';
import type {
  ClassScene,
  DeploymentScene,
  Diagnostic,
  ExecResult,
  GrimoireProject,
  LinePreview,
  ProjectPreset,
} from './types';

let initialized = false;

export async function ensureWasmReady(): Promise<void> {
  if (!initialized) {
    await init();
    initialized = true;
  }
}

export function getProjectPresets(): ProjectPreset[] {
  return JSON.parse(get_project_presets_json()) as ProjectPreset[];
}

export function buildClassScene(project: GrimoireProject, fileId: string): ClassScene {
  return JSON.parse(build_class_scene_json(JSON.stringify(project), fileId)) as ClassScene;
}

export function buildDeploymentScene(project: GrimoireProject): DeploymentScene {
  return JSON.parse(build_deployment_scene_json(JSON.stringify(project))) as DeploymentScene;
}

export function generateProjectCCode(project: GrimoireProject): string {
  return generate_project_c_code(JSON.stringify(project));
}

export function checkProject(project: GrimoireProject): Diagnostic[] {
  return JSON.parse(check_project_json(JSON.stringify(project))) as Diagnostic[];
}

export function interpretProject(project: GrimoireProject, manaLimit = 50000): ExecResult {
  const res = JSON.parse(
    interpret_project_json(JSON.stringify(project), manaLimit),
  ) as ExecResult;
  return { ...res, backend: 'magie WASM (Contract-Checked)' };
}

export function previewLineTokens(project: GrimoireProject, line: string): LinePreview {
  return JSON.parse(preview_line_tokens_json(JSON.stringify(project), line)) as LinePreview;
}
