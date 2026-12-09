import {
  CheckCircle2,
  FolderCog,
  Loader2,
  Save,
  ShieldAlert,
  Sparkles,
  FileCheck2,
  ExternalLink,
  X,
} from "lucide-react";
import {
  AppSettings,
  CompressionPresetId,
  CompressionResultSummary,
  PdfFileInfo,
  SaveResult,
} from "../types";
import { formatBytes, formatTemplate } from "../i18n";
import { TranslationStrings } from "../i18n/types";

const PRESET_ORDER: CompressionPresetId[] = ["lossless", "high", "balanced", "compact"];

interface CompressionPanelProps {
  t: TranslationStrings;
  fileInfo: PdfFileInfo;
  selectedPreset: CompressionPresetId;
  results: Partial<Record<CompressionPresetId, CompressionResultSummary>>;
  loadingPresets: Partial<Record<CompressionPresetId, boolean>>;
  settings: AppSettings;
  isSaving: boolean;
  lastSaveResult: SaveResult | null;
  onSelectPreset: (preset: CompressionPresetId) => void;
  onSavePrimary: () => void;
  onSaveAs: () => void;
  onOpenSettings: () => void;
  onRevealSaved: (path: string) => void;
  onDismissSaveResult: () => void;
}

export function CompressionPanel({
  t,
  fileInfo,
  selectedPreset,
  results,
  loadingPresets,
  settings,
  isSaving,
  lastSaveResult,
  onSelectPreset,
  onSavePrimary,
  onSaveAs,
  onOpenSettings,
  onRevealSaved,
  onDismissSaveResult,
}: CompressionPanelProps) {
  return (
    <aside className="sidebar-panel">
      {/* Original document & size before compression */}
      <section className="card source-card">
        <div className="section-label">{t.originalFile}</div>
        <div className="file-name" title={fileInfo.originalPath}>
          {fileInfo.fileName}
        </div>
        <div className="source-size-row">
          <span className="source-size-label">{t.sizeBeforeCompression}</span>
          <span className="source-size-value">{formatBytes(fileInfo.originalSize)}</span>
        </div>
        <div className="source-meta-tags">
          <span className="meta-chip">
            {formatTemplate(t.pagesCount, { count: fileInfo.pageCount })}
          </span>
          <span className="meta-chip">
            {formatTemplate(t.imagesCount, { count: fileInfo.imageCount })}
          </span>
        </div>
        <div className="source-sharpness-note">
          <CheckCircle2 size={14} />
          <span>
            {fileInfo.hasVectorText ? t.vectorTextPreserved : t.scannedOnlyNote}
          </span>
        </div>
      </section>

      {/* Compression levels */}
      <section className="presets-section">
        <div className="section-header">
          <h2>{t.compressionLevelsTitle}</h2>
          <p>{t.compressionLevelsSubtitle}</p>
        </div>

        <div className="readability-banner">
          <ShieldAlert size={15} />
          <span>{t.readabilityGuarantee}</span>
        </div>

        <div className="preset-list">
          {PRESET_ORDER.map((presetId) => {
            const meta = t.presets[presetId];
            const summary = results[presetId];
            const isLoading = Boolean(loadingPresets[presetId]);
            const isSelected = selectedPreset === presetId;

            return (
              <button
                key={presetId}
                type="button"
                className={`preset-card ${isSelected ? "selected" : ""}`}
                onClick={() => onSelectPreset(presetId)}
              >
                <div className="preset-card-top">
                  <div className="preset-title-group">
                    <span className="preset-title">{meta.title}</span>
                    {presetId === "balanced" && (
                      <span className="badge badge-recommended">
                        <Sparkles size={11} />
                        {t.recommended}
                      </span>
                    )}
                  </div>
                  <span className="badge badge-dpi">{meta.dpiLabel}</span>
                </div>

                <p className="preset-subtitle">{meta.subtitle}</p>

                <div className="preset-metrics">
                  {isLoading && !summary ? (
                    <span className="preset-loading">
                      <Loader2 size={14} className="spin" />
                      <span>{t.calculating}</span>
                    </span>
                  ) : summary ? (
                    <>
                      <div className="metric-block">
                        <span className="metric-label">{t.achievedSize}</span>
                        <span className="metric-value">
                          {formatBytes(summary.compressedSize)}
                        </span>
                      </div>
                      <div className="metric-block metric-right">
                        <span className="metric-label">{t.compressionRate}</span>
                        <span
                          className={`metric-ratio ${
                            summary.alreadyOptimized ? "neutral" : "positive"
                          }`}
                        >
                          {summary.alreadyOptimized
                            ? t.alreadyOptimal
                            : `-${summary.compressionRatioPercent.toFixed(1)}%`}
                        </span>
                      </div>
                    </>
                  ) : null}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Save section */}
      <section className="card save-card">
        <div className="save-folder-row">
          <div className="save-folder-info">
            <span className="section-label">{t.defaultFolderLabel}</span>
            <span
              className={`save-folder-path ${!settings.defaultSaveDir ? "unset" : ""}`}
              title={settings.defaultSaveDir ?? undefined}
            >
              {settings.defaultSaveDir ?? t.defaultFolderNotSet}
            </span>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={onOpenSettings}
            title={t.changeFolder}
          >
            <FolderCog size={15} />
            <span>{t.changeFolder}</span>
          </button>
        </div>

        <div className="save-actions">
          <button
            type="button"
            className="btn btn-primary btn-full"
            disabled={isSaving || Boolean(loadingPresets[selectedPreset])}
            onClick={onSavePrimary}
          >
            {isSaving ? <Loader2 size={16} className="spin" /> : <Save size={16} />}
            <span>{isSaving ? t.saving : t.saveButton}</span>
          </button>

          <button
            type="button"
            className="btn btn-secondary btn-full"
            disabled={isSaving || Boolean(loadingPresets[selectedPreset])}
            onClick={onSaveAs}
          >
            <span>{t.saveAsButton}</span>
          </button>
        </div>

        {lastSaveResult && (
          <div className="save-toast">
            <div className="save-toast-header">
              <div className="save-toast-title">
                <FileCheck2 size={16} />
                <span>{t.saveSuccessTitle}</span>
              </div>
              <button
                type="button"
                className="icon-btn"
                onClick={onDismissSaveResult}
                aria-label={t.dismiss}
              >
                <X size={14} />
              </button>
            </div>
            <div className="save-toast-path" title={lastSaveResult.savedPath}>
              {lastSaveResult.savedPath}
            </div>
            <button
              type="button"
              className="btn btn-ghost btn-sm reveal-btn"
              onClick={() => onRevealSaved(lastSaveResult.savedPath)}
            >
              <ExternalLink size={13} />
              <span>{t.revealInFolder}</span>
            </button>
          </div>
        )}
      </section>
    </aside>
  );
}
