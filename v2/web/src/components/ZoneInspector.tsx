import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { GlyphPack } from '../core/glyphPack';
import type { ClassFile, GrimoireProject, Visibility } from '../core/types';
import { previewLineTokens } from '../core/wasmBridge';
import { GlyphIcon } from '../renderer/SkimaCircleRenderer';

interface ZoneInspectorProps {
  project: GrimoireProject;
  activeFile: ClassFile;
  selectedZoneId: string | null;
  autoFocusNonce: number;
  glyphPack: GlyphPack;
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
      {preview.error && <div className="mini-err">⚠ {preview.error}</div>}
    </div>
  );
};

export const ZoneInspector: React.FC<ZoneInspectorProps> = ({
  project,
  activeFile,
  selectedZoneId,
  autoFocusNonce,
  glyphPack,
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
    if (selectedZoneId.endsWith(':core') || selectedZoneId.startsWith('inv:')) return 'core';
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
    if (selectedZoneId.startsWith('m:')) return 'methods';
    return section;
  }, [selectedZoneId, section]);

  const otherClasses = project.files
    .filter((f) => f.id !== activeFile.id)
    .map((f) => f.class_name);

  return (
    <div className="drawer-body zone-inspector">
      {/* Zone Quick Switch Pills */}
      <div className="zone-pills">
        {(
          [
            ['core', '主円(核・契約)'],
            ['fields', '副円(変数・月)'],
            ['hex', '芒星(import/継承)'],
            ['ctor', '小円(初期化)'],
            ['methods', '外環(メソッド)'],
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
              if (k === 'ctor' && activeFile.constructor) onSelectZone(activeFile.constructor.id);
              if (k === 'methods' && activeFile.methods[0]) onSelectZone(activeFile.methods[0].id);
              if (k === 'fields' && activeFile.fields[0]) onSelectZone(activeFile.fields[0].id);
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
            <span className="o-tag core">中央の主円</span>
            <strong>クラス宣言 ＆ 不変条件 (Contract)</strong>
          </div>
          <label className="field-label">
            クラス名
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
            銘文 / 説明
            <input
              className="text-in"
              value={activeFile.summary}
              onChange={(e) => onUpdateFile((f) => ({ ...f, summary: e.target.value }))}
            />
          </label>

          <div className="sub-head">
            <span>不変条件（コンストラクタ・メソッド後に自動検証）</span>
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
                      message: '不変条件',
                    },
                  ],
                }))
              }
            >
              + 不変条件
            </button>
          </div>
          {activeFile.invariants.length === 0 && (
            <div className="muted-note">不変条件はありません（`+ 不変条件` で契約を追加できます）。</div>
          )}
          {activeFile.invariants.map((inv, idx) => (
            <div key={inv.id} className={`item-box ${selectedZoneId === inv.id ? 'sel' : ''}`}>
              <div className="item-row">
                <input
                  ref={selectedZoneId === inv.id ? selectedInputRef : undefined}
                  className="text-in mono"
                  value={inv.expr}
                  placeholder="例: grade >= 1 && grade <= 4"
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
                  ×
                </button>
              </div>
              <input
                className="text-in small"
                value={inv.message}
                placeholder="契約違反時のメッセージ"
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
            <span className="o-tag field">副円</span>
            <strong>メンバ変数 ＆ 副円の月（構造体）</strong>
          </div>
          <div className="sub-head">
            <span>メンバ変数（副円リング）</span>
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
              + 変数追加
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
                  <option value="private">private</option>
                  <option value="public">public</option>
                </select>
                <input
                  className="text-in mono w-sm"
                  value={fld.ty}
                  placeholder="型"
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
                  placeholder="変数名"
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
                  placeholder="初期値"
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
                  ×
                </button>
              </div>
            </div>
          ))}

          <div className="sub-head" style={{ marginTop: 10 }}>
            <span>副円の月（ネスト構造体）</span>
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
              + 月構造体
            </button>
          </div>
          {activeFile.structs.map((st, si) => (
            <div key={st.id} className={`item-box ${selectedZoneId === st.id ? 'sel' : ''}`}>
              <div className="item-row">
                <span className="o-tag moon">月</span>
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
                  + メンバ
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
                  ×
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
                    ×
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
            <span className="o-tag hex">六芒星（芒星）</span>
            <strong>package / import / 継承 extends</strong>
          </div>
          <label className="field-label">
            所属パッケージ（下三角・辺1）
            <input
              className="text-in mono"
              value={activeFile.package}
              onChange={(e) => onUpdateFile((f) => ({ ...f, package: e.target.value }))}
            />
          </label>

          <label className="field-label">
            継承元クラス extends（上三角）
            <div className="item-row">
              <select
                className="text-in mono"
                value={activeFile.extends || ''}
                onChange={(e) =>
                  onUpdateFile((f) => ({ ...f, extends: e.target.value || null }))
                }
              >
                <option value="">（継承なし）</option>
                {otherClasses.map((cn) => (
                  <option key={cn} value={cn}>
                    {cn}
                  </option>
                ))}
              </select>
              {activeFile.extends && (
                <button
                  type="button"
                  className="mini-btn"
                  onClick={() => onJumpClass(activeFile.extends!)}
                >
                  ↗ 開く
                </button>
              )}
            </div>
          </label>

          <div className="sub-head">
            <span>import 宣言（下三角・辺2〜3）</span>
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
              + import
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
                    ↗ 開く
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
                  ×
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
            <span className="o-tag ctor">跨ぎ小円</span>
            <strong>コンストラクタ（初期化儀式）</strong>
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
              + コンストラクタ小円を生成
            </button>
          ) : (
            <>
              <div className="sub-head">
                <span>引数リスト</span>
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
                  + 引数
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
                    ×
                  </button>
                </div>
              ))}

              <div className="sub-head" style={{ marginTop: 8 }}>
                <span>初期化文（Enter で下に行追加）</span>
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
                  + 行追加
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
                      <span className="ln-chip">L{li + 1}</span>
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
                        ×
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

      {/* 5. OUTERMOST RING: Methods */}
      {activeSection === 'methods' && (
        <div className="zone-card">
          <div className="card-head">
            <span className="o-tag method">最外円環</span>
            <strong>メソッド群</strong>
            <button
              type="button"
              className="mini-btn"
              onClick={() => {
                const newId = `m:method_${Date.now()}`;
                onUpdateFile((f) => ({
                  ...f,
                  methods: [
                    ...f.methods,
                    {
                      id: newId,
                      name: `action${f.methods.length + 1}`,
                      return_type: 'void',
                      params: [],
                      visibility: 'public',
                      is_static: false,
                      body: ['printf("invoked\\n")'],
                    },
                  ],
                }));
                onSelectZone(newId);
              }}
            >
              + メソッド追加
            </button>
          </div>

          {activeFile.methods.map((m, mi) => {
            const isSelectedMethod =
              selectedZoneId === m.id || (selectedZoneId?.startsWith(`${m.id}:`) ?? false);
            return (
              <div key={m.id} className={`item-box ${isSelectedMethod ? 'sel' : ''}`}>
                <div className="item-row">
                  <input
                    className="text-in mono w-sm"
                    value={m.return_type}
                    title="戻り値型"
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        methods: f.methods.map((x, i) =>
                          i === mi ? { ...x, return_type: e.target.value } : x,
                        ),
                      }))
                    }
                  />
                  <input
                    ref={selectedZoneId === m.id ? selectedInputRef : undefined}
                    className="text-in mono"
                    value={m.name}
                    title="メソッド名"
                    onChange={(e) =>
                      onUpdateFile((f) => ({
                        ...f,
                        methods: f.methods.map((x, i) =>
                          i === mi ? { ...x, name: e.target.value } : x,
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
                        methods: f.methods.map((x, i) =>
                          i === mi ? { ...x, body: [...x.body, ''] } : x,
                        ),
                      }))
                    }
                  >
                    + 行
                  </button>
                  {!(activeFile.is_entry && m.name === 'main') && (
                    <button
                      type="button"
                      className="btn-del"
                      onClick={() =>
                        onUpdateFile((f) => ({
                          ...f,
                          methods: f.methods.filter((_, i) => i !== mi),
                        }))
                      }
                    >
                      ×
                    </button>
                  )}
                </div>

                {m.body.map((line, li) => {
                  const lineZone = `${m.id}:L${li + 1}`;
                  return (
                    <div
                      key={li}
                      className={`method-line-box ${selectedZoneId === lineZone ? 'sel-line' : ''}`}
                      onClick={() => onSelectZone(lineZone)}
                    >
                      <div className="item-row">
                        <span className="ln-chip">L{li + 1}</span>
                        <input
                          ref={selectedZoneId === lineZone ? selectedInputRef : undefined}
                          className="text-in mono"
                          value={line}
                          onChange={(e) =>
                            onUpdateFile((f) => ({
                              ...f,
                              methods: f.methods.map((x, i) =>
                                i === mi
                                  ? {
                                      ...x,
                                      body: x.body.map((b, j) =>
                                        j === li ? e.target.value : b,
                                      ),
                                    }
                                  : x,
                              ),
                            }))
                          }
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              const insertAt = e.shiftKey ? li : li + 1;
                              onUpdateFile((f) => ({
                                ...f,
                                methods: f.methods.map((x, i) => {
                                  if (i !== mi) return x;
                                  const next = [...x.body];
                                  next.splice(insertAt, 0, '');
                                  return { ...x, body: next };
                                }),
                              }));
                              onSelectZone(`${m.id}:L${insertAt + 1}`);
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
                              methods: f.methods.map((x, i) =>
                                i === mi
                                  ? { ...x, body: x.body.filter((_, j) => j !== li) }
                                  : x,
                              ),
                            }))
                          }
                        >
                          ×
                        </button>
                      </div>
                      {selectedZoneId === lineZone && (
                        <MiniRunePreview project={project} line={line} glyphPack={glyphPack} />
                      )}
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
