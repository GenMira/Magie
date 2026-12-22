import init, {
  add_class_json,
  add_function_json,
  append_statement_json,
  build_scene_dense_json,
  build_scene_json,
  build_scene_radial_json,
  check_program_json,
  delete_ring_json,
  generate_c_code,
  get_presets_json,
  insert_empty_ring_json,
  interpret_program_json,
  parse_c_to_program_json,
  preview_chant_tokens_json,
  update_ring_code_json,
  update_statement_json,
} from '../wasm-pkg/magic_wasm';
import type {
  ChantPreview,
  Diagnostic,
  ExecResult,
  PresetInfo,
  Program,
  RingEditResult,
  Scene,
} from './types';

let initialized = false;

export async function ensureWasmReady(): Promise<void> {
  if (!initialized) {
    await init();
    initialized = true;
  }
}

export function getPresets(): PresetInfo[] {
  return JSON.parse(get_presets_json()) as PresetInfo[];
}

export function buildScene(program: Program): Scene {
  return JSON.parse(build_scene_json(JSON.stringify(program))) as Scene;
}

export function buildSceneDense(program: Program): Scene {
  return JSON.parse(build_scene_dense_json(JSON.stringify(program))) as Scene;
}

export function buildSceneRadial(program: Program): Scene {
  return JSON.parse(build_scene_radial_json(JSON.stringify(program))) as Scene;
}

export function generateCCode(program: Program): string {
  return generate_c_code(JSON.stringify(program));
}

export function parseCToProgram(cCode: string): Program {
  return JSON.parse(parse_c_to_program_json(cCode)) as Program;
}

export function checkProgram(program: Program): Diagnostic[] {
  return JSON.parse(check_program_json(JSON.stringify(program))) as Diagnostic[];
}

export function interpretProgram(program: Program, manaLimit = 50000): ExecResult {
  const res = JSON.parse(interpret_program_json(JSON.stringify(program), manaLimit)) as ExecResult;
  return { ...res, backend: 'Rust WASM Interpreter' };
}

export function previewChantTokens(code: string, knownClasses: string[]): ChantPreview {
  return JSON.parse(
    preview_chant_tokens_json(code, JSON.stringify(knownClasses)),
  ) as ChantPreview;
}

export function updateStatement(program: Program, placeId: string, code: string): Program {
  return JSON.parse(update_statement_json(JSON.stringify(program), placeId, code)) as Program;
}

export function updateRingCode(program: Program, placeId: string, code: string): RingEditResult {
  return JSON.parse(
    update_ring_code_json(JSON.stringify(program), placeId, code),
  ) as RingEditResult;
}

export function insertEmptyRing(
  program: Program,
  anchorId: string,
  after: boolean,
): RingEditResult {
  return JSON.parse(
    insert_empty_ring_json(JSON.stringify(program), anchorId, after),
  ) as RingEditResult;
}

export function deleteRing(program: Program, placeId: string): Program {
  return JSON.parse(delete_ring_json(JSON.stringify(program), placeId)) as Program;
}

export function appendStatement(program: Program, parentId: string, code: string): Program {
  return JSON.parse(append_statement_json(JSON.stringify(program), parentId, code)) as Program;
}

export function addFunction(program: Program, name: string, retType: string): Program {
  return JSON.parse(add_function_json(JSON.stringify(program), name, retType)) as Program;
}

export function addClass(program: Program, name: string): Program {
  return JSON.parse(add_class_json(JSON.stringify(program), name)) as Program;
}
