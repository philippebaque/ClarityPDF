import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import * as pdfjsLib from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import {
  ChevronLeft,
  ChevronRight,
  Columns2,
  Eye,
  Loader2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { CompressionPresetId, CompressionResultSummary } from "../types";
import { formatBytes, formatTemplate } from "../i18n";
import { TranslationStrings } from "../i18n/types";

pdfjsLib.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

type PreviewMode = "compressed" | "original" | "compare";

interface PdfPreviewProps {
  t: TranslationStrings;
  sessionId: string;
  pageCount: number;
  selectedPreset: CompressionPresetId;
  summary?: CompressionResultSummary;
}

async function renderPageToCanvas(
  pdfDoc: pdfjsLib.PDFDocumentProxy,
  pageNumber: number,
  zoom: number,
  canvas: HTMLCanvasElement,
) {
  const page = await pdfDoc.getPage(pageNumber);
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const viewport = page.getViewport({ scale: zoom });
  const scaledViewport = page.getViewport({ scale: zoom * dpr });

  canvas.width = Math.floor(scaledViewport.width);
  canvas.height = Math.floor(scaledViewport.height);
  canvas.style.width = `${Math.floor(viewport.width)}px`;
  canvas.style.height = `${Math.floor(viewport.height)}px`;

  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, canvas.width, canvas.height);

  await page.render({
    canvasContext: ctx,
    viewport: scaledViewport,
    canvas,
  }).promise;
}

