import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { FolderOpen, RotateCcw, X } from "lucide-react";
import { AppSettings } from "../types";
import { TranslationStrings } from "../i18n/types";

interface SettingsModalProps {
  t: TranslationStrings;
  settings: AppSettings;
  onSave: (next: AppSettings) => void;
  onClose: () => void;
}

export function SettingsModal({ t, settings, onSave, onClose }: SettingsModalProps) {
  const [defaultSaveDir, setDefaultSaveDir] = useState<string | null>(settings.defaultSaveDir);
  const [filenameSuffix, setFilenameSuffix] = useState<string>(
    settings.filenameSuffix ?? "_compressed",
  );
  const [overwriteExisting, setOverwriteExisting] = useState<boolean>(
    settings.overwriteExisting,
  );

  async function handleSelectFolder() {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: defaultSaveDir ?? undefined,
    });
    if (typeof selected === "string" && selected.length > 0) {
      setDefaultSaveDir(selected);
    }
  }

  function handleSave() {
    onSave({
      ...settings,
      defaultSaveDir,
      filenameSuffix: filenameSuffix.trim() || "_compressed",
      overwriteExisting,
    });
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h3>{t.settingsModalTitle}</h3>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t.close}>
            <X size={18} />
          </button>
        </div>

        <div className="settings-body">
          <div className="setting-group">
            <div className="setting-title">{t.settingsDefaultDirTitle}</div>
            <p className="setting-desc">{t.settingsDefaultDirDesc}</p>
            <div className="folder-box">
              <span className={!defaultSaveDir ? "unset" : ""}>
                {defaultSaveDir ?? t.defaultFolderNotSet}
              </span>
            </div>
            <div className="setting-row-actions">
              <button type="button" className="btn btn-secondary btn-sm" onClick={handleSelectFolder}>
                <FolderOpen size={15} />
                <span>{t.settingsSelectDir}</span>
              </button>
              {defaultSaveDir && (
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => setDefaultSaveDir(null)}
                >
                  <RotateCcw size={14} />
                  <span>{t.settingsClearDir}</span>
                </button>
              )}
            </div>
          </div>

          <div className="setting-group">
            <label className="setting-title" htmlFor="suffix-input">
              {t.settingsSuffixTitle}
            </label>
            <p className="setting-desc">{t.settingsSuffixDesc}</p>
            <input
              id="suffix-input"
              type="text"
              className="text-input"
              value={filenameSuffix}
              onChange={(e) => setFilenameSuffix(e.target.value)}
            />
          </div>

          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={overwriteExisting}
              onChange={(e) => setOverwriteExisting(e.target.checked)}
            />
            <span>{t.settingsOverwriteLabel}</span>
          </label>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn btn-secondary" onClick={onClose}>
            {t.cancel}
          </button>
          <button type="button" className="btn btn-primary" onClick={handleSave}>
            {t.settingsSaveButton}
          </button>
        </div>
      </div>
    </div>
  );
}
