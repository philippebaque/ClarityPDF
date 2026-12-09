mod compressor;
mod models;
mod settings;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{ipc::Response, AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::compressor::{compress_pdf, inspect_pdf};
use crate::models::{
    AppSettings, CompressionPresetId, CompressionResultSummary, PdfFileInfo, SaveResult,
};
use crate::settings::{load_settings, write_settings};

struct PdfSession {
    original_path: PathBuf,
    original_bytes: Arc<Vec<u8>>,
    compressed_cache: HashMap<CompressionPresetId, Arc<Vec<u8>>>,
}

#[derive(Default)]
pub struct AppState {
    sessions: Mutex<HashMap<String, PdfSession>>,
}

#[tauri::command]
async fn open_pdf(path: String, state: State<'_, AppState>) -> Result<PdfFileInfo, String> {
    let path_buf = PathBuf::from(&path);
    if !path_buf.exists() {
        return Err("File does not exist.".to_string());
    }

    let bytes = tauri::async_runtime::spawn_blocking(move || fs::read(&path_buf))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
        .map_err(|e| format!("Failed to read PDF file: {e}"))?;

    let original_size = bytes.len() as u64;
    let bytes_arc = Arc::new(bytes);
    let bytes_for_inspect = Arc::clone(&bytes_arc);

    let inspection =
        tauri::async_runtime::spawn_blocking(move || inspect_pdf(&bytes_for_inspect))
            .await
            .map_err(|e| format!("Task join error: {e}"))??;

    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "document.pdf".to_string());

    let session_id = Uuid::new_v4().to_string();

    {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        // Keep memory clean by replacing prior active sessions
        sessions.clear();
        sessions.insert(
            session_id.clone(),
            PdfSession {
                original_path: PathBuf::from(&path),
                original_bytes: bytes_arc,
                compressed_cache: HashMap::new(),
            },
        );
    }

    Ok(PdfFileInfo {
        session_id,
        file_name,
        original_path: path,
        original_size,
        page_count: inspection.page_count,
        image_count: inspection.image_count,
        has_vector_text: inspection.has_vector_text,
    })
}

#[tauri::command]
async fn compress_for_preset(
    session_id: String,
    preset: CompressionPresetId,
    state: State<'_, AppState>,
) -> Result<CompressionResultSummary, String> {
    let original_bytes = {
        let sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| "PDF session not found. Please reopen the file.".to_string())?;
        Arc::clone(&session.original_bytes)
    };

    let output =
        tauri::async_runtime::spawn_blocking(move || compress_pdf(&original_bytes, preset))
            .await
            .map_err(|e| format!("Compression task failed: {e}"))??;

    let compressed_arc = Arc::new(output.bytes);

    {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        if let Some(session) = sessions.get_mut(&session_id) {
            session.compressed_cache.insert(preset, compressed_arc);
        }
    }

    Ok(output.summary)
}

#[tauri::command]
async fn get_preview_pdf_bytes(
    session_id: String,
    preset: Option<CompressionPresetId>,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    let (original_bytes, cached_bytes) = {
        let sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| "PDF session not found.".to_string())?;
        let cached = preset.and_then(|p| session.compressed_cache.get(&p).cloned());
        (Arc::clone(&session.original_bytes), cached)
    };

    if preset.is_none() {
        return Ok(Response::new((*original_bytes).clone()));
    }

    if let Some(bytes) = cached_bytes {
        return Ok(Response::new((*bytes).clone()));
    }

    let target_preset = preset.unwrap();
    let output = tauri::async_runtime::spawn_blocking(move || compress_pdf(&original_bytes, target_preset))
        .await
        .map_err(|e| format!("Compression task failed: {e}"))??;

    let result_bytes = output.bytes;
    let compressed_arc = Arc::new(result_bytes.clone());

    {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        if let Some(session) = sessions.get_mut(&session_id) {
            session
                .compressed_cache
                .insert(target_preset, compressed_arc);
        }
    }

    Ok(Response::new(result_bytes))
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<AppSettings, String> {
    load_settings(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    write_settings(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
async fn save_compressed_pdf(
    app: AppHandle,
    session_id: String,
    preset: CompressionPresetId,
    destination_path: Option<String>,
    target_dir: Option<String>,
    state: State<'_, AppState>,
) -> Result<SaveResult, String> {
    let (original_path, original_bytes, cached_bytes) = {
        let sessions = state
            .sessions
            .lock()
            .map_err(|_| "Session state lock poisoned".to_string())?;
        let session = sessions
            .get(&session_id)
            .ok_or_else(|| "PDF session not found.".to_string())?;
        (
            session.original_path.clone(),
            Arc::clone(&session.original_bytes),
            session.compressed_cache.get(&preset).cloned(),
        )
    };

    let bytes_to_write: Vec<u8> = if let Some(cached) = cached_bytes {
        (*cached).clone()
    } else {
        let output =
            tauri::async_runtime::spawn_blocking(move || compress_pdf(&original_bytes, preset))
                .await
                .map_err(|e| format!("Compression task failed: {e}"))??;
        output.bytes
    };

    let settings = load_settings(&app)?;
    let dest = if let Some(explicit) = destination_path {
        PathBuf::from(explicit)
    } else {
        let folder = target_dir
            .or(settings.default_save_dir.clone())
            .ok_or_else(|| "No destination directory configured.".to_string())?;
        build_output_path(
            Path::new(&folder),
            &original_path,
            settings.filename_suffix.as_deref(),
            settings.overwrite_existing,
        )
    };

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create output directory: {e}"))?;
    }

    let len = bytes_to_write.len() as u64;
    let dest_clone = dest.clone();
    tauri::async_runtime::spawn_blocking(move || fs::write(&dest_clone, &bytes_to_write))
        .await
        .map_err(|e| format!("Save task failed: {e}"))?
        .map_err(|e| format!("Failed to write output PDF: {e}"))?;

    Ok(SaveResult {
        saved_path: dest.to_string_lossy().to_string(),
        bytes_written: len,
    })
}

fn build_output_path(
    dir: &Path,
    original_path: &Path,
    suffix: Option<&str>,
    overwrite_existing: bool,
) -> PathBuf {
    let stem = original_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_string());
    let suffix_str = suffix.unwrap_or("_compressed");
    let candidate = dir.join(format!("{stem}{suffix_str}.pdf"));
    if overwrite_existing || !candidate.exists() {
        return candidate;
    }
    for idx in 2..1000 {
        let numbered = dir.join(format!("{stem}{suffix_str} ({idx}).pdf"));
        if !numbered.exists() {
            return numbered;
        }
    }
    candidate
}

#[tauri::command]
fn reveal_in_file_manager(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| format!("Failed to open file location: {e}"))
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            open_pdf,
            compress_for_preset,
            get_preview_pdf_bytes,
            get_settings,
            save_settings,
            save_compressed_pdf,
            reveal_in_file_manager,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running ClarityPDF application");
}
