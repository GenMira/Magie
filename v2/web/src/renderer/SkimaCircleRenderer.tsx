import React, { useRef, useState } from 'react';
import type { GlyphEntry, GlyphPack } from '../core/glyphPack';
import type { ClassScene, DrawCmd, GlyphToken } from '../core/types';

interface SkimaCircleRendererProps {
  scene: ClassScene;
  glyphPack: GlyphPack;
  decipherMode: boolean;
  inkTheme: 'dark' | 'light';
  selectedZoneId: string | null;
  activeZoneId: string | null;
  errorZoneIds: Set<string>;
  svgRef?: React.RefObject<SVGSVGElement | null>;
  onSelectZone: (zoneId: string) => void;
  onJumpClass: (className: string) => void;
}

export const GlyphIcon: React.FC<{
  entry?: GlyphEntry;
  fallbackText: string;
  size: number;
  uppercase?: boolean;
  strokeWidth?: number;
}> = ({ entry, fallbackText, size, uppercase, strokeWidth = 1.65 }) => {
  const half = size / 2;
  if (!entry || (!entry.svgInner && !entry.path)) {
    return (
      <text
        x={0}
        y={size * 0.35}
        textAnchor="middle"
        fontSize={size * 0.85}
        fill="currentColor"
        fontFamily="ui-monospace, SFMono-Regular, monospace"
      >
        {fallbackText}
      </text>
    );
  }
  const vb = entry.viewBox || '0 0 24 24';
  return (
    <g>
      <svg
        x={-half}
        y={-half}
        width={size}
        height={size}
        viewBox={vb}
        fill="none"
        stroke="currentColor"
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeLinejoin="round"
        overflow="visible"
      >
        {entry.svgInner ? (
          <g dangerouslySetInnerHTML={{ __html: entry.svgInner }} />
        ) : (
          <path d={entry.path} />
        )}
      </svg>
      {uppercase && (
        <circle cx={0} cy={-half - 2.1} r={1.1} fill="currentColor" opacity={0.9} />
      )}
    </g>
  );
};

function describeSectorPath(
  cx: number,
  cy: number,
  rIn: number,
  rOut: number,
  startA: number,
  endA: number,
) {
  const span = endA - startA;
  if (Math.abs(span) >= Math.PI * 1.999) return null;
  const ox1 = cx + rOut * Math.cos(startA);
  const oy1 = cy + rOut * Math.sin(startA);
  const ox2 = cx + rOut * Math.cos(endA);
  const oy2 = cy + rOut * Math.sin(endA);
  const ix2 = cx + rIn * Math.cos(endA);
  const iy2 = cy + rIn * Math.sin(endA);
  const ix1 = cx + rIn * Math.cos(startA);
  const iy1 = cy + rIn * Math.sin(startA);
  const large = Math.abs(span) > Math.PI ? 1 : 0;
  return [
    `M ${ox1.toFixed(1)} ${oy1.toFixed(1)}`,
    `A ${rOut.toFixed(1)} ${rOut.toFixed(1)} 0 ${large} 1 ${ox2.toFixed(1)} ${oy2.toFixed(1)}`,
    `L ${ix2.toFixed(1)} ${iy2.toFixed(1)}`,
    `A ${rIn.toFixed(1)} ${rIn.toFixed(1)} 0 ${large} 0 ${ix1.toFixed(1)} ${iy1.toFixed(1)}`,
    'Z',
  ].join(' ');
}

function renderHatchedTicks(cx: number, cy: number, r: number, count: number) {
  const ticks: string[] = [];
  for (let i = 0; i < count; i++) {
    const a = (i / count) * Math.PI * 2;
    const len = i % 6 === 0 ? 8 : 4;
    const x1 = cx + (r - len * 0.5) * Math.cos(a);
    const y1 = cy + (r - len * 0.5) * Math.sin(a);
    const x2 = cx + (r + len * 0.5) * Math.cos(a);
    const y2 = cy + (r + len * 0.5) * Math.sin(a);
    ticks.push(`M${x1.toFixed(1)} ${y1.toFixed(1)}L${x2.toFixed(1)} ${y2.toFixed(1)}`);
  }
  return ticks.join(' ');
}

