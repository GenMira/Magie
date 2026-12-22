import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { ClassFile, GrimoireProject, PlaneKind } from '../core/types';
import { ui } from '../i18n';

const CREATE_ITEMS = [
  { kind: 'class', label: ui.explorer.createItems.class },
  { kind: 'interface', label: ui.explorer.createItems.interface },
  { kind: 'enum', label: ui.explorer.createItems.enum },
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
        <span>{ui.explorer.heading}</span>
        <div className="explorer-create-wrap" ref={createMenuRef}>
          <button
            type="button"
            className="mini-btn"
            ref={createButtonRef}
            aria-expanded={showCreateMenu}
            aria-haspopup="menu"
            onClick={() => setShowCreateMenu((open) => !open)}
          >
            {ui.explorer.create}
          </button>
          {showCreateMenu && (
            <div className="explorer-create-dropdown" role="menu" aria-label={ui.explorer.createMenuLabel}>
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
        <div className="project-root-row">{ui.explorer.projectRoot(project.name)}</div>
        {grouped.map(([pkg, files]) => (
          <div key={pkg} className="pkg-group">
            <div className="pkg-folder">{ui.explorer.packageFolder(pkg)}</div>
            {files.map((f) => {
              const isActive = f.id === activeFileId;
              const kind = f.kind ?? 'class';
              const icons = ui.explorer.fileIcons;
              const icon = kind === 'interface' ? icons.interface : kind === 'enum' ? icons.enum : f.is_entry ? icons.entry : icons.class;
              return (
                <div
                  key={f.id}
                  className={`file-row ${isActive ? 'active' : ''}`}
                  onClick={() => onOpenFile(f.id)}
                >
                  <span className={`file-icon plane-icon ${kind}`} title={kind}>{icon}</span>
                  <span className="file-name">{ui.planes.fileName(f.class_name)}</span>
                  {!f.is_entry && project.files.length > 1 && (
                    <button
                      type="button"
                      className="file-del"
                      title={ui.explorer.deletePlane}
                      onClick={(e) => {
                        e.stopPropagation();
                        onDeleteFile(f.id);
                      }}
                    >
                      {ui.explorer.deleteGlyph}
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
            <span>{ui.explorer.outline.heading(activeFile.class_name)}</span>
          </div>
          <div className="outline-scroll">
            <button
              type="button"
              className={`outline-row ${selectedZoneId === `${activeFile.id}:core` ? 'active' : ''}`}
              onClick={() => onSelectZone(`${activeFile.id}:core`)}
            >
              <span className="o-tag core">{ui.explorer.outline.tags.core}</span>
              <span>{ui.planes.declaration(activeFile.kind ?? 'class', activeFile.class_name)}</span>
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
                  <span className="o-tag variant">{ui.explorer.outline.tags.variant}</span>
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
                <span className="o-tag inv">{ui.explorer.outline.tags.invariant}</span>
                <span>{inv.expr}</span>
              </button>
            ))}
            <button
              type="button"
              className={`outline-row ${selectedZoneId === `${activeFile.id}:package` ? 'active' : ''}`}
              onClick={() => onSelectZone(`${activeFile.id}:package`)}
            >
              <span className="o-tag hex">{ui.explorer.outline.tags.package}</span>
              <span>{ui.explorer.outline.package(activeFile.package)}</span>
            </button>
            {activeFile.extends && (
              <button
                type="button"
                className={`outline-row indent ${selectedZoneId === `${activeFile.id}:extends` ? 'active' : ''}`}
                onClick={() => onSelectZone(`${activeFile.id}:extends`)}
              >
                <span className="o-tag hex">{ui.explorer.outline.tags.extends}</span>
                <span>{ui.explorer.outline.extends(activeFile.extends)}</span>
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
                  <span className="o-tag hex">{ui.explorer.outline.tags.implements}</span>
                  <span>{ui.explorer.outline.implements(name)}</span>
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
                <span className="o-tag field">{ui.explorer.outline.tags.field}</span>
                <span>{ui.explorer.outline.field(fld.ty, fld.name)}</span>
              </button>
            ))}
            {activeFile.structs.map((st) => (
              <button
                key={st.id}
                type="button"
                className={`outline-row ${selectedZoneId === st.id ? 'active' : ''}`}
                onClick={() => onSelectZone(st.id)}
              >
                <span className="o-tag moon">{ui.explorer.outline.tags.struct}</span>
                <span>{ui.explorer.outline.struct(st.name)}</span>
              </button>
            ))}
            {activeFile.constructor && (
              <button
                type="button"
                className={`outline-row ${selectedZoneId === activeFile.constructor.id ? 'active' : ''}`}
                onClick={() => onSelectZone(activeFile.constructor!.id)}
              >
                <span className="o-tag ctor">{ui.explorer.outline.tags.constructor}</span>
                <span>{ui.explorer.outline.constructor(activeFile.class_name)}</span>
              </button>
            )}
            {activeFile.kind !== 'enum' && activeFile.methods.map((m) => (
              <button
                key={m.id}
                type="button"
                className={`outline-row ${selectedZoneId === m.id || selectedZoneId?.startsWith(`${m.id}:`) ? 'active' : ''}`}
                onClick={() => onSelectZone(m.id)}
              >
                <span className="o-tag method">{ui.explorer.outline.tags.method}</span>
                <span>{ui.explorer.outline.method(m.name, m.body.length)}</span>
              </button>
            ))}
          </div>
        </div>
      )}
    </aside>
  );
};
