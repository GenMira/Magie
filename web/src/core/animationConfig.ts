import { resolvePublicAssetUrl } from './glyphPack';

export interface HexagramRandomConfig {
  enabled: boolean;
  minDegPerSec: number;
  maxDegPerSec: number;
  randomizeDirection: boolean;
  seed: number | null;
}

export interface ClassSpinOverrides {
  outerRingDegPerSec?: number;
  hexagramDegPerSec?: number;
  hexagramUpDegPerSec?: number | null;
  constructorSpinDegPerSec?: number;
  coreEmblemDegPerSec?: number;
  moonSpinDegPerSec?: number;
}

export interface DeploymentAnimationConfig {
  grandOuterRingDegPerSec: number;
  planetOrbitDegPerSec: number;
  counterRotateClassUpright: boolean;
  entryOuterRingDegPerSec: number;
  outerRingDegPerSec: number;
  hexagramDegPerSec: number;
  hexagramUpDegPerSec: number | null;
  hexagramRandom: HexagramRandomConfig;
  constructorSpinDegPerSec: number;
  coreEmblemDegPerSec: number;
  moonSpinDegPerSec: number;
}

export interface AnimationConfig {
  version: string;
  notes?: string;
  enabled: boolean;
  animateSingleClassView: boolean;
  deployment: DeploymentAnimationConfig;
  classOverrides: Record<string, ClassSpinOverrides>;
}

export interface ResolvedClassAnimation {
  enabled: boolean;
  outerRingDegPerSec: number;
  hexagramDownDegPerSec: number;
  hexagramUpDegPerSec: number;
  constructorSpinDegPerSec: number;
  coreEmblemDegPerSec: number;
  moonSpinDegPerSec: number;
}

export const DEFAULT_ANIMATION_CONFIG: AnimationConfig = {
  version: '1',
  notes: '全体描画（Deployment）の回転アニメーション速度設定。単位は degPerSec（度/秒）。正の値で時計回り（CW）、負の値で反時計回り（CCW）、0 で停止します。hexagramRandom.enabled が true の場合、各クラスの芒星は [minDegPerSec, maxDegPerSec] の範囲でクラスごとにランダム速度になります（seed: null で起動ごとに乱数、数値指定で固定シード）。',
  enabled: true,
  animateSingleClassView: false,
  deployment: {
    grandOuterRingDegPerSec: -2.5,
    planetOrbitDegPerSec: 6.0,
    counterRotateClassUpright: false,
    entryOuterRingDegPerSec: 4.5,
    outerRingDegPerSec: 0.0,
    hexagramDegPerSec: 12.0,
    hexagramUpDegPerSec: null,
    hexagramRandom: {
      enabled: true,
      minDegPerSec: 6.0,
      maxDegPerSec: 22.0,
      randomizeDirection: true,
      seed: null,
    },
    constructorSpinDegPerSec: -18.0,
    coreEmblemDegPerSec: 0.0,
    moonSpinDegPerSec: 0.0,
  },
  classOverrides: {
    Main: {
      constructorSpinDegPerSec: 16.0,
    },
  },
};

const SESSION_HEXAGRAM_SEED = Math.floor(Math.random() * 0x100000000) >>> 0;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value);
}

function normalizeClassSpinOverrides(raw: Record<string, unknown>): ClassSpinOverrides {
  const overrides: ClassSpinOverrides = {};
  const {
    outerRingDegPerSec,
    hexagramDegPerSec,
    hexagramUpDegPerSec,
    constructorSpinDegPerSec,
    coreEmblemDegPerSec,
    moonSpinDegPerSec,
  } = raw;
  if (isFiniteNumber(outerRingDegPerSec)) overrides.outerRingDegPerSec = outerRingDegPerSec;
  if (isFiniteNumber(hexagramDegPerSec)) overrides.hexagramDegPerSec = hexagramDegPerSec;
  if (hexagramUpDegPerSec === null || isFiniteNumber(hexagramUpDegPerSec)) {
    overrides.hexagramUpDegPerSec = hexagramUpDegPerSec;
  }
  if (isFiniteNumber(constructorSpinDegPerSec)) overrides.constructorSpinDegPerSec = constructorSpinDegPerSec;
  if (isFiniteNumber(coreEmblemDegPerSec)) overrides.coreEmblemDegPerSec = coreEmblemDegPerSec;
  if (isFiniteNumber(moonSpinDegPerSec)) overrides.moonSpinDegPerSec = moonSpinDegPerSec;
  return overrides;
}

