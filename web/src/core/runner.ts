import { ui } from '../i18n';
import type { ExecResult, GrimoireProject } from './types';
import { generateProjectCCode, interpretProject } from './wasmBridge';

export type RunnerKind = 'wasm_interp' | 'local_clang';

export const V2_RUNNER_URL = 'http://127.0.0.1:3842';

export async function checkLocalClangHealth(): Promise<{ available: boolean; compiler?: string }> {
  if (typeof window !== 'undefined' && window.location.protocol === 'https:') {
    return { available: false };
  }
  try {
    const r = await fetch(`${V2_RUNNER_URL}/api/health`);
    if (!r.ok) return { available: false };
    const d = await r.json();
    return { available: Boolean(d.ok), compiler: d.compiler };
  } catch {
    return { available: false };
  }
}

export async function runGrimoireProject(
  project: GrimoireProject,
  kind: RunnerKind,
): Promise<ExecResult> {
  if (kind === 'wasm_interp') {
    return interpretProject(project, 50000);
  }
  const cCode = generateProjectCCode(project);
  const traceRes = interpretProject(project, 50000);
  try {
    const r = await fetch(`${V2_RUNNER_URL}/api/run`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ c_code: cCode }),
    });
    const data = await r.json();
    return {
      stdout: data.stdout || '',
      exit_code: data.exit_code ?? (data.ok ? 0 : 1),
      mana_used: traceRes.mana_used,
      trace: traceRes.trace,
      invariant_violation: data.ok ? null : data.stderr?.includes('Assertion failed') ? data.stderr : null,
      error: data.ok ? null : data.stderr || ui.runner.nativeFailure,
      backend: ui.runner.nativeBackend(data.compiler, data.compile_ms, data.run_ms),
    };
  } catch {
    return {
      stdout: '',
      exit_code: 1,
      mana_used: 0,
      trace: [],
      invariant_violation: null,
      error: ui.runner.offlineError,
      backend: ui.runner.offlineBackend,
    };
  }
}
