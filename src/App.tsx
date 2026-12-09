import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { AlertCircle, Loader2, X } from "lucide-react";

import {
  AppSettings,
  CompressionPresetId,
  CompressionResultSummary,
  PdfFileInfo,
  SaveResult,
  SupportedLanguage,
} from "./types";
import { TRANSLATIONS, detectInitialLanguage } from "./i18n";
import { Header } from "./components/Header";
import { DropZone } from "./components/DropZone";
import { CompressionPanel } from "./components/CompressionPanel";
import { PdfPreview } from "./components/PdfPreview";
import { SaveChoiceModal } from "./components/SaveChoiceModal";
import { SettingsModal } from "./components/SettingsModal";
import { HelpModal } from "./components/HelpModal";
import { UpdateAvailableInfo, UpdateModal } from "./components/UpdateModal";

const ALL_PRESETS: CompressionPresetId[] = ["lossless", "high", "balanced", "compact"];
const LATEST_RELEASE_API = "https://api.github.com/repos/philippebaque/ClarityPDF/releases/latest";
const RELEASES_PAGE_URL = "https://github.com/philippebaque/ClarityPDF/releases/latest";

function compareSemver(a: string, b: string): number {
  const parse = (v: string) =>
    v
      .replace(/^v/i, "")
      .split("-")[0]
      .split(".")
      .map((n) => parseInt(n, 10) || 0);
  const pa = parse(a);
  const pb = parse(b);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i++) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