function normalizeHexagramRandom(raw: unknown): HexagramRandomConfig {
  const random = isRecord(raw) ? raw : {};
  const defaults = DEFAULT_ANIMATION_CONFIG.deployment.hexagramRandom;
  const min = isFiniteNumber(random.minDegPerSec) ? random.minDegPerSec : defaults.minDegPerSec;
  const max = isFiniteNumber(random.maxDegPerSec) ? random.maxDegPerSec : defaults.maxDegPerSec;

  return {
    enabled: typeof random.enabled === 'boolean' ? random.enabled : defaults.enabled,
    minDegPerSec: Math.max(0, Math.min(min, max)),
    maxDegPerSec: Math.max(0, min, max),
    randomizeDirection: typeof random.randomizeDirection === 'boolean'
      ? random.randomizeDirection
      : defaults.randomizeDirection,
    seed: isFiniteNumber(random.seed) ? random.seed : null,
  };
}

export function normalizeAnimationConfig(raw: unknown): AnimationConfig {
  const config = isRecord(raw) ? raw : {};
  const deployment = isRecord(config.deployment) ? config.deployment : {};
  const defaults = DEFAULT_ANIMATION_CONFIG;
  const classSpins = normalizeClassSpinOverrides(deployment);
  const overrides = isRecord(config.classOverrides) ? config.classOverrides : defaults.classOverrides;
  const classOverrides = Object.fromEntries<ClassSpinOverrides>(
    Object.entries(overrides).flatMap(([name, value]) =>
      isRecord(value) ? [[name, normalizeClassSpinOverrides(value)]] : [],
    ),
  );

  return {
    version: typeof config.version === 'string' ? config.version : defaults.version,
    notes: typeof config.notes === 'string' ? config.notes : defaults.notes,
    enabled: typeof config.enabled === 'boolean' ? config.enabled : defaults.enabled,
    animateSingleClassView: typeof config.animateSingleClassView === 'boolean'
      ? config.animateSingleClassView
      : defaults.animateSingleClassView,
    deployment: {
      grandOuterRingDegPerSec: isFiniteNumber(deployment.grandOuterRingDegPerSec)
        ? deployment.grandOuterRingDegPerSec
        : defaults.deployment.grandOuterRingDegPerSec,
      planetOrbitDegPerSec: isFiniteNumber(deployment.planetOrbitDegPerSec)
        ? deployment.planetOrbitDegPerSec
        : defaults.deployment.planetOrbitDegPerSec,
      counterRotateClassUpright: typeof deployment.counterRotateClassUpright === 'boolean'
        ? deployment.counterRotateClassUpright
        : defaults.deployment.counterRotateClassUpright,
      entryOuterRingDegPerSec: isFiniteNumber(deployment.entryOuterRingDegPerSec)
        ? deployment.entryOuterRingDegPerSec
        : defaults.deployment.entryOuterRingDegPerSec,
      outerRingDegPerSec: classSpins.outerRingDegPerSec ?? defaults.deployment.outerRingDegPerSec,
      hexagramDegPerSec: classSpins.hexagramDegPerSec ?? defaults.deployment.hexagramDegPerSec,
      hexagramUpDegPerSec: classSpins.hexagramUpDegPerSec === undefined
        ? defaults.deployment.hexagramUpDegPerSec
        : classSpins.hexagramUpDegPerSec,
      hexagramRandom: normalizeHexagramRandom(deployment.hexagramRandom),
      constructorSpinDegPerSec: classSpins.constructorSpinDegPerSec ?? defaults.deployment.constructorSpinDegPerSec,
      coreEmblemDegPerSec: classSpins.coreEmblemDegPerSec ?? defaults.deployment.coreEmblemDegPerSec,
      moonSpinDegPerSec: classSpins.moonSpinDegPerSec ?? defaults.deployment.moonSpinDegPerSec,
    },
    classOverrides,
  };
}

