import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { accessSync, constants } from 'node:fs';
import { mkdtemp, readFile, realpath, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import lsp from '../lspClient.js';

const { MagieLspClient } = lsp;
const extensionDir = fileURLToPath(new URL('..', import.meta.url));
const readJson = async (file) => JSON.parse(await readFile(path.join(extensionDir, file), 'utf8'));

const manifest = await readJson('package.json');
assert.equal(manifest.name, 'magie-lang');
assert.equal(manifest.displayName, 'magie Language & Magic Circle');
assert.equal(manifest.version, '0.3.0');
assert.equal(manifest.publisher, 'magie');
assert.equal(manifest.engines.vscode, '^1.85.0');
assert.equal(manifest.main, './extension.js');
assert.deepEqual(manifest.dependencies ?? {}, {});

const commands = ['openPreview', 'run', 'runInterp', 'exportSvg', 'restartLsp'].map((id) => 'magie.' + id);
assert.deepEqual(manifest.activationEvents, ['onLanguage:magie', ...commands.map((id) => 'onCommand:' + id)]);
assert.deepEqual(manifest.contributes.commands.map(({ command }) => command), commands);
assert.deepEqual(manifest.contributes.menus['editor/title'], commands.slice(0, 2).map((command) => ({
  command, when: 'resourceLangId == magie', group: 'navigation',
})));
const properties = manifest.contributes.configuration.properties;
assert.equal(properties['magie.binaryPath'].default, '');
assert.equal(properties['magie.previewTheme'].default, 'auto');
assert.deepEqual(properties['magie.previewTheme'].enum, ['auto', 'dark', 'light']);

const [language] = manifest.contributes.languages;
assert.equal(language.id, 'magie');
assert.deepEqual(language.aliases, ['magie', 'Magie']);
assert.deepEqual(language.extensions, ['.magie']);
assert.equal(language.configuration, './language-configuration.json');
const configuration = await readJson(language.configuration);
assert.deepEqual(configuration.comments, { lineComment: '//', blockComment: ['/*', '*/'] });
assert.deepEqual(configuration.brackets, [['{', '}'], ['[', ']'], ['(', ')']]);
assert(configuration.autoClosingPairs.some(({ open, close }) => open === '"' && close === '"'));
assert(configuration.surroundingPairs.some(([open, close]) => open === '"' && close === '"'));
const increaseIndent = new RegExp(configuration.indentationRules.increaseIndentPattern);
assert.match('if count / 2 > 0 { // ready', increaseIndent);
assert.doesNotMatch('println("{")', increaseIndent);
assert.match('  }', new RegExp(configuration.indentationRules.decreaseIndentPattern));

const [grammarContribution] = manifest.contributes.grammars;
assert.equal(grammarContribution.language, 'magie');
assert.equal(grammarContribution.scopeName, 'source.magie');
assert.equal(grammarContribution.path, './syntaxes/magie.tmLanguage.json');
assert.equal(grammarContribution.embeddedLanguages['meta.embedded.expression.magie'], 'magie');
const grammar = await readJson(grammarContribution.path);
assert.equal(grammar.scopeName, grammarContribution.scopeName);
for (const rule of ['comments', 'strings', 'annotations', 'keywords', 'types', 'numbers', 'operators']) {
  assert(grammar.repository[rule], 'Missing grammar rule: ' + rule);
  assert(grammar.patterns.some(({ include }) => include === '#' + rule));
}
function validatePatterns(rule) {
  if (rule.include?.startsWith('#')) assert(grammar.repository[rule.include.slice(1)], rule.include);
  for (const key of ['match', 'begin', 'end']) {
    if (rule[key]) new RegExp(rule[key]);
  }
  rule.patterns?.forEach(validatePatterns);
}
validatePatterns(grammar);
Object.values(grammar.repository).forEach(validatePatterns);
console.log('PASS manifest, language configuration, and TextMate grammar');

const exe = process.platform === 'win32' ? 'magie.exe' : 'magie';
const binary = ['release', 'debug'].map((profile) => path.resolve(extensionDir, '../target', profile, exe))
  .find((candidate) => {
    try {
      accessSync(candidate, constants.X_OK);
      return true;
    } catch {
      return false;
    }
  });
assert(binary, 'Build v2/target/release/magie or v2/target/debug/magie before running the smoke test');

const temp = await mkdtemp(path.join(tmpdir(), 'magie-vscode-'));
const redArc = /<path\b[^>]*\bd="[^"]* A [^"]*"[^>]*\bstroke="#e63956"/;
let client;
let diagnosticListener;
let stderr = '';

function diagnosticsAfter(uri, send) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      diagnosticListener = undefined;
      reject(new Error('Timed out waiting for diagnostics: ' + uri));
    }, 5000);
    diagnosticListener = (params) => {
      if (params.uri !== uri) return;
      clearTimeout(timer);
      diagnosticListener = undefined;
      resolve(params.diagnostics);
    };
    try {
      send();
    } catch (error) {
      clearTimeout(timer);
      diagnosticListener = undefined;
      reject(error);
    }
  });
}