export function App() {
  const [settings, setSettings] = useState<AppSettings>({
    defaultSaveDir: null,
    filenameSuffix: "_compressed",
    overwriteExisting: false,
    language: null,
  });
  const [language, setLanguage] = useState<SupportedLanguage>(detectInitialLanguage);

  const [fileInfo, setFileInfo] = useState<PdfFileInfo | null>(null);
  const [selectedPreset, setSelectedPreset] = useState<CompressionPresetId>("balanced");
  const [results, setResults] = useState<
    Partial<Record<CompressionPresetId, CompressionResultSummary>>
  >({});
  const [loadingPresets, setLoadingPresets] = useState<
    Partial<Record<CompressionPresetId, boolean>>
  >({});
  const [isOpening, setIsOpening] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [lastSaveResult, setLastSaveResult] = useState<SaveResult | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [showSaveChoice, setShowSaveChoice] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showHelp, setShowHelp] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateAvailableInfo | null>(null);

  const t = TRANSLATIONS[language];

  // Load persisted settings on startup
  useEffect(() => {
    invoke<AppSettings>("get_settings")
      .then((loaded) => {
        setSettings(loaded);
        if (loaded.language && loaded.language in TRANSLATIONS) {
          setLanguage(loaded.language);
        }
      })
      .catch(() => {});
  }, []);

  // Check GitHub Releases for a newer version on startup (silent if offline)
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const currentVersion = await getVersion().catch(() => "0.2.1");
        const res = await fetch(LATEST_RELEASE_API, {
          headers: { Accept: "application/vnd.github+json" },
        });
        if (!res.ok) return;
        const data = (await res.json()) as {
          tag_name?: string;
          html_url?: string;
          draft?: boolean;
          prerelease?: boolean;
        };
        if (cancelled || !data.tag_name || data.draft || data.prerelease) return;
        const latestVersion = data.tag_name.replace(/^v/i, "");
        if (compareSemver(latestVersion, currentVersion) > 0) {
          setUpdateInfo({
            currentVersion,
            latestVersion,
            downloadUrl: data.html_url || RELEASES_PAGE_URL,
          });
        }
      } catch {
        // Ignore network/offline failures silently
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // Close open modals on Escape
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setShowSaveChoice(false);
        setShowSettings(false);
        setShowHelp(false);
        setUpdateInfo(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const loadPdfFromPath = useCallback(async (path: string) => {
    if (!path.toLowerCase().endsWith(".pdf")) {
      setErrorMsg(TRANSLATIONS[language].errorInvalidFile);
      return;
    }

    setErrorMsg(null);
    setLastSaveResult(null);
    setIsOpening(true);

    try {
      const info = await invoke<PdfFileInfo>("open_pdf", { path });
      setFileInfo(info);
      setSelectedPreset("balanced");
      setResults({});
      setLoadingPresets({
        lossless: true,
        high: true,
        balanced: true,
        compact: true,
      });
      setIsOpening(false);

      // Compute all safe compression presets concurrently so each card shows real size & ratio
      await Promise.all(
        ALL_PRESETS.map(async (preset) => {
          try {
            const summary = await invoke<CompressionResultSummary>("compress_for_preset", {
              sessionId: info.sessionId,
              preset,
            });
            setResults((prev) => ({ ...prev, [preset]: summary }));
          } catch (err) {
            setErrorMsg(err instanceof Error ? err.message : String(err));
          } finally {
            setLoadingPresets((prev) => ({ ...prev, [preset]: false }));
          }
        }),
      );
    } catch (err) {
      setIsOpening(false);
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }, [language]);

  // Listen to native Tauri drag-and-drop events
  useEffect(() => {
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setIsDragging(true);
        } else if (event.payload.type === "leave") {
          setIsDragging(false);
        } else if (event.payload.type === "drop") {
          setIsDragging(false);
          const firstPdf = event.payload.paths.find((p) => p.toLowerCase().endsWith(".pdf"));
          if (firstPdf) {
            loadPdfFromPath(firstPdf);
          } else if (event.payload.paths.length > 0) {
            setErrorMsg(t.errorInvalidFile);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [loadPdfFromPath, t.errorInvalidFile]);

  async function handleChooseFile() {
    const selected = await openDialog({
      multiple: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (typeof selected === "string" && selected.length > 0) {
      await loadPdfFromPath(selected);
    }
  }

  async function handleLanguageChange(nextLang: SupportedLanguage) {
    setLanguage(nextLang);
    const updated = { ...settings, language: nextLang };
    setSettings(updated);
    invoke("save_settings", { settings: updated }).catch(() => {});
  }

  async function handleSaveSettings(nextSettings: AppSettings) {
    try {
      const saved = await invoke<AppSettings>("save_settings", {
        settings: { ...nextSettings, language },
      });
      setSettings(saved);
      setShowSettings(false);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }

  async function executeSaveToDir(dir: string) {
    if (!fileInfo) return;
    setIsSaving(true);
    setErrorMsg(null);
    try {
      const res = await invoke<SaveResult>("save_compressed_pdf", {
        sessionId: fileInfo.sessionId,
        preset: selectedPreset,
        destinationPath: null,
        targetDir: dir,
      });
      setLastSaveResult(res);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setIsSaving(false);
    }
  }

  async function executeSaveAs() {
    if (!fileInfo) return;
    const suffix = settings.filenameSuffix ?? "_compressed";
    const stem = fileInfo.fileName.replace(/\.pdf$/i, "");
    const defaultName = `${stem}${suffix}.pdf`;

    const chosen = await saveDialog({
      defaultPath: settings.defaultSaveDir
        ? `${settings.defaultSaveDir}/${defaultName}`
        : defaultName,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });

    if (!chosen) return;

    setIsSaving(true);
    setErrorMsg(null);
    try {
      const res = await invoke<SaveResult>("save_compressed_pdf", {
        sessionId: fileInfo.sessionId,
        preset: selectedPreset,
        destinationPath: chosen,
        targetDir: null,
      });
      setLastSaveResult(res);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setIsSaving(false);
    }
  }

  function handleSavePrimary() {
    if (!fileInfo) return;
    if (settings.defaultSaveDir) {
      executeSaveToDir(settings.defaultSaveDir);
    } else {
      setShowSaveChoice(true);
    }
  }

  async function handleSetDefaultFolderAndSave() {
    const selectedDir = await openDialog({
      directory: true,
      multiple: false,
    });
    if (typeof selectedDir !== "string" || !selectedDir) {
      return;
    }
    setShowSaveChoice(false);
    const updated: AppSettings = {
      ...settings,
      defaultSaveDir: selectedDir,
      language,
    };
    try {
      const saved = await invoke<AppSettings>("save_settings", { settings: updated });
      setSettings(saved);
      await executeSaveToDir(selectedDir);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleSaveOnceFromChoice() {
    setShowSaveChoice(false);
    await executeSaveAs();
  }

  async function handleRevealSaved(path: string) {
    try {
      await invoke("reveal_in_file_manager", { path });
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <div className="app-shell">
      <Header
        t={t}
        language={language}
        hasFile={Boolean(fileInfo)}
        onLanguageChange={handleLanguageChange}
        onOpenFile={handleChooseFile}
        onOpenSettings={() => setShowSettings(true)}
        onOpenHelp={() => setShowHelp(true)}
      />

      {errorMsg && (
        <div className="error-banner" role="alert">
          <div className="error-banner-text">
            <AlertCircle size={17} />
            <strong>{t.errorTitle}:</strong>
            <span>{errorMsg}</span>
          </div>
          <button type="button" className="icon-btn" onClick={() => setErrorMsg(null)}>
            <X size={16} />
          </button>
        </div>
      )}

      {isOpening ? (
        <div className="center-loader">
          <Loader2 size={32} className="spin" />
        </div>
      ) : !fileInfo ? (
        <DropZone t={t} isDragging={isDragging} onChooseFile={handleChooseFile} />
      ) : (
        <main className={`workspace ${isDragging ? "dragging-overlay" : ""}`}>
          <CompressionPanel
            t={t}
            fileInfo={fileInfo}
            selectedPreset={selectedPreset}
            results={results}
            loadingPresets={loadingPresets}
            settings={settings}
            isSaving={isSaving}
            lastSaveResult={lastSaveResult}
            onSelectPreset={(preset) => {
              setSelectedPreset(preset);
              setLastSaveResult(null);
            }}
            onSavePrimary={handleSavePrimary}
            onSaveAs={executeSaveAs}
            onOpenSettings={() => setShowSettings(true)}
            onRevealSaved={handleRevealSaved}
            onDismissSaveResult={() => setLastSaveResult(null)}
          />

          <PdfPreview
            t={t}
            sessionId={fileInfo.sessionId}
            pageCount={fileInfo.pageCount}
            selectedPreset={selectedPreset}
            summary={results[selectedPreset]}
          />
        </main>
      )}

      {showSaveChoice && (
        <SaveChoiceModal
          t={t}
          onSetDefaultAndSave={handleSetDefaultFolderAndSave}
          onSaveOnce={handleSaveOnceFromChoice}
          onClose={() => setShowSaveChoice(false)}
        />
      )}

      {showSettings && (
        <SettingsModal
          t={t}
          settings={settings}
          onSave={handleSaveSettings}
          onClose={() => setShowSettings(false)}
        />
      )}

      {showHelp && <HelpModal t={t} language={language} onClose={() => setShowHelp(false)} />}

      {updateInfo && (
        <UpdateModal
          t={t}
          info={updateInfo}
          onOpenDownload={() => {
            openUrl(updateInfo.downloadUrl).catch(() => {});
          }}
          onQuitApp={() => {
            invoke("quit_app").catch(() => {});
          }}
          onClose={() => setUpdateInfo(null)}
        />
      )}
    </div>
  );
}

export default App;
