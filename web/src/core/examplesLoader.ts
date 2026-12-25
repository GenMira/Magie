import { ui } from '../i18n';
import { resolvePublicAssetUrl } from './glyphPack';
import type { ExamplePresetMeta, ProjectPreset } from './types';
import { loadProjectFromSources } from './wasmBridge';

function isRelativePath(value: unknown): value is string {
  return typeof value === 'string' && !value.includes('\\') &&
    value.split('/').every((part) => part !== '' && part !== '.' && part !== '..');
}

function isExamplePresetMeta(value: unknown): value is ExamplePresetMeta {
  if (typeof value !== 'object' || value === null) return false;
  const { id, title, description, projectName, dir, files } = value as Record<string, unknown>;
  return typeof id === 'string' && id.trim() !== '' &&
    typeof title === 'string' && title.trim() !== '' &&
    typeof description === 'string' &&
    typeof projectName === 'string' && projectName.trim() !== '' &&
    isRelativePath(dir) &&
    Array.isArray(files) && files.length > 0 &&
    files.every((file) => isRelativePath(file) && file.endsWith('.magie'));
}

async function fetchExample(url: string): Promise<Response> {
  const response = await fetch(url, { cache: 'no-cache' });
  if (!response.ok) throw new Error(ui.app.exampleFetchError(url, response.status));
  return response;
}

export async function loadExampleManifest(
  url = resolvePublicAssetUrl('examples/manifest.json'),
): Promise<ExamplePresetMeta[]> {
  const response = await fetchExample(url);
  const manifest: unknown = await response.json();
  if (typeof manifest !== 'object' || manifest === null ||
      !('version' in manifest) || manifest.version !== '1' ||
      !('presets' in manifest) || !Array.isArray(manifest.presets) ||
      manifest.presets.length === 0 || !manifest.presets.every(isExamplePresetMeta)) {
    throw new Error(ui.app.exampleManifestInvalid(url));
  }
  return manifest.presets;
}

export async function loadExamplePreset(meta: ExamplePresetMeta): Promise<ProjectPreset> {
  const sources = await Promise.all(meta.files.map(async (id) => {
    const path = `${meta.dir}/${id}`.split('/').map(encodeURIComponent).join('/');
    const response = await fetchExample(resolvePublicAssetUrl(`examples/${path}`));
    return { id, source: await response.text() };
  }));
  const loaded = loadProjectFromSources(meta.projectName, sources);
  if (loaded.diagnostics.length > 0) {
    const details = loaded.diagnostics.map(({ file_id, line, message }) =>
      `${file_id}${line == null ? '' : `:${line}`}: ${message}`,
    ).join('\n');
    throw new Error(ui.app.exampleParseError(meta.title, details));
  }
  if (loaded.project.files.length === 0) {
    throw new Error(ui.app.exampleProjectEmpty(meta.title));
  }
  return { id: meta.id, title: meta.title, description: meta.description, project: loaded.project };
}
