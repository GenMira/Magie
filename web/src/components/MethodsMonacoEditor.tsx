/// <reference types="vite/client" />
import { useLayoutEffect, useMemo, useRef } from 'react';
import * as monaco from 'monaco-editor';
import editorWorker from 'monaco-editor/editor/editor.worker.js?worker';
import type { ClassFile, Diagnostic, GrimoireProject, MethodDef } from '../core/types';
import { formatMethodsBuffer, parseMethodsBuffer } from '../core/wasmBridge';
import { ui } from '../i18n';

(self as unknown as { MonacoEnvironment?: unknown }).MonacoEnvironment = {
  getWorker: () => new editorWorker(),
};

monaco.languages.register({ id: 'magie' });
monaco.languages.setLanguageConfiguration('magie', {
  comments: { lineComment: '//', blockComment: ['/*', '*/'] },
  brackets: [['{', '}'], ['[', ']'], ['(', ')']],
  autoClosingPairs: [
    { open: '{', close: '}', notIn: ['string', 'comment'] },
    { open: '[', close: ']', notIn: ['string', 'comment'] },
    { open: '(', close: ')', notIn: ['string', 'comment'] },
    { open: '"', close: '"', notIn: ['string', 'comment'] },
  ],
});

monaco.languages.setMonarchTokensProvider('magie', {
  keywords: [
    'public', 'private', 'static', 'func', 'var', 'if', 'else', 'for', 'in', 'while',
    'switch', 'case', 'default', 'return', 'break', 'continue', 'new', 'nil', 'true',
    'false', 'class', 'interface', 'enum',
  ],
  types: ['int', 'double', 'string', 'bool', 'void', 'err', 'List', 'Queue', 'Stack'],
  tokenizer: {
    root: [
      [/[a-zA-Z_]\w*/, { cases: { '@keywords': 'keyword', '@types': 'type', '@default': 'identifier' } }],
      [/@[a-zA-Z_]\w*/, 'annotation'],
      [/\/\/.*$/, 'comment'],
      [/\/\*/, 'comment', '@comment'],
      [/\$"/, 'string.quote', '@interpolated'],
      [/"/, 'string.quote', '@string'],
      [/\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/, 'number'],
      [/=>|\.\.=|\.\.|[=!<>]=|&&|\|\||[-+*/%]=|[-+*/%=!<>?:&|]/, 'operator'],
      [/[{}()[\]]/, '@brackets'],
      [/[.,;]/, 'delimiter'],
    ],
    comment: [
      [/\*\//, 'comment', '@pop'],
      [/[^*]+|\*/, 'comment'],
    ],
    string: [
      [/\\./, 'string.escape'],
      [/"/, 'string.quote', '@pop'],
      [/[^"\\]+|\\/, 'string'],
    ],
    interpolated: [
      [/\\./, 'string.escape'],
      [/\{/, 'interpolation', '@interpolation'],
      [/"/, 'string.quote', '@pop'],
      [/[^"\\{]+|\\/, 'string'],
    ],
    interpolation: [
      [/\{/, 'interpolation', '@push'],
      [/\}/, 'interpolation', '@pop'],
      { include: '@root' },
    ],
  },
});

monaco.editor.defineTheme('magie-dark', {
  base: 'vs-dark',
  inherit: true,
  rules: [
    { token: 'keyword', foreground: '7CE8FF' },
    { token: 'type', foreground: 'FFE49C' },
    { token: 'annotation', foreground: 'D8BFFF' },
    { token: 'interpolation', foreground: '7CE8FF', fontStyle: 'bold' },
    { token: 'operator', foreground: 'A8CDFF' },
    { token: 'string', foreground: 'A9DBAF' },
    { token: 'comment', foreground: '8F9EB8', fontStyle: 'italic' },
  ],
  colors: {
    'editor.background': '#0f1420',
    'editor.foreground': '#eef3ff',
    'editor.lineHighlightBackground': '#192335',
    'editor.selectionBackground': '#294768',
    'editorCursor.foreground': '#ffe49c',
    'editorError.foreground': '#ff6b7c',
  },
});

monaco.editor.defineTheme('magie-light', {
  base: 'vs',
  inherit: true,
  rules: [
    { token: 'keyword', foreground: '006781' },
    { token: 'type', foreground: '885400' },
    { token: 'annotation', foreground: '70438E' },
    { token: 'interpolation', foreground: '006781', fontStyle: 'bold' },
    { token: 'operator', foreground: '30567E' },
    { token: 'string', foreground: '377048' },
    { token: 'comment', foreground: '66675A', fontStyle: 'italic' },
  ],
  colors: {
    'editor.background': '#faf7ef',
    'editor.foreground': '#24221d',
    'editor.lineHighlightBackground': '#f1eadd',
    'editor.selectionBackground': '#d5e6eb',
    'editorCursor.foreground': '#885400',
    'editorError.foreground': '#bd2141',
  },
});

interface MethodsMonacoEditorProps {
  project: GrimoireProject;
  activeFile: ClassFile;
  selectedZoneId: string | null;
  inkTheme: 'dark' | 'light';
  diagnostics: Diagnostic[];
  autoFocusNonce: number;
  onUpdateFile: (updater: (file: ClassFile) => ClassFile) => void;
  onSelectZone: (zoneId: string) => void;
}

function zoneAtLine(methods: MethodDef[], line: number) {
  let enclosingMethod: MethodDef | undefined;
  for (const method of methods) {
    const bodyIndex = method.line_map?.indexOf(line) ?? -1;
    if (bodyIndex !== -1) return `${method.id}:L${bodyIndex + 1}`;
    if (method.source_start_line && method.source_start_line <= line) enclosingMethod = method;
  }
  return enclosingMethod?.id;
}

function lineForZone(methods: MethodDef[], zoneId: string) {
  const match = /:L(\d+)$/.exec(zoneId);
  if (zoneId.startsWith('buffer:')) return Number(match?.[1]);
  const methodId = match ? zoneId.slice(0, match.index) : zoneId;
  const method = methods.find((entry) => entry.id === methodId);
  if (!method?.source_start_line) return undefined;
  if (!match) {
    return method.parse_errors?.find((error) => error.zone_id === zoneId)?.line ?? method.source_start_line;
  }
  const bodyLine = Number(match[1]);
  return method.line_map?.[bodyLine - 1] || method.source_start_line + bodyLine;
}

export function MethodsMonacoEditor(props: MethodsMonacoEditorProps) {
  const { project, activeFile, selectedZoneId, inkTheme, diagnostics, autoFocusNonce } = props;
  const hostRef = useRef<HTMLDivElement>(null);
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const latest = useRef(props);
  const methodsRef = useRef(activeFile.methods);
  const orphanLines = useRef(new Set<number>());
  const lastEmittedText = useRef<string | null>(null);
  const cursorZone = useRef<string | null>(null);
  const focusNonce = useRef(autoFocusNonce);
  const syncing = useRef(false);

  function revealLine(line: number, fromCircle = false) {
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model) return;
    const lineNumber = Math.max(1, Math.min(line, model.getLineCount()));
    syncing.current = fromCircle;
    editor.revealLineInCenter(lineNumber);
    editor.setPosition({ lineNumber, column: model.getLineFirstNonWhitespaceColumn(lineNumber) || 1 });
    editor.focus();
    syncing.current = false;
  }

  useLayoutEffect(() => {
    monaco.editor.setTheme(inkTheme === 'dark' ? 'magie-dark' : 'magie-light');
  }, [inkTheme]);

  useLayoutEffect(() => {
    if (!hostRef.current) return;
    const model = monaco.editor.createModel('', 'magie');
    const editor = monaco.editor.create(hostRef.current, {
      model,
      automaticLayout: true,
      ariaLabel: ui.monaco.editorLabel,
      minimap: { enabled: false },
      tabSize: 4,
      scrollBeyondLastLine: false,
    });
    editorRef.current = editor;

    const selectAtLine = (line: number) => {
      if (syncing.current) return;
      const { selectedZoneId, onSelectZone } = latest.current;
      const zone = orphanLines.current.has(line) ? `buffer:L${line}` : zoneAtLine(methodsRef.current, line);
      if (zone && zone !== (cursorZone.current ?? selectedZoneId)) {
        cursorZone.current = zone;
        onSelectZone(zone);
      }
    };

    const contentListener = editor.onDidChangeModelContent(() => {
      if (syncing.current) return;
      const { project, activeFile, onUpdateFile } = latest.current;
      const nextText = model.getValue();
      const parsed = parseMethodsBuffer(project, activeFile.id, nextText);
      methodsRef.current = parsed.methods;
      orphanLines.current = new Set(parsed.errors.filter((error) => error.zone_id.startsWith('buffer:')).map((error) => error.line));
      lastEmittedText.current = nextText;
      onUpdateFile((file) => ({ ...file, methods_source: nextText, methods: parsed.methods }));
      // Monaco can finish moving the cursor after the model event.
      queueMicrotask(() => {
        if (editorRef.current !== editor || !editor.hasTextFocus()) return;
        const position = editor.getPosition();
        if (position) selectAtLine(position.lineNumber);
      });
    });
    const cursorListener = editor.onDidChangeCursorPosition(({ position }) => selectAtLine(position.lineNumber));

    return () => {
      contentListener.dispose();
      cursorListener.dispose();
      editor.dispose();
      model.dispose();
      editorRef.current = null;
      lastEmittedText.current = null;
    };
  }, []);

  useLayoutEffect(() => {
    latest.current = props;
  });

  const { onUpdateFile } = props;
  useLayoutEffect(() => {
    methodsRef.current = activeFile.methods;
    orphanLines.current = new Set(diagnostics.flatMap((diagnostic) => (
      diagnostic.file_id === activeFile.id && diagnostic.zone_id.startsWith('buffer:') && diagnostic.line
        ? [diagnostic.line]
        : []
    )));
    const model = editorRef.current?.getModel();
    if (!model) return;
    const text = activeFile.methods_source ?? formatMethodsBuffer(project, activeFile.id);
    if (text !== lastEmittedText.current && text !== model.getValue()) {
      syncing.current = true;
      model.setValue(text);
      syncing.current = false;
      lastEmittedText.current = null;
    }

    // Presets expressed only as IR need source locations before the first edit.
    if (activeFile.methods_source == null && text) {
      const { methods } = parseMethodsBuffer(project, activeFile.id, text);
      methodsRef.current = methods;
      lastEmittedText.current = text;
      onUpdateFile((file) => file.methods_source == null
        ? { ...file, methods_source: text, methods }
        : file);
    }
  }, [project, activeFile, diagnostics, onUpdateFile]);

  useLayoutEffect(() => {
    const fromCursor = cursorZone.current === selectedZoneId && focusNonce.current === autoFocusNonce;
    cursorZone.current = null;
    focusNonce.current = autoFocusNonce;
    if (fromCursor || !selectedZoneId) return;
    const line = lineForZone(methodsRef.current, selectedZoneId);
    if (line) revealLine(line, true);
  }, [selectedZoneId, autoFocusNonce]);

  const { messages, hasSyntaxErrors } = useMemo(() => {
    const syntaxErrors = activeFile.methods.flatMap((method) => method.parse_errors ?? []);
    const lineDiagnostics = diagnostics.filter(
      (diagnostic) => diagnostic.file_id === activeFile.id && (diagnostic.line ?? 0) > 0,
    );
    const messages = new Map<string, { line: number; message: string; severity: monaco.MarkerSeverity }>();
    for (const { line, message } of syntaxErrors) {
      messages.set(JSON.stringify([line, message]), { line, message, severity: monaco.MarkerSeverity.Error });
    }
    for (const { line, message, severity } of lineDiagnostics) {
      const key = JSON.stringify([line, message]);
      if (!line || messages.has(key)) continue;
      messages.set(key, {
        line,
        message,
        severity: severity === 'warning' ? monaco.MarkerSeverity.Warning : monaco.MarkerSeverity.Error,
      });
    }
    return {
      messages,
      hasSyntaxErrors: syntaxErrors.length > 0 || lineDiagnostics.some((diagnostic) => diagnostic.zone_id.startsWith('buffer:')),
    };
  }, [activeFile.id, activeFile.methods, diagnostics]);
  const errorLines = Array.from(messages.values())
    .filter((marker) => marker.severity === monaco.MarkerSeverity.Error)
    .map((marker) => marker.line);
  const firstErrorLine = errorLines.length ? Math.min(...errorLines) : undefined;

  useLayoutEffect(() => {
    const model = editorRef.current?.getModel();
    if (!model) return;
    const markers = Array.from(messages.values())
      .filter(({ line }) => line > 0 && line <= model.getLineCount())
      .map(({ line, message, severity }) => ({
        message,
        severity,
        startLineNumber: line,
        endLineNumber: line,
        startColumn: model.getLineFirstNonWhitespaceColumn(line) || 1,
        endColumn: Math.max(2, model.getLineMaxColumn(line)),
      }));
    monaco.editor.setModelMarkers(model, 'magie', markers);
  }, [messages]);

  const appendTemplate = () => {
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model) return;
    const names = new Set(methodsRef.current.map((method) => method.name));
    let n = methodsRef.current.length + 1;
    while (names.has(`spell${n}`)) n++;
    const signature = activeFile.kind === 'interface'
      ? `public func spell${n}()`
      : `public func (${activeFile.class_name} x) spell${n}() {\n    \n}`;
    const endLine = model.getLineCount();
    const endColumn = model.getLineMaxColumn(endLine);
    const separator = model.getValue() ? (endColumn === 1 ? '\n' : '\n\n') : '';
    const templateLine = endLine + separator.length;
    editor.pushUndoStop();
    editor.executeEdits('magie.template', [{
      range: new monaco.Range(endLine, endColumn, endLine, endColumn),
      text: separator + signature,
    }]);
    editor.pushUndoStop();
    revealLine(templateLine);
  };

  const format = () => {
    if (hasSyntaxErrors) return;
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model) return;
    const text = formatMethodsBuffer({
      ...project,
      files: project.files.map((file) => file.id === activeFile.id ? { ...file, methods_source: null } : file),
    }, activeFile.id);
    if (text === model.getValue()) return;
    editor.pushUndoStop();
    editor.executeEdits('magie.format', [{ range: model.getFullModelRange(), text }]);
    editor.pushUndoStop();
  };

  return (
    <div className="monaco-methods-wrap">
      <div className="monaco-methods-toolbar">
        <button className="mini-btn" type="button" onClick={appendTemplate}>{ui.monaco.addMethod}</button>
        <button className="mini-btn" type="button" onClick={format} disabled={hasSyntaxErrors}>{ui.monaco.format}</button>
        {firstErrorLine === undefined ? (
          <span className="methods-status" role="status">{ui.monaco.syntaxOk}</span>
        ) : (
          <button
            className="methods-status error"
            type="button"
            onClick={() => revealLine(firstErrorLine)}
          >
            {ui.monaco.errorCount(errorLines.length)}
          </button>
        )}
      </div>
      <div ref={hostRef} className="monaco-methods-editor" />
    </div>
  );
}
