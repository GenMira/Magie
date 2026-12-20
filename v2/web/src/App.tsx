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
  DeploymentScene,
  Diagnostic,
  ExecResult,
  GrimoireProject,
  ProjectPreset,
} from './core/types';
import {
  buildClassScene,
  buildDeploymentScene,
  checkProject,
  ensureWasmReady,
  generateProjectCCode,
  getProjectPresets,
} from './core/wasmBridge';
import { DeploymentCircleRenderer } from './renderer/DeploymentCircleRenderer';
import { SkimaCircleRenderer } from './renderer/SkimaCircleRenderer';

const TRACE_SPEED_PRESETS = [
  { id: 'instant', label: '⚡ 爆速 (16ms×2)', intervalMs: 16, stepBy: 2 },
  { id: 'ultra', label: '⚡ 超高速 (25ms)', intervalMs: 25, stepBy: 1 },
  { id: 'fast', label: '⚡ 高速 (60ms)', intervalMs: 60, stepBy: 1 },
  { id: 'normal', label: '標準 (150ms)', intervalMs: 150, stepBy: 1 },
  { id: 'slow', label: 'じっくり (350ms)', intervalMs: 350, stepBy: 1 },
  { id: 'crawl', label: 'スロー (700ms)', intervalMs: 700, stepBy: 1 },
] as const;

type TraceSpeedId = (typeof TRACE_SPEED_PRESETS)[number]['id'];

