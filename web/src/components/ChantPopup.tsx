import React, { useEffect, useMemo, useRef, useState } from 'react';
import type { GlyphPack } from '../core/glyphPack';
import { previewChantTokens } from '../core/wasmBridge';
import { GlyphIcon } from '../renderer/SvgMagicRenderer';

interface ChantPopupProps {
  mode: 'edit' | 'append';
  placeId: string;
  initialCode: string;
  knownClasses: string[];
  glyphPack: GlyphPack;
  onConfirm: (code: string) => void;
  onClose: () => void;
}

export const ChantPopup: React.FC<ChantPopupProps> = ({
  mode,
  placeId,
  initialCode,
  knownClasses,
  glyphPack,
  onConfirm,
  onClose,
}) => {
  const [code, setCode] = useState(initialCode);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setCode(initialCode);
    setTimeout(() => inputRef.current?.focus(), 20);
  }, [initialCode, placeId]);

  const preview = useMemo(() => previewChantTokens(code, knownClasses), [code, knownClasses]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!code.trim() || !preview.ok) return;
    onConfirm(code.trim());
  };

  return (
    <div className="chant-popup">
      <div className="chant-header">
        <div>
          <span className="chant-badge">{mode === 'edit' ? '詠唱刻印 (Edit)' : '新規術式追加 (Append)'}</span>
          <span className="chant-id">{placeId}</span>
        </div>
        <button type="button" className="icon-btn" onClick={onClose}>
          ✕
        </button>
      </div>

      <form onSubmit={handleSubmit}>
        <input
          ref={inputRef}
          className="chant-input"
          value={code}
          onChange={(e) => setCode(e.target.value)}
          placeholder="例: sum = sum + i * 2  /  aria.cast(25)  /  printf(&quot;%d\\n&quot;, x)"
          spellCheck={false}
        />

        {/* Real-time circular rune + large operator preview */}
        <div className="chant-preview-box">
          <div className="chant-preview-label">円環ルーン即時プレビュー</div>
          <svg viewBox="0 0 460 72" className="chant-preview-svg">
            <path d="M 18 58 Q 230 14 442 58" fill="none" stroke="#ffffff" strokeOpacity={0.22} strokeWidth={1} />
            {preview.tokens.map((tok, idx) => {
              const total = Math.max(preview.tokens.length, 1);
              const t = total === 1 ? 0.5 : idx / (total - 1);
              const x = 34 + t * 392;
              const arcLift = Math.sin(t * Math.PI) * 20;
              const y = 46 - arcLift;
              if (tok.kind === 'space') return null;
              const entry = glyphPack.glyphs[tok.key];
              const isBig = tok.kind === 'operator' || tok.kind === 'keyword';
              const size = isBig ? 24 : 15;
              return (
                <g key={idx} transform={`translate(${x}, ${y})`} style={{ color: isBig ? '#9befff' : '#f4f7ff' }}>
                  {isBig && (
                    <circle cx={0} cy={0} r={14} fill="#070c16" stroke="currentColor" strokeWidth={0.9} />
                  )}
                  <GlyphIcon entry={entry} fallbackText={tok.plain} size={size} uppercase={tok.uppercase} />
                </g>
              );
            })}
          </svg>
        </div>

        {preview.error && <div className="chant-error">⚠ 構文エラー: {preview.error}</div>}

        <div className="chant-actions">
          <span className="chant-hint">Enterで魔法陣に刻印</span>
          <div>
            <button type="button" className="btn-ghost" onClick={onClose}>
              キャンセル
            </button>
            <button type="submit" className="btn-primary" disabled={!preview.ok || !code.trim()}>
              ✦ 魔法陣へ刻印
            </button>
          </div>
        </div>
      </form>
    </div>
  );
};
