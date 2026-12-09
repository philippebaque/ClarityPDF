use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::process::Command;
use std::time::Instant;

use flate2::write::ZlibEncoder;
use flate2::Compression;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, GrayImage, ImageFormat, RgbImage};
use lopdf::content::Content;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use uuid::Uuid;

use crate::models::{CompressionPresetId, CompressionResultSummary};

#[derive(Debug, Clone)]
struct PresetConfig {
    target_dpi: Option<f64>,
    jpeg_quality: u8,
    skip_small_under_px: u32,
}

impl PresetConfig {
    fn for_preset(preset: CompressionPresetId) -> Self {
        match preset {
            CompressionPresetId::Lossless => Self {
                target_dpi: None,
                jpeg_quality: 100,
                skip_small_under_px: u32::MAX,
            },
            CompressionPresetId::High => Self {
                target_dpi: Some(220.0),
                jpeg_quality: 88,
                skip_small_under_px: 160,
            },
            CompressionPresetId::Balanced => Self {
                target_dpi: Some(165.0),
                jpeg_quality: 80,
                skip_small_under_px: 140,
            },
            CompressionPresetId::Compact => Self {
                target_dpi: Some(135.0),
                jpeg_quality: 72,
                skip_small_under_px: 120,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct PdfInspection {
    pub page_count: u32,
    pub image_count: usize,
    pub has_vector_text: bool,
}

#[derive(Debug)]
pub struct CompressedOutput {
    pub bytes: Vec<u8>,
    pub summary: CompressionResultSummary,
}

/// Inspects a PDF in memory and checks encryption, page count, image count, and vector text presence.
pub fn inspect_pdf(bytes: &[u8]) -> Result<PdfInspection, String> {
    let doc = Document::load_mem(bytes).map_err(|e| format!("Invalid PDF file: {e}"))?;
    if doc.is_encrypted() {
        return Err("Encrypted PDFs are not supported. Please unlock the PDF first.".to_string());
    }

    let pages = doc.get_pages();
    let page_count = pages.len() as u32;
    let mut image_count = 0usize;
    let mut has_vector_text = false;

    for object in doc.objects.values() {
        if let Object::Stream(stream) = object {
            if is_image_xobject(&stream.dict) {
                image_count += 1;
            }
        }
    }

    for &page_id in pages.values() {
        if let Ok(raw_content) = doc.get_page_content(page_id) {
            if let Ok(content) = Content::decode(&raw_content) {
                for op in &content.operations {
                    if matches!(op.operator.as_str(), "Tj" | "TJ" | "'" | "\"") {
                        has_vector_text = true;
                        break;
                    }
                }
            }
        }
        if has_vector_text {
            break;
        }
    }

    Ok(PdfInspection {
        page_count,
        image_count,
        has_vector_text,
    })
}

/// Compresses PDF bytes using the chosen readability-safe preset.
pub fn compress_pdf(
    original_bytes: &[u8],
    preset: CompressionPresetId,
) -> Result<CompressedOutput, String> {
    let start = Instant::now();
    let original_size = original_bytes.len() as u64;

    let mut doc =
        Document::load_mem(original_bytes).map_err(|e| format!("Invalid PDF file: {e}"))?;
    if doc.is_encrypted() {
        return Err("Encrypted PDFs are not supported. Please unlock the PDF first.".to_string());
    }

    let cfg = PresetConfig::for_preset(preset);

    // 1. Safe structural cleanup (never removes visible content or vector fonts)
    strip_non_visible_bloat(&mut doc);
    doc.prune_objects();

    let mut images_optimized = 0usize;
    let mut encountered_unhandled_image = false;

    // 2. Optimize raster images only for non-lossless presets, keeping strict DPI/quality floors
    if let Some(target_dpi) = cfg.target_dpi {
        let smask_targets = collect_smask_targets(&doc);
        let rendered_dims = collect_image_rendered_sizes(&doc);
        let fallback_page_pt = estimate_median_page_size_pt(&doc);

        let image_ids: Vec<ObjectId> = doc
            .objects
            .iter()
            .filter_map(|(&id, obj)| match obj {
                Object::Stream(stream) if is_image_xobject(&stream.dict) => Some(id),
                _ => None,
            })
            .collect();

        for obj_id in image_ids {
            if smask_targets.contains(&obj_id) {
                continue;
            }
            let rendered_pt = rendered_dims.get(&obj_id).copied().or(fallback_page_pt);
            match optimize_image_object(&mut doc, obj_id, target_dpi, &cfg, rendered_pt) {
                ImageOptOutcome::Optimized => images_optimized += 1,
                ImageOptOutcome::UnhandledFormat => encountered_unhandled_image = true,
                ImageOptOutcome::KeptAsIs => {}
            }
        }
    }

    // 3. Deduplicate identical streams across objects and recompress streams with zlib level 9
    deduplicate_identical_streams(&mut doc);
    recompress_general_streams(&mut doc);

    // 4. Clean up unused objects and renumber cleanly
    doc.prune_objects();
    doc.renumber_objects();

    let mut rust_bytes = Vec::with_capacity(original_bytes.len());
    doc.save_to(&mut rust_bytes)
        .map_err(|e| format!("Failed to serialize compressed PDF: {e}"))?;

    let mut best_bytes = if (rust_bytes.len() as u64) < original_size {
        rust_bytes
    } else {
        original_bytes.to_vec()
    };

    // 5. Optional cross-platform Ghostscript fallback when pure Rust saw unhandled encodings
    //    (e.g. JPXDecode / CMYK / JBIG2) or minimal reduction due to ObjStm/font overhead.
    let rust_saved_ratio = if original_size > 0 {
        (original_size as f64 - best_bytes.len() as f64) / (original_size as f64)
    } else {
        0.0
    };

    let gs_threshold = match preset {
        CompressionPresetId::Lossless => 0.05,
        _ => 0.25,
    };

    if encountered_unhandled_image || rust_saved_ratio < gs_threshold {
        if let Some(gs_bytes) = try_ghostscript_compress(original_bytes, preset) {
            if (gs_bytes.len() as u64) < (best_bytes.len() as u64)
                && inspect_pdf(&gs_bytes).is_ok()
            {
                best_bytes = gs_bytes;
                if images_optimized == 0 && preset != CompressionPresetId::Lossless {
                    images_optimized = inspect_pdf(original_bytes)
                        .map(|i| i.image_count)
                        .unwrap_or(0);
                }
            }
        }
    }

    let already_optimized = (best_bytes.len() as u64) >= original_size;
    if already_optimized {
        best_bytes = original_bytes.to_vec();
    }

    let compressed_size = best_bytes.len() as u64;
    let savings_bytes = original_size as i64 - compressed_size as i64;
    let compression_ratio_percent = if original_size > 0 {
        ((savings_bytes as f64) / (original_size as f64)) * 100.0
    } else {
        0.0
    };

    Ok(CompressedOutput {
        bytes: best_bytes,
        summary: CompressionResultSummary {
            preset,
            original_size,
            compressed_size,
            savings_bytes,
            compression_ratio_percent: (compression_ratio_percent * 10.0).round() / 10.0,
            target_dpi: preset.min_dpi(),
            jpeg_quality: preset.jpeg_quality(),
            images_optimized,
            already_optimized,
            duration_ms: start.elapsed().as_millis() as u64,
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImageOptOutcome {
    Optimized,
    KeptAsIs,
    UnhandledFormat,
}

fn is_image_xobject(dict: &lopdf::Dictionary) -> bool {
    matches!(dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Image")
}

fn is_form_xobject(dict: &lopdf::Dictionary) -> bool {
    matches!(dict.get(b"Subtype"), Ok(Object::Name(n)) if n == b"Form")
}

fn strip_non_visible_bloat(doc: &mut Document) {
    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for page_id in page_ids {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.remove(b"Thumb");
            dict.remove(b"PieceInfo");
        }
    }
    if let Ok(Object::Reference(root_id)) = doc.trailer.get(b"Root").cloned() {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(root_id) {
            dict.remove(b"PieceInfo");
        }
    }
}

fn collect_smask_targets(doc: &Document) -> HashSet<ObjectId> {
    let mut targets = HashSet::new();
    for obj in doc.objects.values() {
        if let Object::Stream(stream) = obj {
            if let Ok(Object::Reference(id)) = stream.dict.get(b"SMask") {
                targets.insert(*id);
            }
            if let Ok(Object::Reference(id)) = stream.dict.get(b"Mask") {
                targets.insert(*id);
            }
        }
    }
    targets
}

fn estimate_median_page_size_pt(doc: &Document) -> Option<(f64, f64)> {
    let mut sizes = Vec::new();
    for &page_id in doc.get_pages().values() {
        if let Some((w, h)) = get_page_mediabox(doc, page_id) {
            sizes.push((w, h));
        }
    }
    sizes.first().copied()
}

fn get_page_mediabox(doc: &Document, page_id: ObjectId) -> Option<(f64, f64)> {
    let mut current = Some(page_id);
    for _ in 0..8 {
        let id = current?;
        let Ok(Object::Dictionary(dict)) = doc.get_object(id) else {
            return None;
        };
        if let Ok(Object::Array(arr)) = dict.get(b"MediaBox") {
            if arr.len() == 4 {
                if let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
                    obj_to_f64(&arr[0]),
                    obj_to_f64(&arr[1]),
                    obj_to_f64(&arr[2]),
                    obj_to_f64(&arr[3]),
                ) {
                    let w = (x1 - x0).abs();
                    let h = (y1 - y0).abs();
                    if w > 10.0 && h > 10.0 {
                        return Some((w, h));
                    }
                }
            }
        }
        current = match dict.get(b"Parent") {
            Ok(Object::Reference(parent_id)) => Some(*parent_id),
            _ => None,
        };
    }
    None
}

/// Parses page and nested Form XObject content streams to track the CTM (`cm`, `q`, `Q`)
/// and compute the largest rendered point dimensions `(width_pt, height_pt)` for each image XObject.
fn collect_image_rendered_sizes(doc: &Document) -> HashMap<ObjectId, (f64, f64)> {
    let mut map: HashMap<ObjectId, (f64, f64)> = HashMap::new();

    for &page_id in doc.get_pages().values() {
        let xobjects = resolve_page_xobjects(doc, page_id);
        let Ok(raw_content) = doc.get_page_content(page_id) else {
            continue;
        };
        let mut visited_forms = HashSet::new();
        walk_content_ctm(
            doc,
            &raw_content,
            &xobjects,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            &mut map,
            &mut visited_forms,
            0,
        );
    }

    map
}

fn walk_content_ctm(
    doc: &Document,
    raw_content: &[u8],
    xobjects: &HashMap<Vec<u8>, ObjectId>,
    initial_ctm: [f64; 6],
    map: &mut HashMap<ObjectId, (f64, f64)>,
    visited_forms: &mut HashSet<ObjectId>,
    depth: u8,
) {
    if depth > 8 || xobjects.is_empty() {
        return;
    }
    let Ok(content) = Content::decode(raw_content) else {
        return;
    };

    let mut stack: Vec<[f64; 6]> = Vec::new();
    let mut ctm = initial_ctm;

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => stack.push(ctm),
            "Q" => {
                if let Some(prev) = stack.pop() {
                    ctm = prev;
                }
            }
            "cm" if op.operands.len() == 6 => {
                if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                    obj_to_f64(&op.operands[0]),
                    obj_to_f64(&op.operands[1]),
                    obj_to_f64(&op.operands[2]),
                    obj_to_f64(&op.operands[3]),
                    obj_to_f64(&op.operands[4]),
                    obj_to_f64(&op.operands[5]),
                ) {
                    ctm = mul_matrix([a, b, c, d, e, f], ctm);
                }
            }
            "Do" if op.operands.len() == 1 => {
                if let Object::Name(name) = &op.operands[0] {
                    if let Some(&obj_id) = xobjects.get(name) {
                        if let Ok(Object::Stream(stream)) = doc.get_object(obj_id) {
                            if is_image_xobject(&stream.dict) {
                                let w_pt = (ctm[0] * ctm[0] + ctm[1] * ctm[1]).sqrt();
                                let h_pt = (ctm[2] * ctm[2] + ctm[3] * ctm[3]).sqrt();
                                if w_pt > 1.0 && h_pt > 1.0 {
                                    map.entry(obj_id)
                                        .and_modify(|existing| {
                                            existing.0 = existing.0.max(w_pt);
                                            existing.1 = existing.1.max(h_pt);
                                        })
                                        .or_insert((w_pt, h_pt));
                                }
                            } else if is_form_xobject(&stream.dict) && visited_forms.insert(obj_id)
                            {
                                let form_matrix = parse_matrix_array(&stream.dict)
                                    .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                                let form_ctm = mul_matrix(form_matrix, ctm);
                                let form_xobjects =
                                    resolve_dict_xobjects(doc, &stream.dict, xobjects);
                                if let Ok(form_bytes) = stream.decompressed_content() {
                                    walk_content_ctm(
                                        doc,
                                        &form_bytes,
                                        &form_xobjects,
                                        form_ctm,
                                        map,
                                        visited_forms,
                                        depth + 1,
                                    );
                                } else {
                                    walk_content_ctm(
                                        doc,
                                        &stream.content,
                                        &form_xobjects,
                                        form_ctm,
                                        map,
                                        visited_forms,
                                        depth + 1,
                                    );
                                }
                                visited_forms.remove(&obj_id);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_matrix_array(dict: &lopdf::Dictionary) -> Option<[f64; 6]> {
    let Ok(Object::Array(arr)) = dict.get(b"Matrix") else {
        return None;
    };
    if arr.len() != 6 {
        return None;
    }
    Some([
        obj_to_f64(&arr[0])?,
        obj_to_f64(&arr[1])?,
        obj_to_f64(&arr[2])?,
        obj_to_f64(&arr[3])?,
        obj_to_f64(&arr[4])?,
        obj_to_f64(&arr[5])?,
    ])
}

fn mul_matrix(m1: [f64; 6], m2: [f64; 6]) -> [f64; 6] {
    [
        m1[0] * m2[0] + m1[1] * m2[2],
        m1[0] * m2[1] + m1[1] * m2[3],
        m1[2] * m2[0] + m1[3] * m2[2],
        m1[2] * m2[1] + m1[3] * m2[3],
        m1[4] * m2[0] + m1[5] * m2[2] + m2[4],
        m1[4] * m2[1] + m1[5] * m2[3] + m2[5],
    ]
}

fn resolve_page_xobjects(doc: &Document, page_id: ObjectId) -> HashMap<Vec<u8>, ObjectId> {
    let mut result = HashMap::new();
    let Ok((Some(resources), _)) = doc.get_page_resources(page_id) else {
        return result;
    };
    extract_xobjects_from_resources(doc, resources, &mut result);
    result
}

fn resolve_dict_xobjects(
    doc: &Document,
    dict: &lopdf::Dictionary,
    fallback: &HashMap<Vec<u8>, ObjectId>,
) -> HashMap<Vec<u8>, ObjectId> {
    let mut result = fallback.clone();
    let Ok(res_obj) = dict.get(b"Resources") else {
        return result;
    };
    let res_dict = match deref_object(doc, res_obj) {
        Some(Object::Dictionary(d)) => Some(d),
        _ => None,
    };
    if let Some(resources) = res_dict {
        extract_xobjects_from_resources(doc, resources, &mut result);
    }
    result
}

fn extract_xobjects_from_resources(
    doc: &Document,
    resources: &lopdf::Dictionary,
    out: &mut HashMap<Vec<u8>, ObjectId>,
) {
    let Ok(xobj_entry) = resources.get(b"XObject") else {
        return;
    };
    let xobj_dict = match deref_object(doc, xobj_entry) {
        Some(Object::Dictionary(d)) => Some(d),
        _ => None,
    };
    if let Some(dict) = xobj_dict {
        for (name, val) in dict.iter() {
            if let Object::Reference(id) = val {
                out.insert(name.clone(), *id);
            }
        }
    }
}

fn deref_object<'a>(doc: &'a Document, mut obj: &'a Object) -> Option<&'a Object> {
    for _ in 0..6 {
        match obj {
            Object::Reference(id) => {
                obj = doc.get_object(*id).ok()?;
            }
            other => return Some(other),
        }
    }
    None
}

fn obj_to_f64(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64),
        _ => None,
    }
}

fn obj_to_u32(obj: &Object) -> Option<u32> {
    match obj {
        Object::Integer(i) if *i > 0 => Some(*i as u32),
        _ => None,
    }
}

#[derive(Debug, Clone)]
enum ColorMode {
    Rgb,
    Gray,
    IndexedRgb(Vec<[u8; 3]>),
    CmykOrSpecial,
    Unspecified,
}

fn detect_image_color_mode(doc: &Document, dict: &lopdf::Dictionary) -> ColorMode {
    let Ok(raw_cs) = dict.get(b"ColorSpace") else {
        return ColorMode::Unspecified;
    };
    resolve_color_space_obj(doc, raw_cs, 0)
}

fn resolve_color_space_obj(doc: &Document, obj: &Object, depth: u8) -> ColorMode {
    if depth > 6 {
        return ColorMode::CmykOrSpecial;
    }
    let Some(resolved) = deref_object(doc, obj) else {
        return ColorMode::CmykOrSpecial;
    };

    match resolved {
        Object::Name(name) if name == b"DeviceRGB" || name == b"CalRGB" => ColorMode::Rgb,
        Object::Name(name) if name == b"DeviceGray" || name == b"CalGray" => ColorMode::Gray,
        Object::Name(_) => ColorMode::CmykOrSpecial,
        Object::Array(arr) if !arr.is_empty() => {
            let Some(Object::Name(kind)) = deref_object(doc, &arr[0]) else {
                return ColorMode::CmykOrSpecial;
            };
            if kind == b"CalRGB" {
                return ColorMode::Rgb;
            }
            if kind == b"CalGray" {
                return ColorMode::Gray;
            }
            if kind == b"ICCBased" {
                if let Some(icc_obj) = arr.get(1) {
                    if let Some(Object::Stream(icc_stream)) = deref_object(doc, icc_obj) {
                        if let Ok(Object::Integer(n)) = icc_stream.dict.get(b"N") {
                            return match *n {
                                3 => ColorMode::Rgb,
                                1 => ColorMode::Gray,
                                _ => ColorMode::CmykOrSpecial,
                            };
                        }
                    }
                }
                return ColorMode::CmykOrSpecial;
            }
            if kind == b"Indexed" && arr.len() >= 4 {
                let base_mode = resolve_color_space_obj(doc, &arr[1], depth + 1);
                let Ok(Object::Integer(hival)) =
                    deref_object(doc, &arr[2]).ok_or(())
                else {
                    return ColorMode::CmykOrSpecial;
                };
                if *hival < 0 || *hival > 255 {
                    return ColorMode::CmykOrSpecial;
                }
                let palette_bytes = match deref_object(doc, &arr[3]) {
                    Some(Object::String(bytes, _)) => Some(bytes.clone()),
                    Some(Object::Stream(s)) => {
                        s.decompressed_content().ok().or_else(|| Some(s.content.clone()))
                    }
                    _ => None,
                };
                if let Some(bytes) = palette_bytes {
                    let count = (*hival as usize) + 1;
                    match base_mode {
                        ColorMode::Rgb if bytes.len() >= count * 3 => {
                            let mut lut = Vec::with_capacity(count);
                            for i in 0..count {
                                lut.push([bytes[i * 3], bytes[i * 3 + 1], bytes[i * 3 + 2]]);
                            }
                            return ColorMode::IndexedRgb(lut);
                        }
                        ColorMode::Gray if bytes.len() >= count => {
                            let mut lut = Vec::with_capacity(count);
                            for &g in bytes.iter().take(count) {
                                lut.push([g, g, g]);
                            }
                            return ColorMode::IndexedRgb(lut);
                        }
                        _ => {}
                    }
                }
            }
            ColorMode::CmykOrSpecial
        }
        _ => ColorMode::CmykOrSpecial,
    }
}

fn optimize_image_object(
    doc: &mut Document,
    obj_id: ObjectId,
    target_dpi: f64,
    cfg: &PresetConfig,
    rendered_pt: Option<(f64, f64)>,
) -> ImageOptOutcome {
    let (stream_clone, color_mode) = {
        let Ok(Object::Stream(stream)) = doc.get_object(obj_id) else {
            return ImageOptOutcome::KeptAsIs;
        };
        if matches!(stream.dict.get(b"ImageMask"), Ok(Object::Boolean(true))) {
            return ImageOptOutcome::KeptAsIs;
        }
        if matches!(stream.dict.get(b"BitsPerComponent"), Ok(Object::Integer(bpc)) if *bpc != 8) {
            return ImageOptOutcome::UnhandledFormat;
        }
        let cm = detect_image_color_mode(doc, &stream.dict);
        if matches!(cm, ColorMode::CmykOrSpecial) {
            return ImageOptOutcome::UnhandledFormat;
        }
        (stream.clone(), cm)
    };

    let orig_len = stream_clone.content.len();
    if orig_len < 1024 {
        return ImageOptOutcome::KeptAsIs;
    }

    let filter_names = extract_filter_names(doc, &stream_clone.dict);
    let is_jpeg = filter_names.len() == 1 && filter_names[0] == b"DCTDecode";
    let is_flate = filter_names.len() == 1 && filter_names[0] == b"FlateDecode";
    let is_raw = filter_names.is_empty();

    if !is_jpeg && !is_flate && !is_raw {
        return ImageOptOutcome::UnhandledFormat;
    }

    let (decoded_img, target_cs) = if is_jpeg {
        let Ok(img) = image::load_from_memory_with_format(&stream_clone.content, ImageFormat::Jpeg)
        else {
            return ImageOptOutcome::UnhandledFormat;
        };
        let cs = match (&color_mode, img.color()) {
            (ColorMode::Gray, _) | (ColorMode::Unspecified, ColorType::L8 | ColorType::La8) => {
                SimpleCs::Gray
            }
            _ => SimpleCs::Rgb,
        };
        (img, cs)
    } else {
        if matches!(color_mode, ColorMode::Unspecified) {
            return ImageOptOutcome::UnhandledFormat;
        }
        let Some((img, cs)) =
            decode_raw_or_flate_image(doc, &stream_clone, &color_mode, is_flate)
        else {
            return ImageOptOutcome::UnhandledFormat;
        };
        (img, cs)
    };

    let (orig_w, orig_h) = (decoded_img.width(), decoded_img.height());
    if orig_w == 0 || orig_h == 0 {
        return ImageOptOutcome::KeptAsIs;
    }

    let (new_w, new_h) =
        compute_safe_target_dimensions(orig_w, orig_h, target_dpi, cfg, rendered_pt);
    let resized = new_w < orig_w || new_h < orig_h;

    let working_img = if resized {
        decoded_img.resize_exact(new_w, new_h, FilterType::Lanczos3)
    } else {
        decoded_img
    };

    // For small/medium crisp diagrams/UI with few colors, test lossless Flate with PNG predictor
    // vs JPEG so text/lines never get JPEG ringing artifacts.
    let small_low_color = !is_jpeg
        && new_w <= 1000
        && new_h <= 1000
        && is_low_color_graphic(&working_img);

    let encoded = if small_low_color {
        encode_flate_image(&working_img, target_cs)
    } else {
        encode_jpeg_image(&working_img, target_cs, cfg.jpeg_quality)
    };

    let Some(encoded_stream) = encoded else {
        return ImageOptOutcome::KeptAsIs;
    };

    // Accept replacement if strictly smaller (at least 2% smaller to avoid churn)
    if encoded_stream.bytes.len() * 100 >= orig_len * 98 {
        return ImageOptOutcome::KeptAsIs;
    }

    if let Ok(Object::Stream(stream)) = doc.get_object_mut(obj_id) {
        stream.set_content(encoded_stream.bytes);
        stream.dict.set("Width", new_w as i64);
        stream.dict.set("Height", new_h as i64);
        stream.dict.set("BitsPerComponent", 8);
        stream
            .dict
            .set("Filter", Object::Name(encoded_stream.filter.to_vec()));
        if let Some(parms) = encoded_stream.decode_parms {
            stream.dict.set("DecodeParms", Object::Dictionary(parms));
        } else {
            stream.dict.remove(b"DecodeParms");
        }
        stream.dict.remove(b"Decode");
        stream
            .dict
            .set("ColorSpace", Object::Name(encoded_stream.color_space.to_vec()));
        return ImageOptOutcome::Optimized;
    }

    ImageOptOutcome::KeptAsIs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SimpleCs {
    Rgb,
    Gray,
}

struct EncodedImage {
    bytes: Vec<u8>,
    filter: &'static [u8],
    color_space: &'static [u8],
    decode_parms: Option<lopdf::Dictionary>,
}

fn compute_safe_target_dimensions(
    orig_w: u32,
    orig_h: u32,
    target_dpi: f64,
    cfg: &PresetConfig,
    rendered_pt: Option<(f64, f64)>,
) -> (u32, u32) {
    let longest = orig_w.max(orig_h);
    if longest <= cfg.skip_small_under_px {
        return (orig_w, orig_h);
    }

    let (target_w_by_dpi, target_h_by_dpi) = if let Some((w_pt, h_pt)) = rendered_pt {
        let max_w = ((w_pt / 72.0) * target_dpi).round() as u32;
        let max_h = ((h_pt / 72.0) * target_dpi).round() as u32;
        (max_w.max(1), max_h.max(1))
    } else {
        // Conservative A4 full-page fallback when CTM is unavailable
        let max_w = (8.27 * target_dpi).round() as u32;
        let max_h = (11.69 * target_dpi).round() as u32;
        (max_w, max_h)
    };

    let scale_w = target_w_by_dpi as f64 / orig_w as f64;
    let scale_h = target_h_by_dpi as f64 / orig_h as f64;
    let mut scale = scale_w.min(scale_h);

    // Never upscale, and only downsample when reduction is meaningful (> 8%)
    if scale >= 0.92 {
        return (orig_w, orig_h);
    }

    // Small-graphic floor: never crush an image below 160 px on its longest side
    let floor = 160u32.min(longest);
    if (((longest as f64) * scale).round() as u32) < floor {
        scale = floor as f64 / longest as f64;
    }

    if scale >= 0.92 {
        return (orig_w, orig_h);
    }

    let final_w = ((orig_w as f64 * scale).round() as u32).max(1);
    let final_h = ((orig_h as f64 * scale).round() as u32).max(1);
    (final_w, final_h)
}

fn extract_filter_names(doc: &Document, dict: &lopdf::Dictionary) -> Vec<Vec<u8>> {
    let Ok(raw) = dict.get(b"Filter") else {
        return Vec::new();
    };
    match deref_object(doc, raw) {
        Some(Object::Name(n)) => vec![n.clone()],
        Some(Object::Array(arr)) => arr
            .iter()
            .filter_map(|o| match deref_object(doc, o) {
                Some(Object::Name(n)) => Some(n.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn extract_decode_parms<'a>(
    doc: &'a Document,
    dict: &'a lopdf::Dictionary,
) -> Option<&'a lopdf::Dictionary> {
    let raw = dict.get(b"DecodeParms").ok()?;
    match deref_object(doc, raw)? {
        Object::Dictionary(d) => Some(d),
        Object::Array(arr) => arr.first().and_then(|item| match deref_object(doc, item)? {
            Object::Dictionary(d) => Some(d),
            _ => None,
        }),
        _ => None,
    }
}

fn decode_raw_or_flate_image(
    doc: &Document,
    stream: &Stream,
    color_mode: &ColorMode,
    is_flate: bool,
) -> Option<(DynamicImage, SimpleCs)> {
    let width = obj_to_u32(stream.dict.get(b"Width").ok()?)?;
    let height = obj_to_u32(stream.dict.get(b"Height").ok()?)?;
    let channels: usize = match color_mode {
        ColorMode::Rgb => 3,
        ColorMode::Gray | ColorMode::IndexedRgb(_) => 1,
        ColorMode::CmykOrSpecial | ColorMode::Unspecified => return None,
    };

    let mut raw = if is_flate {
        stream.decompressed_content().ok()?
    } else {
        stream.content.clone()
    };

    if let Some(parms) = extract_decode_parms(doc, &stream.dict) {
        if let Ok(Object::Integer(predictor)) = parms.get(b"Predictor") {
            if *predictor >= 10 {
                let cols = match parms.get(b"Columns") {
                    Ok(Object::Integer(c)) if *c > 0 => *c as usize,
                    _ => width as usize,
                };
                let colors = match parms.get(b"Colors") {
                    Ok(Object::Integer(c)) if *c > 0 => *c as usize,
                    _ => channels,
                };
                raw = unfilter_png_predictor(&raw, cols, colors)?;
            } else if *predictor > 1 {
                return None;
            }
        }
    }

    let expected_len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(channels)?;
    if raw.len() != expected_len {
        return None;
    }

    match color_mode {
        ColorMode::Rgb => {
            RgbImage::from_raw(width, height, raw).map(|img| (DynamicImage::ImageRgb8(img), SimpleCs::Rgb))
        }
        ColorMode::Gray => {
            GrayImage::from_raw(width, height, raw).map(|img| (DynamicImage::ImageLuma8(img), SimpleCs::Gray))
        }
        ColorMode::IndexedRgb(lut) => {
            let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
            for idx in raw {
                let c = lut.get(idx as usize).copied().unwrap_or([0, 0, 0]);
                rgb.extend_from_slice(&c);
            }
            RgbImage::from_raw(width, height, rgb)
                .map(|img| (DynamicImage::ImageRgb8(img), SimpleCs::Rgb))
        }
        ColorMode::CmykOrSpecial | ColorMode::Unspecified => None,
    }
}

fn unfilter_png_predictor(data: &[u8], columns: usize, bytes_per_pixel: usize) -> Option<Vec<u8>> {
    let row_bytes = columns.checked_mul(bytes_per_pixel)?;
    let stride = row_bytes + 1;
    if data.is_empty() || data.len() % stride != 0 {
        return None;
    }
    let rows = data.len() / stride;
    let mut out = vec![0u8; rows * row_bytes];

    for r in 0..rows {
        let src = &data[r * stride..(r + 1) * stride];
        let filter_type = src[0];
        let dst_start = r * row_bytes;
        for i in 0..row_bytes {
            let x = src[i + 1];
            let a = if i >= bytes_per_pixel {
                out[dst_start + i - bytes_per_pixel]
            } else {
                0
            };
            let b = if r > 0 {
                out[(r - 1) * row_bytes + i]
            } else {
                0
            };
            let c = if r > 0 && i >= bytes_per_pixel {
                out[(r - 1) * row_bytes + i - bytes_per_pixel]
            } else {
                0
            };

            let val = match filter_type {
                0 => x,
                1 => x.wrapping_add(a),
                2 => x.wrapping_add(b),
                3 => x.wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => x.wrapping_add(paeth_predictor(a, b, c)),
                _ => return None,
            };
            out[dst_start + i] = val;
        }
    }

    Some(out)
}

fn filter_png_sub(raw: &[u8], width: usize, bpp: usize) -> Vec<u8> {
    let row_bytes = width * bpp;
    let rows = raw.len() / row_bytes;
    let mut filtered = Vec::with_capacity(rows * (row_bytes + 1));
    for r in 0..rows {
        let row = &raw[r * row_bytes..(r + 1) * row_bytes];
        filtered.push(1); // PNG Sub filter
        for i in 0..row_bytes {
            let a = if i >= bpp { row[i - bpp] } else { 0 };
            filtered.push(row[i].wrapping_sub(a));
        }
    }
    filtered
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn is_low_color_graphic(img: &DynamicImage) -> bool {
    let rgb = img.to_rgb8();
    let raw = rgb.as_raw();
    let total_pixels = raw.len() / 3;
    let step = (total_pixels / 4096).max(1);
    let mut colors = HashSet::with_capacity(24);
    for idx in (0..total_pixels).step_by(step) {
        let base = idx * 3;
        colors.insert((raw[base], raw[base + 1], raw[base + 2]));
        if colors.len() > 16 {
            return false;
        }
    }
    true
}

fn encode_jpeg_image(img: &DynamicImage, cs: SimpleCs, quality: u8) -> Option<EncodedImage> {
    let mut buf = Vec::new();
    let (cs_name, color_type, pixels): (&'static [u8], ColorType, Vec<u8>) = match cs {
        SimpleCs::Gray => {
            let gray = img.to_luma8();
            (b"DeviceGray", ColorType::L8, gray.into_raw())
        }
        SimpleCs::Rgb => {
            let rgb = img.to_rgb8();
            (b"DeviceRGB", ColorType::Rgb8, rgb.into_raw())
        }
    };

    let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
    encoder
        .encode(&pixels, img.width(), img.height(), color_type.into())
        .ok()?;

    Some(EncodedImage {
        bytes: buf,
        filter: b"DCTDecode",
        color_space: cs_name,
        decode_parms: None,
    })
}

fn encode_flate_image(img: &DynamicImage, cs: SimpleCs) -> Option<EncodedImage> {
    let (cs_name, bpp, raw): (&'static [u8], usize, Vec<u8>) = match cs {
        SimpleCs::Gray => (b"DeviceGray", 1, img.to_luma8().into_raw()),
        SimpleCs::Rgb => (b"DeviceRGB", 3, img.to_rgb8().into_raw()),
    };

    let mut plain_enc = ZlibEncoder::new(Vec::new(), Compression::best());
    plain_enc.write_all(&raw).ok()?;
    let plain_bytes = plain_enc.finish().ok()?;

    let sub_filtered = filter_png_sub(&raw, img.width() as usize, bpp);
    let mut sub_enc = ZlibEncoder::new(Vec::new(), Compression::best());
    sub_enc.write_all(&sub_filtered).ok()?;
    let sub_bytes = sub_enc.finish().ok()?;

    if sub_bytes.len() < plain_bytes.len() {
        let parms = dictionary! {
            "Predictor" => 11,
            "Colors" => bpp as i64,
            "BitsPerComponent" => 8,
            "Columns" => img.width() as i64,
        };
        Some(EncodedImage {
            bytes: sub_bytes,
            filter: b"FlateDecode",
            color_space: cs_name,
            decode_parms: Some(parms),
        })
    } else {
        Some(EncodedImage {
            bytes: plain_bytes,
            filter: b"FlateDecode",
            color_space: cs_name,
            decode_parms: None,
        })
    }
}

fn deduplicate_identical_streams(doc: &mut Document) {
    let mut seen: HashMap<(Vec<u8>, Option<Vec<u8>>), ObjectId> = HashMap::new();
    let mut replacements: HashMap<ObjectId, ObjectId> = HashMap::new();

    let mut ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    ids.sort();

    for id in ids {
        if let Ok(Object::Stream(stream)) = doc.get_object(id) {
            if stream.content.len() < 512 {
                continue;
            }
            let subtype = stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| match o {
                    Object::Name(n) => Some(n.clone()),
                    _ => None,
                });
            let key = (stream.content.clone(), subtype);
            if let Some(&canonical_id) = seen.get(&key) {
                if let Ok(Object::Stream(canon)) = doc.get_object(canonical_id) {
                    if canon.dict == stream.dict {
                        replacements.insert(id, canonical_id);
                    }
                }
            } else {
                seen.insert(key, id);
            }
        }
    }

    if replacements.is_empty() {
        return;
    }

    let rewrite = |obj: &mut Object| {
        if let Object::Reference(ref mut target) = obj {
            if let Some(&canon) = replacements.get(target) {
                *target = canon;
            }
        }
    };
    doc.traverse_objects(rewrite);
}

fn recompress_general_streams(doc: &mut Document) {
    let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    for id in ids {
        let is_image = matches!(
            doc.get_object(id),
            Ok(Object::Stream(s)) if is_image_xobject(&s.dict)
        );
        if is_image {
            continue;
        }
        let filters = match doc.get_object(id) {
            Ok(Object::Stream(s)) => extract_filter_names(doc, &s.dict),
            _ => continue,
        };
        let Ok(Object::Stream(stream)) = doc.get_object_mut(id) else {
            continue;
        };

        if filters.is_empty() {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
            if encoder.write_all(&stream.content).is_ok() {
                if let Ok(compressed) = encoder.finish() {
                    if compressed.len() + 16 < stream.content.len() {
                        stream.set_content(compressed);
                        stream.dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
                    }
                }
            }
        } else if filters.len() == 1
            && filters[0] == b"FlateDecode"
            && !stream.dict.has(b"DecodeParms")
        {
            if let Ok(raw) = stream.decompressed_content() {
                let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
                if encoder.write_all(&raw).is_ok() {
                    if let Ok(compressed) = encoder.finish() {
                        if compressed.len() < stream.content.len() {
                            stream.set_content(compressed);
                        }
                    }
                }
            }
        }
    }
}

fn find_ghostscript_binary() -> Option<&'static str> {
    let candidates: &[&str] = if cfg!(target_os = "windows") {
        &["gswin64c", "gswin32c", "gs"]
    } else if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin/gs", "/usr/local/bin/gs", "gs"]
    } else {
        &["gs"]
    };

    for bin in candidates {
        if Command::new(bin).arg("--version").output().is_ok() {
            return Some(bin);
        }
    }
    None
}

fn try_ghostscript_compress(
    original_bytes: &[u8],
    preset: CompressionPresetId,
) -> Option<Vec<u8>> {
    let bin = find_ghostscript_binary()?;
    let tmp_dir = std::env::temp_dir();
    let uid = Uuid::new_v4().to_string();
    let in_path = tmp_dir.join(format!("claritypdf_in_{uid}.pdf"));
    let out_path = tmp_dir.join(format!("claritypdf_out_{uid}.pdf"));

    if std::fs::write(&in_path, original_bytes).is_err() {
        return None;
    }

    let mut cmd = Command::new(bin);
    cmd.args([
        "-sDEVICE=pdfwrite",
        "-dCompatibilityLevel=1.5",
        "-dNOPAUSE",
        "-dQUIET",
        "-dBATCH",
        "-dDetectDuplicateImages=true",
        "-dCompressPages=true",
        "-dCompressFonts=true",
        "-dSubsetFonts=true",
    ]);

    match preset {
        CompressionPresetId::Lossless => {
            cmd.args([
                "-dDownsampleColorImages=false",
                "-dDownsampleGrayImages=false",
                "-dDownsampleMonoImages=false",
                "-dAutoFilterColorImages=false",
                "-dEncodeColorImages=false",
                "-dAutoFilterGrayImages=false",
                "-dEncodeGrayImages=false",
                "-dPassThroughJPEGImages=true",
                "-dPassThroughJPXImages=true",
            ]);
        }
        CompressionPresetId::High | CompressionPresetId::Balanced | CompressionPresetId::Compact => {
            let dpi = preset.min_dpi().unwrap_or(165);
            let jpeg_q = preset.jpeg_quality().unwrap_or(80);
            cmd.args([
                "-dDownsampleColorImages=true",
                "-dColorImageDownsampleType=/Bicubic",
                &format!("-dColorImageResolution={dpi}"),
                "-dColorImageDownsampleThreshold=1.05",
                "-dAutoFilterColorImages=false",
                "-dColorImageFilter=/DCTEncode",
                "-dDownsampleGrayImages=true",
                "-dGrayImageDownsampleType=/Bicubic",
                &format!("-dGrayImageResolution={dpi}"),
                "-dGrayImageDownsampleThreshold=1.05",
                "-dAutoFilterGrayImages=false",
                "-dGrayImageFilter=/DCTEncode",
                "-dDownsampleMonoImages=false",
                &format!("-dJPEGQ={jpeg_q}"),
            ]);
        }
    }

    cmd.arg(format!("-sOutputFile={}", out_path.display()));
    cmd.arg(&in_path);

    let status = cmd.status().ok();
    let result = if status.map(|s| s.success()).unwrap_or(false) {
        std::fs::read(&out_path).ok()
    } else {
        None
    };

    let _ = std::fs::remove_file(&in_path);
    let _ = std::fs::remove_file(&out_path);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, Stream};

    fn create_sample_pdf_with_indirect_icc_and_form() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });

        // ICCBased color space referenced indirectly (like macOS Quartz / Chrome)
        let icc_stream_id = doc.add_object(Stream::new(
            dictionary! { "N" => 3 },
            vec![0u8; 32],
        ));
        let cs_ref_id = doc.add_object(Object::Array(vec![
            Object::Name(b"ICCBased".to_vec()),
            Object::Reference(icc_stream_id),
        ]));

        // 2400x1600 photo-like JPEG image embedded at high quality inside a Form XObject
        let width: u32 = 2400;
        let height: u32 = 1600;
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                rgb.push(((x * 255) / width) as u8);
                rgb.push(((y * 255) / height) as u8);
                rgb.push((((x ^ y) * 17) % 255) as u8);
            }
        }
        let mut jpg_buf = Vec::new();
        JpegEncoder::new_with_quality(&mut jpg_buf, 96)
            .encode(&rgb, width, height, ColorType::Rgb8.into())
            .unwrap();

        let img_id = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => width as i64,
                "Height" => height as i64,
                "ColorSpace" => Object::Reference(cs_ref_id),
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            jpg_buf,
        ));

        // Wrap image inside a Form XObject scaled to 288x192 pt (4 x 2.67 in -> 600 DPI)
        let form_resources = dictionary! {
            "XObject" => dictionary! { "Im1" => img_id },
        };
        let form_id = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()],
                "Matrix" => vec![288.into(), 0.into(), 0.into(), 192.into(), 0.into(), 0.into()],
                "Resources" => form_resources,
            },
            b"/Im1 Do".to_vec(),
        ));

        let page_resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
            "XObject" => dictionary! { "Fm1" => form_id },
        });

        let content_bytes =
            b"q 1 0 0 1 50 400 cm /Fm1 Do Q BT /F1 18 Tf 50 760 Td (Readable Vector Text) Tj ET"
                .to_vec();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => page_resources_id,
            "Contents" => content_id,
        });

        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    }

    #[test]
    fn test_inspect_and_compress_all_presets() {
        let original = create_sample_pdf_with_indirect_icc_and_form();
        let info = inspect_pdf(&original).unwrap();
        assert_eq!(info.page_count, 1);
        assert_eq!(info.image_count, 1);
        assert!(info.has_vector_text);

        let lossless = compress_pdf(&original, CompressionPresetId::Lossless).unwrap();
        let high = compress_pdf(&original, CompressionPresetId::High).unwrap();
        let balanced = compress_pdf(&original, CompressionPresetId::Balanced).unwrap();
        let compact = compress_pdf(&original, CompressionPresetId::Compact).unwrap();

        assert!(lossless.bytes.len() <= original.len());
        assert!(
            high.bytes.len() < original.len(),
            "High ({}) should be smaller than original ({})",
            high.bytes.len(),
            original.len()
        );
        assert!(
            balanced.bytes.len() < high.bytes.len(),
            "Balanced ({}) should be smaller than High ({})",
            balanced.bytes.len(),
            high.bytes.len()
        );
        assert!(
            compact.bytes.len() < balanced.bytes.len(),
            "Compact ({}) should be smaller than Balanced ({})",
            compact.bytes.len(),
            balanced.bytes.len()
        );

        for out in [&lossless, &high, &balanced, &compact] {
            let re_info = inspect_pdf(&out.bytes).unwrap();
            assert_eq!(re_info.page_count, 1);
            assert!(re_info.has_vector_text);
        }
    }

    #[test]
    fn test_png_predictor_decoding() {
        let row1 = [1u8, 10, 20, 30, 5, 5, 5];
        let row2 = [2u8, 1, 2, 3, 1, 2, 3];
        let mut data = Vec::new();
        data.extend_from_slice(&row1);
        data.extend_from_slice(&row2);

        let decoded = unfilter_png_predictor(&data, 2, 3).unwrap();
        assert_eq!(decoded, vec![10, 20, 30, 15, 25, 35, 11, 22, 33, 16, 27, 38]);
    }
}
