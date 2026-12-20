import React from 'react';
import type { ClassFile } from '../core/types';

interface EditorTabsProps {
  openFileIds: string[];
  activeFileId: string;
  viewMode: 'class' | 'deploy';
  files: ClassFile[];
  onSelectTab: (fileId: string) => void;
  onSelectDeploy: () => void;
  onCloseTab: (fileId: string) => void;
}

export const EditorTabs: React.FC<EditorTabsProps> = ({
  openFileIds,
  activeFileId,
  viewMode,
  files,
  onSelectTab,
  onSelectDeploy,
  onCloseTab,
}) => {
  return (
    <div className="editor-tabs">
      <div
        className={`editor-tab deploy-tab ${viewMode === 'deploy' ? 'active' : ''}`}
        onClick={onSelectDeploy}
        title="全クラスを統合した大魔法陣（術式展開ビュー）"
      >
        <span className="tab-sigil">✡</span>
        <span className="tab-title">術式展開</span>
        <span className="tab-pkg">ALL ({files.length})</span>
      </div>

      {openFileIds.map((fid) => {
        const f = files.find((x) => x.id === fid);
        if (!f) return null;
        const active = viewMode === 'class' && fid === activeFileId;
        return (
          <div
            key={fid}
            className={`editor-tab ${active ? 'active' : ''}`}
            onClick={() => onSelectTab(fid)}
          >
            <span className="tab-sigil">{f.is_entry ? '▶' : '✦'}</span>
            <span className="tab-title">{f.class_name}.magie</span>
            <span className="tab-pkg">{f.package}</span>
            {openFileIds.length > 1 && (
              <button
                type="button"
                className="tab-close"
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(fid);
                }}
                aria-label={`Close ${f.class_name}.magie`}
              >
                ×
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
};
