'use strict';

const vscode = require('vscode');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFile } = require('node:child_process');
const { promisify } = require('node:util');
const { MagieLspClient } = require('./lspClient');

const execFileAsync = promisify(execFile);
const settings = () => vscode.workspace.getConfiguration('magie');
const workspaceFolders = () => (vscode.workspace.workspaceFolders ?? [])
  .filter(({ uri }) => uri.scheme === 'file');

let stopExtension;

function isMagie(document) {
  return document?.languageId === 'magie' && document.uri.scheme === 'file'
    && path.extname(document.uri.fsPath) === '.magie';
}

function resolveBinary(document) {
  const folder = document && vscode.workspace.getWorkspaceFolder(document.uri);
  const configured = vscode.workspace.getConfiguration('magie', document?.uri)
    .get('binaryPath', '').trim();
  if (configured) {
    const expanded = configured.replace(/^~(?=[\\/])/, os.homedir());
    return path.resolve(folder?.uri.fsPath ?? workspaceFolders()[0]?.uri.fsPath ?? '.', expanded);
  }

  const exe = process.platform === 'win32' ? 'magie.exe' : 'magie';
  const roots = new Set([folder, ...workspaceFolders()].filter(Boolean).map(({ uri }) => uri.fsPath));
  const candidates = [];
  for (const root of roots) {
    candidates.push(
      path.join(root, 'v2', 'target', 'release', exe),
      path.join(root, 'target', 'release', exe),
      path.join(root, 'v2', 'target', 'debug', exe),
    );
  }
  candidates.push(
    path.resolve(__dirname, '../target/release', exe),
    path.resolve(__dirname, '../target/debug', exe),
    path.join(os.homedir(), '.cargo', 'bin', exe),
  );
  return candidates.find((candidate) => {
    try {
      fs.accessSync(candidate, fs.constants.X_OK);
      return fs.statSync(candidate).isFile();
    } catch {
      return false;
    }
  }) ?? 'magie';
}

function range({ start, end }) {
  return new vscode.Range(start.line, start.character, end.line, end.character);
}

function markdown({ kind, value }) {
  return kind === 'markdown'
    ? new vscode.MarkdownString(value)
    : new vscode.MarkdownString().appendText(value);
}

const completionKinds = [
  'Text', 'Method', 'Function', 'Constructor', 'Field', 'Variable', 'Class', 'Interface',
  'Module', 'Property', 'Unit', 'Value', 'Enum', 'Keyword', 'Snippet', 'Color', 'File',
  'Reference', 'Folder', 'EnumMember', 'Constant', 'Struct', 'Event', 'Operator', 'TypeParameter',
];

function completionItem(item) {
  const completion = new vscode.CompletionItem(
    item.label, vscode.CompletionItemKind[completionKinds[item.kind - 1]],
  );
  completion.detail = item.detail;
  if (item.documentation) {
    completion.documentation = typeof item.documentation === 'string'
      ? item.documentation : markdown(item.documentation);
  }
  if (item.textEdit) {
    completion.range = range(item.textEdit.range);
    completion.insertText = item.textEdit.newText;
  } else {
    completion.insertText = item.insertText;
  }
  return completion;
}

