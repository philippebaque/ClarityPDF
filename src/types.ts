export type CompressionPresetId = "lossless" | "high" | "balanced" | "compact";

export type SupportedLanguage = "en" | "fr" | "es" | "it" | "de";

export interface PdfFileInfo {
  sessionId: string;
  fileName: string;
  originalPath: string;
  originalSize: number;
  pageCount: number;
  imageCount: number;
  hasVectorText: boolean;
}

export interface CompressionResultSummary {
  preset: CompressionPresetId;
  originalSize: number;
  compressedSize: number;
  savingsBytes: number;
  compressionRatioPercent: number;
  targetDpi: number | null;
  jpegQuality: number | null;
  imagesOptimized: number;
  alreadyOptimized: boolean;
  durationMs: number;
}

export interface AppSettings {
  defaultSaveDir: string | null;
  filenameSuffix: string | null;
  overwriteExisting: boolean;
  language: SupportedLanguage | null;
}

export interface SaveResult {
  savedPath: string;
  bytesWritten: number;
}
