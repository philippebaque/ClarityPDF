import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { HelpCircle, ShieldCheck, X } from "lucide-react";
import { SupportedLanguage } from "../types";
import { TranslationStrings } from "../i18n/types";

const RELEASE_DATE_ISO = "2026-12-09T00:00:00";

interface HelpModalProps {
  t: TranslationStrings;
  language: SupportedLanguage;
  onClose: () => void;
}

export function HelpModal({ t, language, onClose }: HelpModalProps) {
  const [appVersion, setAppVersion] = useState<string>("0.1.0");

  useEffect(() => {
    getVersion()
      .then((v) => setAppVersion(v))
      .catch(() => {});
  }, []);

  const formattedDate = new Intl.DateTimeFormat(language, {
    year: "numeric",
    month: "long",
    day: "numeric",
  }).format(new Date(RELEASE_DATE_ISO));

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card modal-card-wide"
        role="dialog"
        aria-modal="true"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <div className="modal-title-with-icon">
            <HelpCircle size={20} className="accent-icon" />
            <h3>{t.helpModalTitle}</h3>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t.close}>
            <X size={18} />
          </button>
        </div>

        <p className="help-intro">{t.helpIntro}</p>

        <div className="help-sections">
          {t.helpSections.map((sec) => (
            <div key={sec.title} className="help-section-card">
              <h4>{sec.title}</h4>
              <p>{sec.body}</p>
            </div>
          ))}
        </div>

        <div className="help-about-card">
          <div className="help-about-row">
            <span className="help-about-label">{t.helpVersionLabel}</span>
            <span className="help-about-value">v{appVersion}</span>
          </div>
          <div className="help-about-row">
            <span className="help-about-label">{t.helpDateLabel}</span>
            <span className="help-about-value">{formattedDate}</span>
          </div>
          <div className="help-about-row">
            <span className="help-about-label">{t.helpCopyrightLabel}</span>
            <span className="help-about-value">
              © 2026 Philippe BAQUÉ —{" "}
              <a href="mailto:philippe@baque.fr" className="help-email-link">
                philippe@baque.fr
              </a>
            </span>
          </div>
        </div>

        <div className="modal-footer help-footer">
          <div className="privacy-pill">
            <ShieldCheck size={15} />
            <span>{t.privacyNote}</span>
          </div>
          <button type="button" className="btn btn-primary" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
