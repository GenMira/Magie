import React from 'react';
import type { ClassFile } from '../core/types';
import { ui } from '../i18n';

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
        title={ui.tabs.deployTitle}
      >
        <span className="tab-sigil">{ui.tabs.deploySigil}</span>
        <span className="tab-title">{ui.tabs.deploy}</span>
        <span className="tab-pkg">{ui.tabs.deployFileCount(files.length)}</span>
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
            <span className="tab-sigil">{f.is_entry ? ui.tabs.entrySigil : ui.tabs.fileSigil}</span>
            <span className="tab-title">{ui.planes.fileName(f.class_name)}</span>
            <span className="tab-pkg">{f.package}</span>
            {openFileIds.length > 1 && (
              <button
                type="button"
                className="tab-close"
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(fid);
                }}
                aria-label={ui.tabs.closeFile(f.class_name)}
              >
                {ui.tabs.closeGlyph}
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
};
