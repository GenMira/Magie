import React from 'react';
import type { ClassFile } from '../core/types';

interface EditorTabsProps {
  openFileIds: string[];
  activeFileId: string;
  files: ClassFile[];
  onSelectTab: (fileId: string) => void;
  onCloseTab: (fileId: string) => void;
}

export const EditorTabs: React.FC<EditorTabsProps> = ({
  openFileIds,
  activeFileId,
  files,
  onSelectTab,
  onCloseTab,
}) => {
  return (
    <div className="editor-tabs">
      {openFileIds.map((fid) => {
        const f = files.find((x) => x.id === fid);
        if (!f) return null;
        const active = fid === activeFileId;
        return (
          <div
            key={fid}
            className={`editor-tab ${active ? 'active' : ''}`}
            onClick={() => onSelectTab(fid)}
          >
            <span className="tab-sigil">{f.is_entry ? '▶' : '✦'}</span>
            <span className="tab-title">{f.class_name}.circle</span>
            <span className="tab-pkg">{f.package}</span>
            {openFileIds.length > 1 && (
              <button
                type="button"
                className="tab-close"
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(fid);
                }}
                aria-label={`Close ${f.class_name}.circle`}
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
