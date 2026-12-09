import { ArrowDownToLine, ExternalLink, LogOut, X } from "lucide-react";
import { formatTemplate } from "../i18n";
import { TranslationStrings } from "../i18n/types";

export interface UpdateAvailableInfo {
  currentVersion: string;
  latestVersion: string;
  downloadUrl: string;
}

interface UpdateModalProps {
  t: TranslationStrings;
  info: UpdateAvailableInfo;
  onOpenDownload: () => void;
  onQuitApp: () => void;
  onClose: () => void;
}

export function UpdateModal({
  t,
  info,
  onOpenDownload,
  onQuitApp,
  onClose,
}: UpdateModalProps) {
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div className="modal-title-with-icon">
            <ArrowDownToLine size={20} className="accent-icon" />
            <h3>{t.updateModalTitle}</h3>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t.close}>
            <X size={18} />
          </button>
        </div>

        <p className="modal-desc">
          {formatTemplate(t.updateAvailableText, {
            latest: `v${info.latestVersion}`,
            current: info.currentVersion,
          })}
        </p>

        <div className="update-url-box">
          <div className="update-url-label">{t.updateDownloadLabel}</div>
          <a
            href={info.downloadUrl}
            className="update-url-link"
            onClick={(e) => {
              e.preventDefault();
              onOpenDownload();
            }}
          >
            {info.downloadUrl}
          </a>
        </div>

        <div className="modal-footer update-modal-footer">
          <button type="button" className="btn btn-danger-outline" onClick={onQuitApp}>
            <LogOut size={15} />
            <span>{t.updateQuitButton}</span>
          </button>
          <div className="update-footer-right">
            <button type="button" className="btn btn-secondary" onClick={onClose}>
              {t.updateLaterButton}
            </button>
            <button type="button" className="btn btn-primary" onClick={onOpenDownload}>
              <ExternalLink size={15} />
              <span>{t.updateOpenDownloadButton}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