export const App: React.FC = () => {
  const [ready, setReady] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);
  const [glyphPack, setGlyphPack] = useState<GlyphPack | null>(null);
  const [presets, setPresets] = useState<ProjectPreset[]>([]);
  const [presetId, setPresetId] = useState('school_student');
  const [project, setProject] = useState<GrimoireProject | null>(null);

  const [openFileIds, setOpenFileIds] = useState<string[]>([]);
  const [activeFileId, setActiveFileId] = useState<string>('');
  const [viewMode, setViewMode] = useState<'class' | 'deploy'>('class');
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
  const [traceSpeedId, setTraceSpeedId] = useState<TraceSpeedId>(() => {
    try {
      const saved = window.localStorage.getItem('magie_trace_speed') as TraceSpeedId | null;
      if (saved && TRACE_SPEED_PRESETS.some((p) => p.id === saved)) return saved;
    } catch {
      // ignore storage access errors
    }
    return 'fast';
  });
  const [showGlyphStudio, setShowGlyphStudio] = useState(false);
  const [autoFocusNonce, setAutoFocusNonce] = useState(0);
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

  const deploymentScene: DeploymentScene | null = useMemo(() => {
    if (!ready || !project || viewMode !== 'deploy') return null;
    try {
      return buildDeploymentScene(project);
    } catch {
      return null;
    }
  }, [ready, project, viewMode]);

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

  const traceSpeed = useMemo(
    () => TRACE_SPEED_PRESETS.find((p) => p.id === traceSpeedId) || TRACE_SPEED_PRESETS[2],
    [traceSpeedId],
  );

  const handleChangeTraceSpeed = (nextId: TraceSpeedId) => {
    setTraceSpeedId(nextId);
    try {
      window.localStorage.setItem('magie_trace_speed', nextId);
    } catch {
      // ignore storage access errors
    }
  };

  // Mana trace playback timer (respects user-configured step speed in real time!)
  useEffect(() => {
    if (!playingTrace || !execResult || execResult.trace.length === 0) return;
    const t = window.setInterval(() => {
      setTraceIdx((prev) => {
        const next = prev + traceSpeed.stepBy;
        if (next >= execResult.trace.length) {
          setPlayingTrace(false);
          return execResult.trace.length - 1;
        }
        return next;
      });
    }, traceSpeed.intervalMs);
    return () => window.clearInterval(t);
  }, [playingTrace, execResult, traceSpeed]);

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
    if (id === 'grand_arcana' || id === 'oop_labyrinth_5') {
      setViewMode('deploy');
    }
    setExecResult(null);
    setTraceIdx(-1);
    setPlayingTrace(false);
  };

  const handleOpenFile = useCallback((fileId: string) => {
    setViewMode('class');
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
    const newId = `${pkg}/${className}.magie`;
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

  // Insert a new line / entry after (Enter) or before (Shift+Enter) the currently selected section or ring!
  const handleInsertAfterSelected = useCallback(
    (zoneId: string, after: boolean) => {
      if (!activeFile) return;

      // 1. Outermost Ring: Method line (`m:xxx:L3`)
      const methodLineMatch = zoneId.match(/^(m:.+):L(\d+)$/);
      if (methodLineMatch) {
        const methodId = methodLineMatch[1];
        const lineNum = Number(methodLineMatch[2]);
        const targetMethod = activeFile.methods.find((m) => m.id === methodId);
        if (targetMethod) {
          const curIdx = Math.max(0, Math.min(targetMethod.body.length, lineNum - 1));
          const insertIdx = after ? Math.min(targetMethod.body.length, curIdx + 1) : curIdx;
          handleUpdateActiveFile((f) => ({
            ...f,
            methods: f.methods.map((m) => {
              if (m.id !== methodId) return m;
              const nextBody = [...m.body];
              nextBody.splice(insertIdx, 0, '');
              return { ...m, body: nextBody };
            }),
          }));
          setSelectedZoneId(`${methodId}:L${insertIdx + 1}`);
          setRightTab('inspector');
          setAutoFocusNonce((n) => n + 1);
          return;
        }
      }

      // 2. Outermost Ring: Method major section seal / header / rim medallion (`m:xxx`) -> spawn a new method section!
      if (zoneId.startsWith('m:')) {
        const curIdx = activeFile.methods.findIndex((m) => m.id === zoneId);
        if (curIdx !== -1) {
          const insertIdx = after ? curIdx + 1 : curIdx;
          const newId = `m:spell_${Date.now()}`;
          handleUpdateActiveFile((f) => {
            const nextMethods = [...f.methods];
            nextMethods.splice(insertIdx, 0, {
              id: newId,
              name: `spell${f.methods.length + 1}`,
              return_type: 'void',
              params: [],
              visibility: 'public',
              is_static: false,
              body: [''],
            });
            return { ...f, methods: nextMethods };
          });
          setSelectedZoneId(newId);
          setRightTab('inspector');
          setAutoFocusNonce((n) => n + 1);
          return;
        }
      }

      // 3. Spanning Small Circle: Constructor line (`ctor:xxx:L2`)
      const ctorLineMatch = zoneId.match(/^(ctor:.+):L(\d+)$/);
      if (ctorLineMatch && activeFile.constructor && activeFile.constructor.id === ctorLineMatch[1]) {
        const ctor = activeFile.constructor;
        const lineNum = Number(ctorLineMatch[2]);
        const curIdx = Math.max(0, Math.min(ctor.body.length, lineNum - 1));
        const insertIdx = after ? Math.min(ctor.body.length, curIdx + 1) : curIdx;
        handleUpdateActiveFile((f) => {
          if (!f.constructor) return f;
          const nextBody = [...f.constructor.body];
          nextBody.splice(insertIdx, 0, '');
          return { ...f, constructor: { ...f.constructor, body: nextBody } };
        });
        setSelectedZoneId(`${ctor.id}:L${insertIdx + 1}`);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
        return;
      }

      // 4. Spanning Small Circle: Constructor circle (`ctor:xxx`)
      if (zoneId.startsWith('ctor:') && activeFile.constructor) {
        const ctor = activeFile.constructor;
        const insertIdx = after ? ctor.body.length : 0;
        handleUpdateActiveFile((f) => {
          if (!f.constructor) return f;
          const nextBody = [...f.constructor.body];
          nextBody.splice(insertIdx, 0, '');
          return { ...f, constructor: { ...f.constructor, body: nextBody } };
        });
        setSelectedZoneId(`${ctor.id}:L${insertIdx + 1}`);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
        return;
      }

      // 5. Intermediate Ring: Member field sector (`fld:xxx`) -> insert new field sector
      if (zoneId.startsWith('fld:')) {
        const curIdx = activeFile.fields.findIndex((fl) => fl.id === zoneId);
        const insertIdx =
          curIdx === -1 ? activeFile.fields.length : after ? curIdx + 1 : curIdx;
        const newId = `fld:${Date.now()}`;
        handleUpdateActiveFile((f) => {
          const next = [...f.fields];
          next.splice(insertIdx, 0, {
            id: newId,
            name: `field${f.fields.length + 1}`,
            ty: 'int',
            visibility: 'private',
            default_expr: '0',
          });
          return { ...f, fields: next };
        });
        setSelectedZoneId(newId);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
        return;
      }

      // 6. Intermediate Ring: Moon Struct (`moon:xxx`) -> add new struct member
      if (zoneId.startsWith('moon:')) {
        handleUpdateActiveFile((f) => ({
          ...f,
          structs: f.structs.map((st) =>
            st.id === zoneId
              ? {
                  ...st,
                  members: [
                    ...st.members,
                    { name: `prop${st.members.length + 1}`, ty: 'int', default_expr: '0' },
                  ],
                }
              : st,
          ),
        }));
        setSelectedZoneId(zoneId);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
        return;
      }

      // 7. Central Main Circle: Core (`:core`) or Invariant (`inv:xxx`) -> add new invariant
      if (zoneId.endsWith(':core') || zoneId.startsWith('inv:')) {
        const curIdx = activeFile.invariants.findIndex((inv) => inv.id === zoneId);
        const insertIdx =
          curIdx === -1 ? activeFile.invariants.length : after ? curIdx + 1 : curIdx;
        const newId = `inv:${Date.now()}`;
        handleUpdateActiveFile((f) => {
          const next = [...f.invariants];
          next.splice(insertIdx, 0, {
            id: newId,
            expr: '',
            message: '不変条件',
          });
          return { ...f, invariants: next };
        });
        setSelectedZoneId(newId);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
        return;
      }

      // 8. Hexagram: package / import / extends -> insert new import edge
      if (
        zoneId.startsWith('imp:') ||
        zoneId.endsWith(':package') ||
        zoneId.endsWith(':extends') ||
        zoneId.includes(':import_slot') ||
        zoneId.includes(':implements')
      ) {
        const curIdx = activeFile.imports.findIndex((im) => im.id === zoneId);
        const insertIdx =
          curIdx === -1 ? activeFile.imports.length : after ? curIdx + 1 : curIdx;
        const newId = `imp:${Date.now()}`;
        handleUpdateActiveFile((f) => {
          const next = [...f.imports];
          next.splice(insertIdx, 0, {
            id: newId,
            target: '',
            is_stdlib: false,
          });
          return { ...f, imports: next };
        });
        setSelectedZoneId(newId);
        setRightTab('inspector');
        setAutoFocusNonce((n) => n + 1);
      }
    },
    [activeFile, handleUpdateActiveFile],
  );

  // Delete an empty line via Backspace / Delete when selected on canvas (matching v1 behavior)
  const handleDeleteEmptySelected = useCallback(
    (zoneId: string) => {
      if (!activeFile) return;

      const methodLineMatch = zoneId.match(/^(m:.+):L(\d+)$/);
      if (methodLineMatch) {
        const methodId = methodLineMatch[1];
        const idx = Number(methodLineMatch[2]) - 1;
        const m = activeFile.methods.find((x) => x.id === methodId);
        if (m && idx >= 0 && idx < m.body.length && m.body[idx].trim() === '' && m.body.length > 1) {
          handleUpdateActiveFile((f) => ({
            ...f,
            methods: f.methods.map((x) =>
              x.id === methodId ? { ...x, body: x.body.filter((_, i) => i !== idx) } : x,
            ),
          }));
          const prevLine = Math.max(1, idx);
          setSelectedZoneId(`${methodId}:L${prevLine}`);
        }
        return;
      }

      const ctorLineMatch = zoneId.match(/^(ctor:.+):L(\d+)$/);
      if (ctorLineMatch && activeFile.constructor && activeFile.constructor.id === ctorLineMatch[1]) {
        const ctor = activeFile.constructor;
        const idx = Number(ctorLineMatch[2]) - 1;
        if (idx >= 0 && idx < ctor.body.length && ctor.body[idx].trim() === '' && ctor.body.length > 1) {
          handleUpdateActiveFile((f) => {
            if (!f.constructor) return f;
            return {
              ...f,
              constructor: {
                ...f.constructor,
                body: f.constructor.body.filter((_, i) => i !== idx),
              },
            };
          });
          const prevLine = Math.max(1, idx);
          setSelectedZoneId(`${ctor.id}:L${prevLine}`);
        }
      }
    },
    [activeFile, handleUpdateActiveFile],
  );

  // Global keyboard shortcuts when a section or ring is selected on the magic circle (like v1!)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isTyping =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);
      if (isTyping || showGlyphStudio || viewMode !== 'class' || !selectedZoneId) return;

      if (e.key === 'Enter') {
        e.preventDefault();
        handleInsertAfterSelected(selectedZoneId, !e.shiftKey);
        return;
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (!scene || scene.zones.length === 0) return;
        e.preventDefault();
        const curIdx = scene.zones.findIndex((z) => z.zone_id === selectedZoneId);
        if (curIdx === -1) {
          setSelectedZoneId(scene.zones[0].zone_id);
        } else {
          const nextIdx =
            e.key === 'ArrowDown'
              ? (curIdx + 1) % scene.zones.length
              : (curIdx - 1 + scene.zones.length) % scene.zones.length;
          setSelectedZoneId(scene.zones[nextIdx].zone_id);
        }
        return;
      }
      if (e.key === 'Backspace' || e.key === 'Delete') {
        e.preventDefault();
        handleDeleteEmptySelected(selectedZoneId);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    selectedZoneId,
    scene,
    showGlyphStudio,
    viewMode,
    handleInsertAfterSelected,
    handleDeleteEmptySelected,
  ]);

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
    const svgEl = svgRef.current;
    if (!svgEl || !activeFile || !project) return;

    // Measure the true untransformed bounding box of the entire magic circle (ignoring current pan/zoom!)
    const liveRoot = svgEl.querySelector('g[data-export-root="true"]') as SVGGElement | null;
    const pad = 20;
    let vx = 0;
    let vy = 0;
    let vw = viewMode === 'deploy' ? (deploymentScene?.width ?? 1400) : (scene?.width ?? 1280);
    let vh = viewMode === 'deploy' ? (deploymentScene?.height ?? 1400) : (scene?.height ?? 1280);

    if (liveRoot) {
      try {
        const bbox = liveRoot.getBBox();
        if (bbox.width > 0 && bbox.height > 0) {
          vx = Math.floor(bbox.x - pad);
          vy = Math.floor(bbox.y - pad);
          vw = Math.ceil(bbox.width + pad * 2);
          vh = Math.ceil(bbox.height + pad * 2);
        }
      } catch {
        // Fallback to scene bounds if getBBox is unavailable
      }
    }

    // Clone SVG so the user's live pan/zoom state is untouched
    const clone = svgEl.cloneNode(true) as SVGSVGElement;
    clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
    clone.setAttribute('viewBox', `${vx} ${vy} ${vw} ${vh}`);
    clone.setAttribute('width', String(vw));
    clone.setAttribute('height', String(vh));
    clone.removeAttribute('class');

    const vpGroup = clone.querySelector('g[data-viewport-transform="true"]');
    if (vpGroup) {
      vpGroup.removeAttribute('transform');
    }
    const bgRect = clone.querySelector('rect[data-bg-rect="true"]');
    if (bgRect) {
      bgRect.setAttribute('x', String(vx));
      bgRect.setAttribute('y', String(vy));
      bgRect.setAttribute('width', String(vw));
      bgRect.setAttribute('height', String(vh));
    }

    const xml = `<?xml version="1.0" encoding="UTF-8"?>\n${new XMLSerializer().serializeToString(clone)}`;
    const blob = new Blob([xml], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download =
      viewMode === 'deploy'
        ? `${project.name}_Deployment.svg`
        : `${activeFile.class_name}.svg`;
    a.click();
    URL.revokeObjectURL(url);
  };

  if (bootError) {
    return (
      <div className="boot-screen">
        <h1>✦ magie 初期化エラー</h1>
        <pre>{bootError}</pre>
      </div>
    );
  }

  if (!ready || !glyphPack || !project || !activeFile || !scene) {
    return (
      <div className="boot-screen">
        <div className="boot-spinner" />
        <p>magie (1平面1クラス OOP 魔法陣IDE) を展開中…</p>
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
            <span>magie</span>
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
            className={`btn-toggle ${viewMode === 'deploy' ? 'active' : ''}`}
            onClick={() => setViewMode((m) => (m === 'deploy' ? 'class' : 'deploy'))}
            title="全クラスを1つの大魔法陣として統合表示（術式展開）"
          >
            {viewMode === 'deploy' ? '✡ 術式展開中' : '✡ 術式展開'}
          </button>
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
            value={traceSpeedId}
            onChange={(e) => handleChangeTraceSpeed(e.target.value as TraceSpeedId)}
            aria-label="ステップ再生速度"
            title="実行時の魔力トレース再生速度"
          >
            {TRACE_SPEED_PRESETS.map((sp) => (
              <option key={sp.id} value={sp.id}>
                {sp.label}
              </option>
            ))}
          </select>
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
            viewMode={viewMode}
            files={project.files}
            onSelectTab={handleOpenFile}
            onSelectDeploy={() => setViewMode('deploy')}
            onCloseTab={handleCloseTab}
          />
          <div className="canvas-stage">
            {viewMode === 'deploy' && deploymentScene ? (
              <DeploymentCircleRenderer
                scene={deploymentScene}
                glyphPack={glyphPack}
                decipherMode={decipherMode}
                inkTheme={inkTheme}
                selectedFileId={activeFile.id}
                activeFileId={activeTrace?.file_id ?? null}
                activeZoneId={activeTrace?.zone_id ?? null}
                svgRef={svgRef}
                onSelectClass={(fid) => {
                  setActiveFileId(fid);
                  setSelectedZoneId(`${fid}:core`);
                }}
                onOpenClass={handleOpenFile}
              />
            ) : (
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
                  // Blur any previously focused toolbar button / input so pressing Enter immediately inserts a new line!
                  if (document.activeElement instanceof HTMLElement) {
                    document.activeElement.blur();
                  }
                  setSelectedZoneId(z);
                  setRightTab('inspector');
                }}
                onJumpClass={handleJumpClass}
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
                <select
                  className="runner-select"
                  value={traceSpeedId}
                  onChange={(e) => handleChangeTraceSpeed(e.target.value as TraceSpeedId)}
                  aria-label="トレース再生速度"
                  title="ステップ再生速度を切替"
                >
                  {TRACE_SPEED_PRESETS.map((sp) => (
                    <option key={sp.id} value={sp.id}>
                      {sp.label}
                    </option>
                  ))}
                </select>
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
              autoFocusNonce={autoFocusNonce}
              glyphPack={glyphPack}
              onUpdateFile={handleUpdateActiveFile}
              onSelectZone={setSelectedZoneId}
              onRequestFocus={() => setAutoFocusNonce((n) => n + 1)}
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
                  右上の <strong>✦ プロジェクト実行</strong> を押すと、エントリクラス（<code>{project.entry_class}.magie</code>）から全クラス連携で実行され、各クラス平面を跨いで魔力フローが再生されます。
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
