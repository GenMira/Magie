import React, { useRef, useState } from 'react';
import type { ResolvedClassAnimation } from '../core/animationConfig';
import type { GlyphEntry, GlyphPack } from '../core/glyphPack';
import type { ClassScene, DrawCmd, GlyphToken } from '../core/types';
import { ui } from '../i18n';

export interface HoverTipInfo {
  text: string;
  sub?: string;
}

interface SkimaCircleRendererProps {
  scene: ClassScene;
  animation?: ResolvedClassAnimation;
  glyphPack: GlyphPack;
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

export function renderHatchedTicks(cx: number, cy: number, r: number, count: number) {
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

interface Spin {
  cx: number;
  cy: number;
  degPerSec: number;
  dataAnim: string;
}

function isSpinActive(degPerSec: number): boolean {
  return Number.isFinite(degPerSec) && Math.abs(degPerSec) >= 0.001;
}

export function SpinGroup({ cx, cy, degPerSec, dataAnim, children }: React.PropsWithChildren<Spin>) {
  if (!isSpinActive(degPerSec)) return <>{children}</>;

  return (
    <g transform={`translate(${cx.toFixed(2)}, ${cy.toFixed(2)})`}>
      <g
        className={degPerSec > 0 ? 'magie-spin-cw' : 'magie-spin-ccw'}
        data-anim={dataAnim}
        style={{ animationDuration: `${(360 / Math.abs(degPerSec)).toFixed(3)}s` }}
      >
        <g transform={`translate(${(-cx).toFixed(2)}, ${(-cy).toFixed(2)})`}>
          {children}
        </g>
      </g>
    </g>
  );
}

function hexagramTriangle(id: string): 'hexagram-down' | 'hexagram-up' | undefined {
  if (id.startsWith('hex:down:') || /^hex:vertex:[0-2]$/.test(id)) return 'hexagram-down';
  if (id.startsWith('hex:up:') || /^hex:vertex:[3-5]$/.test(id)) return 'hexagram-up';
}

function isConstructorCommand(cmd: DrawCmd): boolean {
  return cmd.cmd === 'constructor_circle' || cmd.id.startsWith('ctor:')
    || cmd.id.startsWith('ctor_sep:') || cmd.id.startsWith('ctor_slot:');
}

function isOuterMethodRingCommand(cmd: DrawCmd): boolean {
  return (
    cmd.cmd === 'rim_medallion' ||
    cmd.id.startsWith('outer:') ||
    cmd.id.startsWith('m_sep_') ||
    cmd.id.startsWith('m_hdr:') ||
    cmd.id.startsWith('m_slot:')
  );
}

function renderClassCommands(
  { commands, center_x: cx, center_y: cy }: ClassScene,
  animation: ResolvedClassAnimation | undefined,
  renderCommand: (cmd: DrawCmd) => React.ReactNode,
): React.ReactNode[] {
  if (!animation?.enabled) return commands.map(renderCommand);

  const animated = new Map<DrawCmd, React.ReactElement | null>();
  const addSpin = (group: DrawCmd[], spin: Spin, anchor = group[0]) => {
    if (!anchor || !isSpinActive(spin.degPerSec)) return;
    for (const cmd of group) animated.set(cmd, null);
    animated.set(anchor, <SpinGroup key={anchor.id} {...spin}>{group.map(renderCommand)}</SpinGroup>);
  };

  addSpin(commands.filter(isOuterMethodRingCommand), {
    cx,
    cy,
    degPerSec: animation.outerRingDegPerSec,
    dataAnim: 'outer-ring',
  });

  const { hexagramDownDegPerSec, hexagramUpDegPerSec, constructorSpinDegPerSec } = animation;
  if (hexagramDownDegPerSec === hexagramUpDegPerSec) {
    addSpin(
      commands.filter(({ id }) => hexagramTriangle(id) || id.startsWith('hex:inter:')),
      { cx, cy, degPerSec: hexagramDownDegPerSec, dataAnim: 'hexagram' },
    );
  } else {
    // The vertices paint after both triangles and the intersections. Spin each contiguous run in place.
    for (let i = 0; i < commands.length; i++) {
      const triangle = hexagramTriangle(commands[i].id);
      if (!triangle) continue;
      const start = i;
      while (i + 1 < commands.length && hexagramTriangle(commands[i + 1].id) === triangle) i++;
      addSpin(commands.slice(start, i + 1), {
        cx,
        cy,
        degPerSec: triangle === 'hexagram-down' ? hexagramDownDegPerSec : hexagramUpDegPerSec,
        dataAnim: triangle,
      });
    }
  }

  const ctor = commands.find((cmd) => cmd.cmd === 'constructor_circle');
  if (ctor) {
    addSpin(commands.filter(isConstructorCommand), {
      cx: ctor.cx,
      cy: ctor.cy,
      degPerSec: constructorSpinDegPerSec,
      dataAnim: 'constructor',
    }, ctor);
  }

  return commands.map((cmd) => {
    const layer = animated.get(cmd);
    if (layer !== undefined) return layer;
    if (cmd.cmd === 'core_emblem' && isSpinActive(animation.coreEmblemDegPerSec)) {
      return (
        <SpinGroup key={cmd.id} cx={cmd.cx} cy={cmd.cy} degPerSec={animation.coreEmblemDegPerSec} dataAnim="core-emblem">
          {renderCommand(cmd)}
        </SpinGroup>
      );
    }
    if (cmd.cmd === 'moon_struct' && isSpinActive(animation.moonSpinDegPerSec)) {
      return (
        <SpinGroup key={cmd.id} cx={cmd.cx} cy={cmd.cy} degPerSec={animation.moonSpinDegPerSec} dataAnim="moon-struct">
          {renderCommand(cmd)}
        </SpinGroup>
      );
    }
    return renderCommand(cmd);
  });
}

export interface ClassSceneContentProps {
  scene: ClassScene;
  animation?: ResolvedClassAnimation;
  glyphPack: GlyphPack;
  inkTheme: 'dark' | 'light';
  selectedZoneId: string | null;
  activeZoneId: string | null;
  errorZoneIds: Set<string>;
  interactive?: boolean;
  onSelectZone?: (zoneId: string) => void;
  onJumpClass?: (className: string) => void;
  onHoverTip?: (tip: HoverTipInfo | null) => void;
}

export const ClassSceneContent: React.FC<ClassSceneContentProps> = React.memo(
  ({
    scene,
    animation,
    glyphPack,
    inkTheme,
    selectedZoneId,
    activeZoneId,
    errorZoneIds,
    interactive = true,
    onSelectZone,
    onJumpClass,
    onHoverTip,
  }) => {
    const [hoveredZone, setHoveredZone] = useState<string | null>(null);
    const selectZone = (zoneId: string) => {
      if (interactive && onSelectZone) onSelectZone(zoneId);
    };
    const jumpClass = (className: string) => {
      if (interactive && onJumpClass) onJumpClass(className);
    };
    const enterZone = (zoneId: string, text?: string, sub?: string) => {
      if (!interactive) return;
      setHoveredZone(zoneId);
      if (onHoverTip) {
        if (text) {
          onHoverTip({ text, sub });
        } else {
          const z = scene.zones.find((x) => x.zone_id === zoneId);
          onHoverTip(z ? { text: z.plain_code || z.label, sub: z.label } : null);
        }
      }
    };
    const leaveZone = (zoneId: string) => {
      if (!interactive) return;
      setHoveredZone((cur) => {
        if (cur === zoneId) {
          if (onHoverTip) onHoverTip(null);
          return null;
        }
        return cur;
      });
    };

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
      if (interactive && hoveredZone === zoneId) return isLight ? '#006899' : '#a8ebff';
      return fallback;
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
    fixedFont?: number,
    strokeWidth = 1.45,
  ) => {
    if (!tokens.length) return null;
    const totalArc = endA - startA;
    const arcLen = Math.abs(totalArc) * r;
    const weights = tokens.map((t) =>
      t.kind === 'space'
        ? 0.46
        : t.kind === 'operator' || t.kind === 'keyword'
          ? 1.72
          : t.kind === 'punct'
            ? 0.82
            : 0.96,
    );
    const totalW = weights.reduce((a, b) => a + b, 0);
    const pitch = 1.12;
    const baseSize =
      fixedFont && fixedFont > 0
        ? Math.max(6.2, Math.min(fixedFont, arcLen / Math.max(totalW * pitch, 1)))
        : Math.max(6.8, Math.min(maxFont, arcLen / Math.max(totalW * 1.18, 9)));
    const maxSpan = Math.min(Math.abs(totalArc), (totalW * baseSize * pitch) / r);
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
                  r={sz * 0.54}
                  fill={surface}
                  stroke="currentColor"
                  strokeWidth={0.75}
                />
              )}
              <GlyphIcon
                entry={entry}
                fallbackText={tok.plain}
                size={sz}
                uppercase={tok.uppercase}
                strokeWidth={strokeWidth}
              />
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
    tStart = 0.14,
    tEnd = 0.86,
  ) => {
    if (!tokens.length) return null;
    // Restrict inscription strictly to the obstacle-free sub-segment [tStart, tEnd]
    const subX1 = x1 + (x2 - x1) * tStart;
    const subY1 = y1 + (y2 - y1) * tStart;
    const subX2 = x1 + (x2 - x1) * tEnd;
    const subY2 = y1 + (y2 - y1) * tEnd;
    const dx = subX2 - subX1;
    const dy = subY2 - subY1;
    const len = Math.hypot(dx, dy);
    if (len < 20) return null;
    // Keep text upright when edge runs right-to-left
    const flip = dx < 0;
    const sx = flip ? subX2 : subX1;
    const sy = flip ? subY2 : subY1;
    const ex = flip ? subX1 : subX2;
    const ey = flip ? subY1 : subY2;
    const angleDeg = (Math.atan2(ey - sy, ex - sx) * 180) / Math.PI;

    const usable = len * 0.90;
    const baseSize = Math.max(7.2, Math.min(maxFont, usable / Math.max(tokens.length * 1.12, 8)));
    const totalLen = Math.min(usable, tokens.length * baseSize * 1.06);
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

  const renderInlineRunes = (
    id: string,
    cx: number,
    cy: number,
    tokens: GlyphToken[],
    maxWidth: number,
    maxSize: number,
    color: string,
    strokeWidth = 1.65,
  ) => {
    const visible = tokens.filter((t) => t.kind !== 'space');
    if (!visible.length) return null;
    const stepRatio = 0.86;
    const size = Math.max(5.5, Math.min(maxSize, maxWidth / Math.max(visible.length * stepRatio, 1)));
    const step = size * stepRatio;
    const totalW = (visible.length - 1) * step;
    return (
      <g style={{ color }} pointerEvents="none">
        {visible.map((tok, i) => {
          const x = cx - totalW * 0.5 + i * step;
          const entry = glyphPack.glyphs[tok.key];
          return (
            <g key={`${id}:${i}`} transform={`translate(${x.toFixed(1)}, ${cy.toFixed(1)})`}>
              <GlyphIcon
                entry={entry}
                fallbackText={tok.plain}
                size={size}
                uppercase={tok.uppercase}
                strokeWidth={strokeWidth}
              />
            </g>
          );
        })}
      </g>
    );
  };

  const renderCoreEmblem = (cmd: Extract<DrawCmd, { cmd: 'core_emblem' }>) => {
    const petals = (cmd.seed % 2 === 0 ? 6 : 8);
    const innerR = cmd.r * 0.58;
    const kind = cmd.plane_kind ?? scene.plane_kind ?? 'class';
    const isInterface = kind === 'interface';
    const color = zoneColor(cmd.zone_id, isInterface ? ink : discInk);
    const isSel = selectedZoneId === cmd.zone_id;
    return (
      <g
        key={cmd.id}
        style={{ color, cursor: 'pointer' }}
        onPointerDown={(e) => {
          e.stopPropagation();
          selectZone(cmd.zone_id);
        }}
        onPointerEnter={() => enterZone(cmd.zone_id, ui.planes.declaration(kind, cmd.class_name), cmd.summary || ui.canvas.core)}
        onPointerLeave={() => leaveZone(cmd.zone_id)}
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
        <circle
          cx={cmd.cx}
          cy={cmd.cy}
          r={innerR * 0.52}
          fill={isInterface ? 'transparent' : discFill}
          stroke="currentColor"
          strokeWidth={1.25}
          strokeDasharray={isInterface ? '4 4' : undefined}
        />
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
        {renderInlineRunes(
          `${cmd.id}:name`,
          cmd.cx,
          cmd.cy,
          cmd.name_tokens,
          innerR * 0.88,
          14.5,
          color,
          1.75,
        )}
      </g>
    );
  };

  const renderCommand = (cmd: DrawCmd) => {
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
                        selectZone(cmd.zone_id);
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
                const c = zoneColor(cmd.zone_id, ink);
                const isHighlighted = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                const poly = `${cmd.outer_x1.toFixed(2)},${cmd.outer_y1.toFixed(2)} ${cmd.outer_x2.toFixed(2)},${cmd.outer_y2.toFixed(2)} ${cmd.inner_x2.toFixed(2)},${cmd.inner_y2.toFixed(2)} ${cmd.inner_x1.toFixed(2)},${cmd.inner_y1.toFixed(2)}`;
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isHighlighted ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      selectZone(cmd.zone_id);
                    }}
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      if (cmd.jump_class) jumpClass(cmd.jump_class);
                    }}
                    onPointerEnter={() =>
                      enterZone(
                        cmd.zone_id,
                        cmd.plain_text || ui.canvas.emptyHexEdge,
                        cmd.jump_class
                          ? ui.canvas.jumpToClass(cmd.jump_class)
                          : ui.canvas.hexEdge,
                      )
                    }
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
                  >
                    <polygon
                      points={poly}
                      fill={cmd.is_thick_ribbon ? surface : 'transparent'}
                      fillOpacity={cmd.is_thick_ribbon ? 0.92 : 0}
                      stroke="none"
                    />
                    <line
                      x1={cmd.outer_x1}
                      y1={cmd.outer_y1}
                      x2={cmd.outer_x2}
                      y2={cmd.outer_y2}
                      stroke="currentColor"
                      strokeWidth={cmd.is_thick_ribbon ? 1.85 : 1.05}
                      strokeLinecap="round"
                    />
                    <line
                      x1={cmd.inner_x1}
                      y1={cmd.inner_y1}
                      x2={cmd.inner_x2}
                      y2={cmd.inner_y2}
                      stroke="currentColor"
                      strokeWidth={cmd.is_thick_ribbon ? 1.85 : 1.05}
                      strokeLinecap="round"
                    />
                    {renderLineTokens(
                      cmd.id,
                      cmd.x1,
                      cmd.y1,
                      cmd.x2,
                      cmd.y2,
                      cmd.tokens,
                      c,
                      11.5,
                      cmd.text_t_start ?? 0.14,
                      cmd.text_t_end ?? 0.86,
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
                const isErr = Boolean(cmd.is_error) || errorZoneIds.has(cmd.zone_id);
                const c = isErr ? errColor : zoneColor(cmd.zone_id, ink);
                const isSel = selectedZoneId === cmd.zone_id;
                const isAct = activeZoneId === cmd.zone_id;
                const isHov = hoveredZone === cmd.zone_id;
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
                  ? 'rgba(230, 57, 86, 0.18)'
                  : isAct
                    ? 'rgba(122, 234, 255, 0.18)'
                    : isSel
                      ? 'rgba(255, 228, 148, 0.14)'
                      : isHov
                        ? 'rgba(122, 234, 255, 0.08)'
                        : 'transparent';
                const span = cmd.end_angle - cmd.start_angle;
                const padA = Math.min(span * 0.08, ((cmd.font_size || 10.5) * 0.52) / Math.max(midR, 1));
                const divX1 = cmd.cx + cmd.r_inner * Math.cos(cmd.start_angle);
                const divY1 = cmd.cy + cmd.r_inner * Math.sin(cmd.start_angle);
                const divX2 = cmd.cx + cmd.r_outer * Math.cos(cmd.start_angle);
                const divY2 = cmd.cy + cmd.r_outer * Math.sin(cmd.start_angle);
                const hdrInnerR = cmd.r_inner + 3.2;
                const hdrOuterR = cmd.r_outer - 3.2;
                const hdrLarge = Math.abs(span) > Math.PI ? 1 : 0;
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel || isAct ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => enterZone(cmd.zone_id, cmd.plain_text, cmd.badge)}
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
                  >
                    {sectorD ? (
                      <path
                        d={sectorD}
                        fill={
                          fillTint !== 'transparent'
                            ? fillTint
                            : cmd.is_section_header
                              ? isLight
                                ? 'rgba(16, 18, 24, 0.06)'
                                : 'rgba(242, 246, 255, 0.06)'
                              : 'transparent'
                        }
                        stroke={isErr ? errColor : isSel || isAct || isHov ? c : 'none'}
                        strokeWidth={isErr ? 1.9 : isSel || isAct ? 1.5 : 0.9}
                      />
                    ) : (
                      <>
                        <circle
                          cx={cmd.cx}
                          cy={cmd.cy}
                          r={midR}
                          fill="none"
                          stroke={fillTint}
                          strokeWidth={cmd.r_outer - cmd.r_inner}
                        />
                        {isErr && [cmd.r_inner, cmd.r_outer].map((r) => (
                          <circle key={r} cx={cmd.cx} cy={cmd.cy} r={r} fill="none" stroke={errColor} strokeWidth={1.9} />
                        ))}
                      </>
                    )}
                    {cmd.is_section_header && sectorD && (
                      <g pointerEvents="none" opacity={0.48}>
                        <path
                          d={`M ${(cmd.cx + hdrInnerR * Math.cos(cmd.start_angle)).toFixed(1)} ${(cmd.cy + hdrInnerR * Math.sin(cmd.start_angle)).toFixed(1)} A ${hdrInnerR.toFixed(1)} ${hdrInnerR.toFixed(1)} 0 ${hdrLarge} 1 ${(cmd.cx + hdrInnerR * Math.cos(cmd.end_angle)).toFixed(1)} ${(cmd.cy + hdrInnerR * Math.sin(cmd.end_angle)).toFixed(1)}`}
                          fill="none"
                          stroke={c}
                          strokeWidth={0.9}
                        />
                        <path
                          d={`M ${(cmd.cx + hdrOuterR * Math.cos(cmd.start_angle)).toFixed(1)} ${(cmd.cy + hdrOuterR * Math.sin(cmd.start_angle)).toFixed(1)} A ${hdrOuterR.toFixed(1)} ${hdrOuterR.toFixed(1)} 0 ${hdrLarge} 1 ${(cmd.cx + hdrOuterR * Math.cos(cmd.end_angle)).toFixed(1)} ${(cmd.cy + hdrOuterR * Math.sin(cmd.end_angle)).toFixed(1)}`}
                          fill="none"
                          stroke={c}
                          strokeWidth={0.9}
                        />
                      </g>
                    )}
                    {sectorD && cmd.draw_start_divider && (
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
                    {cmd.tokens.length > 0 ? (
                      renderArcTokens(
                        cmd.id,
                        cmd.cx,
                        cmd.cy,
                        midR,
                        cmd.start_angle + padA,
                        cmd.end_angle - padA,
                        cmd.tokens,
                        c,
                        12.5,
                        cmd.font_size,
                        cmd.is_section_header ? 1.75 : 1.45,
                      )
                    ) : (
                      <g
                        transform={`translate(${(cmd.cx + midR * Math.cos(midA)).toFixed(1)}, ${(cmd.cy + midR * Math.sin(midA)).toFixed(1)}) rotate(${((midA * 180) / Math.PI + 90).toFixed(1)})`}
                        pointerEvents="none"
                      >
                        <path
                          d="M 0 -5 L 5 0 L 0 5 L -5 0 Z"
                          fill={isSel ? c : 'none'}
                          fillOpacity={isSel ? 0.35 : 0}
                          stroke={c}
                          strokeWidth={isSel ? 1.4 : 0.95}
                          strokeDasharray={isSel ? undefined : '2 2'}
                          opacity={isSel ? 0.95 : 0.65}
                        />
                      </g>
                    )}
                  </g>
                );
              }
              case 'delimiter_glyph': {
                const c = zoneColor(cmd.zone_id, ink);
                const isSel = selectedZoneId === cmd.zone_id || hoveredZone === cmd.zone_id;
                const midR = (cmd.r_inner + cmd.r_outer) * 0.5;
                const x = cmd.cx + midR * Math.cos(cmd.angle);
                const y = cmd.cy + midR * Math.sin(cmd.angle);
                const deg = (cmd.angle * 180) / Math.PI + 90;
                const entry = glyphPack.glyphs[cmd.glyph_key];
                const barInX = cmd.cx + cmd.r_inner * Math.cos(cmd.angle);
                const barInY = cmd.cy + cmd.r_inner * Math.sin(cmd.angle);
                const barOutX = cmd.cx + cmd.r_outer * Math.cos(cmd.angle);
                const barOutY = cmd.cy + cmd.r_outer * Math.sin(cmd.angle);
                return (
                  <g
                    key={cmd.id}
                    style={{ color: c, cursor: 'pointer' }}
                    filter={isSel ? 'url(#v2-glow)' : undefined}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => enterZone(cmd.zone_id)}
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
                  >
                    {cmd.is_major && (
                      <line
                        x1={barInX}
                        y1={barInY}
                        x2={barOutX}
                        y2={barOutY}
                        stroke="currentColor"
                        strokeWidth={isSel ? 2.1 : 1.35}
                        opacity={0.82}
                      />
                    )}
                    <g transform={`translate(${x.toFixed(1)}, ${y.toFixed(1)}) rotate(${deg.toFixed(1)})`}>
                      <circle
                        cx={0}
                        cy={0}
                        r={cmd.is_major ? cmd.size * 0.62 : cmd.size * 0.55}
                        fill={cmd.is_major ? surface : 'transparent'}
                        stroke={cmd.is_major ? 'currentColor' : 'none'}
                        strokeWidth={cmd.is_major ? (isSel ? 1.5 : 1.0) : 0}
                      />
                      <GlyphIcon
                        entry={entry}
                        fallbackText={cmd.is_major ? ui.canvas.dividerGlyph.major : ui.canvas.dividerGlyph.minor}
                        size={cmd.size * (entry?.scale ? Math.min(entry.scale, 1.35) : 1.0)}
                        strokeWidth={cmd.is_major ? 1.5 : 1.35}
                      />
                    </g>
                  </g>
                );
              }
              case 'tail_arc': {
                const span = cmd.end_angle - cmd.start_angle;
                if (span <= 0.04) return null;
                const midR = (cmd.r_inner + cmd.r_outer) * 0.5;
                const arcLen = span * midR;
                const tickCount = Math.max(2, Math.floor(arcLen / 11));
                const bandH = cmd.r_outer - cmd.r_inner;
                const sx = cmd.cx + midR * Math.cos(cmd.start_angle);
                const sy = cmd.cy + midR * Math.sin(cmd.start_angle);
                const ex = cmd.cx + midR * Math.cos(cmd.end_angle);
                const ey = cmd.cy + midR * Math.sin(cmd.end_angle);
                const isFull = span >= Math.PI * 1.99;
                const large = span > Math.PI ? 1 : 0;
                const tickPaths: string[] = [];
                const stars: Array<{ x: number; y: number; deg: number }> = [];
                for (let i = 1; i < tickCount; i++) {
                  const a = cmd.start_angle + (i / tickCount) * span;
                  const isMajorTick = i % 5 === 0;
                  const halfLen = isMajorTick ? bandH * 0.24 : bandH * 0.12;
                  const x1 = cmd.cx + (midR - halfLen) * Math.cos(a);
                  const y1 = cmd.cy + (midR - halfLen) * Math.sin(a);
                  const x2 = cmd.cx + (midR + halfLen) * Math.cos(a);
                  const y2 = cmd.cy + (midR + halfLen) * Math.sin(a);
                  tickPaths.push(`M${x1.toFixed(1)} ${y1.toFixed(1)}L${x2.toFixed(1)} ${y2.toFixed(1)}`);
                  if (isMajorTick) {
                    stars.push({
                      x: cmd.cx + midR * Math.cos(a),
                      y: cmd.cy + midR * Math.sin(a),
                      deg: (a * 180) / Math.PI + 90,
                    });
                  }
                }
                return (
                  <g key={cmd.id} style={{ color: ink }} pointerEvents="none" opacity={0.34}>
                    {isFull ? (
                      <circle
                        cx={cmd.cx}
                        cy={cmd.cy}
                        r={midR}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={0.8}
                        strokeDasharray="2 5"
                      />
                    ) : (
                      <path
                        d={`M ${sx.toFixed(1)} ${sy.toFixed(1)} A ${midR.toFixed(1)} ${midR.toFixed(1)} 0 ${large} 1 ${ex.toFixed(1)} ${ey.toFixed(1)}`}
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={0.8}
                        strokeDasharray="2 5"
                      />
                    )}
                    <path d={tickPaths.join(' ')} stroke="currentColor" strokeWidth={0.75} />
                    {stars.map((st, si) => (
                      <path
                        key={si}
                        d="M 0 -3.2 L 2.2 0 L 0 3.2 L -2.2 0 Z"
                        fill={surface}
                        stroke="currentColor"
                        strokeWidth={0.85}
                        transform={`translate(${st.x.toFixed(1)}, ${st.y.toFixed(1)}) rotate(${st.deg.toFixed(1)})`}
                      />
                    ))}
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
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => enterZone(cmd.zone_id, cmd.plain_summary, ui.canvas.moonStruct)}
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
                  >
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r} fill={discFill} stroke="currentColor" strokeWidth={2.0} />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 5} fill="none" stroke="currentColor" strokeWidth={0.9} />
                    {/* Crescent Moon emblem inside the Moon Struct medallion */}
                    <path
                      d={`M ${cmd.cx + cmd.r * 0.28} ${cmd.cy - cmd.r * 0.62} A ${cmd.r * 0.65} ${cmd.r * 0.65} 0 1 1 ${cmd.cx + cmd.r * 0.28} ${cmd.cy + cmd.r * 0.62} A ${cmd.r * 0.50} ${cmd.r * 0.50} 0 1 0 ${cmd.cx + cmd.r * 0.28} ${cmd.cy - cmd.r * 0.62} Z`}
                      fill="currentColor"
                      fillOpacity={0.22}
                      stroke="currentColor"
                      strokeWidth={0.9}
                    />
                    {renderInlineRunes(
                      `${cmd.id}:center`,
                      cmd.cx - 2,
                      cmd.cy,
                      cmd.title_tokens,
                      cmd.r * 1.18,
                      10.5,
                      c,
                      1.55,
                    )}
                    {cmd.member_lines.length > 0 &&
                      renderArcTokens(
                        `${cmd.id}:members`,
                        cmd.cx,
                        cmd.cy,
                        cmd.r - 11.5,
                        -Math.PI * 0.85,
                        Math.PI * 0.45,
                        cmd.member_lines.flatMap((ml, idx) =>
                          idx === 0
                            ? ml
                            : [
                                { key: 'punct.dot', kind: 'punct' as const, plain: '.' },
                                ...ml,
                              ],
                        ),
                        c,
                        7.5,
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
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => enterZone(cmd.zone_id, cmd.plain_sig, ui.canvas.constructor)}
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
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
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 5} fill="none" stroke="currentColor" strokeWidth={1.0} />
                    <circle cx={cmd.cx} cy={cmd.cy} r={cmd.r - 23} fill="none" stroke="currentColor" strokeWidth={0.9} strokeDasharray="4 3" />
                    <circle cx={cmd.cx} cy={cmd.cy} r={20} fill={discFill} stroke="currentColor" strokeWidth={1.2} />
                    {renderInlineRunes(
                      `${cmd.id}:seal`,
                      cmd.cx,
                      cmd.cy,
                      cmd.seal_tokens,
                      28,
                      8.5,
                      discInk,
                      1.6,
                    )}
                    {/* Constructor signature around outer rim of small circle */}
                    {renderArcTokens(
                      `${cmd.id}:hdr`,
                      cmd.cx,
                      cmd.cy,
                      cmd.r - 13.5,
                      -Math.PI * 0.85,
                      Math.PI * 0.85,
                      cmd.header_tokens,
                      c,
                      8.6,
                    )}
                    {/* Initialization statements inscribed along inner concentric rings (individually clickable!) */}
                    {(() => {
                      const count = cmd.line_arcs.length;
                      const maxR = cmd.r - 34;
                      const minR = 32;
                      const ringStep = count <= 1 ? 18 : Math.min(18, (maxR - minR) / Math.max(count - 1, 1));
                      return cmd.line_arcs.map(([lid, toks, plainLine], idx) => {
                        const lr = maxR - idx * ringStep;
                        if (lr < 27) return null;
                        const lineColor = zoneColor(lid, c);
                        const lineSel = selectedZoneId === lid;
                        const lineHov = hoveredZone === lid;
                        return (
                          <g
                            key={lid}
                            style={{ cursor: 'pointer' }}
                            onPointerDown={(e) => {
                              e.stopPropagation();
                              selectZone(lid);
                            }}
                            onPointerEnter={() => enterZone(lid, plainLine || ui.canvas.emptyLine, ui.canvas.constructorLine(idx + 1))}
                            onPointerLeave={() => leaveZone(lid)}
                          >
                            {/* Wide transparent hit ring so each constructor line is easy to click */}
                            <circle
                              cx={cmd.cx}
                              cy={cmd.cy}
                              r={lr}
                              fill="none"
                              stroke="transparent"
                              strokeWidth={Math.max(12, ringStep)}
                            />
                            <circle
                              cx={cmd.cx}
                              cy={cmd.cy}
                              r={lr}
                              fill="none"
                              stroke={lineColor}
                              strokeWidth={lineSel ? 1.5 : lineHov ? 1.1 : 0.55}
                              opacity={lineSel ? 0.95 : lineHov ? 0.78 : 0.42}
                            />
                            {toks.length > 0 ? (
                              renderArcTokens(lid, cmd.cx, cmd.cy, lr, -Math.PI * 0.72, Math.PI * 0.72, toks, lineColor, 8.2)
                            ) : (
                              <path
                                d={`M ${cmd.cx} ${cmd.cy - lr - 4} L ${cmd.cx + 4} ${cmd.cy - lr} L ${cmd.cx} ${cmd.cy - lr + 4} L ${cmd.cx - 4} ${cmd.cy - lr} Z`}
                                fill={lineSel ? lineColor : 'none'}
                                fillOpacity={lineSel ? 0.35 : 0}
                                stroke={lineColor}
                                strokeWidth={1.1}
                                pointerEvents="none"
                              />
                            )}
                          </g>
                        );
                      });
                    })()}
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
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() => enterZone(cmd.zone_id, cmd.plain_label, ui.canvas.method)}
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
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
                  </g>
                );
              }
              case 'core_emblem':
                return renderCoreEmblem(cmd);
              case 'arc_runes': {
                const c = zoneColor(cmd.zone_id, discInk);
                return (
                  <g
                    key={cmd.id}
                    style={{ cursor: 'pointer' }}
                    onPointerDown={(e) => {
                      e.stopPropagation();
                      selectZone(cmd.zone_id);
                    }}
                    onPointerEnter={() =>
                      enterZone(
                        cmd.zone_id,
                        cmd.plain_text,
                        cmd.plain_text.startsWith('invariant:') ? ui.canvas.coreInvariant : ui.canvas.core,
                      )
                    }
                    onPointerLeave={() => leaveZone(cmd.zone_id)}
                  >
                    {renderArcTokens(cmd.id, cmd.cx, cmd.cy, cmd.r, cmd.start_angle, cmd.end_angle, cmd.tokens, c, 9.5)}
                  </g>
                );
              }
              default:
                return null;
            }
  };

  return (
    <g pointerEvents={interactive ? undefined : 'none'}>
      {renderClassCommands(scene, animation, renderCommand)}
    </g>
  );
});

