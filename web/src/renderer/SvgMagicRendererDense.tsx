import React, { useMemo, useRef, useState } from 'react';
import type { GlyphPack } from '../core/glyphPack';
import type { DrawCmd, GlyphToken, MedallionKind, Scene } from '../core/types';
import { GlyphIcon } from './SvgMagicRenderer';

interface SvgMagicRendererDenseProps {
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
  onClickTailSpare?: (anchorId: string) => void;
}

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

function describeArcPath(cx: number, cy: number, r: number, startAngle: number, endAngle: number) {
  const span = endAngle - startAngle;
  if (Math.abs(span) >= Math.PI * 1.999) {
    return null;
  }
  const x1 = cx + r * Math.cos(startAngle);
  const y1 = cy + r * Math.sin(startAngle);
  const x2 = cx + r * Math.cos(endAngle);
  const y2 = cy + r * Math.sin(endAngle);
  const largeArc = Math.abs(span) > Math.PI ? 1 : 0;
  const sweep = span >= 0 ? 1 : 0;
  return `M ${x1.toFixed(1)} ${y1.toFixed(1)} A ${r.toFixed(1)} ${r.toFixed(1)} 0 ${largeArc} ${sweep} ${x2.toFixed(1)} ${y2.toFixed(1)}`;
}

function describeSectorBandPath(
  cx: number,
  cy: number,
  rInner: number,
  rOuter: number,
  startAngle: number,
  endAngle: number,
) {
  const span = endAngle - startAngle;
  if (Math.abs(span) >= Math.PI * 1.999) {
    return null;
  }
  const ox1 = cx + rOuter * Math.cos(startAngle);
  const oy1 = cy + rOuter * Math.sin(startAngle);
  const ox2 = cx + rOuter * Math.cos(endAngle);
  const oy2 = cy + rOuter * Math.sin(endAngle);
  const ix2 = cx + rInner * Math.cos(endAngle);
  const iy2 = cy + rInner * Math.sin(endAngle);
  const ix1 = cx + rInner * Math.cos(startAngle);
  const iy1 = cy + rInner * Math.sin(startAngle);
  const largeArc = Math.abs(span) > Math.PI ? 1 : 0;
  return [
    `M ${ox1.toFixed(1)} ${oy1.toFixed(1)}`,
    `A ${rOuter.toFixed(1)} ${rOuter.toFixed(1)} 0 ${largeArc} 1 ${ox2.toFixed(1)} ${oy2.toFixed(1)}`,
    `L ${ix2.toFixed(1)} ${iy2.toFixed(1)}`,
    `A ${rInner.toFixed(1)} ${rInner.toFixed(1)} 0 ${largeArc} 0 ${ix1.toFixed(1)} ${iy1.toFixed(1)}`,
    'Z',
  ].join(' ');
}