export const SkimaCircleRenderer: React.FC<SkimaCircleRendererProps> = ({
  scene,
  glyphPack,
  decipherMode,
  inkTheme,
  selectedZoneId,
  activeZoneId,
  errorZoneIds,
  svgRef,
  onSelectZone,
  onJumpClass,
}) => {
  const [view, setView] = useState({ x: 0, y: 0, scale: 1 });
  const [hoveredZone, setHoveredZone] = useState<string | null>(null);
  const dragRef = useRef<{ startX: number; startY: number; origX: number; origY: number } | null>(
    null,
  );
  const containerRef = useRef<HTMLDivElement | null>(null);

  const isLight = inkTheme === 'light';
  const ink = isLight ? '#101218' : '#f2f6ff';
  const surface = isLight ? '#f7f6f2' : '#05070b';
  const discFill = isLight ? '#141720' : '#060911';
  const discInk = '#f4f7ff';
  const selColor = isLight ? '#b86e00' : '#ffe494';
  const actColor = isLight ? '#0077aa' : '#7aeaff';
  const errColor = '#e63956';

  const zoneColor = (zoneId: string, fallback = ink) => {
    if (errorZoneIds.has(zoneId)) return errColor;
    if (activeZoneId === zoneId) return actColor;
    if (selectedZoneId === zoneId) return selColor;
    if (hoveredZone === zoneId) return isLight ? '#006899' : '#a8ebff';
    return fallback;
  };

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const f = e.deltaY < 0 ? 1.1 : 0.91;
    setView((v) => ({ ...v, scale: Math.max(0.45, Math.min(3.5, v.scale * f)) }));
  };

  const handlePointerDownBg = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    dragRef.current = { startX: e.clientX, startY: e.clientY, origX: view.x, origY: view.y };
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d) return;
    const rect = containerRef.current?.getBoundingClientRect();
    const fit = rect ? Math.min(rect.width / scene.width, rect.height / scene.height) * view.scale : 1;
    setView((v) => ({
      ...v,
      x: d.origX + (e.clientX - d.startX) / fit,
      y: d.origY + (e.clientY - d.startY) / fit,
    }));
  };

  const handlePointerUp = () => {
    dragRef.current = null;
  };

  const renderArcTokens = (
    id: string,
    cx: number,
    cy: number,
    r: number,
    startA: number,
    endA: number,
    tokens: GlyphToken[],
    color: string,
    maxFont = 12,
  ) => {
    if (!tokens.length) return null;
    const totalArc = endA - startA;
    const arcLen = Math.abs(totalArc) * r;
    const baseSize = Math.max(6.8, Math.min(maxFont, arcLen / Math.max(tokens.length * 1.18, 9)));
    const weights = tokens.map((t) =>
      t.kind === 'space' ? 0.52 : t.kind === 'operator' || t.kind === 'keyword' ? 1.8 : 1.0,
    );
    const totalW = weights.reduce((a, b) => a + b, 0);
    const maxSpan = Math.min(Math.abs(totalArc), (totalW * baseSize * 1.18) / r);
    const start = startA + (totalArc - Math.sign(totalArc || 1) * maxSpan) * 0.5;
    const dir = totalArc >= 0 ? 1 : -1;

    let acc = 0;
    return (
      <g style={{ color }} pointerEvents="none">
        {tokens.map((tok, i) => {
          const w = weights[i];
          const midW = acc + w * 0.5;
          acc += w;
          if (tok.kind === 'space') return null;
          const a = start + dir * (midW / totalW) * maxSpan;
          const x = cx + r * Math.cos(a);
          const y = cy + r * Math.sin(a);
          const deg = (a * 180) / Math.PI + 90;
          const entry = glyphPack.glyphs[tok.key];
          const isBig = tok.kind === 'operator' || tok.kind === 'keyword';
          const sz = baseSize * (entry?.scale ?? (isBig ? 1.55 : 1.0));
          return (
            <g key={`${id}:${i}`} transform={`translate(${x.toFixed(1)}, ${y.toFixed(1)}) rotate(${deg.toFixed(1)})`}>
              {isBig && (
                <circle
                  cx={0}
                  cy={0}
                  r={sz * 0.58}
                  fill={surface}
                  stroke="currentColor"
                  strokeWidth={0.75}
                />
              )}
              <GlyphIcon entry={entry} fallbackText={tok.plain} size={sz} uppercase={tok.uppercase} strokeWidth={1.45} />
            </g>
          );
        })}
      </g>
    );
  };

  const renderLineTokens = (
    id: string,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    tokens: GlyphToken[],
    color: string,
    maxFont = 11.5,
  ) => {
    if (!tokens.length) return null;
    const dx = x2 - x1;
    const dy = y2 - y1;
    const len = Math.hypot(dx, dy);
    if (len < 20) return null;
    // Keep text upright when edge runs right-to-left
    const flip = dx < 0;
    const sx = flip ? x2 : x1;
    const sy = flip ? y2 : y1;
    const ex = flip ? x1 : x2;
    const ey = flip ? y1 : y2;
    const angleDeg = (Math.atan2(ey - sy, ex - sx) * 180) / Math.PI;

    const usable = len * 0.62;
    const baseSize = Math.max(7.2, Math.min(maxFont, usable / Math.max(tokens.length * 1.15, 8)));
    const totalLen = Math.min(usable, tokens.length * baseSize * 1.08);
    const startOff = (len - totalLen) * 0.5;
    const ux = (ex - sx) / len;
    const uy = (ey - sy) / len;

    return (
      <g style={{ color }} pointerEvents="none">
        {tokens.map((tok, i) => {
          if (tok.kind === 'space') return null;
          const t = tokens.length === 1 ? 0.5 : i / (tokens.length - 1);
          const dist = startOff + t * totalLen;
          const x = sx + ux * dist;
          const y = sy + uy * dist;
          const entry = glyphPack.glyphs[tok.key];
          return (
            <g key={`${id}:${i}`} transform={`translate(${x.toFixed(1)}, ${y.toFixed(1)}) rotate(${angleDeg.toFixed(1)})`}>
              <GlyphIcon entry={entry} fallbackText={tok.plain} size={baseSize} uppercase={tok.uppercase} strokeWidth={1.4} />
            </g>
          );
        })}
      </g>
    );
  };

  const renderCoreEmblem = (cmd: Extract<DrawCmd, { cmd: 'core_emblem' }>) => {
    const petals = (cmd.seed % 2 === 0 ? 6 : 8);
    const innerR = cmd.r * 0.58;
    const color = zoneColor(cmd.zone_id, discInk);
    const isSel = selectedZoneId === cmd.zone_id;
    return (
      <g
        key={cmd.id}
        style={{ color, cursor: 'pointer' }}
        onPointerDown={(e) => {
          e.stopPropagation();
          onSelectZone(cmd.zone_id);
        }}
        onPointerEnter={() => setHoveredZone(cmd.zone_id)}
        onPointerLeave={() => setHoveredZone((c) => (c === cmd.zone_id ? null : c))}
      >
        {/* Deterministic sacred geometry flower/astrolabe unique to this class */}
        {Array.from({ length: petals }, (_, i) => {
          const deg = (i / petals) * 360;
          return (
            <path
              key={i}
              d={`M ${cmd.cx} ${cmd.cy} Q ${cmd.cx + innerR * 0.55} ${cmd.cy - innerR * 0.45} ${cmd.cx} ${cmd.cy - innerR * 1.05} Q ${cmd.cx - innerR * 0.55} ${cmd.cy - innerR * 0.45} ${cmd.cx} ${cmd.cy}`}
              fill="none"
              stroke="currentColor"
              strokeWidth={0.95}
              opacity={0.72}
              transform={`rotate(${deg} ${cmd.cx} ${cmd.cy})`}
            />
          );
        })}
        <circle cx={cmd.cx} cy={cmd.cy} r={innerR * 0.48} fill={discFill} stroke="currentColor" strokeWidth={1.25} />
        {cmd.has_invariants && (
          <circle
            cx={cmd.cx}
            cy={cmd.cy}
            r={innerR * 0.78}
            fill="none"
            stroke={isSel ? selColor : actColor}
            strokeWidth={1.0}
            strokeDasharray="3 3"
            opacity={0.85}
          />
        )}
        <text
          x={cmd.cx}
          y={cmd.cy + 4}
          textAnchor="middle"
          fontSize={13}
          fontWeight={700}
          letterSpacing="0.08em"
          fill="currentColor"
          fontFamily="ui-monospace, SFMono-Regular, monospace"
        >
          {cmd.class_name}
        </text>
      </g>
    );
  };

  return (
    <div
      ref={containerRef}
      className="canvas-viewport"
      style={{ background: surface }}
      onWheel={handleWheel}
      onPointerDown={handlePointerDownBg}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
    >
      <svg
        ref={svgRef}
        xmlns="http://www.w3.org/2000/svg"
        viewBox={`0 0 ${scene.width} ${scene.height}`}
        className="magic-svg"
      >
        <defs>
          <filter id="v2-glow" x="-40%" y="-40%" width="180%" height="180%">
            <feGaussianBlur stdDeviation="4.5" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <rect x={0} y={0} width={scene.width} height={scene.height} fill={surface} />

        <g transform={`translate(${scene.center_x + view.x}, ${scene.center_y + view.y}) scale(${view.scale}) translate(${-scene.center_x}, ${-scene.center_y})`}>
          {scene.commands.map((cmd) => {
            switch (cmd.cmd) {
              case 'ring': {
                const c = zoneColor(cmd.zone_id, ink);
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c }}
                    opacity={cmd.opacity}
                    onPointerDown={(e) => {
                      if (cmd.fill_core) {
                        e.stopPropagation();
                        onSelectZone(cmd.zone_id);
                      }
                    }}
                  >
                    <circle
                      cx={cmd.cx}
                      cy={cmd.cy}
                      r={cmd.r}
                      fill={cmd.fill_core ? discFill : 'none'}
                      stroke="currentColor"
                      strokeWidth={cmd.stroke_width}
                      strokeDasharray={cmd.style === 'dotted' ? '2 5' : undefined}
                    />
                    {cmd.style === 'double' && (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={cmd.r - 5.5}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={cmd.stroke_width * 0.55}
                      />
                    )}
                    {cmd.style === 'hatched_scale' && (
                      <path
                        d={renderHatchedTicks(cmd.cx, cmd.cy, cmd.r, 144)}
                        stroke="currentColor"
                        strokeWidth={0.8}
                      />
                    )}
                  </g>
                );
              }
              case 'hex_edge': {
                const dx = cmd.x2 - cmd.x1;
                const dy = cmd.y2 - cmd.y1;
                const len = Math.hypot(dx, dy) || 1;
                const px = -dy / len;
                const py = dx / len;
                const w = cmd.ribbon_half_width;
                const c = zoneColor(cmd.zone_id, ink);
                const isHighlighted = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                const poly = `${(cmd.x1 + px * w).toFixed(1)},${(cmd.y1 + py * w).toFixed(1)} ${(cmd.x2 + px * w).toFixed(1)},${(cmd.y2 + py * w).toFixed(1)} ${(cmd.x2 - px * w).toFixed(1)},${(cmd.y2 - py * w).toFixed(1)} ${(cmd.x1 - px * w).toFixed(1)},${(cmd.y1 - py * w).toFixed(1)}`;
                const midX = (cmd.x1 + cmd.x2) * 0.5;
                const midY = (cmd.y1 + cmd.y2) * 0.5;
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isHighlighted ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      if (cmd.jump_class) onJumpClass(cmd.jump_class);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    <polygon
                      points={poly}
                      fill={cmd.is_thick_ribbon ? surface : 'transparent'}
                      fillOpacity={cmd.is_thick_ribbon ? 0.92 : 0}
                      stroke="none"
                    />
                    <line
                      x1={cmd.x1 + px * w}
                      y1={cmd.y1 + py * w}
                      x2={cmd.x2 + px * w}
                      y2={cmd.y2 + py * w}
                      stroke="currentColor"
                      strokeWidth={cmd.is_thick_ribbon ? 1.8 : 1.0}
                    />
                    <line
                      x1={cmd.x1 - px * w}
                      y1={cmd.y1 - py * w}
                      x2={cmd.x2 - px * w}
                      y2={cmd.y2 - py * w}
                      stroke="currentColor"
                      strokeWidth={cmd.is_thick_ribbon ? 1.8 : 1.0}
                    />
                    {renderLineTokens(cmd.id, cmd.x1, cmd.y1, cmd.x2, cmd.y2, cmd.tokens, c)}
                    {(decipherMode || isHighlighted) && cmd.plain_text && (
                      <g transform={`translate(${midX.toFixed(1)}, ${midY.toFixed(1)})`} pointerEvents="none">
                        <rect
                          x={-Math.min(cmd.plain_text.length * 3.8 + 12, 130)}
                          y={-10}
                          width={Math.min(cmd.plain_text.length * 7.6 + 24, 260)}
                          height={19}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.85}
                        />
                        <text
                          x={0}
                          y={3.5}
                          textAnchor="middle"
                          fontSize={10}
                          fill={discInk}
                          fontFamily="ui-monospace, SFMono-Regular, monospace"
                        >
                          {cmd.plain_text}
                          {cmd.jump_class ? ' ↗' : ''}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'dot_node':
                return (
                  <circle
                    key={cmd.id}
                    cx={cmd.cx}
                    cy={cmd.cy}
                    r={cmd.r}
                    fill={cmd.filled ? ink : surface}
                    stroke={ink}
                    strokeWidth={cmd.filled ? 0.8 : 1.5}
                    pointerEvents="none"
                  />
                );
              case 'arc_sector': {
                const c = zoneColor(cmd.zone_id, ink);
                const isSel = selectedZoneId === cmd.zone_id;
                const isAct = activeZoneId === cmd.zone_id;
                const isHov = hoveredZone === cmd.zone_id;
                const isErr = errorZoneIds.has(cmd.zone_id);
                const sectorD = describeSectorPath(
                  cmd.cx,
                  cmd.cy,
                  cmd.r_inner,
                  cmd.r_outer,
                  cmd.start_angle,
                  cmd.end_angle,
                );
                const midR = (cmd.r_inner + cmd.r_outer) * 0.5;
                const midA = (cmd.start_angle + cmd.end_angle) * 0.5;
                const fillTint = isErr
                  ? 'rgba(230, 57, 86, 0.16)'
                  : isAct
                    ? 'rgba(122, 234, 255, 0.18)'
                    : isSel
                      ? 'rgba(255, 228, 148, 0.14)'
                      : isHov
                        ? 'rgba(122, 234, 255, 0.08)'
                        : 'transparent';
                const divX1 = cmd.cx + cmd.r_inner * Math.cos(cmd.start_angle);
                const divY1 = cmd.cy + cmd.r_inner * Math.sin(cmd.start_angle);
                const divX2 = cmd.cx + cmd.r_outer * Math.cos(cmd.start_angle);
                const divY2 = cmd.cy + cmd.r_outer * Math.sin(cmd.start_angle);
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel || isAct ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    {sectorD ? (
                      <path
                        d={sectorD}
                        fill={fillTint}
                        stroke={isSel || isAct || isHov ? c : 'none'}
                        strokeWidth={isSel || isAct ? 1.5 : 0.9}
                      />
                    ) : (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={midR}
                        fill="none"
                        stroke={fillTint === 'transparent' ? 'transparent' : fillTint}
                        strokeWidth={cmd.r_outer - cmd.r_inner}
                      />
                    )}
                    {sectorD && (
                      <line
                        x1={divX1}
                        y1={divY1}
                        x2={divX2}
                        y2={divY2}
                        stroke={c}
                        strokeWidth={isSel || isAct ? 1.5 : 0.95}
                        opacity={0.8}
                      />
                    )}
                    {renderArcTokens(
                      cmd.id,
                      cmd.cx,
                      cmd.cy,
                      midR,
                      cmd.start_angle + 0.06,
                      cmd.end_angle - 0.06,
                      cmd.tokens,
                      c,
                      11.5,
                    )}
                    {(decipherMode || isSel || isHov) && cmd.plain_text && (
                      <g
                        transform={`translate(${(cmd.cx + (midR + 18) * Math.cos(midA)).toFixed(1)}, ${(cmd.cy + (midR + 18) * Math.sin(midA)).toFixed(1)})`}
                        pointerEvents="none"
                      >
                        <rect
                          x={-Math.min(cmd.plain_text.length * 3.6 + 10, 125)}
                          y={-10}
                          width={Math.min(cmd.plain_text.length * 7.2 + 20, 250)}
                          height={18}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.8}
                        />
                        <text
                          x={0}
                          y={3}
                          textAnchor="middle"
                          fontSize={9.5}
                          fill={discInk}
                          fontFamily="ui-monospace, SFMono-Regular, monospace"
                        >
                          {cmd.plain_text.length > 34 ? `${cmd.plain_text.slice(0, 33)}…` : cmd.plain_text}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'moon_struct': {
                const c = zoneColor(cmd.zone_id, discInk);
                const isSel = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r} fill={discFill} stroke="currentColor" strokeWidth={2.0} />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 5} fill="none" stroke="currentColor" strokeWidth={0.9} />
                    {/* Crescent Moon emblem inside the Moon Struct medallion ("副円の月") */}
                    <path
                      d={`M ${cmd.cx + cmd.r * 0.28} ${cmd.cy - cmd.r * 0.62} A ${cmd.r * 0.65} ${cmd.r * 0.65} 0 1 1 ${cmd.cx + cmd.r * 0.28} ${cmd.cy + cmd.r * 0.62} A ${cmd.r * 0.50} ${cmd.r * 0.50} 0 1 0 ${cmd.cx + cmd.r * 0.28} ${cmd.cy - cmd.r * 0.62} Z`}
                      fill="currentColor"
                      fillOpacity={0.22}
                      stroke="currentColor"
                      strokeWidth={0.9}
                    />
                    <text
                      x={cmd.cx - 4}
                      y={cmd.cy + 3}
                      textAnchor="middle"
                      fontSize={10}
                      fontWeight={700}
                      fill="currentColor"
                      fontFamily="ui-monospace, SFMono-Regular, monospace"
                    >
                      {cmd.name}
                    </text>
                    {renderArcTokens(
                      `${cmd.id}:title`,
                      cmd.cx,
                      cmd.cy,
                      cmd.r - 12,
                      -Math.PI * 0.8,
                      Math.PI * 0.3,
                      cmd.title_tokens,
                      c,
                      8.5,
                    )}
                    {(decipherMode || isSel) && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy + cmd.r + 14})`} pointerEvents="none">
                        <rect
                          x={-Math.min(cmd.plain_summary.length * 3.5 + 10, 140)}
                          y={-10}
                          width={Math.min(cmd.plain_summary.length * 7.0 + 20, 280)}
                          height={18}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.8}
                        />
                        <text x={0} y={3} textAnchor="middle" fontSize={9.5} fill={discInk} fontFamily="ui-monospace, SFMono-Regular, monospace">
                          {cmd.plain_summary.length > 36 ? `${cmd.plain_summary.slice(0, 35)}…` : cmd.plain_summary}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'constructor_circle': {
                const c = zoneColor(cmd.zone_id, ink);
                const isSel =
                  selectedZoneId === cmd.zone_id ||
                  (selectedZoneId?.startsWith(`${cmd.zone_id}:`) ?? false);
                const isAct =
                  activeZoneId === cmd.zone_id ||
                  (activeZoneId?.startsWith(`${cmd.zone_id}:`) ?? false);
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel || isAct ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    {/* Semi-transparent backing so overlapping Hexagram & Sub-ring remain atmospherically visible */}
                    <circle
                      cx={cmd.cx}
                      cy={cmd.cy}
                      r={cmd.r}
                      fill={surface}
                      fillOpacity={0.78}
                      stroke="currentColor"
                      strokeWidth={isSel || isAct ? 2.8 : 2.1}
                    />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 6} fill="none" stroke="currentColor" strokeWidth={1.0} />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 24} fill="none" stroke="currentColor" strokeWidth={0.9} strokeDasharray="4 3" />
                    <circle cx={cmd.cx} cy={cmd.cy} r={24} fill={discFill} stroke="currentColor" strokeWidth={1.2} />
                    <text
                      x={cmd.cx}
                      y={cmd.cy + 3.5}
                      textAnchor="middle"
                      fontSize={9}
                      fontWeight={700}
                      fill={discInk}
                      fontFamily="ui-monospace, SFMono-Regular, monospace"
                    >
                      INIT
                    </text>
                    {/* Constructor signature around outer rim of small circle */}
                    {renderArcTokens(
                      `${cmd.id}:hdr`,
                      cmd.cx,
                      cmd.cy,
                      cmd.r - 15,
                      -Math.PI * 0.85,
                      Math.PI * 0.85,
                      cmd.header_tokens,
                      c,
                      9.5,
                    )}
                    {/* Initialization statements inscribed along inner concentric rings */}
                    {cmd.line_arcs.slice(0, 4).map(([lid, toks], idx) => {
                      const lr = cmd.r - 36 - idx * 18;
                      if (lr < 32) return null;
                      return (
                        <g key={lid}>
                          <circle cx={cmd.cx} cy={cmd.cy} r={lr} fill="none" stroke="currentColor" strokeWidth={0.5} opacity={0.38} />
                          {renderArcTokens(lid, cmd.cx, cmd.cy, lr, -Math.PI * 0.7, Math.PI * 0.7, toks, c, 8.2)}
                        </g>
                      );
                    })}
                    {(decipherMode || isSel || hoveredZone === cmd.zone_id) && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy + cmd.r + 15})`} pointerEvents="none">
                        <rect
                          x={-Math.min(cmd.plain_sig.length * 3.8 + 12, 145)}
                          y={-10}
                          width={Math.min(cmd.plain_sig.length * 7.6 + 24, 290)}
                          height={19}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.85}
                        />
                        <text x={0} y={3.5} textAnchor="middle" fontSize={10} fill={discInk} fontFamily="ui-monospace, SFMono-Regular, monospace">
                          {cmd.plain_sig}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'rim_medallion': {
                const c = zoneColor(cmd.zone_id, discInk);
                const isSel = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    <circle
                      cx={cmd.cx}
                      cy={cmd.cy}
                      r={cmd.r}
                      fill={discFill}
                      stroke="currentColor"
                      strokeWidth={1.6}
                      strokeDasharray={cmd.is_public ? undefined : '4 3'}
                    />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 4} fill="none" stroke="currentColor" strokeWidth={0.75} />
                    <g transform={`translate(${cmd.cx}, ${cmd.cy})`}>
                      {cmd.tokens.slice(0, 3).map((tok, i, arr) => {
                        const step = 8.5;
                        const ox = (i - (arr.length - 1) / 2) * step;
                        return (
                          <g key={i} transform={`translate(${ox}, 0)`}>
                            <GlyphIcon entry={glyphPack.glyphs[tok.key]} fallbackText={tok.plain} size={9.5} uppercase={tok.uppercase} />
                          </g>
                        );
                      })}
                    </g>
                    {(decipherMode || isSel) && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy + cmd.r + 13})`} pointerEvents="none">
                        <rect
                          x={-Math.min(cmd.plain_label.length * 3.6 + 10, 120)}
                          y={-9}
                          width={Math.min(cmd.plain_label.length * 7.2 + 20, 240)}
                          height={17}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.8}
                        />
                        <text x={0} y={3} textAnchor="middle" fontSize={9.5} fill={discInk} fontFamily="ui-monospace, SFMono-Regular, monospace">
                          {cmd.plain_label}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'core_emblem':
                return renderCoreEmblem(cmd);
              case 'arc_runes': {
                const c = zoneColor(cmd.zone_id, discInk);
                const isSel = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                return (
                  <g
                    key={cmd.id}
                    style={{ cursor: 'pointer' }}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      onSelectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => setHoveredZone(cmd.zone_id)}
                    onPointerLeave={() => setHoveredZone((x) => (x === cmd.zone_id ? null : x))}
                  >
                    {renderArcTokens(cmd.id, cmd.cx, cmd.cy, cmd.r, cmd.start_angle, cmd.end_angle, cmd.tokens, c, 9.5)}
                    {(decipherMode || isSel) && cmd.plain_text.startsWith('invariant:') && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy + cmd.r + 12})`} pointerEvents="none">
                        <rect
                          x={-Math.min(cmd.plain_text.length * 3.5 + 10, 120)}
                          y={-9}
                          width={Math.min(cmd.plain_text.length * 7.0 + 20, 240)}
                          height={17}
                          rx={4}
                          fill={discFill}
                          stroke={c}
                          strokeWidth={0.8}
                        />
                        <text x={0} y={3} textAnchor="middle" fontSize={9.5} fill={discInk} fontFamily="ui-monospace, SFMono-Regular, monospace">
                          {cmd.plain_text}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              default:
                return null;
            }
          })}
        </g>
      </svg>

      <div className="canvas-hud">
        <button type="button" onClick={() => setView({ x: 0, y: 0, scale: 1 })}>
          ⌖ リセット ({Math.round(view.scale * 100)}%)
        </button>
        <span className="hud-hint">
          主円: クラス＆不変条件 / 副円: 変数＆月構造体 / 六芒星: import・継承(Wクリックでジャンプ) / 小円: コンストラクタ / 最外円: メソッド
        </span>
      </div>
    </div>
  );
};
