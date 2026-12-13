import React, { useMemo, useRef, useState } from 'react';
import type { GlyphEntry, GlyphPack } from '../core/glyphPack';
import type { DrawCmd, GlyphToken, MedallionKind, Scene } from '../core/types';

interface SvgMagicRendererProps {
  scene: Scene;
  glyphPack: GlyphPack;
  decipherMode: boolean;
  selectedPlaceId: string | null;
  activePlaceId: string | null;
  activeLinkIds: Set<string>;
  errorPlaceIds: Set<string>;
  svgRef?: React.RefObject<SVGSVGElement | null>;
  onSelectPlace: (placeId: string, clientX: number, clientY: number) => void;
  onDragOffset: (placeId: string, ddx: number, ddy: number) => void;
}

/** Renders a single GlyphEntry centered at (0, 0) with given box size. */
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
        <circle cx={0} cy={-half - 2.2} r={1.1} fill="currentColor" opacity={0.9} />
      )}
    </g>
  );
};

function renderHatchedTicks(cx: number, cy: number, r: number, count: number) {
  const ticks: string[] = [];
  for (let i = 0; i < count; i++) {
    const a = (i / count) * Math.PI * 2;
    const len = i % 5 === 0 ? 7.5 : 3.8;
    const x1 = cx + (r - len * 0.5) * Math.cos(a);
    const y1 = cy + (r - len * 0.5) * Math.sin(a);
    const x2 = cx + (r + len * 0.5) * Math.cos(a);
    const y2 = cy + (r + len * 0.5) * Math.sin(a);
    ticks.push(`M${x1.toFixed(1)} ${y1.toFixed(1)}L${x2.toFixed(1)} ${y2.toFixed(1)}`);
  }
  return ticks.join(' ');
}

function renderMedallionDetails(kind: MedallionKind, cx: number, cy: number, r: number) {
  switch (kind) {
    case 'main_function':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05060a" stroke="currentColor" strokeWidth={1.6} />
          <circle cx={cx} cy={cy} r={r * 0.84} fill="none" stroke="currentColor" strokeWidth={0.9} />
          <circle cx={cx} cy={cy} r={r * 0.64} fill="none" stroke="currentColor" strokeWidth={0.8} strokeDasharray="3 2" />
          {[0, 120, 240].map((deg) => (
            <path
              key={deg}
              d={`M ${cx} ${cy} Q ${cx + r * 0.35} ${cy - r * 0.25} ${cx} ${cy - r * 0.52}`}
              fill="none"
              stroke="currentColor"
              strokeWidth={1.1}
              transform={`rotate(${deg} ${cx} ${cy})`}
            />
          ))}
          <circle cx={cx} cy={cy} r={r * 0.16} fill="currentColor" fillOpacity={0.18} stroke="currentColor" strokeWidth={1} />
        </g>
      );
    case 'class_circle':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05060a" fillOpacity={0.95} stroke="currentColor" strokeWidth={1.8} />
          <circle cx={cx} cy={cy} r={r - 6} fill="none" stroke="currentColor" strokeWidth={1.0} />
          <circle cx={cx} cy={cy} r={r - 28} fill="none" stroke="currentColor" strokeWidth={0.85} opacity={0.75} />
          <circle cx={cx} cy={cy} r={r * 0.22} fill="#070910" stroke="currentColor" strokeWidth={1.1} />
          <line x1={cx - r + 8} y1={cy} x2={cx + r - 8} y2={cy} stroke="currentColor" strokeWidth={0.5} opacity={0.3} />
          <line x1={cx} y1={cy - r + 8} x2={cx} y2={cy + r - 8} stroke="currentColor" strokeWidth={0.5} opacity={0.3} />
        </g>
      );
    case 'satellite_function':
    case 'method_circle':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05060a" fillOpacity={0.94} stroke="currentColor" strokeWidth={1.45} />
          <circle cx={cx} cy={cy} r={r - 5} fill="none" stroke="currentColor" strokeWidth={0.85} />
          <circle cx={cx} cy={cy} r={r * 0.24} fill="none" stroke="currentColor" strokeWidth={0.8} opacity={0.75} />
        </g>
      );
    case 'control_for':
    case 'control_while':
      // Signature on-circumference Loop Gate circle embedded right onto a concentric orbit!
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05070c" stroke="currentColor" strokeWidth={1.6} />
          <circle cx={cx} cy={cy} r={r - 4.5} fill="none" stroke="currentColor" strokeWidth={0.85} />
          <circle cx={cx} cy={cy} r={r - 16} fill="none" stroke="currentColor" strokeWidth={0.75} strokeDasharray="4 2.5" opacity={0.85} />
          <circle cx={cx} cy={cy} r={r * 0.34} fill="#070b14" stroke="currentColor" strokeWidth={0.95} />
        </g>
      );
    case 'control_if':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05060a" stroke="currentColor" strokeWidth={1.3} />
          <path
            d={`M ${cx} ${cy - r + 2} L ${cx + r - 2} ${cy} L ${cx} ${cy + r - 2} L ${cx - r + 2} ${cy} Z`}
            fill="none"
            stroke="currentColor"
            strokeWidth={0.85}
          />
        </g>
      );
    case 'variable_core':
    case 'field_core':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#07090f" stroke="currentColor" strokeWidth={1.35} />
          <circle cx={cx} cy={cy} r={r - 3.5} fill="none" stroke="currentColor" strokeWidth={0.75} />
          <line x1={cx} y1={cy - r} x2={cx} y2={cy - r + 4} stroke="currentColor" strokeWidth={1.1} />
          <line x1={cx} y1={cy + r - 4} x2={cx} y2={cy + r} stroke="currentColor" strokeWidth={1.1} />
        </g>
      );
    case 'empty_slot':
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#05070c" stroke="currentColor" strokeWidth={1.1} strokeDasharray="3 2" />
        </g>
      );
    case 'statement_node':
    default:
      return (
        <g>
          <circle cx={cx} cy={cy} r={r} fill="#06080e" stroke="currentColor" strokeWidth={1.25} />
          <circle cx={cx} cy={cy} r={r - 3} fill="none" stroke="currentColor" strokeWidth={0.65} opacity={0.8} />
        </g>
      );
  }
}

