import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { GlyphPack } from '../core/glyphPack';
import type { ClassFile, Diagnostic, GrimoireProject, PlaneKind, Visibility } from '../core/types';
import { MethodsMonacoEditor } from './MethodsMonacoEditor';
import { previewLineTokens } from '../core/wasmBridge';
import { ui } from '../i18n';
import { GlyphIcon } from '../renderer/SkimaCircleRenderer';

interface ZoneInspectorProps {
  project: GrimoireProject;
  activeFile: ClassFile;
  selectedZoneId: string | null;
  autoFocusNonce: number;
  glyphPack: GlyphPack;
  inkTheme: 'dark' | 'light';
  diagnostics: Diagnostic[];
  onUpdateFile: (updater: (file: ClassFile) => ClassFile) => void;
  onSelectZone: (zoneId: string) => void;
  onRequestFocus: () => void;
  onJumpClass: (className: string) => void;
}

const MiniRunePreview: React.FC<{
  project: GrimoireProject;
  line: string;
  glyphPack: GlyphPack;
}> = ({ project, line, glyphPack }) => {
  const preview = useMemo(() => previewLineTokens(project, line), [project, line]);
  return (
    <div className="mini-preview">
      <svg viewBox="0 0 340 46" className="mini-preview-svg">
        <path d="M 10 36 Q 170 8 330 36" fill="none" stroke="rgba(255,255,255,0.2)" strokeWidth={0.9} />
        {preview.tokens.map((tok, i) => {
          if (tok.kind === 'space') return null;
          const total = Math.max(preview.tokens.length, 1);
          const t = total === 1 ? 0.5 : i / (total - 1);
          const x = 18 + t * 304;
          const y = 30 - Math.sin(t * Math.PI) * 12;
          const entry = glyphPack.glyphs[tok.key];
          const isBig = tok.kind === 'operator' || tok.kind === 'keyword';
          return (
            <g key={i} transform={`translate(${x}, ${y})`} style={{ color: isBig ? '#8eeeff' : '#eef3ff' }}>
              <GlyphIcon entry={entry} fallbackText={tok.plain} size={isBig ? 17 : 11} uppercase={tok.uppercase} />
            </g>
          );
        })}
      </svg>
      {preview.error && <div className="mini-err">{ui.inspector.previewError(preview.error)}</div>}
    </div>
  );
};

