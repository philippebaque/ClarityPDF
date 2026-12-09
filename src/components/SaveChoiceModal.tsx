import { FolderPlus, FileOutput, X } from "lucide-react";
import { TranslationStrings } from "../i18n/types";

interface SaveChoiceModalProps {
  t: TranslationStrings;
  onSetDefaultAndSave: () => void;
  onSaveOnce: () => void;
  onClose: () => void;
}

export function SaveChoiceModal({
  t,
  onSetDefaultAndSave,
  onSaveOnce,
  onClose,
}: SaveChoiceModalProps) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h3>{t.saveChoiceModalTitle}</h3>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t.cancel}>
            <X size={18} />
          </button>
        </div>

        <p className="modal-desc">{t.saveChoiceModalDesc}</p>

        <div className="choice-list">
          <button type="button" className="choice-card primary" onClick={onSetDefaultAndSave}>
            <div className="choice-icon">
              <FolderPlus size={22} />
            </div>
            <div className="choice-text">
              <div className="choice-title">{t.saveChoiceSetDefaultTitle}</div>
              <div className="choice-desc">{t.saveChoiceSetDefaultDesc}</div>
            </div>
          </button>

          <button type="button" className="choice-card" onClick={onSaveOnce}>
            <div className="choice-icon">
              <FileOutput size={22} />
            </div>
            <div className="choice-text">
              <div className="choice-title">{t.saveChoiceOnceTitle}</div>
              <div className="choice-desc">{t.saveChoiceOnceDesc}</div>
            </div>
          </button>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn btn-secondary" onClick={onClose}>
            {t.cancel}
          </button>
        </div>
      </div>
    </div>
  );
}