export const SvgMagicRenderer: React.FC<SvgMagicRendererProps> = ({
  scene,
  glyphPack,
  decipherMode,
  selectedPlaceId,
  activePlaceId,
  activeLinkIds,
  errorPlaceIds,
  svgRef,
  onSelectPlace,
  onDragOffset,
}) => {
  const [view, setView] = useState({ x: 0, y: 0, scale: 1 });
  const [hoveredPlaceId, setHoveredPlaceId] = useState<string | null>(null);
  const dragRef = useRef<{
    mode: 'pan' | 'node';
    placeId?: string;
    startX: number;
    startY: number;
    origViewX: number;
    origViewY: number;
    moved: boolean;
  } | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);

  const hitboxMap = useMemo(() => {
    const m = new Map<string, (typeof scene.hitboxes)[number]>();
    for (const h of scene.hitboxes) m.set(h.place_id, h);
    return m;
  }, [scene.hitboxes]);

  const toSceneDelta = (dxPx: number, dyPx: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect) return { dx: dxPx, dy: dyPx };
    const fitScale = Math.min(rect.width / scene.width, rect.height / scene.height) * view.scale;
    return { dx: dxPx / fitScale, dy: dyPx / fitScale };
  };

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.1 : 0.91;
    setView((v) => ({
      ...v,
      scale: Math.max(0.42, Math.min(3.8, v.scale * factor)),
    }));
  };

  const handlePointerDownBg = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    dragRef.current = {
      mode: 'pan',
      startX: e.clientX,
      startY: e.clientY,
      origViewX: view.x,
      origViewY: view.y,
      moved: false,
    };
  };

  const handlePointerDownNode = (e: React.PointerEvent, placeId: string, draggable: boolean) => {
    e.stopPropagation();
    if (e.button !== 0) return;
    dragRef.current = {
      mode: draggable ? 'node' : 'pan',
      placeId,
      startX: e.clientX,
      startY: e.clientY,
      origViewX: view.x,
      origViewY: view.y,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d) return;
    const dxPx = e.clientX - d.startX;
    const dyPx = e.clientY - d.startY;
    if (Math.hypot(dxPx, dyPx) > 4) {
      d.moved = true;
    }
    if (d.mode === 'pan') {
      const { dx, dy } = toSceneDelta(dxPx, dyPx);
      setView((v) => ({ ...v, x: d.origViewX + dx, y: d.origViewY + dy }));
    } else if (d.mode === 'node' && d.placeId && d.moved) {
      const { dx, dy } = toSceneDelta(dxPx, dyPx);
      d.startX = e.clientX;
      d.startY = e.clientY;
      onDragOffset(d.placeId, dx, dy);
    }
  };

  const handlePointerUp = (e: React.PointerEvent) => {
    const d = dragRef.current;
    dragRef.current = null;
    if (d && d.placeId && !d.moved) {
      onSelectPlace(d.placeId, e.clientX, e.clientY);
    }
  };

  const renderArcTokens = (cmd: Extract<DrawCmd, { cmd: 'arc_band' }>, color: string, isHighlighted: boolean) => {
    const tokens = cmd.tokens;
    if (!tokens.length) return null;

    const totalArc = cmd.end_angle - cmd.start_angle;
    const arcLen = Math.abs(totalArc) * cmd.r;
    const baseSize = Math.max(7.2, Math.min(13.0, arcLen / Math.max(tokens.length * 1.18, 9)));

    const weights = tokens.map((t) => {
      if (t.kind === 'space') return 0.55;
      if (t.kind === 'operator' || t.kind === 'keyword') return 1.85;
      return 1.0;
    });
    const totalW = weights.reduce((a, b) => a + b, 0);
    const maxSpan = Math.min(Math.abs(totalArc), (totalW * baseSize * 1.18) / cmd.r);
    const startA = cmd.start_angle + (totalArc - Math.sign(totalArc || 1) * maxSpan) * 0.5;
    const dir = totalArc >= 0 ? 1 : -1;

    let acc = 0;
    const showPlain = decipherMode || hoveredPlaceId === cmd.owner_id || selectedPlaceId === cmd.owner_id;

    const isProgramMeta = cmd.owner_id === 'program' || cmd.owner_id.startsWith('program:');
    return (
      <g
        key={cmd.id}
        style={{ color, cursor: !isProgramMeta ? 'pointer' : 'default' }}
        filter={isHighlighted ? 'url(#mana-glow)' : undefined}
        onPointerDown={(e) => {
          if (!isProgramMeta) {
            handlePointerDownNode(e, cmd.owner_id, false);
          }
        }}
        onPointerEnter={() => {
          if (cmd.owner_id !== 'program') setHoveredPlaceId(cmd.owner_id);
        }}
        onPointerLeave={() => setHoveredPlaceId((cur) => (cur === cmd.owner_id ? null : cur))}
      >
        {tokens.map((tok: GlyphToken, idx: number) => {
          const w = weights[idx];
          const centerW = acc + w * 0.5;
          acc += w;
          if (tok.kind === 'space') return null;

          const angle = startA + dir * (centerW / totalW) * maxSpan;
          const x = cmd.cx + cmd.r * Math.cos(angle);
          const y = cmd.cy + cmd.r * Math.sin(angle);
          const deg = (angle * 180) / Math.PI + 90;

          const entry = glyphPack.glyphs[tok.key];
          const scale = entry?.scale ?? (tok.kind === 'operator' ? 1.65 : 1.0);
          const glyphSize = baseSize * scale;

          return (
            <g
              key={`${cmd.id}:${idx}`}
              transform={`translate(${x.toFixed(1)}, ${y.toFixed(1)}) rotate(${deg.toFixed(1)})`}
            >
              {tok.kind === 'operator' || tok.kind === 'keyword' ? (
                <g>
                  <circle
                    cx={0}
                    cy={0}
                    r={glyphSize * 0.62}
                    fill="#05060a"
                    stroke="currentColor"
                    strokeWidth={0.8}
                    opacity={0.94}
                  />
                  <GlyphIcon entry={entry} fallbackText={tok.plain} size={glyphSize} strokeWidth={1.7} />
                </g>
              ) : (
                <GlyphIcon
                  entry={entry}
                  fallbackText={tok.plain}
                  size={glyphSize}
                  uppercase={tok.uppercase}
                  strokeWidth={1.45}
                />
              )}
            </g>
          );
        })}

        {showPlain && cmd.plain_text && cmd.owner_id !== 'program' && (
          <g pointerEvents="none">
            {(() => {
              const midA = (cmd.start_angle + cmd.end_angle) * 0.5;
              const lx = cmd.cx + (cmd.r + 18) * Math.cos(midA);
              const ly = cmd.cy + (cmd.r + 18) * Math.sin(midA);
              const text = cmd.plain_text.length > 36 ? `${cmd.plain_text.slice(0, 35)}…` : cmd.plain_text;
              const bw = Math.min(text.length * 7.2 + 16, 260);
              return (
                <g transform={`translate(${lx.toFixed(1)}, ${ly.toFixed(1)})`}>
                  <rect
                    x={-bw / 2}
                    y={-10}
                    width={bw}
                    height={18}
                    rx={4}
                    fill="#080c16"
                    fillOpacity={0.94}
                    stroke={color}
                    strokeWidth={0.8}
                  />
                  <text
                    x={0}
                    y={3}
                    textAnchor="middle"
                    fontSize={10}
                    fill={color}
                    fontFamily="ui-monospace, SFMono-Regular, monospace"
                  >
                    {text}
                  </text>
                </g>
              );
            })()}
          </g>
        )}
      </g>
    );
  };

  const renderRadialBridge = (cmd: Extract<DrawCmd, { cmd: 'radial_bridge' }>) => {
    const cosA = Math.cos(cmd.angle);
    const sinA = Math.sin(cmd.angle);
    const px = -sinA;
    const py = cosA;
    const xOut = cmd.cx + cmd.r_outer * cosA;
    const yOut = cmd.cy + cmd.r_outer * sinA;
    const xIn = cmd.cx + cmd.r_inner * cosA;
    const yIn = cmd.cy + cmd.r_inner * sinA;
    const isActive = cmd.owner_id === activePlaceId || cmd.owner_id === selectedPlaceId;
    const color = cmd.owner_id === activePlaceId ? '#7deaff' : isActive ? '#ffe89a' : '#dce6ff';

    if (cmd.style === 'loop_return') {
      // Sweeping dashed return arc connecting innermost loop row back out to the loop gate circle
      const ctrlA = cmd.angle - 0.16;
      const midR = (cmd.r_outer + cmd.r_inner) * 0.52;
      const cxCtrl = cmd.cx + midR * Math.cos(ctrlA);
      const cyCtrl = cmd.cy + midR * Math.sin(ctrlA);
      // Arrowhead pointing outward toward the loop gate
      const tipX = xOut;
      const tipY = yOut;
      const backX = tipX - cosA * 9;
      const backY = tipY - sinA * 9;
      return (
        <g key={cmd.id} style={{ color }} opacity={isActive ? 1 : 0.78} filter={isActive ? 'url(#mana-glow)' : undefined}>
          <path
            d={`M ${xIn.toFixed(1)} ${yIn.toFixed(1)} Q ${cxCtrl.toFixed(1)} ${cyCtrl.toFixed(1)} ${xOut.toFixed(1)} ${yOut.toFixed(1)}`}
            fill="none"
            stroke="currentColor"
            strokeWidth={isActive ? 1.6 : 1.1}
            strokeDasharray="5 3"
          />
          <path
            d={`M ${(backX + px * 4.5).toFixed(1)} ${(backY + py * 4.5).toFixed(1)} L ${tipX.toFixed(1)} ${tipY.toFixed(1)} L ${(backX - px * 4.5).toFixed(1)} ${(backY - py * 4.5).toFixed(1)}`}
            fill="none"
            stroke="currentColor"
            strokeWidth={1.3}
          />
        </g>
      );
    }

    if (cmd.style === 'false_jump') {
      // Hatched radial Jump Strut connecting `if` -> `else if` -> `else` downward across concentric layers
      const gap = 3.5;
      const steps = Math.max(3, Math.floor(Math.abs(cmd.r_outer - cmd.r_inner) / 8));
      const hatches: string[] = [];
      for (let i = 1; i < steps; i++) {
        const t = i / steps;
        const rx = xOut + (xIn - xOut) * t;
        const ry = yOut + (yIn - yOut) * t;
        hatches.push(
          `M ${(rx + px * gap).toFixed(1)} ${(ry + py * gap).toFixed(1)} L ${(rx - px * gap).toFixed(1)} ${(ry - py * gap).toFixed(1)}`,
        );
      }
      // Inward jump arrowhead at r_inner
      const backX = xIn + cosA * 8;
      const backY = yIn + sinA * 8;
      return (
        <g key={cmd.id} style={{ color }} opacity={isActive ? 1 : 0.85} filter={isActive ? 'url(#mana-glow)' : undefined}>
          <line x1={xOut + px * gap} y1={yOut + py * gap} x2={xIn + px * gap} y2={yIn + py * gap} stroke="currentColor" strokeWidth={1.0} />
          <line x1={xOut - px * gap} y1={yOut - py * gap} x2={xIn - px * gap} y2={yIn - py * gap} stroke="currentColor" strokeWidth={1.0} />
          <path d={hatches.join(' ')} stroke="currentColor" strokeWidth={0.75} />
          <path
            d={`M ${(backX + px * 5.5).toFixed(1)} ${(backY + py * 5.5).toFixed(1)} L ${xIn.toFixed(1)} ${yIn.toFixed(1)} L ${(backX - px * 5.5).toFixed(1)} ${(backY - py * 5.5).toFixed(1)}`}
            fill="none"
            stroke="currentColor"
            strokeWidth={1.3}
          />
        </g>
      );
    }

    // TrueNest: crisp double solid bridge stepping inward into a multi-line body
    const gap = 2.4;
    return (
      <g key={cmd.id} style={{ color }} opacity={isActive ? 1 : 0.82}>
        <line x1={xOut + px * gap} y1={yOut + py * gap} x2={xIn + px * gap} y2={yIn + py * gap} stroke="currentColor" strokeWidth={1.15} />
        <line x1={xOut - px * gap} y1={yOut - py * gap} x2={xIn - px * gap} y2={yIn - py * gap} stroke="currentColor" strokeWidth={1.15} />
      </g>
    );
  };

  const renderLink = (cmd: Extract<DrawCmd, { cmd: 'line_link' }>) => {
    const dx = cmd.x2 - cmd.x1;
    const dy = cmd.y2 - cmd.y1;
    const dist = Math.hypot(dx, dy);
    if (dist < 1) return null;
    const ux = dx / dist;
    const uy = dy / dist;
    const px = -uy;
    const py = ux;

    const isActive = activeLinkIds.has(cmd.id);
    const strokeColor = isActive
      ? '#7deaff'
      : cmd.kind === 'Call' || cmd.kind === 'MethodCall'
        ? '#ffffff'
        : cmd.kind === 'TypeRef'
          ? '#d6e3ff'
          : '#c8d4f0';

    if (cmd.style === 'tangent_v') {
      const spreadA = Math.min(cmd.r_from * 0.72, 22);
      const spreadB = Math.min(cmd.r_to * 0.35, 9);
      return (
        <g key={cmd.id} filter={isActive ? 'url(#mana-glow)' : undefined} opacity={isActive ? 1 : 0.72}>
          <line
            x1={cmd.x1 + px * spreadA}
            y1={cmd.y1 + py * spreadA}
            x2={cmd.x2 + px * spreadB}
            y2={cmd.y2 + py * spreadB}
            stroke={strokeColor}
            strokeWidth={isActive ? 1.8 : 1.0}
          />
          <line
            x1={cmd.x1 - px * spreadA}
            y1={cmd.y1 - py * spreadA}
            x2={cmd.x2 - px * spreadB}
            y2={cmd.y2 - py * spreadB}
            stroke={strokeColor}
            strokeWidth={isActive ? 1.8 : 1.0}
          />
          <line
            x1={cmd.x1}
            y1={cmd.y1}
            x2={cmd.x2}
            y2={cmd.y2}
            stroke={strokeColor}
            strokeWidth={isActive ? 1.4 : 0.45}
            strokeDasharray={isActive ? '8 6' : '2 6'}
            className={isActive ? 'mana-flow-line' : undefined}
          />
        </g>
      );
    }

    if (cmd.style === 'hatched_strut') {
      const gap = 3.2;
      const steps = Math.max(4, Math.floor(dist / 12));
      const hatches: string[] = [];
      for (let i = 1; i < steps; i++) {
        const t = i / steps;
        const mx = cmd.x1 + dx * t;
        const my = cmd.y1 + dy * t;
        hatches.push(
          `M${(mx + px * gap).toFixed(1)} ${(my + py * gap).toFixed(1)}L${(mx - px * gap).toFixed(1)} ${(my - py * gap).toFixed(1)}`,
        );
      }
      return (
        <g key={cmd.id} filter={isActive ? 'url(#mana-glow)' : undefined} opacity={isActive ? 1 : 0.65}>
          <line x1={cmd.x1 + px * gap} y1={cmd.y1 + py * gap} x2={cmd.x2 + px * gap} y2={cmd.y2 + py * gap} stroke={strokeColor} strokeWidth={0.9} />
          <line x1={cmd.x1 - px * gap} y1={cmd.y1 - py * gap} x2={cmd.x2 - px * gap} y2={cmd.y2 - py * gap} stroke={strokeColor} strokeWidth={0.9} />
          <path d={hatches.join(' ')} stroke={strokeColor} strokeWidth={0.65} opacity={0.75} />
        </g>
      );
    }

    const gap = 2.0;
    return (
      <g key={cmd.id} filter={isActive ? 'url(#mana-glow)' : undefined} opacity={isActive ? 1 : 0.52}>
        <line x1={cmd.x1 + px * gap} y1={cmd.y1 + py * gap} x2={cmd.x2 + px * gap} y2={cmd.y2 + py * gap} stroke={strokeColor} strokeWidth={isActive ? 1.5 : 0.75} />
        <line x1={cmd.x1 - px * gap} y1={cmd.y1 - py * gap} x2={cmd.x2 - px * gap} y2={cmd.y2 - py * gap} stroke={strokeColor} strokeWidth={isActive ? 1.5 : 0.75} />
      </g>
    );
  };

  return (
    <div
      ref={containerRef}
      className="canvas-viewport"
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
          <radialGradient id="astral-bg" cx="50%" cy="50%" r="58%">
            <stop offset="0%" stopColor="#0a0e18" />
            <stop offset="65%" stopColor="#05060a" />
            <stop offset="100%" stopColor="#020305" />
          </radialGradient>
          <filter id="mana-glow" x="-40%" y="-40%" width="180%" height="180%">
            <feGaussianBlur stdDeviation="4.5" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
          <filter id="error-glow" x="-40%" y="-40%" width="180%" height="180%">
            <feGaussianBlur stdDeviation="4" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        <rect x={0} y={0} width={scene.width} height={scene.height} fill="url(#astral-bg)" />

        <g transform={`translate(${scene.center_x + view.x}, ${scene.center_y + view.y}) scale(${view.scale}) translate(${-scene.center_x}, ${-scene.center_y})`}>
          {scene.commands.map((cmd) => {
            switch (cmd.cmd) {
              case 'ring': {
                const isSelected = cmd.clickable && cmd.owner_id === selectedPlaceId;
                const isActive = cmd.owner_id === activePlaceId;
                const isError = cmd.clickable && errorPlaceIds.has(cmd.owner_id);
                const isHovered = cmd.clickable && hoveredPlaceId === cmd.owner_id;
                const color = isError
                  ? '#ff6b7c'
                  : isActive
                    ? '#7deaff'
                    : isSelected
                      ? '#ffe89a'
                      : isHovered
                        ? '#b9efff'
                        : '#eef3ff';
                const dash =
                  cmd.style === 'dashed'
                    ? '5 4'
                    : cmd.style === 'empty_row'
                      ? '7 6'
                      : undefined;
                return (
                  <g
                    key={cmd.id}
                    opacity={isActive || isSelected || isHovered ? 1 : cmd.opacity || 0.85}
                    style={{ color, cursor: cmd.clickable ? 'pointer' : 'default' }}
                    filter={isError ? 'url(#error-glow)' : isActive || isSelected ? 'url(#mana-glow)' : undefined}
                  >
                    {/* Wide transparent hit ring so clicking anywhere on the circumference selects this line */}
                    {cmd.clickable && (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={cmd.r}
                        fill="none"
                        stroke="transparent"
                        strokeWidth={18}
                        onPointerDown={(e) => handlePointerDownNode(e, cmd.owner_id, false)}
                        onPointerEnter={() => setHoveredPlaceId(cmd.owner_id)}
                        onPointerLeave={() => setHoveredPlaceId((cur) => (cur === cmd.owner_id ? null : cur))}
                      />
                    )}
                    <circle
                      cx={cmd.cx}
                      cy={cmd.cy}
                      r={cmd.r}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth={isSelected || isActive ? cmd.stroke_width + 0.9 : cmd.stroke_width}
                      strokeDasharray={dash}
                      pointerEvents="none"
                    />
                    {cmd.style === 'double' && (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={cmd.r - 5}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={cmd.stroke_width * 0.65}
                        pointerEvents="none"
                      />
                    )}
                    {cmd.style === 'hatched_scale' && (
                      <path
                        d={renderHatchedTicks(cmd.cx, cmd.cy, cmd.r, Math.max(48, Math.round(cmd.r * 0.35)))}
                        stroke="currentColor"
                        strokeWidth={0.75}
                        opacity={0.78}
                        pointerEvents="none"
                      />
                    )}
                    {/* Subtle line-number marker on clickable concentric code rows (at 12 o'clock) */}
                    {cmd.clickable && cmd.line_number != null && cmd.r > 80 && (
                      <g
                        transform={`translate(${cmd.cx}, ${cmd.cy - cmd.r})`}
                        pointerEvents="none"
                      >
                        <rect
                          x={-11}
                          y={-6.5}
                          width={22}
                          height={13}
                          rx={6}
                          fill="#05070c"
                          stroke="currentColor"
                          strokeWidth={isSelected ? 1.0 : 0.6}
                          opacity={isSelected || isHovered ? 0.98 : 0.72}
                        />
                        <text
                          x={0}
                          y={3}
                          textAnchor="middle"
                          fontSize={8}
                          fill="currentColor"
                          fontFamily="ui-monospace, SFMono-Regular, monospace"
                        >
                          L{cmd.line_number}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'line_link':
                return renderLink(cmd);
              case 'radial_bridge':
                return renderRadialBridge(cmd);
              case 'glyph': {
                const entry = glyphPack.glyphs[cmd.key];
                const isCrest = cmd.key.startsWith('ornament.crest');
                const isSelected = cmd.owner_id === selectedPlaceId;
                const isActive = cmd.owner_id === activePlaceId;
                const color = isActive ? '#7deaff' : isSelected ? '#ffe89a' : '#f3f6ff';
                return (
                  <g
                    key={cmd.id}
                    transform={`translate(${cmd.x}, ${cmd.y}) rotate(${cmd.angle})`}
                    style={{ color }}
                    opacity={0.92}
                    pointerEvents="none"
                  >
                    {isCrest ? (
                      <svg
                        x={-cmd.size / 2}
                        y={-40}
                        width={cmd.size}
                        height={80}
                        viewBox={entry?.viewBox || '0 0 400 80'}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={1.6}
                        strokeLinecap="round"
                        strokeLinejoin="round"
                      >
                        {entry?.svgInner ? (
                          <g dangerouslySetInnerHTML={{ __html: entry.svgInner }} />
                        ) : (
                          <path d={entry?.path || ''} />
                        )}
                      </svg>
                    ) : (
                      <GlyphIcon entry={entry} fallbackText={cmd.plain_label} size={cmd.size} />
                    )}
                  </g>
                );
              }
              case 'arc_band': {
                const isActive = cmd.owner_id === activePlaceId;
                const isSelected = cmd.owner_id === selectedPlaceId;
                const isError = errorPlaceIds.has(cmd.owner_id);
                const color = isError
                  ? '#ff6b7c'
                  : isActive
                    ? '#8beeff'
                    : isSelected
                      ? '#ffe89a'
                      : '#eef3ff';
                return renderArcTokens(cmd, color, isActive || isSelected);
              }
              case 'medallion': {
                const hb = hitboxMap.get(cmd.owner_id);
                const isSelected = cmd.owner_id === selectedPlaceId;
                const isActive = cmd.owner_id === activePlaceId;
                const isError = errorPlaceIds.has(cmd.owner_id);
                const isHovered = hoveredPlaceId === cmd.owner_id;
                const color = isError
                  ? '#ff6b7c'
                  : isActive
                    ? '#7deaff'
                    : isSelected
                      ? '#ffe89a'
                      : '#f4f7ff';
                const showTitle = decipherMode || isHovered || isSelected;
                return (
                  <g
                    key={cmd.id}
                    className="magic-medallion"
                    style={{ color, cursor: hb?.draggable ? 'grab' : 'pointer' }}
                    filter={isError ? 'url(#error-glow)' : isActive || isSelected ? 'url(#mana-glow)' : undefined}
                    onPointerDown={(e) => handlePointerDownNode(e, cmd.owner_id, hb?.draggable ?? false)}
                    onPointerEnter={() => setHoveredPlaceId(cmd.owner_id)}
                    onPointerLeave={() => setHoveredPlaceId((cur) => (cur === cmd.owner_id ? null : cur))}
                  >
                    {renderMedallionDetails(cmd.kind, cmd.cx, cmd.cy, cmd.r)}
                    {cmd.r <= 24 && cmd.kind !== 'control_for' && cmd.kind !== 'control_while' && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy})`}>
                        {cmd.title_tokens.slice(0, 3).map((tok, idx, arr) => {
                          const step = Math.min(8.5, (cmd.r * 1.15) / Math.max(arr.length, 1));
                          const ox = (idx - (arr.length - 1) / 2) * step;
                          return (
                            <g key={idx} transform={`translate(${ox}, 0)`}>
                              <GlyphIcon
                                entry={glyphPack.glyphs[tok.key]}
                                fallbackText={tok.plain}
                                size={step * 1.1}
                                uppercase={tok.uppercase}
                                strokeWidth={1.45}
                              />
                            </g>
                          );
                        })}
                      </g>
                    )}

                    {showTitle && (
                      <g pointerEvents="none" transform={`translate(${cmd.cx}, ${cmd.cy + cmd.r + 14})`}>
                        <rect
                          x={-Math.min(cmd.plain_code.length * 3.6 + 10, 130)}
                          y={-10}
                          width={Math.min(cmd.plain_code.length * 7.2 + 20, 260)}
                          height={18}
                          rx={4}
                          fill="#070b14"
                          fillOpacity={0.94}
                          stroke={color}
                          strokeWidth={0.75}
                        />
                        <text
                          x={0}
                          y={3}
                          textAnchor="middle"
                          fontSize={10}
                          fill={color}
                          fontFamily="ui-monospace, SFMono-Regular, monospace"
                        >
                          {cmd.plain_code.length > 34 ? `${cmd.plain_code.slice(0, 33)}…` : cmd.plain_code}
                        </text>
                      </g>
                    )}
                  </g>
                );
              }
              case 'margin_note': {
                return (
                  <g key={cmd.id} transform={`translate(${cmd.x}, ${cmd.y})`} style={{ color: '#d8e2ff' }} opacity={0.82}>
                    {cmd.lines.map((lineTokens, li) => (
                      <g key={li} transform={`translate(0, ${li * 15})`}>
                        {decipherMode ? (
                          <text
                            x={0}
                            y={8}
                            fontSize={10}
                            fill="#a8e2ff"
                            fontFamily="ui-monospace, SFMono-Regular, monospace"
                          >
                            {cmd.plain_lines[li]}
                          </text>
                        ) : (
                          lineTokens.slice(0, 28).map((tok, ti) => (
                            <g key={ti} transform={`translate(${ti * 8.2}, 0)`}>
                              <GlyphIcon
                                entry={glyphPack.glyphs[tok.key]}
                                fallbackText={tok.plain}
                                size={8.5}
                                uppercase={tok.uppercase}
                                strokeWidth={1.3}
                              />
                            </g>
                          ))
                        )}
                      </g>
                    ))}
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
        <button type="button" onClick={() => setView({ x: 0, y: 0, scale: 1 })} title="中央へ戻す">
          ⌖ リセット ({Math.round(view.scale * 100)}%)
        </button>
        <span className="hud-hint">円周クリック: 選択 / Enter: 下に空円周追加 / Shift+Enter: 上に追加 / ↑↓: 行移動</span>
      </div>
    </div>
  );
};
