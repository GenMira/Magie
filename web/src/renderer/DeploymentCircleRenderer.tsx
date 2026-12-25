import React, { useMemo, useRef, useState } from 'react';
import { resolveClassAnimation, type AnimationConfig } from '../core/animationConfig';
import type { GlyphPack } from '../core/glyphPack';
import type { DeployClassNode, DeploymentScene, GlyphToken } from '../core/types';
import { ui } from '../i18n';
import { ClassSceneContent, GlyphIcon, SpinGroup, renderHatchedTicks, type HoverTipInfo } from './SkimaCircleRenderer';

interface DeploymentCircleRendererProps {
  scene: DeploymentScene;
  animationConfig: AnimationConfig;
  glyphPack: GlyphPack;
  inkTheme: 'dark' | 'light';
  selectedFileId: string | null;
  activeFileId: string | null;
  activeZoneId: string | null;
  svgRef?: React.RefObject<SVGSVGElement | null>;
  onSelectClass: (fileId: string) => void;
  onOpenClass: (fileId: string) => void;
}

const EMPTY_SET = new Set<string>();

function quadPoint(
  x1: number,
  y1: number,
  cx: number,
  cy: number,
  x2: number,
  y2: number,
  t: number,
) {
  const mt = 1 - t;
  return {
    x: mt * mt * x1 + 2 * mt * t * cx + t * t * x2,
    y: mt * mt * y1 + 2 * mt * t * cy + t * t * y2,
    tx: 2 * mt * (cx - x1) + 2 * t * (x2 - cx),
    ty: 2 * mt * (cy - y1) + 2 * t * (y2 - cy),
  };
}

