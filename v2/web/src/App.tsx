import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { EditorTabs } from './components/EditorTabs';
import { ExplorerSidebar } from './components/ExplorerSidebar';
import { GlyphStudioModal } from './components/GlyphStudioModal';
import { ZoneInspector } from './components/ZoneInspector';
import { loadGlyphPack, type GlyphPack } from './core/glyphPack';
import { checkLocalClangHealth, runGrimoireProject, type RunnerKind } from './core/runner';
import type {
  ClassFile,
  ClassScene,
  Diagnostic,
  ExecResult,
  GrimoireProject,
  ProjectPreset,
} from './core/types';
import {
  buildClassScene,
  checkProject,
  ensureWasmReady,
  generateProjectCCode,
  getProjectPresets,
} from './core/wasmBridge';
import { SkimaCircleRenderer } from './renderer/SkimaCircleRenderer';

export const App: React.FC = () => {
  const [ready, setReady] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);
  const [glyphPack, setGlyphPack] = useState<GlyphPack | null>(null);
  const [presets, setPresets] = useState<ProjectPreset[]>([]);
  const [presetId, setPresetId] = useState('school_student');
  const [project, setProject] = useState<GrimoireProject | null>(null);

  const [openFileIds, setOpenFileIds] = useState<string[]>([]);
  const [activeFileId, setActiveFileId] = useState<string>('');
  const [selectedZoneId, setSelectedZoneId] = useState<string | null>(null);

  const [decipherMode, setDecipherMode] = useState(false);
  const [inkTheme, setInkTheme] = useState<'dark' | 'light'>('dark');
  const [rightTab, setRightTab] = useState<'inspector' | 'c_code' | 'console'>('inspector');
  const [runnerKind, setRunnerKind] = useState<RunnerKind>('wasm_interp');
  const [clangHealthy, setClangHealthy] = useState(false);
  const [execResult, setExecResult] = useState<ExecResult | null>(null);
  const [running, setRunning] = useState(false);

  const [traceIdx, setTraceIdx] = useState(-1);
  const [playingTrace, setPlayingTrace] = useState(false);
  const [showGlyphStudio, setShowGlyphStudio] = useState(false);
  const svgRef = useRef<SVGSVGElement | null>(null);

  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        await ensureWasmReady();
        const [pack, loadedPresets, health] = await Promise.all([
          loadGlyphPack(),
          Promise.resolve(getProjectPresets()),
          checkLocalClangHealth(),
        ]);
        if (!alive) return;
        setGlyphPack(pack);
        setPresets(loadedPresets);
        setClangHealthy(health.available);
        const first = loadedPresets.find((p) => p.id === 'school_student') || loadedPresets[0];
        if (first) {
          setPresetId(first.id);
          setProject(first.project);
          const ids = first.project.files.map((f) => f.id);
          setOpenFileIds(ids);
          // Show Student.circle first so all 5 SKIMA zones (core+invariant, sub-ring+moon, hexagram, ctor, 5 methods) shine!
          setActiveFileId(ids[0]);
          setSelectedZoneId(`${ids[0]}:core`);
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

  const activeFile: ClassFile | null = useMemo(() => {
    if (!project) return null;
    return project.files.find((f) => f.id === activeFileId) || project.files[0] || null;
  }, [project, activeFileId]);

  const scene: ClassScene | null = useMemo(() => {
    if (!ready || !project || !activeFile) return null;
    try {
      return buildClassScene(project, activeFile.id);
    } catch {
      return null;
    }
  }, [ready, project, activeFile]);

  const diagnostics: Diagnostic[] = useMemo(() => {
    if (!ready || !project) return [];
    try {
      return checkProject(project);
    } catch {
      return [];
    }
  }, [ready, project]);

  const generatedC = useMemo(() => {
    if (!ready || !project) return '';
    try {
      return generateProjectCCode(project);
    } catch (err) {
      return `/* Error: ${String(err)} */`;
    }
  }, [ready, project]);

  // Mana trace playback timer (automatically switches plane tab when execution crosses classes!)
  useEffect(() => {
    if (!playingTrace || !execResult || execResult.trace.length === 0) return;
    const t = window.setInterval(() => {
      setTraceIdx((prev) => {
        if (prev + 1 >= execResult.trace.length) {
          setPlayingTrace(false);
          return prev;
        }
        return prev + 1;
      });
    }, 240);
    return () => window.clearInterval(t);
  }, [playingTrace, execResult]);

  const activeTrace =
    execResult && traceIdx >= 0 && traceIdx < execResult.trace.length
      ? execResult.trace[traceIdx]
      : null;

  useEffect(() => {
    if (activeTrace && project?.files.some((f) => f.id === activeTrace.file_id)) {
      setActiveFileId(activeTrace.file_id);
      setOpenFileIds((ids) => (ids.includes(activeTrace.file_id) ? ids : [...ids, activeTrace.file_id]));
    }
  }, [activeTrace, project]);

  const errorZoneIds = useMemo(() => {
    const s = new Set<string>();
    for (const d of diagnostics) {
      if (d.file_id === activeFile?.id) s.add(d.zone_id);
    }
    if (execResult?.invariant_violation && activeFile) {
      s.add(`${activeFile.id}:core`);
      for (const inv of activeFile.invariants) s.add(inv.id);
    }
    return s;
  }, [diagnostics, activeFile, execResult]);

  const handleSelectPreset = (id: string) => {
    const found = presets.find((p) => p.id === id);
    if (!found) return;
    setPresetId(id);
    setProject(found.project);
    const ids = found.project.files.map((f) => f.id);
    setOpenFileIds(ids);
    setActiveFileId(ids[0]);
    setSelectedZoneId(`${ids[0]}:core`);
    setExecResult(null);
    setTraceIdx(-1);
    setPlayingTrace(false);
  };

  const handleOpenFile = useCallback((fileId: string) => {
    setActiveFileId(fileId);
    setOpenFileIds((prev) => (prev.includes(fileId) ? prev : [...prev, fileId]));
    setSelectedZoneId(`${fileId}:core`);
  }, []);

  const handleCloseTab = useCallback(
    (fileId: string) => {
      setOpenFileIds((prev) => {
        const next = prev.filter((id) => id !== fileId);
        if (activeFileId === fileId && next.length > 0) {
          setActiveFileId(next[next.length - 1]);
        }
        return next;
      });
    },
    [activeFileId],
  );

  const handleJumpClass = useCallback(
    (className: string) => {
      if (!project) return;
      const target = project.files.find((f) => f.class_name === className);
      if (target) {
        handleOpenFile(target.id);
      }
    },
    [project, handleOpenFile],
  );

  const handleCreateClass = () => {
    if (!project) return;
    const rawName = window.prompt('新規クラスの英語名を入力してください（例: Course）');
    const className = rawName?.trim();
    if (!className) return;
    const pkg = activeFile?.package || 'app';
    const newId = `${pkg}/${className}.circle`;
    if (project.files.some((f) => f.id === newId || f.class_name === className)) {
      alert('同じ名前のクラス平面がすでに存在します');
      return;
    }
    const newFile: ClassFile = {
      id: newId,
      package: pkg,
      class_name: className,
      is_entry: false,
      summary: `${className} クラス平面`,
      imports: [{ id: `imp:stdio:${Date.now()}`, target: '<stdio.h>', is_stdlib: true }],
      extends: null,
      implements: [],
      invariants: [],
      fields: [
        {
          id: `fld:id:${Date.now()}`,
          name: 'id',
          ty: 'int',
          visibility: 'private',
          default_expr: '0',
        },
      ],
      structs: [],
      constructor: {
        id: `ctor:${className}`,
        params: [{ name: 'id', ty: 'int' }],
        body: ['this.id = id'],
      },
      methods: [
        {
          id: `m:getId:${Date.now()}`,
          name: 'getId',
          return_type: 'int',
          params: [],
          visibility: 'public',
          is_static: false,
          body: ['return this.id'],
        },
      ],
    };
    setProject((p) => (p ? { ...p, files: [...p.files, newFile] } : p));
    handleOpenFile(newId);
  };

  const handleDeleteFile = (fileId: string) => {
    if (!project) return;
    const remaining = project.files.filter((f) => f.id !== fileId);
    if (remaining.length === 0) return;
    setProject({ ...project, files: remaining });
    setOpenFileIds((prev) => prev.filter((id) => id !== fileId));
    if (activeFileId === fileId) {
      setActiveFileId(remaining[0].id);
    }
  };

  const handleUpdateActiveFile = useCallback(
    (updater: (f: ClassFile) => ClassFile) => {
      setProject((prev) => {
        if (!prev || !activeFile) return prev;
        return {
          ...prev,
          files: prev.files.map((f) => (f.id === activeFile.id ? updater(f) : f)),
        };
      });
    },
    [activeFile],
  );

  const handleInvoke = async () => {
    if (!project) return;
    setRunning(true);
    setRightTab('console');
    try {
      const res = await runGrimoireProject(project, runnerKind);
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

  const handleExportSvg = () => {
    if (!svgRef.current || !activeFile) return;
    const xml = new XMLSerializer().serializeToString(svgRef.current);
    const blob = new Blob([xml], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${activeFile.class_name}.svg`;
    a.click();
    URL.revokeObjectURL(url);
  };

  if (bootError) {
    return (
      <div className="boot-screen">
        <h1>✦ Grimoire v2 初期化エラー</h1>
        <pre>{bootError}</pre>
      </div>
    );
  }

  if (!ready || !glyphPack || !project || !activeFile || !scene) {
    return (
      <div className="boot-screen">
        <div className="boot-spinner" />
        <p>Grimoire v2 (1平面1クラス OOP 魔導書IDE) を展開中…</p>
      </div>
    );
  }

  return (
    <div className="ide-shell">
      {/* Top IDE Command Bar */}
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand">
            <span className="brand-sigil">✡</span>
            <span>GRIMOIRE v2</span>
            <span className="brand-sub">1-PLANE = 1-CLASS OOP</span>
          </div>
          <select
            className="preset-select"
            value={presetId}
            onChange={(e) => handleSelectPreset(e.target.value)}
            aria-label="プロジェクトプリセット"
          >
            {presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.title}
              </option>
            ))}
          </select>
        </div>

        <div className="topbar-right">
          <button
            type="button"
            className={`btn-toggle ${inkTheme === 'light' ? 'active' : ''}`}
            onClick={() => setInkTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
            title="漆黒×白銀 と SKIMA原画風の白紙×墨黒 を切替"
          >
            {inkTheme === 'dark' ? '◐ 漆黒モード' : '◑ 羊皮紙(墨黒)'}
          </button>
          <button
            type="button"
            className={`btn-toggle ${decipherMode ? 'active' : ''}`}
            onClick={() => setDecipherMode((v) => !v)}
          >
            {decipherMode ? '👁 解読 ON' : '👁 解読モード'}
          </button>
          <button type="button" className="btn-ghost" onClick={() => setShowGlyphStudio(true)}>
            ᚱ グリフ差替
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
                void checkLocalClangHealth().then((h) => setClangHealthy(h.available));
              }
            }}
            aria-label="実行エンジン"
          >
            <option value="wasm_interp">WASM内蔵（契約検証）</option>
            <option value="local_clang">Local Clang ({clangHealthy ? '接続済' : '未起動'})</option>
          </select>
          <button type="button" className="btn-invoke" onClick={handleInvoke} disabled={running}>
            {running ? '詠唱中…' : '✦ プロジェクト実行'}
          </button>
        </div>
      </header>

      {/* Main VSCode 3-Pane Workspace: Explorer | Tabs + Magic Circle Canvas | Right Inspector */}
      <div className="ide-body">
        <ExplorerSidebar
          project={project}
          activeFileId={activeFile.id}
          selectedZoneId={selectedZoneId}
          onOpenFile={handleOpenFile}
          onCreateClass={handleCreateClass}
          onDeleteFile={handleDeleteFile}
          onSelectZone={(z) => {
            setSelectedZoneId(z);
            setRightTab('inspector');
          }}
        />

        <section className="editor-center">
          <EditorTabs
            openFileIds={openFileIds}
            activeFileId={activeFile.id}
            files={project.files}
            onSelectTab={handleOpenFile}
            onCloseTab={handleCloseTab}
          />
          <div className="canvas-stage">
            <SkimaCircleRenderer
              scene={scene}
              glyphPack={glyphPack}
              decipherMode={decipherMode}
              inkTheme={inkTheme}
              selectedZoneId={selectedZoneId}
              activeZoneId={activeTrace?.file_id === activeFile.id ? activeTrace.zone_id : null}
              errorZoneIds={errorZoneIds}
              svgRef={svgRef}
              onSelectZone={(z) => {
                setSelectedZoneId(z);
                setRightTab('inspector');
              }}
              onJumpClass={handleJumpClass}
            />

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
                  {playingTrace ? '⏸ 停止' : '▶ 魔力再生'}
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
                  {activeTrace ? ` · ${activeTrace.file_id.split('/').pop()} · ${activeTrace.note}` : ''}
                </span>
              </div>
            )}
          </div>
        </section>

        <aside className="drawer">
          <div className="drawer-tabs">
            <button
              type="button"
              className={rightTab === 'inspector' ? 'active' : ''}
              onClick={() => setRightTab('inspector')}
            >
              ゾーン編集
            </button>
            <button
              type="button"
              className={rightTab === 'c_code' ? 'active' : ''}
              onClick={() => setRightTab('c_code')}
            >
              統合 C99
            </button>
            <button
              type="button"
              className={rightTab === 'console' ? 'active' : ''}
              onClick={() => setRightTab('console')}
            >
              コンソール {diagnostics.length > 0 ? `(${diagnostics.length})` : ''}
            </button>
          </div>

          {rightTab === 'inspector' && (
            <ZoneInspector
              project={project}
              activeFile={activeFile}
              selectedZoneId={selectedZoneId}
              glyphPack={glyphPack}
              onUpdateFile={handleUpdateActiveFile}
              onSelectZone={setSelectedZoneId}
              onJumpClass={handleJumpClass}
            />
          )}

          {rightTab === 'c_code' && (
            <div className="drawer-body">
              <div className="muted-note">
                全クラス平面（{project.files.length} ファイル）を統合した純C99コード（継承＋<code>assert</code>不変条件付き）
              </div>
              <pre className="c-readonly">{generatedC}</pre>
            </div>
          )}

          {rightTab === 'console' && (
            <div className="drawer-body">
              {diagnostics.length > 0 && (
                <div className="diag-box">
                  <div className="sub-head">⚠ 術式破綻（静的チェック）</div>
                  {diagnostics.map((d, i) => (
                    <div key={i} className="diag-item">
                      <code>{d.file_id}</code> · {d.message}
                    </div>
                  ))}
                </div>
              )}
              {execResult ? (
                <>
                  <div className="exec-meta">
                    <span>実行系: {execResult.backend}</span>
                    <span>
                      消費魔力: {execResult.mana_used} steps / exit {execResult.exit_code}
                    </span>
                  </div>
                  {execResult.invariant_violation && (
                    <div className="error-banner">🛡 {execResult.invariant_violation}</div>
                  )}
                  {execResult.error && !execResult.invariant_violation && (
                    <div className="error-banner">⚠ {execResult.error}</div>
                  )}
                  <div className="sub-head">標準出力 (stdout)</div>
                  <pre className="stdout-box">{execResult.stdout || '(出力なし)'}</pre>
                </>
              ) : (
                <div className="muted-note">
                  右上の <strong>✦ プロジェクト実行</strong> を押すと、エントリクラス（<code>{project.entry_class}.circle</code>）から全クラス連携で実行され、各クラス平面を跨いで魔力フローが再生されます。
                </div>
              )}
            </div>
          )}
        </aside>
      </div>

      {showGlyphStudio && (
        <GlyphStudioModal
          glyphPack={glyphPack}
          onUpdatePack={setGlyphPack}
          onResetPack={async () => setGlyphPack(await loadGlyphPack())}
          onClose={() => setShowGlyphStudio(false)}
        />
      )}
    </div>
  );
};