try {
  const root = path.join(await realpath(temp), '魔法 学校');
  execFileSync(binary, ['new', root], { timeout: 5000 });
  const file = path.join(root, 'Student.magie');
  const uri = pathToFileURL(file).href;
  const rootUri = pathToFileURL(root).href;
  const text = await readFile(file, 'utf8');

  client = new MagieLspClient(binary, {
    cwd: root,
    onNotification(method, params) {
      if (method === 'textDocument/publishDiagnostics') diagnosticListener?.(params);
    },
    onStderr(chunk) { stderr += chunk; },
  });
  const initialized = await client.request('initialize', {
    processId: process.pid,
    rootUri,
    workspaceFolders: [{ uri: rootUri, name: '魔法 学校' }],
    capabilities: {},
  });
  assert.equal(initialized.capabilities.textDocumentSync, 1);
  assert.deepEqual(initialized.capabilities.completionProvider.triggerCharacters, ['.', '@']);
  client.notify('initialized', {});

  const opened = await diagnosticsAfter(uri, () => client.notify('textDocument/didOpen', {
    textDocument: { uri, languageId: 'magie', version: 1, text },
  }));
  assert.deepEqual(opened, []);
  console.log('PASS initialize and didOpen (0 diagnostics)');

  const broken = text
    .replace(': "Grade must be between 1 and 4"', ': 123')
    .replace(/\}\s*$/, '    public func (Student s) broken() int {\n        return 1 +\n    }\n}\n');
  assert.notEqual(broken, text);
  const changed = await diagnosticsAfter(uri, () => client.notify('textDocument/didChange', {
    textDocument: { uri, version: 2 },
    contentChanges: [{ text: broken }],
  }));
  const errors = changed.filter(({ severity }) => severity === 1);
  assert(errors.some(({ message }) => message.includes('不変条件の構文エラー')), JSON.stringify(changed));
  console.log('PASS unsaved didChange (' + errors.length + ' error diagnostics, including Japanese text)');

  const previews = await Promise.all(['class', 'deploy'].map((mode) =>
    client.request('magie/renderSvg', { uri, mode, light: mode === 'class' })));
  for (const [index, mode] of ['class', 'deploy'].entries()) {
    const result = previews[index];
    assert.equal(result.mode, mode);
    assert.equal(result.className, mode === 'class' ? 'Student' : null);
    assert(result.errorCount >= errors.length);
    assert.match(result.svg, /<svg\b[^>]*\bviewBox="[^"]+"[^>]*>[\s\S]*<\/svg>\s*$/);
    assert.match(result.svg, mode === 'class' ? /#f7f6f2/ : /#05070b/);
    assert.match(result.svg, redArc);
    console.log('PASS ' + mode + ' SVG (red error arc, errorCount=' + result.errorCount + ')');
  }
  assert.equal(await readFile(file, 'utf8'), text);

  const stopped = await client.stop();
  assert.deepEqual(stopped, { code: 0, signal: null, error: undefined });
  assert.equal(stderr, '');
  console.log('PASS shutdown and exit (code 0, no stderr) using ' + path.relative(process.cwd(), binary));
} finally {
  await client?.stop();
  await rm(temp, { recursive: true, force: true });
}
