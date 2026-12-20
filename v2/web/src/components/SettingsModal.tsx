import React from 'react';
import type { RunnerKind } from '../core/runner';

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
        aria-label="設定"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <div>
            <h2>⚙ 設定</h2>
            <p className="muted-note">magie IDE の表示テーマ・実行光速度・コンパイラを切り替えます。</p>
          </div>
          <button type="button" className="btn-ghost" onClick={onClose}>
            閉じる
          </button>
        </div>

        <div className="settings-body">
          {/* 1. Dark Mode Toggle */}
          <div className="setting-row">
            <div className="setting-info">
              <div className="setting-title">ダークモード</div>
              <div className="setting-desc">
                {darkMode ? 'ON: 漆黒キャンバス×白銀インク' : 'OFF: 白紙（羊皮紙）×墨黒インク'}
              </div>
            </div>
            <label className="toggle-switch" aria-label="ダークモード切替">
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
              <div className="setting-title">実行光速度</div>
              <div className="setting-desc">実行時の魔力トレース（ステップ光）の再生速度</div>
            </div>
            <select
              className="runner-select"
              value={traceSpeedId}
              onChange={(e) => onChangeTraceSpeed(e.target.value)}
              aria-label="実行光速度"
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
                <div className="setting-title">コンパイラ / 実行エンジン</div>
                <div className="setting-desc">
                  ブラウザ内蔵 WASM か、ローカル C99 Clang コンパイラを選択します
                </div>
              </div>
              <button type="button" className="mini-btn" onClick={onRecheckClang}>
                ↻ 接続確認
              </button>
            </div>

            <div className="compiler-options">
              <button
                type="button"
                className={`compiler-option ${runnerKind === 'wasm_interp' ? 'active' : ''}`}
                onClick={() => onChangeRunnerKind('wasm_interp')}
              >
                <div className="compiler-opt-title">WASM 内蔵（契約検証）</div>
                <div className="compiler-opt-sub">サーバー不要・不変条件チェック＆魔力トレース対応</div>
              </button>
              <button
                type="button"
                className={`compiler-option ${runnerKind === 'local_clang' ? 'active' : ''}`}
                onClick={() => onChangeRunnerKind('local_clang')}
              >
                <div className="compiler-opt-title">
                  Local Clang (C99)
                  <span className={`status-pill ${clangHealthy ? 'ok' : 'off'}`}>
                    {clangHealthy ? '接続済' : '未起動'}
                  </span>
                </div>
                <div className="compiler-opt-sub">
                  magie-runner (:3842) 経由でネイティブ C99 コンパイル実行
                </div>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
