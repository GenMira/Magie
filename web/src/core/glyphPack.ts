import { ui } from '../i18n';

export interface GlyphEntry {
  plain: string;
  name: string;
  unicode?: string;
  svgFile?: string;
  viewBox?: string;
  path?: string;
  scale?: number;
  /** Extracted raw inner SVG markup when loaded from external .svg file or user upload */
  svgInner?: string;
}

export interface GlyphPack {
  packName: string;
  version: string;
  notes?: string;
  defaultViewBox: string;
  glyphs: Record<string, GlyphEntry>;
}

const STORAGE_KEY = 'astral_circle_custom_glyphs_v1';

/** Extracts inner SVG markup and viewBox from any standalone SVG file string. */
export function parseStandaloneSvg(svgText: string): { viewBox: string; inner: string } | null {
  try {
    const parser = new DOMParser();
    const doc = parser.parseFromString(svgText, 'image/svg+xml');
    const svg = doc.querySelector('svg');
    if (!svg) return null;
    const vb =
      svg.getAttribute('viewBox') ||
      `0 0 ${svg.getAttribute('width') || '32'} ${svg.getAttribute('height') || '32'}`;
    // Normalize hardcoded black strokes so custom user SVGs render cleanly in white-on-black mode
    const raw = svg.innerHTML
      .replace(/stroke="#000(000)?"/gi, 'stroke="currentColor"')
      .replace(/stroke="black"/gi, 'stroke="currentColor"')
      .replace(/fill="#000(000)?"/gi, 'fill="currentColor"')
      .replace(/fill="black"/gi, 'fill="currentColor"');
    return { viewBox: vb, inner: raw };
  } catch {
    return null;
  }
}

export function resolvePublicAssetUrl(assetPath: string): string {
  if (/^(?:https?:|data:|blob:)/i.test(assetPath)) {
    return assetPath;
  }
  const base = import.meta.env.BASE_URL.endsWith('/')
    ? import.meta.env.BASE_URL
    : `${import.meta.env.BASE_URL}/`;
  return `${base}${assetPath.replace(/^\/+/, '')}`;
}

export async function loadGlyphPack(url = resolvePublicAssetUrl('glyphs/glyph-pack.json')): Promise<GlyphPack> {
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(ui.app.glyphPackLoadError(url));
  }
  const pack: GlyphPack = await resp.json();

  // Resolve any external svgFile entries in parallel
  const entries = Object.entries(pack.glyphs);
  await Promise.all(
    entries.map(async ([key, entry]) => {
      if (entry.svgFile) {
        try {
          const r = await fetch(resolvePublicAssetUrl(entry.svgFile));
          if (r.ok) {
            const txt = await r.text();
            const parsed = parseStandaloneSvg(txt);
            if (parsed) {
              pack.glyphs[key] = {
                ...entry,
                viewBox: parsed.viewBox,
                svgInner: parsed.inner,
              };
            }
          }
        } catch {
          // Gracefully fall back to inline `path`
        }
      }
    }),
  );

  // Merge any locally saved user overrides from localStorage
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved) {
      const overrides: Record<string, Partial<GlyphEntry>> = JSON.parse(saved);
      for (const [k, v] of Object.entries(overrides)) {
        if (pack.glyphs[k]) {
          pack.glyphs[k] = { ...pack.glyphs[k], ...v };
        } else {
          pack.glyphs[k] = {
            plain: v.plain || k,
            name: v.name || k,
            ...v,
          };
        }
      }
    }
  } catch {
    // Ignore storage errors
  }

  return pack;
}

export function saveGlyphOverride(key: string, patch: Partial<GlyphEntry>): void {
  try {
    const existing: Record<string, Partial<GlyphEntry>> = JSON.parse(
      localStorage.getItem(STORAGE_KEY) || '{}',
    );
    existing[key] = { ...(existing[key] || {}), ...patch };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(existing));
  } catch {
    // Ignore storage errors
  }
}

export function clearGlyphOverrides(): void {
  try {
    localStorage.removeItem(STORAGE_KEY);
  } catch {
    // Ignore
  }
}
