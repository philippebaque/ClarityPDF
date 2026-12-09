use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionPresetId {
    Lossless,
    High,
    Balanced,
    Compact,
}

impl CompressionPresetId {
    pub fn min_dpi(&self) -> Option<u32> {
        match self {
            CompressionPresetId::Lossless => None,
            CompressionPresetId::High => Some(220),
            CompressionPresetId::Balanced => Some(165),
            CompressionPresetId::Compact => Some(135),
        }
    }

    pub fn jpeg_quality(&self) -> Option<u8> {
        match self {
            CompressionPresetId::Lossless => None,
            CompressionPresetId::High => Some(88),
            CompressionPresetId::Balanced => Some(80),
            CompressionPresetId::Compact => Some(72),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfFileInfo {
    pub session_id: String,
    pub file_name: String,
    pub original_path: String,
    pub original_size: u64,
    pub page_count: u32,
    pub image_count: usize,
    pub has_vector_text: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionResultSummary {
    pub preset: CompressionPresetId,
    pub original_size: u64,
    pub compressed_size: u64,
    pub savings_bytes: i64,
    pub compression_ratio_percent: f64,
    pub target_dpi: Option<u32>,
    pub jpeg_quality: Option<u8>,
    pub images_optimized: usize,
    pub already_optimized: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub default_save_dir: Option<String>,
    pub filename_suffix: Option<String>,
    pub overwrite_existing: bool,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub saved_path: String,
    pub bytes_written: u64,
}