export async function loadAnimationConfig(url = resolvePublicAssetUrl('config/animation-config.json')): Promise<AnimationConfig> {
  try {
    const response = await fetch(url, { cache: 'no-cache' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return normalizeAnimationConfig(await response.json());
  } catch (error) {
    console.warn(`Could not load animation config from ${url}. Using defaults.`, error);
    return DEFAULT_ANIMATION_CONFIG;
  }
}

function seededUnitPair(seed: number, key: string): [number, number] {
  const input = `${seed}:${key}`;
  // Hash the seed and class name with FNV-1a to initialize Mulberry32.
  let state = 0x811c9dc5;
  for (let i = 0; i < input.length; i++) {
    state = Math.imul(state ^ input.charCodeAt(i), 0x01000193);
  }

  const next = () => {
    state = (state + 0x6d2b79f5) | 0;
    let value = Math.imul(state ^ (state >>> 15), state | 1);
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
    return ((value ^ (value >>> 14)) >>> 0) / 0x100000000;
  };

  return [next(), next()];
}

export function resolveClassAnimation(
  config: AnimationConfig,
  className: string,
  options?: { isEntry?: boolean },
): ResolvedClassAnimation {
  if (!config.enabled) {
    return {
      enabled: false,
      outerRingDegPerSec: 0,
      hexagramDownDegPerSec: 0,
      hexagramUpDegPerSec: 0,
      constructorSpinDegPerSec: 0,
      coreEmblemDegPerSec: 0,
      moonSpinDegPerSec: 0,
    };
  }

  const { deployment, classOverrides } = config;
  const override = Object.hasOwn(classOverrides, className) ? classOverrides[className] : undefined;
  const { hexagramRandom } = deployment;
  let hexagramDownDegPerSec = override?.hexagramDegPerSec ?? deployment.hexagramDegPerSec;
  if (override?.hexagramDegPerSec === undefined && hexagramRandom.enabled) {
    const [uSpeed, uDir] = seededUnitPair(hexagramRandom.seed ?? SESSION_HEXAGRAM_SEED, className);
    const min = Math.abs(hexagramRandom.minDegPerSec);
    const max = Math.abs(hexagramRandom.maxDegPerSec);
    const lo = Math.min(min, max);
    const hi = Math.max(min, max);
    const magnitude = lo + uSpeed * (hi - lo);
    const counterClockwise = hexagramRandom.randomizeDirection ? uDir < 0.5 : deployment.hexagramDegPerSec < 0;
    hexagramDownDegPerSec = (Math.round(magnitude * 100) / 100) * (counterClockwise ? -1 : 1);
  }
  const hexagramUp = override?.hexagramUpDegPerSec === undefined
    ? deployment.hexagramUpDegPerSec
    : override.hexagramUpDegPerSec;

  return {
    enabled: true,
    outerRingDegPerSec: override?.outerRingDegPerSec
      ?? (options?.isEntry ? deployment.entryOuterRingDegPerSec : deployment.outerRingDegPerSec),
    hexagramDownDegPerSec,
    hexagramUpDegPerSec: hexagramUp ?? hexagramDownDegPerSec,
    constructorSpinDegPerSec: override?.constructorSpinDegPerSec ?? deployment.constructorSpinDegPerSec,
    coreEmblemDegPerSec: override?.coreEmblemDegPerSec ?? deployment.coreEmblemDegPerSec,
    moonSpinDegPerSec: override?.moonSpinDegPerSec ?? deployment.moonSpinDegPerSec,
  };
}
