import { ui } from '../i18n';
import init, {
  build_class_scene_json,
  build_deployment_scene_json,
  check_project_json,
  export_class_svg,
  export_project_svg,
  format_methods_buffer_json,
  generate_project_c_code,
  interpret_project_json,
  load_project_from_sources_json,
  parse_magie_svg_json,
  parse_methods_buffer_json,
  preview_line_tokens_json,
} from '../wasm-pkg/magie_wasm';
import type {
  ClassScene,
  DeploymentScene,
  Diagnostic,
  ExecResult,
  GrimoireProject,
  LinePreview,
  LoadedProject,
  MethodDef,
  MethodsBufferParseResult,
  SvgPayload,
} from './types';

let initialized = false;

export async function ensureWasmReady(): Promise<void> {
  if (!initialized) {
    await init();
    initialized = true;
  }
}

export function loadProjectFromSources(
  name: string,
  files: Array<{ id: string; source: string }>,
): LoadedProject {
  return JSON.parse(load_project_from_sources_json(name, JSON.stringify(files))) as LoadedProject;
}

export function buildClassScene(
  project: GrimoireProject,
  fileId: string,
  diagnostics: Diagnostic[] = [],
): ClassScene {
  const file = project.files.find((entry) => entry.id === fileId);
  if (file?.methods_source != null && file.kind !== 'enum') {
    // Give declaration errors that have no MethodDef a sector in the existing ring layout.
    const lines = file.methods_source.split(/\r?\n/);
    const orphanErrors = new Map<number, MethodDef>();
    for (const { file_id, zone_id, line, message } of diagnostics) {
      if (file_id !== fileId || !zone_id.startsWith('buffer:') || !line || orphanErrors.has(line)) continue;
      orphanErrors.set(line, {
        id: zone_id,
        name: `L${line}`,
        visibility: 'public',
        return_type: 'void',
        is_static: true,
        params: [],
        body: [],
        source_start_line: line,
        // The WASM layout uses usize::MAX to identify a declaration error.
        parse_errors: [{ line, body_index: 0xffffffff, zone_id, text: lines[line - 1] ?? '', message }],
      });
    }
    let hasRawBodyLines = false;
    const methods = file.methods.map((method) => {
      const bodyErrors = method.parse_errors?.filter((error) => error.body_index < method.body.length);
      if (!bodyErrors?.length) return method;
      hasRawBodyLines = true;
      const body = [...method.body];
      for (const error of bodyErrors) body[error.body_index] = error.text.trim();
      return { ...method, body };
    });
    if (orphanErrors.size || hasRawBodyLines) {
      const sceneMethods = [...methods, ...orphanErrors.values()].sort(
        (a, b) => (a.source_start_line ?? 0) - (b.source_start_line ?? 0),
      );
      project = { ...project, files: project.files.map((entry) => entry === file ? { ...file, methods: sceneMethods } : entry) };
    }
  }
  const scene = JSON.parse(build_class_scene_json(JSON.stringify(project), fileId)) as ClassScene;
  if (file?.methods_source != null) {
    const errors = new Map(file.methods.flatMap((method) => (method.parse_errors ?? []).map((error) => [error.zone_id, error] as const)));
    for (const cmd of scene.commands) {
      if (cmd.cmd !== 'arc_sector' || !cmd.is_error) continue;
      const error = errors.get(cmd.zone_id);
      if (error) {
        cmd.source_line = error.line;
        cmd.plain_text = error.text;
      } else if (cmd.zone_id.startsWith('buffer:') && cmd.source_line) {
        cmd.plain_text = file.methods_source.split(/\r?\n/)[cmd.source_line - 1] ?? '';
      }
    }
  }
  return scene;
}

export function parseMethodsBuffer(project: GrimoireProject, fileId: string, source: string): MethodsBufferParseResult {
  return JSON.parse(parse_methods_buffer_json(JSON.stringify(project), fileId, source)) as MethodsBufferParseResult;
}

export function formatMethodsBuffer(project: GrimoireProject, fileId: string): string {
  return format_methods_buffer_json(JSON.stringify(project), fileId);
}

export function buildDeploymentScene(project: GrimoireProject): DeploymentScene {
  return JSON.parse(build_deployment_scene_json(JSON.stringify(project))) as DeploymentScene;
}

export function exportProjectSvg(project: GrimoireProject, light: boolean): string {
  return export_project_svg(JSON.stringify(project), light);
}

export function exportClassSvg(project: GrimoireProject, fileId: string, light: boolean): string {
  return export_class_svg(JSON.stringify(project), fileId, light);
}

export function parseMagieSvg(svgText: string): SvgPayload {
  return JSON.parse(parse_magie_svg_json(svgText)) as SvgPayload;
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
  return { ...res, backend: ui.runner.wasmBackend };
}

export function previewLineTokens(project: GrimoireProject, line: string): LinePreview {
  return JSON.parse(preview_line_tokens_json(JSON.stringify(project), line)) as LinePreview;
}