export function PdfPreview({
  t,
  sessionId,
  pageCount,
  selectedPreset,
  summary,
}: PdfPreviewProps) {
  const [mode, setMode] = useState<PreviewMode>("compressed");
  const [page, setPage] = useState<number>(1);
  const [zoom, setZoom] = useState<number>(1.0);
  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const compressedCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const originalCanvasRef = useRef<HTMLCanvasElement | null>(null);

  const docCacheRef = useRef<Map<string, pdfjsLib.PDFDocumentProxy>>(new Map());

  // Reset page when switching document
  useEffect(() => {
    setPage(1);
    const cache = docCacheRef.current;
    cache.forEach((doc) => {
      doc.destroy().catch(() => {});
    });
    cache.clear();
  }, [sessionId]);

  useEffect(() => {
    let cancelled = false;

    async function loadAndRender() {
      setIsLoading(true);
      setError(null);

      try {
        const getDoc = async (preset: CompressionPresetId | null) => {
          const key = `${sessionId}:${preset ?? "original"}`;
          const existing = docCacheRef.current.get(key);
          if (existing) return existing;

          const buffer = await invoke<ArrayBuffer>("get_preview_pdf_bytes", {
            sessionId,
            preset,
          });
          const data = new Uint8Array(buffer).slice();
          const loaded = await pdfjsLib.getDocument({ data }).promise;
          docCacheRef.current.set(key, loaded);
          return loaded;
        };

        const safePage = Math.max(1, Math.min(page, pageCount || 1));

        if (mode === "compressed") {
          const doc = await getDoc(selectedPreset);
          if (cancelled || !compressedCanvasRef.current) return;
          await renderPageToCanvas(doc, safePage, zoom, compressedCanvasRef.current);
        } else if (mode === "original") {
          const doc = await getDoc(null);
          if (cancelled || !originalCanvasRef.current) return;
          await renderPageToCanvas(doc, safePage, zoom, originalCanvasRef.current);
        } else {
          const [origDoc, compDoc] = await Promise.all([getDoc(null), getDoc(selectedPreset)]);
          if (cancelled) return;
          const tasks: Promise<void>[] = [];
          if (originalCanvasRef.current) {
            tasks.push(renderPageToCanvas(origDoc, safePage, zoom * 0.78, originalCanvasRef.current));
          }
          if (compressedCanvasRef.current) {
            tasks.push(
              renderPageToCanvas(compDoc, safePage, zoom * 0.78, compressedCanvasRef.current),
            );
          }
          await Promise.all(tasks);
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      } finally {
        if (!cancelled) {
          setIsLoading(false);
        }
      }
    }

    loadAndRender();
    return () => {
      cancelled = true;
    };
  }, [sessionId, selectedPreset, mode, page, zoom, pageCount]);

  const presetMeta = t.presets[selectedPreset];

  return (
    <section className="preview-panel">
      <div className="preview-toolbar">
        <div className="preview-title-block">
          <div className="preview-title-row">
            <Eye size={17} />
            <h2>{t.previewTitle}</h2>
            <span className="badge badge-preset-active">{presetMeta.title}</span>
            {summary && (
              <span className="preview-stats-inline">
                {formatBytes(summary.compressedSize)} (
                {summary.alreadyOptimized
                  ? t.alreadyOptimal
                  : `-${summary.compressionRatioPercent.toFixed(1)}%`}
                )
              </span>
            )}
          </div>
          <span className="preview-hint">{t.previewClickHint}</span>
        </div>

        <div className="preview-controls">
          <div className="segmented-control" role="group">
            <button
              type="button"
              className={mode === "compressed" ? "active" : ""}
              onClick={() => setMode("compressed")}
            >
              {t.viewModeCompressed}
            </button>
            <button
              type="button"
              className={mode === "original" ? "active" : ""}
              onClick={() => setMode("original")}
            >
              {t.viewModeOriginal}
            </button>
            <button
              type="button"
              className={mode === "compare" ? "active" : ""}
              onClick={() => setMode("compare")}
            >
              <Columns2 size={14} />
              <span>{t.viewModeSideBySide}</span>
            </button>
          </div>

          <div className="pager-control">
            <button
              type="button"
              className="icon-btn"
              disabled={page <= 1}
              onClick={() => setPage((p) => Math.max(1, p - 1))}
              title={t.prevPage}
            >
              <ChevronLeft size={16} />
            </button>
            <span className="page-indicator">
              {formatTemplate(t.pageOf, { current: page, total: pageCount })}
            </span>
            <button
              type="button"
              className="icon-btn"
              disabled={page >= pageCount}
              onClick={() => setPage((p) => Math.min(pageCount, p + 1))}
              title={t.nextPage}
            >
              <ChevronRight size={16} />
            </button>
          </div>

          <div className="zoom-control">
            <button
              type="button"
              className="icon-btn"
              disabled={zoom <= 0.6}
              onClick={() => setZoom((z) => Math.max(0.5, Number((z - 0.25).toFixed(2))))}
              title={t.zoomOut}
            >
              <ZoomOut size={16} />
            </button>
            <span className="zoom-value">{Math.round(zoom * 100)}%</span>
            <button
              type="button"
              className="icon-btn"
              disabled={zoom >= 2.5}
              onClick={() => setZoom((z) => Math.min(2.5, Number((z + 0.25).toFixed(2))))}
              title={t.zoomIn}
            >
              <ZoomIn size={16} />
            </button>
          </div>
        </div>
      </div>

      <div className="preview-viewport">
        {isLoading && (
          <div className="preview-loading-overlay">
            <Loader2 size={22} className="spin" />
            <span>{t.loadingPreview}</span>
          </div>
        )}

        {error && <div className="preview-error">{error}</div>}

        {mode === "compare" ? (
          <div className="compare-grid">
            <div className="compare-pane">
              <div className="compare-pane-label">{t.originalLabel}</div>
              <div className="canvas-frame">
                <canvas ref={originalCanvasRef} />
              </div>
            </div>
            <div className="compare-pane">
              <div className="compare-pane-label compressed">
                {t.compressedLabel} — {presetMeta.title}
              </div>
              <div className="canvas-frame">
                <canvas ref={compressedCanvasRef} />
              </div>
            </div>
          </div>
        ) : mode === "original" ? (
          <div className="single-pane">
            <div className="canvas-frame">
              <canvas ref={originalCanvasRef} />
            </div>
          </div>
        ) : (
          <div className="single-pane">
            <div className="canvas-frame">
              <canvas ref={compressedCanvasRef} />
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