function renderHatchedArcPath(cx: number, cy: number, r: number, startA: number, endA: number) {
  const span = Math.abs(endA - startA);
  const arcLen = span * r;
  const count = Math.max(4, Math.floor(arcLen / 7.5));
  const dir = endA >= startA ? 1 : -1;
  const ticks: string[] = [];
  for (let i = 0; i <= count; i++) {
    const a = startA + dir * (i / count) * span;
    const len = i % 5 === 0 ? 7.2 : 3.6;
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

/**
 * Approach 2 Dense SVG Renderer (copy of SvgMagicRenderer with rich geometric arc fills,
 * double spell-track rails, astrolabe degree ticks, and secondary metadata rune bands).
 */
export const SvgMagicRendererDense: React.FC<SvgMagicRendererDenseProps> = ({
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
  onClickTailSpare,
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
    if (Math.hypot(dxPx, dyPx) > 4) d.moved = true;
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

  const renderArcSlot = (cmd: Extract<DrawCmd, { cmd: 'arc_slot' }>) => {
    const isSelected = !cmd.is_tail_spare && cmd.owner_id === selectedPlaceId;
    const isActive = !cmd.is_tail_spare && cmd.owner_id === activePlaceId;
    const isError = !cmd.is_tail_spare && errorPlaceIds.has(cmd.owner_id);
    const isHovered = hoveredPlaceId === cmd.owner_id;

    const rInner = cmd.r - cmd.band_half;
    const rOuter = cmd.r + cmd.band_half;
    const isFullCircle = Math.abs(cmd.end_angle - cmd.start_angle) >= Math.PI * 1.999;
    const sectorD = isFullCircle
      ? null
      : describeSectorBandPath(cmd.cx, cmd.cy, rInner, rOuter, cmd.start_angle, cmd.end_angle);

    const strokeColor = isError
      ? '#ff6b7c'
      : isActive
        ? '#7deaff'
        : isSelected
          ? '#ffe89a'
          : isHovered
            ? '#b9efff'
            : cmd.is_tail_spare
              ? 'rgba(200, 218, 255, 0.36)'
              : 'rgba(226, 236, 255, 0.72)';

    const fillColor = isError
      ? 'rgba(255, 107, 124, 0.14)'
      : isActive
        ? 'rgba(125, 234, 255, 0.15)'
        : isSelected
          ? 'rgba(255, 232, 154, 0.12)'
          : isHovered
            ? cmd.is_tail_spare
              ? 'rgba(125, 234, 255, 0.09)'
              : 'rgba(185, 239, 255, 0.08)'
            : 'transparent';

    const midA = (cmd.start_angle + cmd.end_angle) * 0.5;
    const badgeA = isFullCircle ? -Math.PI / 2 : cmd.start_angle + 0.08;
    const bx = cmd.cx + (rOuter - 8) * Math.cos(badgeA);
    const by = cmd.cy + (rOuter - 8) * Math.sin(badgeA);

    const handleClickSlot = (e: React.PointerEvent) => {
      e.stopPropagation();
      if (e.button !== 0) return;
      if (cmd.is_tail_spare) {
        if (onClickTailSpare && cmd.append_anchor_id) {
          onClickTailSpare(cmd.append_anchor_id);
        }
      } else {
        handlePointerDownNode(e, cmd.owner_id, false);
      }
    };

    const divX1 = cmd.cx + rInner * Math.cos(cmd.start_angle);
    const divY1 = cmd.cy + rInner * Math.sin(cmd.start_angle);
    const divX2 = cmd.cx + rOuter * Math.cos(cmd.start_angle);
    const divY2 = cmd.cy + rOuter * Math.sin(cmd.start_angle);

    return (
      <g
        key={cmd.id}
        style={{ cursor: 'pointer' }}
        filter={isError ? 'url(#error-glow)' : isSelected || isActive ? 'url(#mana-glow)' : undefined}
        onPointerDown={handleClickSlot}
        onPointerEnter={() => setHoveredPlaceId(cmd.owner_id)}
        onPointerLeave={() => setHoveredPlaceId((cur) => (cur === cmd.owner_id ? null : cur))}
      >
        {isFullCircle ? (
          <circle
            cx={cmd.cx}
            cy={cmd.cy}
            r={cmd.r}
            fill="none"
            stroke={fillColor === 'transparent' ? 'transparent' : fillColor}
            strokeWidth={cmd.band_half * 2}
          />
        ) : (
          sectorD && (
            <path
              d={sectorD}
              fill={fillColor}
              stroke={isSelected || isActive || isHovered || cmd.is_tail_spare ? strokeColor : 'none'}
              strokeWidth={isSelected || isActive ? 1.5 : cmd.is_tail_spare ? 0.9 : 1.0}
              strokeDasharray={cmd.is_tail_spare || cmd.is_empty ? '6 5' : undefined}
            />
          )
        )}

        {/* Crisp radial slot divider line at start_angle for multi-split rings */}
        {!isFullCircle && (
          <line
            x1={divX1}
            y1={divY1}
            x2={divX2}
            y2={divY2}
            stroke={strokeColor}
            strokeWidth={isSelected || isActive ? 1.5 : 0.95}
            pointerEvents="none"
          />
        )}

        {/* Dashed center guide inside blank user-inserted slot or tail spare slot */}
        {(cmd.is_empty || cmd.is_tail_spare) && (
          <g pointerEvents="none">
            {(() => {
              const midArc = describeArcPath(
                cmd.cx,
                cmd.cy,
                cmd.r,
                cmd.start_angle + 0.08,
                cmd.end_angle - 0.08,
              );
              return (
                <>
                  {midArc ? (
                    <path
                      d={midArc}
                      fill="none"
                      stroke={strokeColor}
                      strokeWidth={0.85}
                      strokeDasharray="4 6"
                      opacity={0.75}
                    />
                  ) : (
                    <circle
                      cx={cmd.cx}
                      cy={cmd.cy}
                      r={cmd.r}
                      fill="none"
                      stroke={strokeColor}
                      strokeWidth={0.9}
                      strokeDasharray="5 6"
                      opacity={0.75}
                    />
                  )}
                  <text
                    x={cmd.cx + cmd.r * Math.cos(midA)}
                    y={cmd.cy + cmd.r * Math.sin(midA) + 4}
                    textAnchor="middle"
                    fontSize={12}
                    fill={isHovered ? '#8beeff' : 'rgba(205, 222, 255, 0.5)'}
                    fontFamily="ui-monospace, SFMono-Regular, monospace"
                  >
                    +
                  </text>
                </>
              );
            })()}
          </g>
        )}

        {/* Subtle slot index tag */}
        {cmd.slot_number != null && (
          <g transform={`translate(${bx.toFixed(1)}, ${by.toFixed(1)})`} pointerEvents="none">
            <rect
              x={-10}
              y={-6}
              width={20}
              height={12}
              rx={5}
              fill="#05070c"
              stroke={strokeColor}
              strokeWidth={isSelected ? 1.0 : 0.55}
              opacity={isSelected || isHovered ? 0.96 : 0.68}
            />
            <text
              x={0}
              y={2.8}
              textAnchor="middle"
              fontSize={7.5}
              fill={strokeColor}
              fontFamily="ui-monospace, SFMono-Regular, monospace"
            >
              {cmd.slot_number}
            </text>
          </g>
        )}
      </g>
    );
  };

  const renderArcDecor = (cmd: Extract<DrawCmd, { cmd: 'arc_decor' }>) => {
    const isSelected = cmd.owner_id === selectedPlaceId;
    const isActive = cmd.owner_id === activePlaceId;
    const color = isActive ? '#7deaff' : isSelected ? '#ffe89a' : '#dce6ff';

    // Radial compass sighting axis (start_angle === end_angle)
    if (Math.abs(cmd.end_angle - cmd.start_angle) < 0.001) {
      const x1 = cmd.cx + 76 * Math.cos(cmd.start_angle);
      const y1 = cmd.cy + 76 * Math.sin(cmd.start_angle);
      const x2 = cmd.cx + cmd.r * Math.cos(cmd.start_angle);
      const y2 = cmd.cy + cmd.r * Math.sin(cmd.start_angle);
      return (
        <line
          key={cmd.id}
          x1={x1}
          y1={y1}
          x2={x2}
          y2={y2}
          stroke="#dbe6ff"
          strokeWidth={0.55}
          strokeDasharray="2 5"
          opacity={cmd.opacity}
          pointerEvents="none"
        />
      );
    }

    if (cmd.style === 'double_track_rails') {
      // Ruled-notebook upper (outer) & lower (inner) boundary rings enclosing the text lane cleanly!
      const railGap = cmd.end_angle > 8 && cmd.end_angle < 32 ? cmd.end_angle : 18.0;
      const isError = errorPlaceIds.has(cmd.owner_id);
      const isHovered = hoveredPlaceId === cmd.owner_id;
      const railColor = isError
        ? '#ff6b7c'
        : isActive
          ? '#7deaff'
          : isSelected
            ? '#ffe89a'
            : isHovered
              ? '#b9efff'
              : '#eef3ff';
      const fillTint = isError
        ? 'rgba(255, 107, 124, 0.10)'
        : isActive
          ? 'rgba(125, 234, 255, 0.11)'
          : isSelected
            ? 'rgba(255, 232, 154, 0.09)'
            : isHovered
              ? 'rgba(185, 239, 255, 0.06)'
              : 'none';
      return (
        <g
          key={cmd.id}
          style={{ color: railColor }}
          opacity={isSelected || isActive || isHovered ? 1 : cmd.opacity}
          filter={isSelected || isActive ? 'url(#mana-glow)' : undefined}
          pointerEvents="none"
        >
          {/* Soft lane highlight band between the upper and lower rule lines */}
          {fillTint !== 'none' && (
            <circle
              cx={cmd.cx}
              cy={cmd.cy}
              r={cmd.r}
              fill="none"
              stroke={fillTint}
              strokeWidth={railGap * 2}
            />
          )}
          {/* Crisp outer & inner rule lines framing the row — NO line through the middle of text! */}
          <circle
            cx={cmd.cx}
            cy={cmd.cy}
            r={cmd.r + railGap}
            fill="none"
            stroke="currentColor"
            strokeWidth={isSelected || isActive ? 1.55 : 0.95}
          />
          <circle
            cx={cmd.cx}
            cy={cmd.cy}
            r={cmd.r - railGap}
            fill="none"
            stroke="currentColor"
            strokeWidth={isSelected || isActive ? 1.55 : 0.95}
          />
        </g>
      );
    }

    if (cmd.style === 'hatched_arc') {
      const ticks = renderHatchedArcPath(cmd.cx, cmd.cy, cmd.r, cmd.start_angle, cmd.end_angle);
      const arcOuter = describeArcPath(cmd.cx, cmd.cy, cmd.r + 3.2, cmd.start_angle, cmd.end_angle);
      const arcInner = describeArcPath(cmd.cx, cmd.cy, cmd.r - 3.2, cmd.start_angle, cmd.end_angle);
      // Small diamond end-caps marking boundaries of the hatched fill
      const sx = cmd.cx + cmd.r * Math.cos(cmd.start_angle);
      const sy = cmd.cy + cmd.r * Math.sin(cmd.start_angle);
      const ex = cmd.cx + cmd.r * Math.cos(cmd.end_angle);
      const ey = cmd.cy + cmd.r * Math.sin(cmd.end_angle);
      return (
        <g key={cmd.id} style={{ color }} opacity={isSelected || isActive ? 0.92 : cmd.opacity} pointerEvents="none">
          {arcOuter && <path d={arcOuter} fill="none" stroke="currentColor" strokeWidth={0.55} opacity={0.65} />}
          {arcInner && <path d={arcInner} fill="none" stroke="currentColor" strokeWidth={0.55} opacity={0.65} />}
          <path d={ticks} fill="none" stroke="currentColor" strokeWidth={0.7} />
          <circle cx={sx} cy={sy} r={2.2} fill="currentColor" />
          <circle cx={ex} cy={ey} r={2.2} fill="currentColor" />
        </g>
      );
    }

    // BeadedArc: celestial constellation beads + fine dashed arc
    const span = Math.abs(cmd.end_angle - cmd.start_angle);
    const dir = cmd.end_angle >= cmd.start_angle ? 1 : -1;
    const count = Math.max(3, Math.floor((span * cmd.r) / 18));
    const arcD = describeArcPath(cmd.cx, cmd.cy, cmd.r, cmd.start_angle, cmd.end_angle);
    return (
      <g key={cmd.id} style={{ color }} opacity={isSelected || isActive ? 0.9 : cmd.opacity} pointerEvents="none">
        {arcD && <path d={arcD} fill="none" stroke="currentColor" strokeWidth={0.65} strokeDasharray="3 5" />}
        {Array.from({ length: count + 1 }, (_, i) => {
          const a = cmd.start_angle + dir * (i / count) * span;
          const bx = cmd.cx + cmd.r * Math.cos(a);
          const by = cmd.cy + cmd.r * Math.sin(a);
          const big = i % 3 === 0;
          return (
            <circle
              key={i}
              cx={bx}
              cy={by}
              r={big ? 2.4 : 1.15}
              fill={big ? '#05070c' : 'currentColor'}
              stroke="currentColor"
              strokeWidth={big ? 0.85 : 0}
            />
          );
        })}
      </g>
    );
  };

  const renderArcTokens = (cmd: Extract<DrawCmd, { cmd: 'arc_band' }>, color: string, isHighlighted: boolean) => {
    const tokens = cmd.tokens;
    if (!tokens.length) return null;

    const isMetaDecor = cmd.owner_id === 'program:decor';
    const isProgramMeta = cmd.owner_id === 'program' || cmd.owner_id.startsWith('program:');

    const totalArc = cmd.end_angle - cmd.start_angle;
    const arcLen = Math.abs(totalArc) * cmd.r;
    const baseSize = isMetaDecor
      ? Math.max(6.8, Math.min(9.2, arcLen / Math.max(tokens.length * 1.3, 12)))
      : Math.max(8.0, Math.min(12.2, arcLen / Math.max(tokens.length * 1.2, 10)));

    const weights = tokens.map((t) => {
      if (t.kind === 'space') return 0.55;
      if (t.kind === 'operator' || t.kind === 'keyword') return 1.85;
      return 1.0;
    });
    const totalW = weights.reduce((a, b) => a + b, 0);
    const maxSpan = Math.min(Math.abs(totalArc), (totalW * baseSize * 1.2) / cmd.r);
    const startA = cmd.start_angle + (totalArc - Math.sign(totalArc || 1) * maxSpan) * 0.5;
    const dir = totalArc >= 0 ? 1 : -1;

    let acc = 0;
    const showPlain =
      !isMetaDecor &&
      (decipherMode || hoveredPlaceId === cmd.owner_id || selectedPlaceId === cmd.owner_id);

    return (
      <g
        key={cmd.id}
        style={{ color, cursor: !isProgramMeta ? 'pointer' : 'default' }}
        opacity={isMetaDecor ? 0.44 : 1}
        filter={isHighlighted ? 'url(#mana-glow)' : undefined}
        pointerEvents={isMetaDecor ? 'none' : undefined}
        onPointerDown={(e) => {
          if (!isProgramMeta) handlePointerDownNode(e, cmd.owner_id, false);
        }}
        onPointerEnter={() => {
          if (!isMetaDecor && cmd.owner_id !== 'program') setHoveredPlaceId(cmd.owner_id);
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
                    strokeWidth={0.85}
                    opacity={0.96}
                  />
                  <GlyphIcon entry={entry} fallbackText={tok.plain} size={glyphSize} strokeWidth={1.7} />
                </g>
              ) : (
                <GlyphIcon
                  entry={entry}
                  fallbackText={tok.plain}
                  size={glyphSize}
                  uppercase={tok.uppercase}
                  strokeWidth={isMetaDecor ? 1.2 : 1.5}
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
      const ctrlA = cmd.angle - 0.16;
      const midR = (cmd.r_outer + cmd.r_inner) * 0.52;
      const cxCtrl = cmd.cx + midR * Math.cos(ctrlA);
      const cyCtrl = cmd.cy + midR * Math.sin(ctrlA);
      const backX = xOut - cosA * 9;
      const backY = yOut - sinA * 9;
      return (
        <g key={cmd.id} style={{ color }} opacity={isActive ? 1 : 0.82} filter={isActive ? 'url(#mana-glow)' : undefined}>
          <path
            d={`M ${xIn.toFixed(1)} ${yIn.toFixed(1)} Q ${cxCtrl.toFixed(1)} ${cyCtrl.toFixed(1)} ${xOut.toFixed(1)} ${yOut.toFixed(1)}`}
            fill="none"
            stroke="currentColor"
            strokeWidth={isActive ? 1.6 : 1.1}
            strokeDasharray="5 3"
          />
          <path
            d={`M ${(backX + px * 4.5).toFixed(1)} ${(backY + py * 4.5).toFixed(1)} L ${xOut.toFixed(1)} ${yOut.toFixed(1)} L ${(backX - px * 4.5).toFixed(1)} ${(backY - py * 4.5).toFixed(1)}`}
            fill="none"
            stroke="currentColor"
            strokeWidth={1.3}
          />
        </g>
      );
    }

    if (cmd.style === 'false_jump') {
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
      const backX = xIn + cosA * 8;
      const backY = yIn + sinA * 8;
      return (
        <g key={cmd.id} style={{ color }} opacity={isActive ? 1 : 0.88} filter={isActive ? 'url(#mana-glow)' : undefined}>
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
        <g key={cmd.id} filter={isActive ? 'url(#mana-glow)' : undefined} opacity={isActive ? 1 : 0.74}>
          <line x1={cmd.x1 + px * spreadA} y1={cmd.y1 + py * spreadA} x2={cmd.x2 + px * spreadB} y2={cmd.y2 + py * spreadB} stroke={strokeColor} strokeWidth={isActive ? 1.8 : 1.0} />
          <line x1={cmd.x1 - px * spreadA} y1={cmd.y1 - py * spreadA} x2={cmd.x2 - px * spreadB} y2={cmd.y2 - py * spreadB} stroke={strokeColor} strokeWidth={isActive ? 1.8 : 1.0} />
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
      <g key={cmd.id} filter={isActive ? 'url(#mana-glow)' : undefined} opacity={isActive ? 1 : 0.54}>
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
              case 'arc_slot':
                return renderArcSlot(cmd);
              case 'arc_decor':
                return renderArcDecor(cmd);
              case 'ring': {
                const isMainCodeRow = cmd.style === 'code_row' && cmd.r >= 85;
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
                    {/* Full-lane transparent hit band so clicking anywhere inside the ruled row selects it */}
                    {cmd.clickable && (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={cmd.r}
                        fill="none"
                        stroke="transparent"
                        strokeWidth={isMainCodeRow ? 34 : 16}
                        onPointerDown={(e) => handlePointerDownNode(e, cmd.owner_id, false)}
                        onPointerEnter={() => setHoveredPlaceId(cmd.owner_id)}
                        onPointerLeave={() => setHoveredPlaceId((cur) => (cur === cmd.owner_id ? null : cur))}
                      />
                    )}
                    {/* For main CodeRows in ruled-notebook style, omit the center strike-through circle!
                        Only draw center circle for frame rings, empty blank rows, and compact satellite rings. */}
                    {!isMainCodeRow && (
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
                    )}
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
                    {cmd.clickable && cmd.line_number != null && cmd.r > 80 && (
                      <g transform={`translate(${cmd.cx}, ${cmd.cy - cmd.r})`} pointerEvents="none">
                        <rect
                          x={-12}
                          y={-7}
                          width={24}
                          height={14}
                          rx={7}
                          fill="#05070c"
                          stroke="currentColor"
                          strokeWidth={isSelected ? 1.1 : 0.65}
                          opacity={isSelected || isHovered ? 0.98 : 0.78}
                        />
                        <text
                          x={0}
                          y={3}
                          textAnchor="middle"
                          fontSize={8.5}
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
        <span className="hud-hint">円周クリック: 選択 / `;`で複数文 / Enter: 下に空円周 / Shift+Enter: 上に追加</span>
      </div>
    </div>
  );
};