function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection('magie');
  const output = vscode.window.createOutputChannel('magie Language Server');
  const selector = { language: 'magie' };
  let session;
  let restarting;
  let deactivating = false;
  let terminal;
  let preview;
  let previewTimer;
  let previewRevision = 0;

  function activeDocument() {
    const document = vscode.window.activeTextEditor?.document;
    return isMagie(document) ? document : undefined;
  }

  function startLsp() {
    const folders = workspaceFolders();
    const document = activeDocument() ?? preview?.document;
    const binary = resolveBinary(document);
    const current = { documents: new Set(), initialized: false, failed: false };
    const client = new MagieLspClient(binary, {
      onStderr: (chunk) => output.append(chunk),
      onExit: ({ code, signal, error }) => {
        if (session !== current || current.failed) return;
        failLsp(current, error ?? new Error('magie lsp exited (' + (signal || code) + ')'));
      },
      onNotification: (method, params) => {
        if (session !== current || method !== 'textDocument/publishDiagnostics') return;
        const severities = [
          vscode.DiagnosticSeverity.Error, vscode.DiagnosticSeverity.Warning,
          vscode.DiagnosticSeverity.Information, vscode.DiagnosticSeverity.Hint,
        ];
        const items = params.diagnostics.map((item) => {
          const diagnostic = new vscode.Diagnostic(range(item.range), item.message, severities[item.severity - 1]);
          diagnostic.source = item.source ?? 'magie';
          diagnostic.code = item.code;
          return diagnostic;
        });
        diagnostics.set(vscode.Uri.parse(params.uri), items);
      },
    });
    current.client = client;
    session = current;
    current.ready = client.request('initialize', {
      processId: process.pid,
      rootUri: folders[0]?.uri.toString() ?? null,
      workspaceFolders: folders.map(({ uri, name }) => ({ uri: uri.toString(), name })),
      capabilities: {},
    }).then(() => {
      if (session !== current) return;
      client.notify('initialized', {});
      current.initialized = true;
      for (const doc of vscode.workspace.textDocuments) openDocument(doc);
    }).catch((error) => {
      if (session === current && !current.failed) {
        failLsp(current, error);
        void client.stop();
      }
    });
    return current.ready;
  }

  function failLsp(current, error) {
    current.failed = true;
    diagnostics.clear();
    output.appendLine(error.message);
    void vscode.window.showErrorMessage('magie Language Server: ' + error.message);
    schedulePreview();
  }

  async function stopLsp() {
    const current = session;
    session = undefined;
    diagnostics.clear();
    await current?.client.stop();
  }

  function restartLsp() {
    restarting ??= (async () => {
      clearTimeout(previewTimer);
      ++previewRevision;
      await stopLsp();
      if (deactivating) return;
      await startLsp();
      schedulePreview();
    })().finally(() => { restarting = undefined; });
    return restarting;
  }

  function notify(method, params) {
    try {
      session.client.notify(method, params);
      return true;
    } catch (error) {
      output.appendLine(error.message);
      return false;
    }
  }

  function openDocument(document) {
    if (!session?.initialized || session.failed || !isMagie(document)) return;
    const uri = document.uri.toString();
    if (session.documents.has(uri)) return;
    if (notify('textDocument/didOpen', {
      textDocument: { uri, languageId: 'magie', version: document.version, text: document.getText() },
    })) session.documents.add(uri);
  }

  async function readySession() {
    if (restarting) await restarting;
    const current = session;
    await current?.ready;
    if (session === current && current?.initialized && !current.failed) return current;
  }

  async function query(method, document, position, token) {
    if (!isMagie(document)) return;
    const current = await readySession();
    if (!current || token.isCancellationRequested) return;
    try {
      const result = await current.client.request(method, {
        textDocument: { uri: document.uri.toString() },
        position: { line: position.line, character: position.character },
      });
      if (session === current && !token.isCancellationRequested) return result;
    } catch (error) {
      if (session === current) output.appendLine(error.message);
    }
  }

  function lightTheme() {
    const theme = settings().get('previewTheme', 'auto');
    if (theme !== 'auto') return theme === 'light';
    return [vscode.ColorThemeKind.Light, vscode.ColorThemeKind.HighContrastLight]
      .includes(vscode.window.activeColorTheme.kind);
  }

  function schedulePreview(delay = 0) {
    clearTimeout(previewTimer);
    const revision = ++previewRevision;
    if (preview?.ready) previewTimer = setTimeout(() => void renderPreview(revision), delay);
  }

  async function renderPreview(revision) {
    const target = preview;
    if (!target || revision !== previewRevision) return;
    const { panel, document, mode } = target;
    const light = target.light ?? lightTheme();
    const uri = document?.uri.toString();
    const reply = (message) => {
      if (preview === target && revision === previewRevision) {
        void panel.webview.postMessage({ ...message, uri, mode, light });
      }
    };

    if (!uri) {
      reply({ error: 'プレビューする .magie ファイルを開いてください。' });
      return;
    }
    const current = await readySession();
    if (revision !== previewRevision) return;
    if (!current) {
      reply({ error: 'magie Language Server に接続できません。' });
      return;
    }
    try {
      const result = await current.client.request('magie/renderSvg', { uri, mode, light });
      reply({
        title: mode === 'deploy' ? 'Deployment' : result.title,
        errorCount: result.errorCount,
        image: 'data:image/svg+xml;base64,' + Buffer.from(result.svg, 'utf8').toString('base64'),
      });
    } catch (error) {
      reply({ error: error.message });
    }
  }

  function openPreview() {
    const document = activeDocument() ?? preview?.document;
    if (!document) {
      void vscode.window.showInformationMessage('プレビューする .magie ファイルを開いてください。');
      return;
    }
    if (preview) {
      preview.document = document;
      preview.panel.reveal(preview.panel.viewColumn, true);
      schedulePreview();
      return;
    }

    const html = fs.readFileSync(path.join(__dirname, 'preview.html'), 'utf8');
    const panel = vscode.window.createWebviewPanel(
      'magie.preview', '魔法陣プレビュー',
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      { enableScripts: true, localResourceRoots: [] },
    );
    const target = { panel, document, mode: 'class', ready: false };
    preview = target;
    const messages = panel.webview.onDidReceiveMessage((message) => {
      switch (message.type) {
        case 'ready':
          target.ready = true;
          break;
        case 'mode':
          if (message.mode !== 'class' && message.mode !== 'deploy') return;
          target.mode = message.mode;
          break;
        case 'toggleTheme':
          target.light = !(target.light ?? lightTheme());
          break;
        default:
          return;
      }
      schedulePreview();
    });
    panel.onDidDispose(() => {
      messages.dispose();
      preview = undefined;
      schedulePreview();
    });
    panel.webview.html = html;
  }

  function cliTarget() {
    const document = activeDocument() ?? preview?.document;
    const folder = document ? vscode.workspace.getWorkspaceFolder(document.uri) : workspaceFolders()[0];
    const target = folder?.uri.fsPath ?? document?.uri.fsPath;
    if (target) return { target, document, cwd: folder?.uri.fsPath ?? path.dirname(target) };
    void vscode.window.showInformationMessage('magie プロジェクトまたは .magie ファイルを開いてください。');
  }

  function run(interp) {
    const source = cliTarget();
    if (!source) return;
    const windows = process.platform === 'win32';
    terminal ??= vscode.window.createTerminal({
      name: 'magie',
      cwd: source.cwd,
      shellPath: windows ? 'powershell.exe' : '/bin/sh',
    });
    const quote = (value) => "'" + value.replace(/'/g, windows ? "''" : "'\\''") + "'";
    const command = [quote(resolveBinary(source.document)), 'run', quote(source.target)];
    if (interp) command.push('--interp');
    terminal.show(true);
    terminal.sendText((windows ? '& ' : '') + command.join(' '));
  }

  async function exportSvg() {
    const source = cliTarget();
    if (!source) return;
    const name = path.basename(source.target, '.magie') + '.svg';
    const destination = await vscode.window.showSaveDialog({
      defaultUri: vscode.Uri.file(path.join(source.cwd, name)),
      filters: { SVG: ['svg'] },
      saveLabel: 'SVG を書き出す',
    });
    if (!destination) return;
    const args = ['svg', source.target, '-o', destination.fsPath];
    if (preview?.light ?? lightTheme()) args.push('--light');
    try {
      const { stdout } = await execFileAsync(resolveBinary(source.document), args, {
        cwd: source.cwd, windowsHide: true,
      });
      output.append(stdout);
      void vscode.window.showInformationMessage('SVG を書き出しました: ' + destination.fsPath);
    } catch (error) {
      output.appendLine(error.message);
      void vscode.window.showErrorMessage('SVG を書き出せませんでした: ' + (error.stderr?.trim() || error.message));
    }
  }

  context.subscriptions.push(
    diagnostics,
    output,
    vscode.workspace.onDidOpenTextDocument((document) => {
      openDocument(document);
      if (isMagie(document)) schedulePreview(120);
    }),
    vscode.workspace.onDidChangeTextDocument(({ document, contentChanges }) => {
      if (!isMagie(document) || !contentChanges.length) return;
      const uri = document.uri.toString();
      if (session?.documents.has(uri) && !session.failed) {
        notify('textDocument/didChange', {
          textDocument: { uri, version: document.version },
          contentChanges: [{ text: document.getText() }],
        });
      }
      schedulePreview(120);
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      const uri = document.uri.toString();
      if (session?.documents.has(uri) && !session.failed) {
        notify('textDocument/didSave', { textDocument: { uri }, text: document.getText() });
      }
      if (isMagie(document)) schedulePreview();
    }),
    vscode.workspace.onDidCloseTextDocument((document) => {
      const uri = document.uri.toString();
      if (session?.documents.delete(uri) && !session.failed) {
        notify('textDocument/didClose', { textDocument: { uri } });
      }
      if (preview?.document?.uri.toString() === uri) {
        preview.document = activeDocument() ?? vscode.window.visibleTextEditors
          .map((editor) => editor.document).find((candidate) => isMagie(candidate) && !candidate.isClosed);
        if (preview.document?.isClosed) preview.document = undefined;
      }
      if (isMagie(document)) schedulePreview();
    }),
    vscode.window.onDidChangeActiveTextEditor((editor) => {
      if (!preview || !isMagie(editor?.document)) return;
      preview.document = editor.document;
      schedulePreview();
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('magie.previewTheme') && preview) {
        preview.light = undefined;
        schedulePreview();
      }
    }),
    vscode.window.onDidChangeActiveColorTheme(() => schedulePreview()),
    vscode.window.onDidCloseTerminal((closed) => {
      if (terminal === closed) terminal = undefined;
    }),
    vscode.languages.registerCompletionItemProvider(selector, {
      async provideCompletionItems(document, position, token) {
        const result = await query('textDocument/completion', document, position, token);
        if (Array.isArray(result)) return result.map(completionItem);
        if (result) return new vscode.CompletionList(result.items.map(completionItem), result.isIncomplete);
      },
    }, '.', '@'),
    vscode.languages.registerHoverProvider(selector, {
      async provideHover(document, position, token) {
        const result = await query('textDocument/hover', document, position, token);
        if (result) return new vscode.Hover(markdown(result.contents), result.range && range(result.range));
      },
    }),
    vscode.languages.registerDefinitionProvider(selector, {
      async provideDefinition(document, position, token) {
        const result = await query('textDocument/definition', document, position, token);
        const location = (item) => new vscode.Location(vscode.Uri.parse(item.uri), range(item.range));
        if (Array.isArray(result)) return result.map(location);
        if (result) return location(result);
      },
    }),
    vscode.commands.registerCommand('magie.openPreview', openPreview),
    vscode.commands.registerCommand('magie.run', () => run(false)),
    vscode.commands.registerCommand('magie.runInterp', () => run(true)),
    vscode.commands.registerCommand('magie.exportSvg', exportSvg),
    vscode.commands.registerCommand('magie.restartLsp', restartLsp),
  );
  stopExtension = async () => {
    deactivating = true;
    preview?.panel.dispose();
    clearTimeout(previewTimer);
    terminal?.dispose();
    await (restarting ?? stopLsp());
    if (session) await stopLsp();
  };
  void startLsp();
}

function deactivate() {
  return stopExtension?.();
}

module.exports = { activate, deactivate };
