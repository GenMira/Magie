import type { ExecResult, Program } from './types';
import { generateCCode, interpretProgram } from './wasmBridge';

export type RunnerKind = 'wasm_interp' | 'local_clang';

export interface MagicRunner {
  readonly kind: RunnerKind;
  readonly label: string;
  run(program: Program): Promise<ExecResult>;
}

export const LOCAL_RUNNER_URL = 'http://127.0.0.1:3841';

export class WasmInterpRunner implements MagicRunner {
  readonly kind = 'wasm_interp' as const;
  readonly label = 'WASM 内蔵インタプリタ（魔力フロー可視化）';

  async run(program: Program): Promise<ExecResult> {
    const t0 = performance.now();
    const res = interpretProgram(program, 50000);
    return {
      ...res,
      backend: 'Rust WASM Interpreter',
      timing_ms: Math.round((performance.now() - t0) * 10) / 10,
    };
  }
}

export class LocalClangRunner implements MagicRunner {
  readonly kind = 'local_clang' as const;
  readonly label = 'Local Clang（本物Cネイティブ実行）';

  async checkHealth(): Promise<{ available: boolean; compiler?: string }> {
    try {
      const resp = await fetch(`${LOCAL_RUNNER_URL}/api/health`, { method: 'GET' });
      if (!resp.ok) return { available: false };
      const data = await resp.json();
      return { available: Boolean(data.ok), compiler: data.compiler };
    } catch {
      return { available: false };
    }
  }

  async run(program: Program): Promise<ExecResult> {
    const cCode = generateCCode(program);
    // Also gather trace from WASM interpreter so the magic circle still glows during native C runs!
    const traceRes = interpretProgram(program, 50000);
    try {
      const resp = await fetch(`${LOCAL_RUNNER_URL}/api/run`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ c_code: cCode }),
      });
      const data = await resp.json();
      return {
        stdout: data.stdout || '',
        exit_code: data.exit_code ?? (data.ok ? 0 : 1),
        mana_used: traceRes.mana_used,
        trace: traceRes.trace,
        error: data.ok ? null : data.stderr || 'Clang compilation/execution failed',
        backend: `Native ${data.compiler || 'clang'} (compile ${data.compile_ms}ms / run ${data.run_ms}ms)`,
        timing_ms: (data.compile_ms || 0) + (data.run_ms || 0),
      };
    } catch {
      return {
        stdout: '',
        exit_code: 1,
        mana_used: 0,
        trace: [],
        error:
          'ローカル実行サーバー (magic-runner) に接続できません。`cargo run -p magic-runner` を起動するか、WASM内蔵モードに切り替えてください。',
        backend: 'Local Clang (offline)',
      };
    }
  }
}
