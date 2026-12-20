import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { EditorTabs } from './components/EditorTabs';
import { ExplorerSidebar } from './components/ExplorerSidebar';
import { SettingsModal } from './components/SettingsModal';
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
  PlaneKind,
  ProjectPreset,
} from './core/types';
import {
  buildClassScene,
  buildDeploymentScene,
  checkProject,
  ensureWasmReady,
  formatMethodsBuffer,
  generateProjectCCode,
  getProjectPresets,
  parseMethodsBuffer,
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

const PLANE_LABELS: Record<PlaneKind, string> = {
  class: 'クラス',
  interface: 'インターフェース',
  enum: 'Enum',
};

const clampDrawerWidth = (width: number) => Math.min(780, Math.max(320, width));

function saveDrawerWidth(width: number) {
  try {
    window.localStorage.setItem('magie_drawer_width', String(width));
  } catch {
    // Ignore storage access errors.
  }
}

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

  const [inkTheme, setInkTheme] = useState<'dark' | 'light'>(() => {
    try {
      const saved = window.localStorage.getItem('magie_dark_mode');
      if (saved === 'false') return 'light';
    } catch {
      // ignore storage access errors
    }
    return 'dark';
  });
  const [rightTab, setRightTab] = useState<'inspector' | 'c_code' | 'console'>('inspector');
  const [drawerWidth, setDrawerWidth] = useState(() => {
    try {
      const saved = window.localStorage.getItem('magie_drawer_width');
      if (saved?.trim() && Number.isFinite(Number(saved))) return clampDrawerWidth(Number(saved));
    } catch {
      // Ignore storage access errors.
    }
    return 440;
  });
  const drawerDrag = useRef<{ pointerId: number; x: number; width: number; latestWidth: number } | null>(null);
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
  const [showFileMenu, setShowFileMenu] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [autoFocusNonce, setAutoFocusNonce] = useState(0);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const fileMenuRef = useRef<HTMLDivElement | null>(null);

  const handleToggleDarkMode = (isDark: boolean) => {
    setInkTheme(isDark ? 'dark' : 'light');
    try {
      window.localStorage.setItem('magie_dark_mode', String(isDark));
    } catch {
      // ignore storage access errors
    }
  };

  useEffect(() => {
    if (!showFileMenu) return;
    const onOutside = (e: MouseEvent) => {
      if (fileMenuRef.current && !fileMenuRef.current.contains(e.target as Node)) {
        setShowFileMenu(false);
      }
    };
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setShowFileMenu(false);
    };
    window.addEventListener('mousedown', onOutside);
    window.addEventListener('keydown', onEsc);
    return () => {
      window.removeEventListener('mousedown', onOutside);
      window.removeEventListener('keydown', onEsc);
    };
  }, [showFileMenu]);

  useEffect(() => {
    if (!showSettings) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setShowSettings(false);
    };
    window.addEventListener('keydown', onEsc);
    return () => window.removeEventListener('keydown', onEsc);
  }, [showSettings]);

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

  const scene: ClassScene | null = useMemo(() => {
    if (!ready || !project || !activeFile) return null;
    try {
      return buildClassScene(project, activeFile.id, diagnostics);
    } catch {
      return null;
    }
  }, [ready, project, activeFile, diagnostics]);

  const generatedC = useMemo(() => {
    if (!ready || !project || rightTab !== 'c_code') return '';
    try {
      return generateProjectCCode(project);
    } catch (err) {
      return `/* Error: ${String(err)} */`;
    }
  }, [ready, project, rightTab]);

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
      if (d.file_id === activeFile?.id && d.severity === 'error') s.add(d.zone_id);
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
          setSelectedZoneId(`${next[next.length - 1]}:core`);
        }
        return next;
      });
    },
    [activeFileId],
  );

  const handleJumpClass = useCallback(
    (className: string) => {
      if (!project) return;
      const target = project.files.find((f) => f.class_name === className || `${f.package}.${f.class_name}` === className);
      if (target) {
        handleOpenFile(target.id);
      }
    },
    [project, handleOpenFile],
  );

  const handleCreateClass = (kind: PlaneKind = 'class') => {
    if (!project) return;
    const label = PLANE_LABELS[kind];
    const rawName = window.prompt(`新規${label}の英語名を入力してください`);
    const className = rawName?.trim();
    if (!className) return;
    if (!/^[a-zA-Z_]\w*$/.test(className)) {
      window.alert('名前には英字・数字・アンダースコアを使い、先頭は英字かアンダースコアにしてください');
      return;
    }
    const pkg = activeFile?.package || 'app';
    const newId = `${pkg}/${className}.magie`;
    if (project.files.some((f) => f.id === newId || f.class_name === className)) {
      window.alert('同じ名前の平面がすでに存在します');
      return;
    }
    const newFile: ClassFile = {
      id: newId,
      package: pkg,
      class_name: className,
      is_entry: false,
      kind,
      summary: `${className} ${label}平面`,
      imports: [],
      extends: null,
      implements: [],
      invariants: [],
      fields: [],
      structs: [],
      constructor: null,
      methods: [],
    };
    if (kind === 'class') {
      newFile.imports = [{ id: `imp:stdio:${Date.now()}`, target: '<stdio.h>', is_stdlib: true }];
      newFile.fields = [
        {
          id: `fld:id:${Date.now()}`,
          name: 'id',
          ty: 'int',
          visibility: 'private',
          default_expr: '0',
        },
      ];
      newFile.constructor = {
        id: `ctor:${className}`,
        params: [{ name: 'id', ty: 'int' }],
        body: ['this.id = id'],
      };
      newFile.methods = [
        {
          id: 'm:getId',
          name: 'getId',
          return_type: 'int',
          params: [],
          visibility: 'public',
          is_static: false,
          body: ['return this.id'],
        },
      ];
    }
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
      setSelectedZoneId(`${remaining[0].id}:core`);
    }
  };

  const fileId = activeFile?.id;
  const handleUpdateActiveFile = useCallback(
    (updater: (f: ClassFile) => ClassFile) => {
      setProject((prev) => {
        const file = prev?.files.find((entry) => entry.id === fileId);
        if (!prev || !file) return prev;
        const nextFile = updater(file);
        if (nextFile === file) return prev;
        const nextProject = { ...prev, files: prev.files.map((entry) => entry === file ? nextFile : entry) };
        if (nextFile.kind !== file.kind || nextFile.class_name !== file.class_name) {
          const source = nextFile.methods_source ??
            (nextFile.kind !== file.kind && file.methods.length ? formatMethodsBuffer(prev, file.id) : null);
          if (source !== null) {
            nextFile.methods_source = source;
            nextFile.methods = nextFile.kind === 'enum' ? [] : parseMethodsBuffer(nextProject, file.id, source).methods;
          }
        }
        return nextProject;
      });
    },
    [fileId],
  );

  const handleSelectInspectorZone = (zoneId: string) => {
    setSelectedZoneId(zoneId);
    setRightTab('inspector');
    if (zoneId.startsWith('m:') || zoneId.startsWith('buffer:')) setAutoFocusNonce((n) => n + 1);
  };

  // Insert a new line / entry after (Enter) or before (Shift+Enter) the currently selected section or ring!
  const handleInsertAfterSelected = useCallback(
    (zoneId: string, after: boolean) => {
      if (!activeFile) return;

      // Spanning Small Circle: Constructor line (`ctor:xxx:L2`)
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

      // Spanning Small Circle: Constructor circle (`ctor:xxx`)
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

      // Intermediate Ring: Member field sector (`fld:xxx`)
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

      // Intermediate Ring: Moon Struct (`moon:xxx`)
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

      // Central Main Circle: Core (`:core`) or Invariant (`inv:xxx`)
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

      // Hexagram: package / import / extends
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
      const target = e.target instanceof HTMLElement ? e.target : null;
      const isTyping =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable ||
          target.closest('.monaco-editor'));
      if (
        e.defaultPrevented || isTyping || target?.closest('button, .drawer-resizer') ||
        showSettings || showFileMenu || viewMode !== 'class' || !selectedZoneId
      ) return;

      if (e.key === 'Enter') {
        e.preventDefault();
        if (selectedZoneId.startsWith('m:') || selectedZoneId.startsWith('buffer:')) {
          setRightTab('inspector');
          setAutoFocusNonce((n) => n + 1);
        } else {
          handleInsertAfterSelected(selectedZoneId, !e.shiftKey);
        }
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
    showSettings,
    showFileMenu,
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
      {/* Top IDE Command Bar — Clean 4-Action Header */}
      <header className="topbar">
        <div className="topbar-left">
          <div className="brand">
            <span className="brand-sigil">✡</span>
            <span>magie</span>
            <span className="brand-sub">{project.name}</span>
          </div>
        </div>

        <div className="topbar-right">
          <button
            type="button"
            className={`btn-toggle ${viewMode === 'deploy' ? 'active' : ''}`}
            onClick={() => setViewMode((m) => (m === 'deploy' ? 'class' : 'deploy'))}
            title="全クラスを統合した大魔法陣（全体描画）を切替"
          >
            ✡ 全体描画
          </button>

          <div className="file-menu-wrap" ref={fileMenuRef}>
            <button
              type="button"
              className={`btn-toggle ${showFileMenu ? 'active' : ''}`}
              onClick={() => setShowFileMenu((v) => !v)}
              aria-expanded={showFileMenu}
              aria-haspopup="menu"
            >
              ファイル ▾
            </button>
            {showFileMenu && (
              <div className="file-dropdown" role="menu">
                <button
                  type="button"
                  className="menu-item"
                  role="menuitem"
                  onClick={() => {
                    setShowFileMenu(false);
                    handleExportSvg();
                  }}
                >
                  <span>↓ SVGとして保存</span>
                  <span className="menu-item-meta">.svg</span>
                </button>
                {(Object.entries(PLANE_LABELS) as [PlaneKind, string][]).map(([kind, label]) => (
                  <button
                    key={kind}
                    type="button"
                    className="menu-item"
                    role="menuitem"
                    onClick={() => {
                      setShowFileMenu(false);
                      handleCreateClass(kind);
                    }}
                  >
                    <span>+ 新規{label}</span>
                    <span className="menu-item-meta">.magie</span>
                  </button>
                ))}
                <button type="button" className="menu-item" role="menuitem" disabled>
                  <span>↑ ファイルアップロード</span>
                  <span className="menu-item-meta">準備中</span>
                </button>

                <div className="menu-divider" />
                <div className="menu-section-label">サンプルプロジェクトを開く</div>
                {presets.map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className={`menu-item ${presetId === p.id ? 'active' : ''}`}
                    role="menuitem"
                    onClick={() => {
                      setShowFileMenu(false);
                      handleSelectPreset(p.id);
                    }}
                  >
                    <span>{p.title}</span>
                    {presetId === p.id && <span className="menu-item-meta">✓</span>}
                  </button>
                ))}
              </div>
            )}
          </div>

          <button type="button" className="btn-invoke" onClick={handleInvoke} disabled={running}>
            {running ? '実行中…' : '▶ 実行'}
          </button>

          <button
            type="button"
            className={`btn-ghost ${showSettings ? 'active' : ''}`}
            onClick={() => {
              setShowFileMenu(false);
              setShowSettings(true);
              void checkLocalClangHealth().then((h) => setClangHealthy(h.available));
            }}
          >
            ⚙ 設定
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
          onCreateClass={() => handleCreateClass()}
          onDeleteFile={handleDeleteFile}
          onSelectZone={handleSelectInspectorZone}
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
                inkTheme={inkTheme}
                selectedZoneId={selectedZoneId}
                activeZoneId={activeTrace?.file_id === activeFile.id ? activeTrace.zone_id : null}
                errorZoneIds={errorZoneIds}
                svgRef={svgRef}
                onSelectZone={(z) => {
                  if (document.activeElement instanceof HTMLElement) {
                    document.activeElement.blur();
                  }
                  handleSelectInspectorZone(z);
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

        <div
          className="drawer-resizer"
          role="separator"
          aria-label="右パネルの幅"
          aria-orientation="vertical"
          aria-valuemin={320}
          aria-valuemax={780}
          aria-valuenow={drawerWidth}
          aria-controls="editor-drawer"
          tabIndex={0}
          onPointerDown={(e) => {
            if (e.button !== 0 || drawerDrag.current) return;
            e.preventDefault();
            const width = e.currentTarget.nextElementSibling?.getBoundingClientRect().width ?? drawerWidth;
            drawerDrag.current = { pointerId: e.pointerId, x: e.clientX, width, latestWidth: drawerWidth };
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerMove={(e) => {
            const drag = drawerDrag.current;
            if (drag?.pointerId !== e.pointerId) return;
            drag.latestWidth = clampDrawerWidth(drag.width + drag.x - e.clientX);
            setDrawerWidth(drag.latestWidth);
          }}
          onPointerUp={(e) => {
            const drag = drawerDrag.current;
            if (drag?.pointerId !== e.pointerId) return;
            const width = clampDrawerWidth(drag.width + drag.x - e.clientX);
            setDrawerWidth(width);
            saveDrawerWidth(width);
            drawerDrag.current = null;
          }}
          onLostPointerCapture={(e) => {
            const drag = drawerDrag.current;
            if (drag?.pointerId !== e.pointerId) return;
            saveDrawerWidth(drag.latestWidth);
            drawerDrag.current = null;
          }}
          onKeyDown={(e) => {
            if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
            e.preventDefault();
            const width = clampDrawerWidth(drawerWidth + (e.key === 'ArrowLeft' ? 16 : -16));
            setDrawerWidth(width);
            saveDrawerWidth(width);
          }}
        />
        <aside className="drawer" id="editor-drawer" style={{ width: drawerWidth }}>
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
              inkTheme={inkTheme}
              diagnostics={diagnostics}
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
                  右上の <strong>▶ 実行</strong> を押すと、エントリクラス（<code>{project.entry_class}.magie</code>）から全クラス連携で実行され、各クラス平面を跨いで魔力フローが再生されます。
                </div>
              )}
            </div>
          )}
        </aside>
      </div>

      {showSettings && (
        <SettingsModal
          darkMode={inkTheme === 'dark'}
          onToggleDarkMode={handleToggleDarkMode}
          traceSpeedId={traceSpeedId}
          traceSpeedPresets={TRACE_SPEED_PRESETS}
          onChangeTraceSpeed={(nextId) => handleChangeTraceSpeed(nextId as TraceSpeedId)}
          runnerKind={runnerKind}
          clangHealthy={clangHealthy}
          onChangeRunnerKind={(next) => {
            setRunnerKind(next);
            if (next === 'local_clang') {
              void checkLocalClangHealth().then((h) => setClangHealthy(h.available));
            }
          }}
          onRecheckClang={() => {
            void checkLocalClangHealth().then((h) => setClangHealthy(h.available));
          }}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
};
