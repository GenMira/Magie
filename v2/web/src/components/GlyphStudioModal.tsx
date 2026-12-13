import React, { useMemo, useState } from 'react';
import {
  clearGlyphOverrides,
  parseStandaloneSvg,
  saveGlyphOverride,
  type GlyphPack,
} from '../core/glyphPack';
import { GlyphIcon } from '../renderer/SkimaCircleRenderer';

interface GlyphStudioModalProps {
  glyphPack: GlyphPack;
  onUpdatePack: (next: GlyphPack) => void;
  onResetPack: () => void;
  onClose: () => void;
}

type TabKey = 'operators' | 'runes' | 'digits' | 'keywords';

export const GlyphStudioModal: React.FC<GlyphStudioModalProps> = ({
  glyphPack,
  onUpdatePack,
  onResetPack,
  onClose,
}) => {
  const [tab, setTab] = useState<TabKey>('operators');
  const [status, setStatus] = useState('');

  const filtered = useMemo(() => {
    return Object.entries(glyphPack.glyphs).filter(([key]) => {
      if (tab === 'operators') return key.startsWith('op.') || key.startsWith('sym.');
      if (tab === 'runes') return key.startsWith('rune.');
      if (tab === 'digits') return key.startsWith('digit.');
      return key.startsWith('kw.') || key.startsWith('type.');
    });
  }, [glyphPack, tab]);

  const applySvgFile = async (key: string, file: File) => {
    const text = await file.text();
    const parsed = parseStandaloneSvg(text);
    if (!parsed) {
      setStatus(`⚠ ${file.name} から有効な <svg> を読み込めませんでした`);
      return;
    }
    const patch = {
      viewBox: parsed.viewBox,
      svgInner: parsed.inner,
      svgFile: `/glyphs/svg/${file.name}`,
    };
    saveGlyphOverride(key, patch);
    onUpdatePack({
      ...glyphPack,
      glyphs: { ...glyphPack.glyphs, [key]: { ...glyphPack.glyphs[key], ...patch } },
    });
    setStatus(`✦ ${key} を ${file.name} に差し替えました`);
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-panel" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div>
            <h2>グリフ辞典 ＆ SVG差し替えスタジオ</h2>
            <p className="modal-sub">
              定義ファイル: <code>v2/web/public/glyphs/glyph-pack.json</code>
            </p>
          </div>
          <button type="button" className="icon-btn" onClick={onClose}>
            ✕
          </button>
        </div>
        <div className="modal-tabs">
          <button type="button" className={tab === 'operators' ? 'active' : ''} onClick={() => setTab('operators')}>
            演算子シンボル
          </button>
          <button type="button" className={tab === 'runes' ? 'active' : ''} onClick={() => setTab('runes')}>
            ルーン26文字
          </button>
          <button type="button" className={tab === 'digits' ? 'active' : ''} onClick={() => setTab('digits')}>
            数字 (0–9)
          </button>
          <button type="button" className={tab === 'keywords' ? 'active' : ''} onClick={() => setTab('keywords')}>
            制御・型
          </button>
        </div>
        {status && <div className="glyph-status">{status}</div>}
        <div className="glyph-grid">
          {filtered.map(([key, entry]) => (
            <div
              key={key}
              className="glyph-card"
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => {
                e.preventDefault();
                const file = e.dataTransfer.files?.[0];
                if (file) void applySvgFile(key, file);
              }}
            >
              <div className="glyph-card-top">
                <span className="glyph-plain">{entry.plain}</span>
                <span className="glyph-key">{key}</span>
              </div>
              <div className="glyph-card-preview">
                <svg viewBox="-26 -26 52 52" width={54} height={54} style={{ color: '#f3f7ff' }}>
                  <GlyphIcon entry={entry} fallbackText={entry.plain} size={36} />
                </svg>
              </div>
              <div className="glyph-card-name">{entry.name}</div>
              <label className="glyph-upload-btn">
                SVG差替
                <input
                  type="file"
                  accept=".svg,image/svg+xml"
                  hidden
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) void applySvgFile(key, file);
                  }}
                />
              </label>
            </div>
          ))}
        </div>
        <div className="modal-footer">
          <button
            type="button"
            className="btn-ghost"
            onClick={() => {
              clearGlyphOverrides();
              onResetPack();
              setStatus('デフォルトへ戻しました');
            }}
          >
            デフォルトへ戻す
          </button>
          <button type="button" className="btn-primary" onClick={onClose}>
            閉じる
          </button>
        </div>
      </div>
    </div>
  );
};