export const SkimaCircleRenderer: React.FC<SkimaCircleRendererProps> = ({
  scene,
  animation,
  glyphPack,
  inkTheme,
  selectedZoneId,
  activeZoneId,
  errorZoneIds,
  svgRef,
  onSelectZone,
  onJumpClass,
}) => {
  const [view, setView] = useState({ x: 0, y: 0, scale: 1 });
  const [hoverTip, setHoverTip] = useState<HoverTipInfo | null>(null);
  const [cursorPos, setCursorPos] = useState({ x: 0, y: 0 });
  const dragRef = useRef<{ startX: number; startY: number; origX: number; origY: number } | null>(
    null,
  );
  const containerRef = useRef<HTMLDivElement | null>(null);
  const surface = inkTheme === 'light' ? '#f7f6f2' : '#05070b';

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
    const rect = containerRef.current?.getBoundingClientRect();
    if (rect) {
      setCursorPos({ x: e.clientX - rect.left, y: e.clientY - rect.top });
    }
    const d = dragRef.current;
    if (!d) return;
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

  const containerW = containerRef.current?.clientWidth ?? 900;
  const containerH = containerRef.current?.clientHeight ?? 700;
  const tipLeft = Math.min(Math.max(12, cursorPos.x + 14), Math.max(12, containerW - 350));
  const tipTop = Math.min(Math.max(12, cursorPos.y + 16), Math.max(12, containerH - 72));

  return (
    <div
      ref={containerRef}
      className="canvas-viewport"
      style={{ background: surface }}
      onWheel={handleWheel}
      onPointerDown={handlePointerDownBg}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerLeave={() => setHoverTip(null)}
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

        <rect data-bg-rect="true" x={0} y={0} width={scene.width} height={scene.height} fill={surface} />

        <g
          data-viewport-transform="true"
          transform={`translate(${scene.center_x + view.x}, ${scene.center_y + view.y}) scale(${view.scale}) translate(${-scene.center_x}, ${-scene.center_y})`}
        >
          <g data-export-root="true">
            <ClassSceneContent
              scene={scene}
              animation={animation}
              glyphPack={glyphPack}
              inkTheme={inkTheme}
              selectedZoneId={selectedZoneId}
              activeZoneId={activeZoneId}
              errorZoneIds={errorZoneIds}
              interactive
              onSelectZone={onSelectZone}
              onJumpClass={onJumpClass}
              onHoverTip={setHoverTip}
            />
          </g>
        </g>
      </svg>

      {hoverTip && (
        <div className="hover-decipher-tooltip" style={{ left: tipLeft, top: tipTop }}>
          <div>{hoverTip.text}</div>
          {hoverTip.sub && <span className="hover-decipher-sub">{hoverTip.sub}</span>}
        </div>
      )}

      <div className="canvas-hud">
        <button type="button" onClick={() => setView({ x: 0, y: 0, scale: 1 })}>
          {ui.canvas.resetZoom(Math.round(view.scale * 100))}
        </button>
        <span className="hud-hint">
          {ui.canvas.keyboardHint}
        </span>
      </div>
    </div>
  );
};