export const ZoneInspector: React.FC<ZoneInspectorProps> = ({
  project,
  activeFile,
  selectedZoneId,
  autoFocusNonce,
  glyphPack,
  inkTheme,
  diagnostics,
  onUpdateFile,
  onSelectZone,
  onRequestFocus,
  onJumpClass,
}) => {
  const [section, setSection] = useState<'core' | 'fields' | 'hex' | 'ctor' | 'methods'>('core');
  const selectedInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (autoFocusNonce === 0) return;
    const t = window.setTimeout(() => {
      if (selectedInputRef.current) {
        selectedInputRef.current.focus();
        selectedInputRef.current.select();
        selectedInputRef.current.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
      }
    }, 20);
    return () => window.clearTimeout(t);
  }, [autoFocusNonce, selectedZoneId]);

  // Auto-select section matching clicked zone on the magic circle
  const activeSection = useMemo(() => {
    if (!selectedZoneId) return section;
    if (
      selectedZoneId.endsWith(':core') ||
      selectedZoneId.startsWith('inv:') ||
      selectedZoneId.startsWith(`${activeFile.id}:variant:`)
    ) return 'core';
    if (selectedZoneId.startsWith('fld:') || selectedZoneId.startsWith('moon:')) return 'fields';
    if (
      selectedZoneId.startsWith('imp:') ||
      selectedZoneId.endsWith(':package') ||
      selectedZoneId.endsWith(':extends') ||
      selectedZoneId.includes(':import_slot') ||
      selectedZoneId.includes(':implements')
    )
      return 'hex';
    if (selectedZoneId.startsWith('ctor:')) return 'ctor';
    if (selectedZoneId.startsWith('m:') || selectedZoneId.startsWith('buffer:') || selectedZoneId.endsWith(':methods')) {
      return 'methods';
    }
    return section;
  }, [activeFile.id, selectedZoneId, section]);

  const otherClasses = project.files
    .filter((f) => f.id !== activeFile.id)
    .map((f) => f.class_name);

  const baseClasses = project.files.filter((f) => f.id !== activeFile.id && (f.kind ?? 'class') === 'class');
  const availableInterfaces = project.files
    .filter((f) => f.id !== activeFile.id && f.kind === 'interface')
    .map((f) => ({ id: f.id, name: f.package && f.package !== activeFile.package ? `${f.package}.${f.class_name}` : f.class_name }))
    .filter((f) => !activeFile.implements.includes(f.name) && !activeFile.implements.includes(`${activeFile.package}.${f.name}`));

  return (
    <div className="drawer-body zone-inspector">
      {/* Zone Quick Switch Pills */}
      <div className="zone-pills">
        {(
          [
            ['core', ui.inspector.sections.core],
            ['fields', ui.inspector.sections.fields],
            ['hex', ui.inspector.sections.hex],
            ['ctor', ui.inspector.sections.ctor],
            ['methods', ui.inspector.sections.methods],
          ] as const
        ).map(([k, label]) => (
          <button
            key={k}
            type="button"
            className={activeSection === k ? 'active' : ''}
            onClick={() => {
              setSection(k);
              if (k === 'core') onSelectZone(`${activeFile.id}:core`);
              if (k === 'hex') onSelectZone(`${activeFile.id}:package`);
              if (k === 'ctor') onSelectZone(activeFile.constructor?.id ?? `ctor:${activeFile.id}`);
              if (k === 'methods' && activeSection !== 'methods') {
                const firstMethod = activeFile.kind === 'enum' ? undefined : activeFile.methods[0];
                onSelectZone(firstMethod?.id ?? `${activeFile.id}:methods`);
              }
              if (k === 'fields') onSelectZone(activeFile.fields[0]?.id ?? `fld:${activeFile.id}`);
            }}
          >
            {label}
          </button>
        ))}
      </div>

      {/* 1. CORE: Class Identity + Design-by-Contract Invariants */}
      {activeSection === 'core' && (
        <div className="zone-card">
          <div className="card-head">
            <span className="o-tag core">{ui.inspector.core.tag}</span>
            <strong>{ui.inspector.core.heading}</strong>
          </div>
          <label className="field-label">
            {ui.inspector.core.planeName}
            <input
              className="text-in"
              value={activeFile.class_name}
              onChange={(e) =>
                onUpdateFile((f) => ({
                  ...f,
                  class_name: e.target.value,
                }))
              }
            />
          </label>
          <label className="field-label">
            {ui.inspector.core.planeKind}
            <select
              className="text-in"
              value={activeFile.kind ?? 'class'}
              onChange={(e) => {
                const kind = e.target.value as PlaneKind;
                onUpdateFile((file) => ({ ...file, kind }));
              }}
            >
              <option value="class">{ui.planes.keywords.class}</option>
              <option value="interface">{ui.planes.keywords.interface}</option>
              <option value="enum">{ui.planes.keywords.enum}</option>
            </select>
          </label>
          <label className="field-label">
            {ui.inspector.core.summary}
            <input
              className="text-in"
              value={activeFile.summary}
              onChange={(e) => onUpdateFile((f) => ({ ...f, summary: e.target.value }))}
            />
          </label>

          {activeFile.kind === 'enum' && (
            <>
              <div className="sub-head">
                <span>{ui.inspector.core.variants}</span>
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() => onUpdateFile((file) => {
                    const variants = file.enum_variants ?? [];
                    let n = variants.length + 1;
                    while (variants.includes(`Variant${n}`)) n++;
                    return { ...file, enum_variants: [...variants, `Variant${n}`] };
                  })}
                >
                  {ui.inspector.core.addVariant}
                </button>
              </div>
              {(activeFile.enum_variants ?? []).map((variant, index) => {
                const zoneId = `${activeFile.id}:variant:${index}`;
                return (
                  <div key={zoneId} className={`item-box item-row ${selectedZoneId === zoneId ? 'sel' : ''}`}>
                    <input
                      className="text-in mono"
                      aria-label={ui.inspector.core.variantLabel(index + 1)}
                      value={variant}
                      onChange={(e) => {
                        const name = e.target.value;
                        onUpdateFile((file) => ({
                          ...file,
                          enum_variants: file.enum_variants?.map((value, i) => i === index ? name : value),
                        }));
                      }}
                    />
                    <button
                      type="button"
                      className="btn-del"
                      aria-label={ui.inspector.deleteNamed(variant)}
                      onClick={() => {
                        if (selectedZoneId?.startsWith(`${activeFile.id}:variant:`)) onSelectZone(`${activeFile.id}:core`);
                        onUpdateFile((file) => ({
                          ...file,
                          enum_variants: file.enum_variants?.filter((_, i) => i !== index),
                        }));
                      }}
                    >
                      {ui.inspector.deleteGlyph}
                    </button>
                  </div>
                );
              })}
            </>
          )}

          <div className="sub-head">
            <span>{ui.inspector.core.invariants}</span>
            <button
              type="button"
              className="mini-btn"
              onClick={() =>
                onUpdateFile((f) => ({
                  ...f,
                  invariants: [
                    ...f.invariants,
                    {
                      id: `inv:${Date.now()}`,
                      expr: 'grade >= 1',
                      message: ui.inspector.core.defaultInvariantMessage,
                    },
                  ],
                }))
              }
            >
              {ui.inspector.core.addInvariant}
            </button>
          </div>
          {activeFile.invariants.length === 0 && (
            <div className="muted-note">{ui.inspector.core.noInvariants}</div>
          )}
          {activeFile.invariants.map((inv, idx) => (
            <div key={inv.id} className={`item-box ${selectedZoneId === inv.id ? 'sel' : ''}`}>
              <div className="item-row">
                <input
                  ref={selectedZoneId === inv.id ? selectedInputRef : undefined}
                  className="text-in mono"
                  value={inv.expr}
                  placeholder={ui.inspector.core.invariantExpressionPlaceholder}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      invariants: f.invariants.map((x, i) =>
                        i === idx ? { ...x, expr: e.target.value } : x,
                      ),
                    }))
                  }
                />
                <button
                  type="button"
                  className="btn-del"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      invariants: f.invariants.filter((_, i) => i !== idx),
                    }))
                  }
                >
                  {ui.inspector.deleteGlyph}
                </button>
              </div>
              <input
                className="text-in small"
                value={inv.message}
                placeholder={ui.inspector.core.invariantMessagePlaceholder}
                onChange={(e) =>
                  onUpdateFile((f) => ({
                    ...f,
                    invariants: f.invariants.map((x, i) =>
                      i === idx ? { ...x, message: e.target.value } : x,
                    ),
                  }))
                }
              />
            </div>
          ))}
        </div>
      )}

      {/* 2. INTERMEDIATE RING: Fields + Moon Structs */}
      {activeSection === 'fields' && (
        <div className="zone-card">
          <div className="card-head">
            <span className="o-tag field">{ui.inspector.fields.tag}</span>
            <strong>{ui.inspector.fields.heading}</strong>
          </div>
          <div className="sub-head">
            <span>{ui.inspector.fields.members}</span>
            <button
              type="button"
              className="mini-btn"
              onClick={() =>
                onUpdateFile((f) => ({
                  ...f,
                  fields: [
                    ...f.fields,
                    {
                      id: `fld:${Date.now()}`,
                      name: `field${f.fields.length + 1}`,
                      ty: 'int',
                      visibility: 'private',
                      default_expr: '0',
                    },
                  ],
                }))
              }
            >
              {ui.inspector.fields.addField}
            </button>
          </div>
          {activeFile.fields.map((fld, idx) => (
            <div key={fld.id} className={`item-box ${selectedZoneId === fld.id ? 'sel' : ''}`}>
              <div className="item-row">
                <select
                  className="mini-select"
                  value={fld.visibility}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      fields: f.fields.map((x, i) =>
                        i === idx ? { ...x, visibility: e.target.value as Visibility } : x,
                      ),
                    }))
                  }
                >
                  <option value="private">{ui.inspector.fields.visibility.private}</option>
                  <option value="public">{ui.inspector.fields.visibility.public}</option>
                </select>
                <input
                  className="text-in mono w-sm"
                  value={fld.ty}
                  placeholder={ui.inspector.fields.typePlaceholder}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      fields: f.fields.map((x, i) => (i === idx ? { ...x, ty: e.target.value } : x)),
                    }))
                  }
                />
                <input
                  ref={selectedZoneId === fld.id ? selectedInputRef : undefined}
                  className="text-in mono"
                  value={fld.name}
                  placeholder={ui.inspector.fields.namePlaceholder}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      fields: f.fields.map((x, i) =>
                        i === idx ? { ...x, name: e.target.value } : x,
                      ),
                    }))
                  }
                />
                <input
                  className="text-in mono w-sm"
                  value={fld.default_expr || ''}
                  placeholder={ui.inspector.fields.initialValuePlaceholder}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      fields: f.fields.map((x, i) =>
                        i === idx
                          ? { ...x, default_expr: e.target.value ? e.target.value : null }
                          : x,
                      ),
                    }))
                  }
                />
                <button
                  type="button"
                  className="btn-del"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      fields: f.fields.filter((_, i) => i !== idx),
                    }))
                  }
                >
                  {ui.inspector.deleteGlyph}
                </button>
              </div>
            </div>
          ))}

          <div className="sub-head" style={{ marginTop: 10 }}>
            <span>{ui.inspector.fields.structs}</span>
            <button
              type="button"
              className="mini-btn"
              onClick={() =>
                onUpdateFile((f) => ({
                  ...f,
                  structs: [
                    ...f.structs,
                    {
                      id: `moon:${Date.now()}`,
                      name: `Data${f.structs.length + 1}`,
                      members: [{ name: 'value', ty: 'int', default_expr: '0' }],
                    },
                  ],
                }))
              }
            >
              {ui.inspector.fields.addStruct}
            </button>
          </div>
          {activeFile.structs.map((st, si) => (
            <div key={st.id} className={`item-box ${selectedZoneId === st.id ? 'sel' : ''}`}>
              <div className="item-row">
                <span className="o-tag moon">{ui.inspector.fields.structTag}</span>
                <input
                  className="text-in mono"
                  value={st.name}
                  onChange={(e) =>
                    onUpdateFile((f) => ({
                      ...f,
                      structs: f.structs.map((x, i) =>
                        i === si ? { ...x, name: e.target.value } : x,
                      ),
                    }))
                  }
                />
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      structs: f.structs.map((x, i) =>
                        i === si
                          ? {
                              ...x,
                              members: [...x.members, { name: 'prop', ty: 'int', default_expr: '0' }],
                            }
                          : x,
                      ),
                    }))
                  }
                >
                  {ui.inspector.fields.addStructMember}
                </button>
                <button
                  type="button"
                  className="btn-del"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      structs: f.structs.filter((_, i) => i !== si),
                    }))
                  }
                >
                  {ui.inspector.deleteGlyph}
                </button>
              </div>
              {st.members.map((m, mi) => (
                <div key={mi} className="item-row indent-row">
                  <input
                    className="text-in mono w-sm"
                    value={m.ty}
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        structs: f.structs.map((x, i) =>
                          i === si
                            ? {
                                ...x,
                                members: x.members.map((mm, j) =>
                                  j === mi ? { ...mm, ty: e.target.value } : mm,
                                ),
                              }
                            : x,
                        ),
                      }))
                    }
                  />
                  <input
                    ref={
                      selectedZoneId === st.id && mi === st.members.length - 1
                        ? selectedInputRef
                        : undefined
                    }
                    className="text-in mono"
                    value={m.name}
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        structs: f.structs.map((x, i) =>
                          i === si
                            ? {
                                ...x,
                                members: x.members.map((mm, j) =>
                                  j === mi ? { ...mm, name: e.target.value } : mm,
                                ),
                              }
                            : x,
                        ),
                      }))
                    }
                  />
                  <button
                    type="button"
                    className="btn-del"
                    onClick={() =>
                      onUpdateFile((f) => ({
                        ...f,
                        structs: f.structs.map((x, i) =>
                          i === si
                            ? { ...x, members: x.members.filter((_, j) => j !== mi) }
                            : x,
                        ),
                      }))
                    }
                  >
                    {ui.inspector.deleteGlyph}
                  </button>
                </div>
              ))}
            </div>
          ))}
        </div>
      )}

      {/* 3. HEXAGRAM: Package, Imports & Inheritance */}
      {activeSection === 'hex' && (
        <div className="zone-card">
          <div className="card-head">
            <span className="o-tag hex">{ui.inspector.hex.tag}</span>
            <strong>{ui.inspector.hex.heading}</strong>
          </div>
          <label className="field-label">
            {ui.inspector.hex.package}
            <input
              className="text-in mono"
              value={activeFile.package}
              onChange={(e) => onUpdateFile((f) => ({ ...f, package: e.target.value }))}
            />
          </label>

          <label className="field-label">
            {ui.inspector.hex.extends}
            <div className="item-row">
              <select
                className="text-in mono"
                value={activeFile.extends || ''}
                onChange={(e) =>
                  onUpdateFile((f) => ({ ...f, extends: e.target.value || null }))
                }
              >
                <option value="">{ui.inspector.hex.noExtends}</option>
                {activeFile.extends && !baseClasses.some((f) => f.class_name === activeFile.extends) && (
                  <option value={activeFile.extends}>{activeFile.extends}</option>
                )}
                {baseClasses.map((f) => (
                  <option key={f.id} value={f.class_name}>{f.class_name}</option>
                ))}
              </select>
              {activeFile.extends && (
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() => onJumpClass(activeFile.extends!)}
                >
                  {ui.inspector.jumpToClass}
                </button>
              )}
            </div>
          </label>

          <label className="field-label">
            {ui.inspector.hex.implements}
            <select
              className="text-in mono"
              value=""
              disabled={availableInterfaces.length === 0}
              onChange={(e) => {
                const name = e.target.value;
                if (name) onUpdateFile((file) => ({ ...file, implements: [...file.implements, name] }));
              }}
            >
              <option value="">{availableInterfaces.length ? ui.inspector.hex.addInterface : ui.inspector.hex.noAvailableInterfaces}</option>
              {availableInterfaces.map((f) => (
                <option key={f.id} value={f.name}>{f.name}</option>
              ))}
            </select>
          </label>
          {activeFile.implements.map((name, index) => (
            <div key={`${name}:${index}`} className={`item-box item-row ${selectedZoneId === `${activeFile.id}:implements:${index}` ? 'sel' : ''}`}>
              <code className="implements-name">{name}</code>
              <button
                type="button"
                className="btn-del"
                aria-label={ui.inspector.deleteNamed(name)}
                onClick={() => {
                  onSelectZone(`${activeFile.id}:package`);
                  onUpdateFile((file) => ({
                    ...file,
                    implements: file.implements.filter((_, i) => i !== index),
                  }));
                }}
              >
                {ui.inspector.deleteGlyph}
              </button>
            </div>
          ))}

          <div className="sub-head">
            <span>{ui.inspector.hex.imports}</span>
            <button
              type="button"
              className="mini-btn"
              onClick={() =>
                onUpdateFile((f) => ({
                  ...f,
                  imports: [
                    ...f.imports,
                    {
                      id: `imp:${Date.now()}`,
                      target: otherClasses[0] ? `${f.package}.${otherClasses[0]}` : '<math.h>',
                      is_stdlib: otherClasses.length === 0,
                    },
                  ],
                }))
              }
            >
              {ui.inspector.hex.addImport}
            </button>
          </div>
          {activeFile.imports.map((imp, idx) => {
            const shortName = imp.target.split('.').pop() || imp.target;
            const canJump = !imp.is_stdlib && project.files.some((f) => f.class_name === shortName);
            return (
              <div key={imp.id} className="item-row">
                <input
                  ref={selectedZoneId === imp.id ? selectedInputRef : undefined}
                  className="text-in mono"
                  value={imp.target}
                  onChange={(e) => {
                    const val = e.target.value;
                    onUpdateFile((f) => ({
                      ...f,
                      imports: f.imports.map((x, i) =>
                        i === idx
                          ? { ...x, target: val, is_stdlib: val.trim().startsWith('<') }
                          : x,
                      ),
                    }));
                  }}
                />
                {canJump && (
                  <button
                    type="button"
                    className="mini-btn"
                    onClick={() => onJumpClass(shortName)}
                  >
                    {ui.inspector.jumpToClass}
                  </button>
                )}
                <button
                  type="button"
                  className="btn-del"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      imports: f.imports.filter((_, i) => i !== idx),
                    }))
                  }
                >
                  {ui.inspector.deleteGlyph}
                </button>
              </div>
            );
          })}
        </div>
      )}

      {/* 4. SPANNING SMALL CIRCLE: Constructor */}
      {activeSection === 'ctor' && (
        <div className="zone-card">
          <div className="card-head">
            <span className="o-tag ctor">{ui.inspector.ctor.tag}</span>
            <strong>{ui.inspector.ctor.heading}</strong>
          </div>
          {!activeFile.constructor ? (
            <button
              type="button"
              className="btn-primary"
              onClick={() =>
                onUpdateFile((f) => ({
                  ...f,
                  constructor: {
                    id: `ctor:${f.class_name}`,
                    params: f.fields.slice(0, 2).map((fl) => ({ name: fl.name, ty: fl.ty })),
                    body: f.fields.slice(0, 2).map((fl) => `this.${fl.name} = ${fl.name}`),
                  },
                }))
              }
            >
              {ui.inspector.ctor.create}
            </button>
          ) : (
            <>
              <div className="sub-head">
                <span>{ui.inspector.ctor.args}</span>
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      constructor: f.constructor
                        ? {
                            ...f.constructor,
                            params: [
                              ...f.constructor.params,
                              { name: `arg${f.constructor.params.length + 1}`, ty: 'int' },
                            ],
                          }
                        : null,
                    }))
                  }
                >
                  {ui.inspector.ctor.addArg}
                </button>
              </div>
              {activeFile.constructor.params.map((p, idx) => (
                <div key={idx} className="item-row">
                  <input
                    className="text-in mono w-sm"
                    value={p.ty}
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        constructor: f.constructor
                          ? {
                              ...f.constructor,
                              params: f.constructor.params.map((x, i) =>
                                i === idx ? { ...x, ty: e.target.value } : x,
                              ),
                            }
                          : null,
                      }))
                    }
                  />
                  <input
                    className="text-in mono"
                    value={p.name}
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        constructor: f.constructor
                          ? {
                              ...f.constructor,
                              params: f.constructor.params.map((x, i) =>
                                i === idx ? { ...x, name: e.target.value } : x,
                              ),
                            }
                          : null,
                      }))
                    }
                  />
                  <button
                    type="button"
                    className="btn-del"
                    onClick={() =>
                      onUpdateFile((f) => ({
                        ...f,
                        constructor: f.constructor
                          ? {
                              ...f.constructor,
                              params: f.constructor.params.filter((_, i) => i !== idx),
                            }
                          : null,
                      }))
                    }
                  >
                    {ui.inspector.deleteGlyph}
                  </button>
                </div>
              ))}

              <div className="sub-head" style={{ marginTop: 8 }}>
                <span>{ui.inspector.ctor.body}</span>
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() =>
                    onUpdateFile((f) => ({
                      ...f,
                      constructor: f.constructor
                        ? { ...f.constructor, body: [...f.constructor.body, ''] }
                        : null,
                    }))
                  }
                >
                  {ui.inspector.ctor.addLine}
                </button>
              </div>
              {activeFile.constructor.body.map((line, li) => {
                const ctorLineZone = `${activeFile.constructor!.id}:L${li + 1}`;
                const isSelLine = selectedZoneId === ctorLineZone;
                return (
                  <div
                    key={li}
                    className={`item-box ${isSelLine ? 'sel-line' : ''}`}
                    onClick={() => onSelectZone(ctorLineZone)}
                  >
                    <div className="item-row">
                      <span className="ln-chip">{ui.inspector.ctor.lineNumber(li + 1)}</span>
                      <input
                        ref={isSelLine ? selectedInputRef : undefined}
                        className="text-in mono"
                        value={line}
                        onChange={(e) =>
                          onUpdateFile((f) => ({
                            ...f,
                            constructor: f.constructor
                              ? {
                                  ...f.constructor,
                                  body: f.constructor.body.map((x, i) =>
                                    i === li ? e.target.value : x,
                                  ),
                                }
                              : null,
                          }))
                        }
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault();
                            const insertAt = e.shiftKey ? li : li + 1;
                            onUpdateFile((f) => {
                              if (!f.constructor) return f;
                              const next = [...f.constructor.body];
                              next.splice(insertAt, 0, '');
                              return { ...f, constructor: { ...f.constructor, body: next } };
                            });
                            onSelectZone(`${activeFile.constructor!.id}:L${insertAt + 1}`);
                            onRequestFocus();
                          }
                        }}
                      />
                      <button
                        type="button"
                        className="btn-del"
                        onClick={() =>
                          onUpdateFile((f) => ({
                            ...f,
                            constructor: f.constructor
                              ? {
                                  ...f.constructor,
                                  body: f.constructor.body.filter((_, i) => i !== li),
                                }
                              : null,
                          }))
                        }
                      >
                        {ui.inspector.deleteGlyph}
                      </button>
                    </div>
                    <MiniRunePreview project={project} line={line} glyphPack={glyphPack} />
                  </div>
                );
              })}
            </>
          )}
        </div>
      )}

      {activeSection === 'methods' && (
        activeFile.kind === 'enum' ? (
          <p className="muted-note">{ui.inspector.enumMethodsNote}</p>
        ) : (
          <MethodsMonacoEditor
            key={activeFile.id}
            project={project}
            activeFile={activeFile}
            selectedZoneId={selectedZoneId}
            autoFocusNonce={autoFocusNonce}
            inkTheme={inkTheme}
            diagnostics={diagnostics}
            onUpdateFile={onUpdateFile}
            onSelectZone={onSelectZone}
          />
        )
      )}
    </div>
  );
};
