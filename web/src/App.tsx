import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { GlyphStudioModal } from './components/GlyphStudioModal';
import { RingInspectorPanel } from './components/RingInspectorPanel';
import { loadGlyphPack, type GlyphPack } from './core/glyphPack';
import { LocalClangRunner, WasmInterpRunner, type RunnerKind } from './core/runner';
import type { Diagnostic, ExecResult, NodeHitbox, PresetInfo, Program, Scene } from './core/types';
import {
  addClass,
  addFunction,
  buildScene,
  buildSceneDense,
  buildSceneRadial,
  checkProgram,
  deleteRing,
  ensureWasmReady,
  generateCCode,
  getPresets,
  insertEmptyRing,
  parseCToProgram,
  updateRingCode,
} from './core/wasmBridge';
import { SvgMagicRenderer } from './renderer/SvgMagicRenderer';
import { SvgMagicRendererDense } from './renderer/SvgMagicRendererDense';

const wasmRunner = new WasmInterpRunner();
const clangRunner = new LocalClangRunner();

export const App: React.FC = () => {
  const [ready, setReady] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);
  const [glyphPack, setGlyphPack] = useState<GlyphPack | null>(null);
  const [presets, setPresets] = useState<PresetInfo[]>([]);
  const [activePresetId, setActivePresetId] = useState<string>('fizzbuzz');
  const [program, setProgram] = useState<Program | null>(null);

  const [decipherMode, setDecipherMode] = useState(false);
  const [layoutMode, setLayoutMode] = useState<'v3_radial' | 'v2_dense' | 'v1_classic'>('v3_radial');
  const [selectedPlaceId, setSelectedPlaceId] = useState<string | null>(null);
  const [autoFocusNonce, setAutoFocusNonce] = useState(0);

  const [rightTab, setRightTab] = useState<'line_editor' | 'c_code' | 'console' | 'bigraph'>(
    'line_editor',
  );
  const [cDraft, setCDraft] = useState('');
  const [cDirty, setCDirty] = useState(false);
  const [cParseError, setCParseError] = useState<string | null>(null);

  const [runnerKind, setRunnerKind] = useState<RunnerKind>('wasm_interp');
  const [clangHealthy, setClangHealthy] = useState(false);
  const [execResult, setExecResult] = useState<ExecResult | null>(null);
  const [running, setRunning] = useState(false);

  // Mana flow trace animation state
  const [traceIdx, setTraceIdx] = useState<number>(-1);
  const [playingTrace, setPlayingTrace] = useState(false);

  const [showGlyphStudio, setShowGlyphStudio] = useState(false);
  const [showDrawer, setShowDrawer] = useState(true);
  const svgRef = useRef<SVGSVGElement | null>(null);

  // Boot WASM & external glyph pack
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        await ensureWasmReady();
        const [pack, loadedPresets, health] = await Promise.all([
          loadGlyphPack(),
          Promise.resolve(getPresets()),
          clangRunner.checkHealth(),
        ]);
        if (!alive) return;
        setGlyphPack(pack);
        setPresets(loadedPresets);
        setClangHealthy(health.available);
        const first = loadedPresets.find((p) => p.id === 'fizzbuzz') || loadedPresets[0];
        if (first) {
          setActivePresetId(first.id);
          setProgram(first.program);
          setCDraft(generateCCode(first.program));
        }
        setReady(true);
      } catch (err) {
        if (!alive) return;
        setBootError(String(err));
      }
    })();
    return () => {
      alive = false;
    };
  }, []);

  // Recompute abstract Scene & diagnostics whenever Bigraph IR or layout mode changes
  const scene: Scene | null = useMemo(() => {
    if (!ready || !program) return null;
    try {
      if (layoutMode === 'v3_radial') return buildSceneRadial(program);
      if (layoutMode === 'v2_dense') return buildSceneDense(program);
      return buildScene(program);
    } catch {
      return null;
    }
  }, [ready, program, layoutMode]);

  const diagnostics: Diagnostic[] = useMemo(() => {
    if (!ready || !program) return [];
    try {
      return checkProgram(program);
    } catch {
      return [];
    }
  }, [ready, program]);

  // All concentric ring rows (main first, then satellites) for outline & arrow-key navigation
  const allRows: NodeHitbox[] = useMemo(() => {
    if (!scene) return [];
    return scene.hitboxes.filter((h) => h.ring_r != null);
  }, [scene]);

  const selectedHitbox: NodeHitbox | null = useMemo(() => {
    if (!scene || !selectedPlaceId) return null;
    return scene.hitboxes.find((h) => h.place_id === selectedPlaceId) ?? null;
  }, [scene, selectedPlaceId]);

  // Sync generated C code when program updates
  useEffect(() => {
    if (!ready || !program || cDirty) return;
    try {
      setCDraft(generateCCode(program));
    } catch {
      // ignore
    }
  }, [ready, program, cDirty]);

  // Mana flow animation timer
  useEffect(() => {
    if (!playingTrace || !execResult || execResult.trace.length === 0) return;
    const timer = window.setInterval(() => {
      setTraceIdx((prev) => {
        if (prev + 1 >= execResult.trace.length) {
          setPlayingTrace(false);
          return prev;
        }
        return prev + 1;
      });
    }, 150);
    return () => window.clearInterval(timer);
  }, [playingTrace, execResult]);

  const activeTrace =
    execResult && traceIdx >= 0 && traceIdx < execResult.trace.length
      ? execResult.trace[traceIdx]
      : null;

  const activeLinkIds = useMemo(
    () => new Set<string>(activeTrace?.active_links ?? []),
    [activeTrace],
  );
  const errorPlaceIds = useMemo(
    () => new Set<string>(diagnostics.map((d) => d.place_id)),
    [diagnostics],
  );
  const knownClasses = useMemo(
    () => (program ? program.classes.map((c) => c.name) : []),
    [program],
  );

  const handleInsertEmpty = useCallback(
    (anchorId: string, after: boolean) => {
      if (!program) return;
      try {
        const res = insertEmptyRing(program, anchorId, after);
        setProgram(res.program);
        setCDirty(false);
        setSelectedPlaceId(res.place_id);
        setRightTab('line_editor');
        setShowDrawer(true);
        setAutoFocusNonce((n) => n + 1);
      } catch (err) {
        alert(`空円周の追加に失敗しました: ${String(err)}`);
      }
    },
    [program],
  );

  const handleCommitRingCode = useCallback(
    (placeId: string, code: string) => {
      if (!program) return;
      try {
        const res = updateRingCode(program, placeId, code);
        setProgram(res.program);
        setCDirty(false);
        setSelectedPlaceId(res.place_id);
      } catch (err) {
        alert(`刻印に失敗しました: ${String(err)}`);
      }
    },
    [program],
  );

  const handleDeleteRow = useCallback(
    (placeId: string) => {
      if (!program) return;
      const curIdx = allRows.findIndex((r) => r.place_id === placeId);
      const nextTarget =
        allRows[curIdx - 1]?.place_id ?? allRows[curIdx + 1]?.place_id ?? null;
      try {
        const next = deleteRing(program, placeId);
        setProgram(next);
        setCDirty(false);
        setSelectedPlaceId(nextTarget);
      } catch (err) {
        alert(`削除に失敗しました: ${String(err)}`);
      }
    },
    [program, allRows],
  );

  // Global keyboard shortcuts when a concentric ring is selected on the canvas (like a text editor!)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isTyping =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);
      if (isTyping || showGlyphStudio || !selectedPlaceId) return;

      if (e.key === 'Enter') {
        e.preventDefault();
        handleInsertEmpty(selectedPlaceId, !e.shiftKey);
        return;
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (allRows.length === 0) return;
        e.preventDefault();
        const curIdx = allRows.findIndex((r) => r.place_id === selectedPlaceId);
        if (curIdx === -1) {
          setSelectedPlaceId(allRows[0].place_id);
        } else {
          const nextIdx =
            e.key === 'ArrowDown'
              ? Math.min(allRows.length - 1, curIdx + 1)
              : Math.max(0, curIdx - 1);
          setSelectedPlaceId(allRows[nextIdx].place_id);
        }
        return;
      }
      if ((e.key === 'Backspace' || e.key === 'Delete') && selectedHitbox?.is_empty) {
        e.preventDefault();
        handleDeleteRow(selectedPlaceId);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    selectedPlaceId,
    selectedHitbox,
    allRows,
    showGlyphStudio,
    handleInsertEmpty,
    handleDeleteRow,
  ]);

  const handleSelectPreset = (id: string) => {
    const found = presets.find((p) => p.id === id);
    if (!found) return;
    setActivePresetId(id);
    setProgram(found.program);
    setCDirty(false);
    setCParseError(null);
    setSelectedPlaceId(null);
    setExecResult(null);
    setTraceIdx(-1);
    setPlayingTrace(false);
  };

  const handleSelectPlace = useCallback((placeId: string) => {
    setSelectedPlaceId(placeId);
    setRightTab('line_editor');
    setShowDrawer(true);
  }, []);

  const handleDragOffset = useCallback((placeId: string, ddx: number, ddy: number) => {
    setProgram((prev) => {
      if (!prev) return prev;
      const cur = prev.placements[placeId] || { dx: 0, dy: 0 };
      return {
        ...prev,
        placements: {
          ...prev.placements,
          [placeId]: { dx: cur.dx + ddx, dy: cur.dy + ddy },
        },
      };
    });
  }, []);

  const handleProjectFromC = () => {
    try {
      const parsed = parseCToProgram(cDraft);
      if (program) {
        parsed.name = program.name;
      }
      setProgram(parsed);
      setCDirty(false);
      setCParseError(null);
    } catch (err) {
      setCParseError(String(err));
    }
  };

  const handleInvoke = async () => {
    if (!program) return;
    setRunning(true);
    setRightTab('console');
    setShowDrawer(true);
    try {
      const runner = runnerKind === 'local_clang' ? clangRunner : wasmRunner;
      const res = await runner.run(program);
      setExecResult(res);
      if (res.trace.length > 0) {
        setTraceIdx(0);
        setPlayingTrace(true);
      } else {
        setTraceIdx(-1);
        setPlayingTrace(false);
      }
    } finally {
      setRunning(false);
    }
  };

  const handleAddFunction = () => {
    if (!program) return;
    const name = window.prompt('追加する衛星関数円の英語名を入力してください（例: calc_bonus）');
    if (!name?.trim()) return;
    try {
      setProgram(addFunction(program, name.trim(), 'int'));
      setCDirty(false);
    } catch (err) {
      alert(String(err));
    }
  };

  const handleAddClass = () => {
    if (!program) return;
    const name = window.prompt('追加する魔導具クラス円の名前を入力してください（例: Golem）');
    if (!name?.trim()) return;
    try {
      setProgram(addClass(program, name.trim()));
      setCDirty(false);
    } catch (err) {
      alert(String(err));
    }
  };

  const handleExportSvg = () => {
    if (!svgRef.current) return;
    const xml = new XMLSerializer().serializeToString(svgRef.current);
    const blob = new Blob([xml], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${(program?.name || 'astral-circle').toLowerCase().replace(/\s+/g, '-')}.svg`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleResetGlyphPack = async () => {
    const fresh = await loadGlyphPack();
    setGlyphPack(fresh);
  };

  if (bootError) {
    return (
      <div className="boot-screen">
        <h1>✦ Astral Circle 初期化エラー</h1>
        <pre>{bootError}</pre>
      </div>
    );
  }

  if (!ready || !glyphPack || !program || !scene) {
    return (
      <div className="boot-screen">
        <div className="boot-spinner" />
        <p>Rust WASM コア ＆ グリフパックを展開中…</p>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand">
            <span className="brand-sigil">✦</span>
            <span>ASTRAL CIRCLE</span>
          </div>
          <select
            className="preset-select"
            value={activePresetId}
            onChange={(e) => handleSelectPreset(e.target.value)}
            aria-label="プリセット魔法陣"
          >
            {presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.title}
              </option>
            ))}
          </select>

          <div className="tool-group">
            <button
              type="button"
              className="btn-ghost"
              onClick={() => handleInsertEmpty(selectedPlaceId || 'fn:main', true)}
              title="選択中の円周の下（内側）に空白の円周を追加 [Enter]"
            >
              + 空白円周 [Enter]
            </button>
            <button type="button" className="btn-ghost" onClick={handleAddFunction}>
              + 衛星関数円
            </button>
            <button type="button" className="btn-ghost" onClick={handleAddClass}>
              + クラス円(OOP)
            </button>
          </div>
        </div>

        <div className="topbar-right">
          <select
            className="runner-select"
            value={layoutMode}
            onChange={(e) =>
              setLayoutMode(e.target.value as 'v3_radial' | 'v2_dense' | 'v1_classic')
            }
            aria-label="魔法陣レイアウト方式"
            title="V3（内→外・比例分割）/ V2（外→内・罫線高密度）/ V1（現行）を即時切替"
          >
            <option value="v3_radial">◈ V3: 内→外・比例分割</option>
            <option value="v2_dense">◈ V2: 外→内・高密度罫線</option>
            <option value="v1_classic">◈ V1: 現行オリジナル</option>
          </select>
          <button
            type="button"
            className={`btn-toggle ${decipherMode ? 'active' : ''}`}
            onClick={() => setDecipherMode((v) => !v)}
            title="ルーン文字に元の英字・C式を重ね表示します"
          >
            {decipherMode ? '👁 解読モード ON' : '👁 解読モード'}
          </button>
          <button type="button" className="btn-ghost" onClick={() => setShowGlyphStudio(true)}>
            ᚱ グリフ / SVG差替
          </button>
          <button type="button" className="btn-ghost" onClick={handleExportSvg}>
            ↓ SVG保存
          </button>

          <select
            className="runner-select"
            value={runnerKind}
            onChange={(e) => {
              const next = e.target.value as RunnerKind;
              setRunnerKind(next);
              if (next === 'local_clang') {
                void clangRunner.checkHealth().then((h) => setClangHealthy(h.available));
              }
            }}
            aria-label="実行エンジン"
          >
            <option value="wasm_interp">WASM内蔵インタプリタ</option>
            <option value="local_clang">
              Local Clang ({clangHealthy ? '接続済' : '未起動'})
            </option>
          </select>

          <button type="button" className="btn-invoke" onClick={handleInvoke} disabled={running}>
            {running ? '詠唱中…' : '✦ 詠唱実行'}
          </button>

          <button
            type="button"
            className="btn-ghost"
            onClick={() => setShowDrawer((v) => !v)}
            title="右パネルを開閉"
          >
            {showDrawer ? 'パネル隠す ▸' : '◂ パネル表示'}
          </button>
        </div>
      </header>

      <main className="workspace">
        <section className="canvas-stage">
          {layoutMode === 'v1_classic' ? (
            <SvgMagicRenderer
              scene={scene}
              glyphPack={glyphPack}
              decipherMode={decipherMode}
              selectedPlaceId={selectedPlaceId}
              activePlaceId={activeTrace?.place_id ?? null}
              activeLinkIds={activeLinkIds}
              errorPlaceIds={errorPlaceIds}
              svgRef={svgRef}
              onSelectPlace={handleSelectPlace}
              onDragOffset={handleDragOffset}
            />
          ) : (
            <SvgMagicRendererDense
              scene={scene}
              glyphPack={glyphPack}
              decipherMode={decipherMode}
              selectedPlaceId={selectedPlaceId}
              activePlaceId={activeTrace?.place_id ?? null}
              activeLinkIds={activeLinkIds}
              errorPlaceIds={errorPlaceIds}
              svgRef={svgRef}
              onSelectPlace={handleSelectPlace}
              onDragOffset={handleDragOffset}
              onClickTailSpare={(anchorId) => handleInsertEmpty(anchorId, true)}
            />
          )}

          {execResult && execResult.trace.length > 0 && (
            <div className="trace-bar">
              <button
                type="button"
                className="btn-ghost"
                onClick={() => {
                  if (traceIdx + 1 >= execResult.trace.length) setTraceIdx(0);
                  setPlayingTrace((v) => !v);
                }}
              >
                {playingTrace ? '⏸ 一時停止' : '▶ 魔力再生'}
              </button>
              <input
                type="range"
                min={0}
                max={execResult.trace.length - 1}
                value={Math.max(0, traceIdx)}
                onChange={(e) => {
                  setPlayingTrace(false);
                  setTraceIdx(Number(e.target.value));
                }}
              />
              <span className="trace-meta">
                Step {Math.max(0, traceIdx) + 1}/{execResult.trace.length}
                {activeTrace ? ` · ${activeTrace.place_id} (${activeTrace.note})` : ''}
              </span>
            </div>
          )}
        </section>

        {showDrawer && (
          <aside className="drawer">
            <div className="drawer-tabs">
              <button
                type="button"
                className={rightTab === 'line_editor' ? 'active' : ''}
                onClick={() => setRightTab('line_editor')}
              >
                術式エディタ
              </button>
              <button
                type="button"
                className={rightTab === 'c_code' ? 'active' : ''}
                onClick={() => setRightTab('c_code')}
              >
                C99 相互変換
              </button>
              <button
                type="button"
                className={rightTab === 'console' ? 'active' : ''}
                onClick={() => setRightTab('console')}
              >
                コンソール {diagnostics.length > 0 ? `(${diagnostics.length})` : ''}
              </button>
              <button
                type="button"
                className={rightTab === 'bigraph' ? 'active' : ''}
                onClick={() => setRightTab('bigraph')}
              >
                Bigraph ({program.links.length})
              </button>
            </div>

            {rightTab === 'line_editor' && (
              <RingInspectorPanel
                selectedHitbox={selectedHitbox}
                allRows={allRows}
                knownClasses={knownClasses}
                glyphPack={glyphPack}
                autoFocusNonce={autoFocusNonce}
                onSelectRow={handleSelectPlace}
                onCommitCode={handleCommitRingCode}
                onInsertEmpty={handleInsertEmpty}
                onDeleteRow={handleDeleteRow}
              />
            )}

            {rightTab === 'c_code' && (
              <div className="drawer-body code-pane">
                <div className="pane-toolbar">
                  <span className="pane-note">
                    C99 / <code>class</code> 構文を編集して魔法陣へ逆投影できます
                  </span>
                  <button type="button" className="btn-primary" onClick={handleProjectFromC}>
                    ✦ 魔法陣へ投影
                  </button>
                </div>
                {cParseError && <div className="error-banner">⚠ 逆変換エラー: {cParseError}</div>}
                <textarea
                  className="c-editor"
                  value={cDraft}
                  onChange={(e) => {
                    setCDraft(e.target.value);
                    setCDirty(true);
                  }}
                  spellCheck={false}
                />
              </div>
            )}

            {rightTab === 'console' && (
              <div className="drawer-body console-pane">
                {diagnostics.length > 0 && (
                  <div className="diag-section">
                    <div className="section-title">⚠ 術式破綻（静的チェック）</div>
                    {diagnostics.map((d, i) => (
                      <div key={i} className="diag-item">
                        <code>{d.place_id}</code>: {d.message}
                      </div>
                    ))}
                  </div>
                )}

                {execResult ? (
                  <div className="exec-box">
                    <div className="exec-meta">
                      <span>実行系: {execResult.backend}</span>
                      <span>
                        消費魔力: {execResult.mana_used} steps / exit {execResult.exit_code}
                      </span>
                    </div>
                    {execResult.error && (
                      <div className="error-banner">⚠ 発動失敗: {execResult.error}</div>
                    )}
                    <div className="section-title">標準出力 (stdout)</div>
                    <pre className="stdout-box">{execResult.stdout || '(出力なし)'}</pre>
                  </div>
                ) : (
                  <div className="empty-console">
                    右上の <strong>✦ 詠唱実行</strong> を押すと、魔法陣が発光してここに結果が表示されます。
                  </div>
                )}
              </div>
            )}

            {rightTab === 'bigraph' && (
              <div className="drawer-body bigraph-pane">
                <div className="section-title">Place Graph（包含構造）</div>
                <ul className="bigraph-list">
                  {program.classes.map((c) => (
                    <li key={c.id}>
                      <strong>ClassCircle</strong> <code>{c.name}</code> ({c.fields.length} fields,{' '}
                      {c.methods.length} methods)
                    </li>
                  ))}
                  {program.functions.map((f) => (
                    <li key={f.id}>
                      <strong>FunctionCircle</strong> <code>{f.name}</code> ({f.body.length} top stmts)
                    </li>
                  ))}
                </ul>

                <div className="section-title">Link Graph（境界をまたぐ接続線: {program.links.length}）</div>
                <ul className="bigraph-list">
                  {program.links.map((l) => (
                    <li key={l.id}>
                      <span className={`link-tag kind-${l.kind}`}>{l.kind}</span>{' '}
                      <code>{l.from}</code> → <code>{l.to}</code> ({l.label})
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </aside>
        )}
      </main>

      {showGlyphStudio && (
        <GlyphStudioModal
          glyphPack={glyphPack}
          onUpdatePack={setGlyphPack}
          onResetPack={handleResetGlyphPack}
          onClose={() => setShowGlyphStudio(false)}
        />
      )}
    </div>
  );
};