export const DeploymentCircleRenderer: React.FC<DeploymentCircleRendererProps> = ({
  scene,
  animationConfig,
  glyphPack,
  inkTheme,
  selectedFileId,
  activeFileId,
  activeZoneId,
  svgRef,
  onSelectClass,
  onOpenClass,
}) => {
  const [view, setView] = useState({ x: 0, y: 0, scale: 1 });
  const [animPaused, setAnimPaused] = useState(false);
  const [hoveredFileId, setHoveredFileId] = useState<string | null>(null);
  const [hoverTip, setHoverTip] = useState<HoverTipInfo | null>(null);
  const [cursorPos, setCursorPos] = useState({ x: 0, y: 0 });
  const dragRef = useRef<{ startX: number; startY: number; origX: number; origY: number } | null>(
    null,
  );
  const containerRef = useRef<HTMLDivElement | null>(null);

  const isLight = inkTheme === 'light';
  const ink = isLight ? '#101218' : '#f2f6ff';
  const surface = isLight ? '#f7f6f2' : '#05070b';
  // Bold SKIMA 3rd-image grand outer dark ring band!
  const grandBandFill = isLight ? '#141720' : '#0b101b';
  const grandBandInk = '#f4f7ff';
  const selColor = isLight ? '#b86e00' : '#ffe494';
  const actColor = isLight ? '#0077aa' : '#7aeaff';
  const grandOuterSpeed = animationConfig.enabled ? animationConfig.deployment.grandOuterRingDegPerSec : 0;
  const orbitSpeed = animationConfig.enabled ? animationConfig.deployment.planetOrbitDegPerSec : 0;
  const counterRotate = animationConfig.enabled
    && animationConfig.deployment.counterRotateClassUpright
    && Math.abs(orbitSpeed) >= 0.001;
  const entryNodes = scene.nodes.filter((node) => node.is_entry);
  const satelliteNodes = scene.nodes.filter((node) => !node.is_entry);
  const classAnimations = useMemo(
    () => new Map(scene.nodes.map((node) => [
      node.file_id,
      resolveClassAnimation(animationConfig, node.class_name, { isEntry: node.is_entry }),
    ])),
    [animationConfig, scene.nodes],
  );

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const f = e.deltaY < 0 ? 1.12 : 0.89;
    setView((v) => ({ ...v, scale: Math.max(0.35, Math.min(6.0, v.scale * f)) }));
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
    const fit = rect
      ? Math.min(rect.width / scene.width, rect.height / scene.height) * view.scale
      : 1;
    setView((v) => ({
      ...v,
      x: d.origX + (e.clientX - d.startX) / fit,
      y: d.origY + (e.clientY - d.startY) / fit,
    }));
  };

  const handlePointerUp = () => {
    dragRef.current = null;
  };

  // Pre-build grand outer ring continuous rune inscriptions (repeated symmetrically around 360°)
  const grandRimTokens = useMemo(() => {
    const base = scene.grand_banner_tokens;
    if (!base.length) return [];
    const sep: GlyphToken = { key: 'sep.section', kind: 'keyword', plain: '❖', uppercase: false };
    const sp: GlyphToken = { key: 'sym.space', kind: 'space', plain: ' ', uppercase: false };
    const unit = [sep, sp, ...base, sp];
    const grandMidR = (scene.grand_r_inner + scene.grand_r_outer) * 0.5;
    const circ = 2 * Math.PI * grandMidR;
    const estUnitPx = unit.length * 16.5;
    const reps = Math.max(2, Math.min(6, Math.round(circ / Math.max(estUnitPx, 200))));
    const out: GlyphToken[] = [];
    for (let i = 0; i < reps; i++) {
      out.push(...unit);
    }
    return out;
  }, [scene.grand_banner_tokens, scene.grand_r_inner, scene.grand_r_outer]);

  const grandMidR = (scene.grand_r_inner + scene.grand_r_outer) * 0.5;
  const grandBandW = scene.grand_r_outer - scene.grand_r_inner;

  const renderInlineRunes = (
    id: string,
    cx: number,
    cy: number,
    tokens: GlyphToken[],
    maxWidth: number,
    maxSize: number,
    color: string,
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
          return (
            <g key={`${id}:${i}`} transform={`translate(${x.toFixed(1)}, ${cy.toFixed(1)})`}>
              <GlyphIcon
                entry={glyphPack.glyphs[tok.key]}
                fallbackText={tok.plain}
                size={size}
                uppercase={tok.uppercase}
                strokeWidth={1.5}
              />
            </g>
          );
        })}
      </g>
    );
  };

  const renderCurveRunes = (
    id: string,
    x1: number,
    y1: number,
    cx: number,
    cy: number,
    x2: number,
    y2: number,
    tokens: GlyphToken[],
    color: string,
    fontSize: number,
  ) => {
    const visible = tokens.filter((t) => t.kind !== 'space');
    if (!visible.length) return null;
    const n = visible.length;
    return (
      <g style={{ color }} pointerEvents="none">
        {visible.map((tok, i) => {
          const t = 0.22 + (n === 1 ? 0.5 : i / (n - 1)) * 0.56;
          const pt = quadPoint(x1, y1, cx, cy, x2, y2, t);
          let deg = (Math.atan2(pt.ty, pt.tx) * 180) / Math.PI;
          if (deg > 90 || deg < -90) deg += 180;
          return (
            <g
              key={`${id}:${i}`}
              transform={`translate(${pt.x.toFixed(1)}, ${pt.y.toFixed(1)}) rotate(${deg.toFixed(1)})`}
            >
              <GlyphIcon
                entry={glyphPack.glyphs[tok.key]}
                fallbackText={tok.plain}
                size={fontSize}
                uppercase={tok.uppercase}
                strokeWidth={1.45}
              />
            </g>
          );
        })}
      </g>
    );
  };

  const renderStarburstSeal = (cx: number, cy: number, r: number, color: string) => {
    const spokes = 8;
    const pts: string[] = [];
    for (let i = 0; i < spokes * 2; i++) {
      const a = (i / (spokes * 2)) * Math.PI * 2 - Math.PI / 2;
      const rad = i % 2 === 0 ? r * 0.72 : r * 0.28;
      pts.push(`${(cx + rad * Math.cos(a)).toFixed(1)},${(cy + rad * Math.sin(a)).toFixed(1)}`);
    }
    return (
      <g style={{ color }} pointerEvents="none">
        <circle cx={cx} cy={cy} r={r} fill={surface} stroke="currentColor" strokeWidth={2.0} />
        <circle cx={cx} cy={cy} r={r - 4} fill="none" stroke="currentColor" strokeWidth={0.9} />
        <polygon points={pts.join(' ')} fill="currentColor" fillOpacity={0.18} stroke="currentColor" strokeWidth={1.1} />
        <circle cx={cx} cy={cy} r={r * 0.16} fill="currentColor" />
      </g>
    );
  };

  const renderClassNode = (node: DeployClassNode) => {
    const isAct = activeFileId === node.file_id;
    const isSel = selectedFileId === node.file_id;
    const isHov = hoveredFileId === node.file_id;
    const haloColor = isAct ? actColor : isSel ? selColor : isHov ? actColor : ink;
    return (
      <g
        key={node.file_id}
        style={{ cursor: 'pointer' }}
        filter={isAct || isSel ? 'url(#v2-glow)' : undefined}
        onPointerDown={(e) => {
          e.stopPropagation();
          onSelectClass(node.file_id);
        }}
        onDoubleClick={(e) => {
          e.stopPropagation();
          onOpenClass(node.file_id);
        }}
        onPointerEnter={() => {
          setHoveredFileId(node.file_id);
          setHoverTip({
            text: ui.deploy.qualifiedClassName(node.package, node.class_name),
            sub: node.is_entry
              ? ui.deploy.entryClass
              : ui.deploy.inheritanceLayer(node.depth),
          });
        }}
        onPointerLeave={() => {
          setHoveredFileId((cur) => (cur === node.file_id ? null : cur));
          setHoverTip(null);
        }}
      >
        {/* Clean opaque circular shield so polygon lines & arcs cleanly pass behind each class circle */}
        <circle
          cx={node.cx}
          cy={node.cy}
          r={node.radius}
          fill={surface}
          stroke={haloColor}
          strokeWidth={isAct || isSel ? 3.2 : isHov ? 2.4 : node.is_entry ? 2.6 : 1.6}
        />
        {/* Actual live v2 Class Magic Circle rendered inside at full fidelity! */}
        <g
          transform={`translate(${node.cx.toFixed(2)}, ${node.cy.toFixed(2)}) scale(${node.scale.toFixed(5)}) translate(${(-node.scene.center_x).toFixed(2)}, ${(-node.scene.center_y).toFixed(2)})`}
        >
          <ClassSceneContent
            scene={node.scene}
            animation={classAnimations.get(node.file_id)}
            glyphPack={glyphPack}
            inkTheme={inkTheme}
            selectedZoneId={null}
            activeZoneId={isAct ? activeZoneId : null}
            errorZoneIds={EMPTY_SET}
            interactive={false}
          />
        </g>
      </g>
    );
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
      onPointerLeave={() => {
        setHoveredFileId(null);
        setHoverTip(null);
      }}
    >
      <svg
        ref={svgRef}
        xmlns="http://www.w3.org/2000/svg"
        viewBox={`0 0 ${scene.width} ${scene.height}`}
        className={animPaused ? 'magic-svg magie-anim-paused' : 'magic-svg'}
      >
        <defs>
          <filter id="v2-glow" x="-40%" y="-40%" width="180%" height="180%">
            <feGaussianBlur stdDeviation="5.5" result="blur" />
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
            {/* Grand outer boundary seal */}
            <SpinGroup
              cx={scene.center_x}
              cy={scene.center_y}
              degPerSec={grandOuterSpeed}
              dataAnim="grand-outer-ring"
            >
              <g style={{ color: ink }}>
                {/* Outer hatched celestial scale */}
                <path
                  d={renderHatchedTicks(scene.center_x, scene.center_y, scene.grand_r_outer + 14, 180)}
                  stroke="currentColor"
                  strokeWidth={1.05}
                  opacity={0.7}
                />
                <circle
                  cx={scene.center_x}
                  cy={scene.center_y}
                  r={scene.grand_r_outer + 22}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth={1.1}
                  opacity={0.62}
                />
                {/* Thick solid dark calligraphic band */}
                <circle
                  cx={scene.center_x}
                  cy={scene.center_y}
                  r={grandMidR}
                  fill="none"
                  stroke={grandBandFill}
                  strokeWidth={grandBandW}
                />
                <circle
                  cx={scene.center_x}
                  cy={scene.center_y}
                  r={scene.grand_r_outer}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth={3.2}
                />
                <circle
                  cx={scene.center_x}
                  cy={scene.center_y}
                  r={scene.grand_r_inner}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth={2.4}
                />
                <circle
                  cx={scene.center_x}
                  cy={scene.center_y}
                  r={scene.grand_r_inner - 9}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth={0.95}
                  strokeDasharray="3 5"
                  opacity={0.72}
                />

                {/* Continuous high-contrast runes inscribed around the Grand Outer Ring */}
                <g style={{ color: grandBandInk }} pointerEvents="none">
                  {grandRimTokens.map((tok, i) => {
                    if (tok.kind === 'space') return null;
                    const a = -Math.PI / 2 + (i / Math.max(grandRimTokens.length, 1)) * Math.PI * 2;
                    const x = scene.center_x + grandMidR * Math.cos(a);
                    const y = scene.center_y + grandMidR * Math.sin(a);
                    const deg = (a * 180) / Math.PI + 90;
                    const isSep = tok.key === 'sep.section';
                    return (
                      <g
                        key={`grand:${i}`}
                        transform={`translate(${x.toFixed(1)}, ${y.toFixed(1)}) rotate(${deg.toFixed(1)})`}
                      >
                        <GlyphIcon
                          entry={glyphPack.glyphs[tok.key]}
                          fallbackText={tok.plain}
                          size={isSep ? 22 : 14.5}
                          uppercase={tok.uppercase}
                          strokeWidth={isSep ? 1.7 : 1.5}
                        />
                      </g>
                    );
                  })}
                </g>

                {/* Symmetric Starburst Rim Seals placed along the Grand Outer Ring */}
                {scene.grand_rim_angles.map((a, idx) => {
                  const rx = scene.center_x + grandMidR * Math.cos(a);
                  const ry = scene.center_y + grandMidR * Math.sin(a);
                  return <g key={`rimseal:${idx}`}>{renderStarburstSeal(rx, ry, 25, ink)}</g>;
                })}
              </g>
            </SpinGroup>

            {/* 2. SYMMETRIC ORBITAL RINGS */}
            {scene.orbit_rings.map((ring) => (
              <circle
                key={ring.id}
                cx={scene.center_x}
                cy={scene.center_y}
                r={ring.r}
                fill="none"
                stroke={ink}
                strokeWidth={ring.stroke_width}
                strokeDasharray={ring.dashed ? '4 6' : undefined}
                opacity={ring.opacity}
                pointerEvents="none"
              />
            ))}

            <SpinGroup
              cx={scene.center_x}
              cy={scene.center_y}
              degPerSec={orbitSpeed}
              dataAnim="planet-orbit"
            >
              {/* Dashed arcs connecting sibling subclasses */}
              {(scene.crown_arcs || []).map((ca) => {
                const span = ca.end_angle - ca.start_angle;
                if (span <= 0.01) return null;
                const large = span > Math.PI ? 1 : 0;
                const d = `M ${(ca.cx + ca.orbit_r * Math.cos(ca.start_angle)).toFixed(1)} ${(ca.cy + ca.orbit_r * Math.sin(ca.start_angle)).toFixed(1)} A ${ca.orbit_r.toFixed(1)} ${ca.orbit_r.toFixed(1)} 0 ${large} 1 ${(ca.cx + ca.orbit_r * Math.cos(ca.end_angle)).toFixed(1)} ${(ca.cy + ca.orbit_r * Math.sin(ca.end_angle)).toFixed(1)}`;
                return (
                  <path
                    key={ca.id}
                    d={d}
                    fill="none"
                    stroke={ink}
                    strokeWidth={1.45}
                    strokeDasharray="6 6"
                    opacity={0.72}
                    pointerEvents="none"
                  />
                );
              })}

              {/* 3. CIRCUMSCRIBED POLYGON / STAR-POLYGON BACKBONE */}
              {scene.polygon_edges.map((edge) => {
                const dx = edge.x2 - edge.x1;
                const dy = edge.y2 - edge.y1;
                const len = Math.hypot(dx, dy) || 1;
                const px = -dy / len;
                const py = dx / len;
                const w = edge.is_thick ? 7.5 : 3.2;
                return (
                  <g key={edge.id} style={{ color: ink }} pointerEvents="none">
                    <line
                      x1={edge.x1 + px * w}
                      y1={edge.y1 + py * w}
                      x2={edge.x2 + px * w}
                      y2={edge.y2 + py * w}
                      stroke="currentColor"
                      strokeWidth={edge.is_thick ? 1.85 : 1.0}
                      opacity={edge.is_thick ? 0.88 : 0.56}
                    />
                    <line
                      x1={edge.x1 - px * w}
                      y1={edge.y1 - py * w}
                      x2={edge.x2 - px * w}
                      y2={edge.y2 - py * w}
                      stroke="currentColor"
                      strokeWidth={edge.is_thick ? 1.85 : 1.0}
                      opacity={edge.is_thick ? 0.88 : 0.56}
                    />
                    {edge.is_thick && (
                      <line
                        x1={edge.x1}
                        y1={edge.y1}
                        x2={edge.x2}
                        y2={edge.y2}
                        stroke="currentColor"
                        strokeWidth={0.7}
                        strokeDasharray="3 5"
                        opacity={0.45}
                      />
                    )}
                  </g>
                );
              })}

              {/* 4. INHERITANCE RADIAL BEAMS (`extends`) & SWEEPING CALL ARCS (`uses`) */}
              {scene.links.map((lk) => {
                const isActiveLink =
                  activeFileId !== null &&
                  (lk.from_file_id === activeFileId || lk.to_file_id === activeFileId);
                const isSelLink =
                  selectedFileId !== null &&
                  (lk.from_file_id === selectedFileId || lk.to_file_id === selectedFileId);
                const c = isActiveLink ? actColor : isSelLink ? selColor : ink;
                const dCurve = `M ${lk.x1.toFixed(1)} ${lk.y1.toFixed(1)} Q ${lk.ctrl_x.toFixed(1)} ${lk.ctrl_y.toFixed(1)} ${lk.x2.toFixed(1)} ${lk.y2.toFixed(1)}`;

                if (lk.kind === 'extends') {
                  const dx = lk.x2 - lk.x1;
                  const dy = lk.y2 - lk.y1;
                  const len = Math.hypot(dx, dy) || 1;
                  const px = -dy / len;
                  const py = dx / len;
                  const w = 8.5;
                  const beamPoly = `${(lk.x1 + px * w).toFixed(1)},${(lk.y1 + py * w).toFixed(1)} ${(lk.x2 + px * w).toFixed(1)},${(lk.y2 + py * w).toFixed(1)} ${(lk.x2 - px * w).toFixed(1)},${(lk.y2 - py * w).toFixed(1)} ${(lk.x1 - px * w).toFixed(1)},${(lk.y1 - py * w).toFixed(1)}`;
                  return (
                    <g
                      key={lk.id}
                      style={{ color: c }}
                      filter={isActiveLink || isSelLink ? 'url(#v2-glow)' : undefined}
                      pointerEvents="none"
                    >
                      {/* Clean opaque backing ribbon so piercing `extends` beams read crisply over the Grand Outer Ring */}
                      <polygon points={beamPoly} fill={surface} fillOpacity={0.9} stroke="none" />
                      <line
                        x1={lk.x1 + px * w}
                        y1={lk.y1 + py * w}
                        x2={lk.x2 + px * w}
                        y2={lk.y2 + py * w}
                        stroke="currentColor"
                        strokeWidth={2.0}
                      />
                      <line
                        x1={lk.x1 - px * w}
                        y1={lk.y1 - py * w}
                        x2={lk.x2 - px * w}
                        y2={lk.y2 - py * w}
                        stroke="currentColor"
                        strokeWidth={2.0}
                      />
                      {renderCurveRunes(lk.id, lk.x1, lk.y1, lk.ctrl_x, lk.ctrl_y, lk.x2, lk.y2, lk.tokens, c, 9.5)}
                    </g>
                  );
                }

                // Sweeping astrolabe orbital arc (`uses` / `import`)
                return (
                  <g
                    key={lk.id}
                    style={{ color: c }}
                    filter={isActiveLink || isSelLink ? 'url(#v2-glow)' : undefined}
                    opacity={isActiveLink || isSelLink ? 0.96 : 0.72}
                    pointerEvents="none"
                  >
                    <path
                      d={dCurve}
                      fill="none"
                      stroke={surface}
                      strokeWidth={14}
                      strokeOpacity={0.78}
                    />
                    <path
                      d={dCurve}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth={isActiveLink || isSelLink ? 2.4 : 1.4}
                    />
                    <path
                      d={dCurve}
                      fill="none"
                      stroke="currentColor"
                      strokeWidth={0.85}
                      strokeDasharray="3 4"
                      opacity={0.75}
                    />
                    {renderCurveRunes(lk.id, lk.x1, lk.y1, lk.ctrl_x, lk.ctrl_y, lk.x2, lk.y2, lk.tokens, c, 9.5)}
                  </g>
                );
              })}

              {/* 5. AUXILIARY STDLIB SEALS & PEARL ORBS */}
              {scene.aux_orbs.map((orb) => (
                <g
                  key={orb.id}
                  style={{ color: ink, cursor: orb.label ? 'default' : undefined }}
                  onPointerEnter={() => {
                    if (orb.label) setHoverTip({ text: orb.label, sub: ui.deploy.stdlibSeal });
                  }}
                  onPointerLeave={() => setHoverTip(null)}
                >
                  <circle
                    cx={orb.cx}
                    cy={orb.cy}
                    r={orb.r}
                    fill={grandBandFill}
                    stroke="currentColor"
                    strokeWidth={orb.r > 20 ? 2.2 : 1.4}
                  />
                  {orb.r > 20 && (
                    <circle
                      cx={orb.cx}
                      cy={orb.cy}
                      r={orb.r - 5.5}
                      fill="none"
                      stroke={grandBandInk}
                      strokeWidth={0.9}
                      opacity={0.8}
                    />
                  )}
                  {renderInlineRunes(
                    orb.id,
                    orb.cx,
                    orb.cy,
                    orb.tokens,
                    orb.r * 1.45,
                    orb.r > 20 ? 11 : 9,
                    grandBandInk,
                  )}
                </g>
              ))}

              {satelliteNodes.map((node) => (
                counterRotate ? (
                  <SpinGroup
                    key={node.file_id}
                    cx={node.cx}
                    cy={node.cy}
                    degPerSec={-orbitSpeed}
                    dataAnim="planet-counter-rotate"
                  >
                    {renderClassNode(node)}
                  </SpinGroup>
                ) : renderClassNode(node)
              ))}
            </SpinGroup>

            {entryNodes.map(renderClassNode)}
          </g>
        </g>
      </svg>

      {hoverTip && (
        <div className="hover-decipher-tooltip" style={{ left: tipLeft, top: tipTop }}>
          <div>{hoverTip.text}</div>
          {hoverTip.sub && <span className="hover-decipher-sub">{hoverTip.sub}</span>}
        </div>
      )}

      <div className="canvas-hud" onPointerDown={(e) => e.stopPropagation()}>
        <button type="button" onClick={() => setView({ x: 0, y: 0, scale: 1 })}>
          {ui.deploy.resetZoom(Math.round(view.scale * 100))}
        </button>
        {animationConfig.enabled && (
          <button type="button" onClick={() => setAnimPaused((paused) => !paused)}>
            {animPaused ? ui.deploy.resumeAnimation : ui.deploy.pauseAnimation}
          </button>
        )}
        <span className="hud-hint">
          {ui.deploy.hint}
        </span>
      </div>
    </div>
  );
};
