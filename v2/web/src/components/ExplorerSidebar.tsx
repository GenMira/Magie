import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { ClassFile, GrimoireProject, PlaneKind } from '../core/types';

const CREATE_ITEMS = [
  { kind: 'class', label: '✦ 新規クラス' },
  { kind: 'interface', label: '◇ 新規インターフェース' },
  { kind: 'enum', label: '≡ 新規Enum' },
] as const;

interface ExplorerSidebarProps {
  project: GrimoireProject;
  activeFileId: string;
  selectedZoneId: string | null;
  onOpenFile: (fileId: string) => void;
  onCreateClass: (kind: PlaneKind) => void;
  onDeleteFile: (fileId: string) => void;
  onSelectZone: (zoneId: string) => void;
}

export const ExplorerSidebar: React.FC<ExplorerSidebarProps> = ({
  project,
  activeFileId,
  selectedZoneId,
  onOpenFile,
  onCreateClass,
  onDeleteFile,
  onSelectZone,
}) => {
  const [showCreateMenu, setShowCreateMenu] = useState(false);
  const createMenuRef = useRef<HTMLDivElement>(null);
  const createButtonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!showCreateMenu) return;
    const onOutside = (e: MouseEvent) => {
      if (!createMenuRef.current?.contains(e.target as Node)) setShowCreateMenu(false);
    };
    const onEscape = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      setShowCreateMenu(false);
      if (createMenuRef.current?.contains(document.activeElement)) createButtonRef.current?.focus();
    };
    window.addEventListener('mousedown', onOutside);
    window.addEventListener('keydown', onEscape);
    return () => {
      window.removeEventListener('mousedown', onOutside);
      window.removeEventListener('keydown', onEscape);
    };
  }, [showCreateMenu]);

  const grouped = useMemo(() => {
    const map = new Map<string, ClassFile[]>();
    for (const f of project.files) {
      const pkg = f.package || 'default';
      if (!map.has(pkg)) map.set(pkg, []);
      map.get(pkg)!.push(f);
    }
    return Array.from(map.entries());
  }, [project.files]);

  const activeFile = project.files.find((f) => f.id === activeFileId) || project.files[0];

  return (
    <aside className="explorer-sidebar">
      <div className="sidebar-section-head">
        <span>EXPLORER · magie</span>
        <div className="explorer-create-wrap" ref={createMenuRef}>
          <button
            type="button"
            className="mini-btn"
            ref={createButtonRef}
            aria-expanded={showCreateMenu}
            aria-haspopup="menu"
            onClick={() => setShowCreateMenu((open) => !open)}
          >
            + 新規 ▾
          </button>
          {showCreateMenu && (
            <div className="explorer-create-dropdown" role="menu" aria-label="平面を作成">
              {CREATE_ITEMS.map(({ kind, label }) => (
                <button
                  key={kind}
                  type="button"
                  className="menu-item"
                  role="menuitem"
                  onClick={() => {
                    setShowCreateMenu(false);
                    createButtonRef.current?.focus();
                    onCreateClass(kind);
                  }}
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      <div className="explorer-tree">
        <div className="project-root-row">▾ {project.name}</div>
        {grouped.map(([pkg, files]) => (
          <div key={pkg} className="pkg-group">
            <div className="pkg-folder">▾ {pkg}/</div>
            {files.map((f) => {
              const isActive = f.id === activeFileId;
              const kind = f.kind ?? 'class';
              const icon = kind === 'interface' ? '◇' : kind === 'enum' ? '≡' : f.is_entry ? '▶' : '✦';
              return (
                <div
                  key={f.id}
                  className={`file-row ${isActive ? 'active' : ''}`}
                  onClick={() => onOpenFile(f.id)}
                >
                  <span className={`file-icon plane-icon ${kind}`} title={kind}>{icon}</span>
                  <span className="file-name">{f.class_name}.magie</span>
                  {!f.is_entry && project.files.length > 1 && (
                    <button
                      type="button"
                      className="file-del"
                      title="この平面を削除"
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteFile(f.id);
                      }}
                    >
                      ×
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        ))}
      </div>

      {/* VSCode-style Outline for the currently open Class Plane */}
      {activeFile && (
        <div className="outline-pane">
          <div className="sidebar-section-head">
            <span>OUTLINE · {activeFile.class_name}</span>
          </div>
          <div className="outline-scroll">
            <button
              type="button"
              className={`outline-row ${selectedZoneId === `${activeFile.id}:core` ? 'active' : ''}`}
              onClick={() => onSelectZone(`${activeFile.id}:core`)}
            >
              <span className="o-tag core">主円</span>
              <span>{activeFile.kind ?? 'class'} {activeFile.class_name}</span>
            </button>
            {activeFile.kind === 'enum' && (activeFile.enum_variants ?? []).map((variant, index) => {
              const zoneId = `${activeFile.id}:variant:${index}`;
              return (
                <button
                  key={zoneId}
                  type="button"
                  className={`outline-row indent ${selectedZoneId === zoneId ? 'active' : ''}`}
                  onClick={() => onSelectZone(zoneId)}
                >
                  <span className="o-tag variant">列挙子</span>
                  <span>{variant}</span>
                </button>
              );
            })}
            {activeFile.invariants.map((inv) => (
              <button
                key={inv.id}
                type="button"
                className={`outline-row indent ${selectedZoneId === inv.id ? 'active' : ''}`}
                onClick={() => onSelectZone(inv.id)}
              >
                <span className="o-tag inv">契約</span>
                <span>{inv.expr}</span>
              </button>
            ))}
            <button
              type="button"
              className={`outline-row ${selectedZoneId === `${activeFile.id}:package` ? 'active' : ''}`}
              onClick={() => onSelectZone(`${activeFile.id}:package`)}
            >
              <span className="o-tag hex">芒星</span>
              <span>package {activeFile.package}</span>
            </button>
            {activeFile.extends && (
              <button
                type="button"
                className={`outline-row indent ${selectedZoneId === `${activeFile.id}:extends` ? 'active' : ''}`}
                onClick={() => onSelectZone(`${activeFile.id}:extends`)}
              >
                <span className="o-tag hex">継承</span>
                <span>extends {activeFile.extends}</span>
              </button>
            )}
            {activeFile.implements.map((name, index) => {
              const zoneId = `${activeFile.id}:implements:${index}`;
              return (
                <button
                  key={zoneId}
                  type="button"
                  className={`outline-row indent ${selectedZoneId === zoneId ? 'active' : ''}`}
                  onClick={() => onSelectZone(zoneId)}
                >
                  <span className="o-tag hex">実装</span>
                  <span>implements {name}</span>
                </button>
              );
            })}
            {activeFile.fields.map((fld) => (
              <button
                key={fld.id}
                type="button"
                className={`outline-row ${selectedZoneId === fld.id ? 'active' : ''}`}
                onClick={() => onSelectZone(fld.id)}
              >
                <span className="o-tag field">副円</span>
                <span>
                  {fld.ty} {fld.name}
                </span>
              </button>
            ))}
            {activeFile.structs.map((st) => (
              <button
                key={st.id}
                type="button"
                className={`outline-row ${selectedZoneId === st.id ? 'active' : ''}`}
                onClick={() => onSelectZone(st.id)}
              >
                <span className="o-tag moon">月</span>
                <span>struct {st.name}</span>
              </button>
            ))}
            {activeFile.constructor && (
              <button
                type="button"
                className={`outline-row ${selectedZoneId === activeFile.constructor.id ? 'active' : ''}`}
                onClick={() => onSelectZone(activeFile.constructor!.id)}
              >
                <span className="o-tag ctor">小円</span>
                <span>new {activeFile.class_name}()</span>
              </button>
            )}
            {activeFile.kind !== 'enum' && activeFile.methods.map((m) => (
              <button
                key={m.id}
                type="button"
                className={`outline-row ${selectedZoneId === m.id || selectedZoneId?.startsWith(`${m.id}:`) ? 'active' : ''}`}
                onClick={() => onSelectZone(m.id)}
              >
                <span className="o-tag method">外環</span>
                <span>
                  {m.name}() ({m.body.length})
                </span>
              </button>
            ))}
          </div>
        </div>
      )}
    </aside>
  );
};
