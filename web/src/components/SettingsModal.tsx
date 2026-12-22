import React from 'react';
import type { RunnerKind } from '../core/runner';
import { ui } from '../i18n';

export interface TraceSpeedOption {
  readonly id: string;
  readonly label: string;
  readonly intervalMs: number;
  readonly stepBy: number;
}

interface SettingsModalProps {
  darkMode: boolean;
  onToggleDarkMode: (next: boolean) => void;
  traceSpeedId: string;
  traceSpeedPresets: readonly TraceSpeedOption[];
  onChangeTraceSpeed: (nextId: string) => void;
  runnerKind: RunnerKind;
  clangHealthy: boolean;
  onChangeRunnerKind: (next: RunnerKind) => void;
  onRecheckClang: () => void;
  onClose: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  darkMode,
  onToggleDarkMode,
  traceSpeedId,
  traceSpeedPresets,
  onChangeTraceSpeed,
  runnerKind,
  clangHealthy,
  onChangeRunnerKind,
  onRecheckClang,
  onClose,
}) => {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-panel settings-modal"
        role="dialog"
        aria-modal="true"
        aria-label={ui.settings.dialogLabel}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <div>
            <h2>{ui.settings.heading}</h2>
            <p className="muted-note">{ui.settings.description}</p>
          </div>
          <button type="button" className="btn-ghost" onClick={onClose}>
            {ui.settings.close}
          </button>
        </div>

        <div className="settings-body">
          {/* 1. Dark Mode Toggle */}
          <div className="setting-row">
            <div className="setting-info">
              <div className="setting-title">{ui.settings.darkMode}</div>
              <div className="setting-desc">
                {darkMode ? ui.settings.darkModeOn : ui.settings.darkModeOff}
              </div>
            </div>
            <label className="toggle-switch" aria-label={ui.settings.toggleDarkMode}>
              <input
                type="checkbox"
                checked={darkMode}
                onChange={(e) => onToggleDarkMode(e.target.checked)}
              />
              <span className="toggle-track">
                <span className="toggle-thumb" />
              </span>
            </label>
          </div>

          {/* 2. Execution Trace Light Speed */}
          <div className="setting-row">
            <div className="setting-info">
              <div className="setting-title">{ui.settings.traceSpeed}</div>
              <div className="setting-desc">{ui.settings.traceSpeedDescription}</div>
            </div>
            <select
              className="runner-select"
              value={traceSpeedId}
              onChange={(e) => onChangeTraceSpeed(e.target.value)}
              aria-label={ui.settings.traceSpeed}
            >
              {traceSpeedPresets.map((sp) => (
                <option key={sp.id} value={sp.id}>
                  {sp.label}
                </option>
              ))}
            </select>
          </div>

          {/* 3. Compiler / Execution Engine */}
          <div className="setting-block">
            <div className="setting-info-head">
              <div>
                <div className="setting-title">{ui.settings.engine}</div>
                <div className="setting-desc">
                  {ui.settings.engineDescription}
                </div>
              </div>
              <button type="button" className="mini-btn" onClick={onRecheckClang}>
                {ui.settings.recheck}
              </button>
            </div>

            <div className="compiler-options">
              <button
                type="button"
                className={`compiler-option ${runnerKind === 'wasm_interp' ? 'active' : ''}`}
                onClick={() => onChangeRunnerKind('wasm_interp')}
              >
                <div className="compiler-opt-title">{ui.settings.wasm}</div>
                <div className="compiler-opt-sub">{ui.settings.wasmDescription}</div>
              </button>
              <button
                type="button"
                className={`compiler-option ${runnerKind === 'local_clang' ? 'active' : ''}`}
                onClick={() => onChangeRunnerKind('local_clang')}
              >
                <div className="compiler-opt-title">
                  {ui.settings.clang}
                  <span className={`status-pill ${clangHealthy ? 'ok' : 'off'}`}>
                    {clangHealthy ? ui.settings.clangConnected : ui.settings.clangOffline}
                  </span>
                </div>
                <div className="compiler-opt-sub">
                  {ui.settings.clangDescription}
                </div>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
