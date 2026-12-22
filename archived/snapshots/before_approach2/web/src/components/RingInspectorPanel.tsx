import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { GlyphPack } from '../core/glyphPack';
import type { NodeHitbox } from '../core/types';
import { previewChantTokens } from '../core/wasmBridge';
import { GlyphIcon } from '../renderer/SvgMagicRenderer';

interface RingInspectorPanelProps {
  selectedHitbox: NodeHitbox | null;
  allRows: NodeHitbox[];
  knownClasses: string[];
  glyphPack: GlyphPack;
  autoFocusNonce: number;
  onSelectRow: (placeId: string) => void;
  onCommitCode: (placeId: string, code: string) => void;
  onInsertEmpty: (anchorId: string, after: boolean) => void;
  onDeleteRow: (placeId: string) => void;
}

export const RingInspectorPanel: React.FC<RingInspectorPanelProps> = ({
  selectedHitbox,
  allRows,
  knownClasses,
  glyphPack,
  autoFocusNonce,
  onSelectRow,
  onCommitCode,
  onInsertEmpty,
  onDeleteRow,
}) => {
  const [draft, setDraft] = useState('');
  const [dirty, setDirty] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isRingEditable = Boolean(
    selectedHitbox &&
      (selectedHitbox.ring_r != null ||
        selectedHitbox.kind === 'control_for' ||
        selectedHitbox.kind === 'control_while' ||
        selectedHitbox.is_empty),
  );

  useEffect(() => {
    setDraft(selectedHitbox?.is_empty ? '' : selectedHitbox?.plain_code || '');
    setDirty(false);
  }, [selectedHitbox?.place_id, selectedHitbox?.plain_code, selectedHitbox?.is_empty]);

  useEffect(() => {
    if (autoFocusNonce > 0 && isRingEditable) {
      setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [autoFocusNonce, isRingEditable]);

  const preview = useMemo(() => previewChantTokens(draft, knownClasses), [draft, knownClasses]);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (!selectedHitbox) return;
    if (e.key === 'Enter' && e.shiftKey) {
      e.preventDefault();
      if (dirty && preview.ok) {
        onCommitCode(selectedHitbox.place_id, draft);
        setDirty(false);
      }
      onInsertEmpty(selectedHitbox.place_id, false);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      if (dirty) {
        if (preview.ok) {
          onCommitCode(selectedHitbox.place_id, draft);
          setDirty(false);
        }
      } else {
        // Already committed: Enter adds a blank concentric ring below (inward), just like a text editor!
        onInsertEmpty(selectedHitbox.place_id, true);
      }
      return;
    }
    if (e.key === 'Backspace' && draft === '' && selectedHitbox.is_empty) {
      e.preventDefault();
      onDeleteRow(selectedHitbox.place_id);
    }
  };

  return (
    <div className="drawer-body ring-inspector-pane">
      {selectedHitbox ? (
        <div className="ring-editor-card">
          <div className="ring-editor-head">
            <div>
              <span className="chant-badge">
                {selectedHitbox.line_index > 0 ? `L${selectedHitbox.line_index}` : 'NODE'} ·{' '}
                {selectedHitbox.role_badge || selectedHitbox.kind}
              </span>
              <span className="chant-id">{selectedHitbox.place_id}</span>
            </div>
            {isRingEditable && (
              <button
                type="button"
                className="btn-danger-ghost"
                onClick={() => onDeleteRow(selectedHitbox.place_id)}
                title="この円周（行）を削除"
              >
                × 削除
              </button>
            )}
          </div>

          {isRingEditable ? (
            <>
              <input
                ref={inputRef}
                className="chant-input"
                value={draft}
                onChange={(e) => {
                  setDraft(e.target.value);
                  setDirty(true);
                }}
                onKeyDown={handleKeyDown}
                placeholder="例: int calc = 10  /  if (x > 0) printf(...)  /  else if (...)  /  for (i=0; i<5; i=i+1)"
                spellCheck={false}
              />

              {/* Real-time curved rune + large operator preview */}
              <div className="chant-preview-box">
                <div className="chant-preview-label">円環ルーン即時プレビュー</div>
                <svg viewBox="0 0 360 66" className="chant-preview-svg">
                  <path
                    d="M 14 54 Q 180 12 346 54"
                    fill="none"
                    stroke="#ffffff"
                    strokeOpacity={0.22}
                    strokeWidth={1}
                  />
                  {preview.tokens.map((tok, idx) => {
                    const total = Math.max(preview.tokens.length, 1);
                    const t = total === 1 ? 0.5 : idx / (total - 1);
                    const x = 26 + t * 308;
                    const arcLift = Math.sin(t * Math.PI) * 18;
                    const y = 44 - arcLift;
                    if (tok.kind === 'space') return null;
                    const entry = glyphPack.glyphs[tok.key];
                    const isBig = tok.kind === 'operator' || tok.kind === 'keyword';
                    const size = isBig ? 22 : 13;
                    return (
                      <g
                        key={idx}
                        transform={`translate(${x}, ${y})`}
                        style={{ color: isBig ? '#9befff' : '#f4f7ff' }}
                      >
                        {isBig && (
                          <circle cx={0} cy={0} r={13} fill="#070c16" stroke="currentColor" strokeWidth={0.9} />
                        )}
                        <GlyphIcon entry={entry} fallbackText={tok.plain} size={size} uppercase={tok.uppercase} />
                      </g>
                    );
                  })}
                </svg>
              </div>

              {preview.error && <div className="chant-error">⚠ 構文エラー: {preview.error}</div>}

              <div className="ring-btn-row">
                <button
                  type="button"
                  className="btn-primary"
                  disabled={!preview.ok}
                  onClick={() => {
                    onCommitCode(selectedHitbox.place_id, draft);
                    setDirty(false);
                  }}
                >
                  ✦ 円周に刻印
                </button>
                <button
                  type="button"
                  className="btn-ghost"
                  onClick={() => onInsertEmpty(selectedHitbox.place_id, true)}
                  title="Enter: このすぐ内側（下）に空白の円周を追加"
                >
                  + 下(内側)に空円周
                </button>
                <button
                  type="button"
                  className="btn-ghost"
                  onClick={() => onInsertEmpty(selectedHitbox.place_id, false)}
                  title="Shift+Enter: このすぐ外側（上）に空白の円周を追加"
                >
                  + 上(外側)に空円周
                </button>
              </div>
              <div className="ring-shortcut-hint">
                Enter: 刻印（確定後は下に空円周追加） / Shift+Enter: 上に空円周追加
              </div>
            </>
          ) : (
            <div className="ring-nonstmt-box">
              <div className="ring-nonstmt-code">{selectedHitbox.plain_code}</div>
              <button
                type="button"
                className="btn-primary"
                onClick={() => onInsertEmpty(selectedHitbox.place_id, true)}
              >
                + この円の先頭に空白の円周を追加
              </button>
            </div>
          )}
        </div>
      ) : (
        <div className="ring-empty-hint">
          魔法陣上の<strong>任意の円周（L1, L2...）をクリック</strong>すると、テキストエディタの行のようにここで編集できます。選択した状態で <code>Enter</code> を押すと、すぐ内側に空白の円周が追加されます。
        </div>
      )}

      {/* Synchronized Concentric Ring Line Outline (Outer -> Inner) */}
      <div className="section-title">円周行アウトライン（外 → 内）</div>
      <div className="ring-outline-list">
        {allRows.map((row) => {
          const active = selectedHitbox?.place_id === row.place_id;
          return (
            <button
              key={`${row.parent_fn_id}:${row.place_id}:${row.line_index}`}
              type="button"
              className={`ring-outline-item ${active ? 'active' : ''} ${row.is_empty ? 'empty' : ''}`}
              onClick={() => onSelectRow(row.place_id)}
            >
              <span className="outline-ln">L{row.line_index}</span>
              <span className="outline-badge">{row.role_badge}</span>
              <span className="outline-code">
                {row.is_empty ? '（空白の円周）' : row.plain_code}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
};
