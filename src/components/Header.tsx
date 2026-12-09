import { HelpCircle, Settings, FileText, Globe, FolderOpen } from "lucide-react";
import { SupportedLanguage } from "../types";
import { LANGUAGE_OPTIONS } from "../i18n";
import { TranslationStrings } from "../i18n/types";

interface HeaderProps {
  t: TranslationStrings;
  language: SupportedLanguage;
  hasFile: boolean;
  onLanguageChange: (lang: SupportedLanguage) => void;
  onOpenFile: () => void;
  onOpenSettings: () => void;
  onOpenHelp: () => void;
}

export function Header({
  t,
  language,
  hasFile,
  onLanguageChange,
  onOpenFile,
  onOpenSettings,
  onOpenHelp,
}: HeaderProps) {
  return (
    <header className="app-header">
      <div className="brand">
        <div className="brand-icon" aria-hidden="true">
          <FileText size={20} />
        </div>
        <div>
          <div className="brand-name">{t.appName}</div>
          <div className="brand-tagline">{t.appTagline}</div>
        </div>
      </div>

      <div className="header-actions">
        {hasFile && (
          <button type="button" className="btn btn-secondary" onClick={onOpenFile}>
            <FolderOpen size={16} />
            <span>{t.changeFile}</span>
          </button>
        )}

        <label className="lang-picker" title={t.languageLabel}>
          <Globe size={15} />
          <select
            aria-label={t.languageLabel}
            value={language}
            onChange={(e) => onLanguageChange(e.target.value as SupportedLanguage)}
          >
            {LANGUAGE_OPTIONS.map((opt) => (
              <option key={opt.code} value={opt.code}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>

        <button
          type="button"
          className="btn btn-ghost"
          onClick={onOpenSettings}
          title={t.settings}
        >
          <Settings size={17} />
          <span>{t.settings}</span>
        </button>

        <button
          type="button"
          className="btn btn-help"
          onClick={onOpenHelp}
          title={t.help}
        >
          <HelpCircle size={17} />
          <span>{t.help}</span>
        </button>
      </div>
    </header>
  );
}
