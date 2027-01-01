use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use lopdf::content::Content;
use lopdf::{Document, Object, Stream, dictionary};

/// Normalized (`0.0..=1.0`, top-left origin) annotation or signature placed on a PDF page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfAnnotation {
    pub id: String,
    /// 1-indexed page number.
    pub page: u32,
    /// Normalized X (`0.0..=1.0` of page width).
    pub x: f32,
    /// Normalized Y (`0.0..=1.0` of page height, from top).
    pub y: f32,
    pub kind: PdfAnnotationKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PdfAnnotationKind {
    Text {
        text: String,
        font_size: f32,
        color: (f32, f32, f32),
    },
    Highlight {
        width: f32,
        height: f32,
        color: (f32, f32, f32),
    },
    Whiteout {
        width: f32,
        height: f32,
    },
    Freehand {
        /// Normalized points `(0.0..=1.0)` relative to the page.
        points: Vec<(f32, f32)>,
        stroke_width: f32,
        color: (f32, f32, f32),
    },
    Signature {
        /// Strokes in normalized `[0.0, 1.0]` coordinates inside `(width, height)`.
        strokes: Vec<Vec<(f32, f32)>>,
        typed: Option<String>,
        /// Normalized box width & height relative to page.
        width: f32,
        height: f32,
        color: (f32, f32, f32),
    },
}

/// Positioned text span extracted from a single PDF page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfTextRun {
    /// Normalized X (`0.0..=1.0`, left-to-right).
    pub x: f32,
    /// Normalized Y (`0.0..=1.0`, top-to-bottom).
    pub y: f32,
    /// Approximate font size in PDF points.
    pub font_size: f32,
    /// Text fill RGB color (`0.0..=1.0`).
    pub color: (f32, f32, f32),
    pub text: String,
}

/// Embedded raster image extracted from a single PDF page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfImageItem {
    /// Normalized X (`0.0..=1.0`, left-to-right).
    pub x: f32,
    /// Normalized Y (`0.0..=1.0`, top-to-bottom).
    pub y: f32,
    /// Normalized width (`0.0..=1.0`).
    pub width: f32,
    /// Normalized height (`0.0..=1.0`).
    pub height: f32,
    /// Ready-to-render `data:image/jpeg;base64,...` or `data:image/png;base64,...`.
    pub data_uri: String,
}

/// Vector path (line, rectangle, border, shape) extracted from a single PDF page.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfVectorPath {
    /// SVG path data in PDF-point coordinates (`0..width` x `0..height`, top-left origin).
    pub svg_d: String,
    pub stroke: Option<(f32, f32, f32)>,
    pub fill: Option<(f32, f32, f32)>,
    pub stroke_width: f32,
}

/// Lightweight single-page PDF content for on-demand rendering without holding the full PDF in RAM.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfPageContent {
    pub page_num: u32,
    pub width: f32,
    pub height: f32,
    pub rotation: i32,
    pub images: Vec<PdfImageItem>,
    pub vectors: Vec<PdfVectorPath>,
    pub runs: Vec<PdfTextRun>,
    pub plain_text: String,
}

/// Lightweight PDF document metadata + per-page dimensions.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfDocumentSummary {
    pub title: Option<String>,
    pub author: Option<String>,
    pub page_sizes: Vec<(f32, f32)>,
}

/// Read PDF metadata and page sizes directly from disk without retaining raw bytes in memory.
pub fn get_pdf_summary_from_path(path: &Path) -> Result<PdfDocumentSummary, String> {
    let doc = Document::load(path).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let mut title = None;
    let mut author = None;
    if let Ok(info_obj) = doc.trailer.get(b"Info") {
        let info_dict = match info_obj {
            Object::Reference(r) => doc.get_dictionary(*r).ok(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        };
        if let Some(d) = info_dict {
            title = pdf_dict_string(d, b"Title");
            author = pdf_dict_string(d, b"Author");
        }
    }
    let pages = doc.get_pages();
    let mut page_sizes = Vec::with_capacity(pages.len());
    for (_page_num, page_id) in pages {
        let (w, h) = page_media_box(&doc, page_id).unwrap_or((612.0, 792.0));
        page_sizes.push((w, h));
    }
    if page_sizes.is_empty() {
        page_sizes.push((612.0, 792.0));
    }
    Ok(PdfDocumentSummary {
        title,
        author,
        page_sizes,
    })
}

fn pdf_dict_string(dict: &lopdf::Dictionary, key: &[u8]) -> Option<String> {
    match dict.get(key).ok()? {
        Object::String(bytes, _) => {
            let s = String::from_utf8_lossy(bytes).trim().to_string();
            (!s.is_empty()).then_some(s)
        }
        _ => None,
    }
}

fn page_rotation(doc: &Document, page_id: lopdf::ObjectId) -> i32 {
    doc.get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Rotate").ok())
        .and_then(|o| match o {
            Object::Integer(i) => Some((*i as i32).rem_euclid(360)),
            _ => None,
        })
        .unwrap_or(0)
}

fn obj_to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(f) => Some(*f),
        _ => None,
    }
}

#[derive(Default)]
struct FontDecodeMap {
    two_byte: bool,
    cmap: HashMap<u16, String>,
    differences: HashMap<u8, char>,
}

fn parse_hex_u16(s: &str) -> Option<(u16, usize)> {
    let hex = s.trim();
    if hex.is_empty() {
        return None;
    }
    u16::from_str_radix(hex, 16).ok().map(|v| (v, hex.len()))
}

fn decode_utf16_hex(hex: &str) -> Option<String> {
    let clean: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() < 2 || clean.len() % 2 != 0 {
        return None;
    }
    let bytes: Vec<u8> = (0..clean.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(&clean[i..i + 2], 16).ok())
        .collect();
    if bytes.len() >= 2 && bytes.len() % 2 == 0 {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        Some(String::from_utf16_lossy(&u16s))
    } else if bytes.len() == 1 {
        Some((bytes[0] as char).to_string())
    } else {
        None
    }
}

fn extract_angle_tokens(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(s) = rest.find('<') {
        let after = &rest[s + 1..];
        if let Some(e) = after.find('>') {
            out.push(&after[..e]);
            rest = &after[e + 1..];
        } else {
            break;
        }
    }
    out
}

fn parse_tounicode_cmap(data: &[u8]) -> FontDecodeMap {
    let text = String::from_utf8_lossy(data);
    let mut map = FontDecodeMap::default();
    let mut in_bfchar = false;
    let mut in_bfrange = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.ends_with("beginbfchar") {
            in_bfchar = true;
            continue;
        }
        if line == "endbfchar" {
            in_bfchar = false;
            continue;
        }
        if line.ends_with("beginbfrange") {
            in_bfrange = true;
            continue;
        }
        if line == "endbfrange" {
            in_bfrange = false;
            continue;
        }

        if in_bfchar {
            let toks = extract_angle_tokens(line);
            for pair in toks.chunks_exact(2) {
                if let (Some((src, src_len)), Some(dst)) = (parse_hex_u16(pair[0]), decode_utf16_hex(pair[1])) {
                    if src_len >= 4 {
                        map.two_byte = true;
                    }
                    map.cmap.insert(src, dst);
                }
            }
        } else if in_bfrange {
            let toks = extract_angle_tokens(line);
            if toks.len() >= 3 {
                if let (Some((start, slen)), Some((end, _))) = (parse_hex_u16(toks[0]), parse_hex_u16(toks[1])) {
                    if slen >= 4 {
                        map.two_byte = true;
                    }
                    if line.contains('[') {
                        for (offset, dst_hex) in toks[2..].iter().enumerate() {
                            if let (Some(code), Some(dst)) = (start.checked_add(offset as u16), decode_utf16_hex(dst_hex)) {
                                if code <= end {
                                    map.cmap.insert(code, dst);
                                }
                            }
                        }
                    } else if let Some((mut dst_code, _)) = parse_hex_u16(toks[2]) {
                        for code in start..=end.min(start.saturating_add(512)) {
                            if let Some(ch) = char::from_u32(dst_code as u32) {
                                map.cmap.insert(code, ch.to_string());
                            }
                            dst_code = dst_code.saturating_add(1);
                        }
                    }
                }
            }
        }
    }
    map
}

fn glyph_name_to_char(name: &[u8]) -> Option<char> {
    match name {
        b"space" => Some(' '),
        b"bullet" => Some('•'),
        b"endash" => Some('–'),
        b"emdash" => Some('—'),
        b"quoteleft" => Some('‘'),
        b"quoteright" => Some('’'),
        b"quotedblleft" => Some('“'),
        b"quotedblright" => Some('”'),
        b"ellipsis" => Some('…'),
        b"hyphen" => Some('-'),
        _ => None,
    }
}

fn build_font_maps(
    doc: &Document,
    resources: Option<&lopdf::Dictionary>,
) -> HashMap<Vec<u8>, FontDecodeMap> {
    let mut out = HashMap::new();
    let Some(res) = resources else {
        return out;
    };
    let font_dict = match res.get(b"Font").ok() {
        Some(Object::Dictionary(d)) => Some(d),
        Some(Object::Reference(r)) => doc.get_dictionary(*r).ok(),
        _ => None,
    };
    let Some(font_dict) = font_dict else {
        return out;
    };

    for (name, obj) in font_dict.iter() {
        let fdict = match obj {
            Object::Dictionary(d) => Some(d),
            Object::Reference(r) => doc.get_dictionary(*r).ok(),
            _ => None,
        };
        let Some(fdict) = fdict else {
            continue;
        };
        let mut f_map = if let Ok(tu_obj) = fdict.get(b"ToUnicode") {
            let tu_stream = match tu_obj {
                Object::Reference(r) => doc.get_object(*r).ok(),
                other => Some(other),
            };
            if let Some(Object::Stream(st)) = tu_stream {
                let bytes = st.decompressed_content().unwrap_or_else(|_| st.content.clone());
                parse_tounicode_cmap(&bytes)
            } else {
                FontDecodeMap::default()
            }
        } else {
            FontDecodeMap::default()
        };

        if let Ok(enc_obj) = fdict.get(b"Encoding") {
            let enc_dict = match enc_obj {
                Object::Reference(r) => doc.get_dictionary(*r).ok(),
                Object::Dictionary(d) => Some(d),
                _ => None,
            };
            if let Some(ed) = enc_dict {
                if let Ok(Object::Array(diffs)) = ed.get(b"Differences") {
                    let mut code = 0u8;
                    for item in diffs {
                        match item {
                            Object::Integer(i) => code = (*i).clamp(0, 255) as u8,
                            Object::Name(gname) => {
                                if let Some(ch) = glyph_name_to_char(gname) {
                                    f_map.differences.insert(code, ch);
                                }
                                code = code.wrapping_add(1);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if fdict
            .get(b"Subtype")
            .ok()
            .and_then(|o| o.as_name().ok())
            == Some(b"Type0")
        {
            f_map.two_byte = true;
        }

        out.insert(name.clone(), f_map);
    }
    out
}

fn winansi_byte_to_char(b: u8) -> char {
    match b {
        0x80 => '€',
        0x82 => '‚',
        0x84 => '„',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x99 => '™',
        0xA0 => ' ',
        b if b >= 0x20 => b as char,
        _ => ' ',
    }
}

fn decode_pdf_text_with_font(bytes: &[u8], font: Option<&FontDecodeMap>) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if let Some(f) = font {
        if !f.cmap.is_empty() {
            let mut out = String::with_capacity(bytes.len());
            if f.two_byte && bytes.len() >= 2 {
                for pair in bytes.chunks_exact(2) {
                    let code = u16::from_be_bytes([pair[0], pair[1]]);
                    if let Some(mapped) = f.cmap.get(&code) {
                        out.push_str(mapped);
                    } else if let Some(ch) = char::from_u32(code as u32) {
                        if !ch.is_control() || ch == ' ' {
                            out.push(ch);
                        }
                    }
                }
                return out;
            }
            for &b in bytes {
                if let Some(mapped) = f.cmap.get(&(b as u16)) {
                    out.push_str(mapped);
                } else if let Some(&ch) = f.differences.get(&b) {
                    out.push(ch);
                } else {
                    out.push(winansi_byte_to_char(b));
                }
            }
            return out;
        }
        if !f.differences.is_empty() {
            return bytes
                .iter()
                .map(|&b| f.differences.get(&b).copied().unwrap_or_else(|| winansi_byte_to_char(b)))
                .collect();
        }
    }
    bytes.iter().map(|&b| winansi_byte_to_char(b)).collect()
}

#[derive(Clone, Copy)]
struct PdfGraphicsState {
    ctm: [f32; 6],
    stroke_color: (f32, f32, f32),
    fill_color: (f32, f32, f32),
    line_width: f32,
}

impl Default for PdfGraphicsState {
    fn default() -> Self {
        Self {
            ctm: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            stroke_color: (0.0, 0.0, 0.0),
            fill_color: (0.0, 0.0, 0.0),
            line_width: 1.0,
        }
    }
}

fn mat_mul(m1: [f32; 6], m2: [f32; 6]) -> [f32; 6] {
    [
        m1[0] * m2[0] + m1[1] * m2[2],
        m1[0] * m2[1] + m1[1] * m2[3],
        m1[2] * m2[0] + m1[3] * m2[2],
        m1[2] * m2[1] + m1[3] * m2[3],
        m1[4] * m2[0] + m1[5] * m2[2] + m2[4],
        m1[4] * m2[1] + m1[5] * m2[3] + m2[5],
    ]
}

fn transform_pt(ctm: [f32; 6], x: f32, y: f32) -> (f32, f32) {
    (
        ctm[0] * x + ctm[2] * y + ctm[4],
        ctm[1] * x + ctm[3] * y + ctm[5],
    )
}

fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(payload);
    let mut crc_buf = Vec::with_capacity(4 + payload.len());
    crc_buf.extend_from_slice(chunk_type);
    crc_buf.extend_from_slice(payload);
    out.extend_from_slice(&crc32_ieee(&crc_buf).to_be_bytes());
}

fn raw_pixels_to_png_data_uri(
    pixels: &[u8],
    w: u32,
    h: u32,
    channels: u8,
) -> Option<String> {
    use std::io::Write;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let color_type = match channels {
        1 => 0_u8,
        3 => 2_u8,
        4 => 6_u8,
        _ => return None,
    };
    let row_bytes = (w as usize) * (channels as usize);
    if pixels.len() < row_bytes * (h as usize) {
        return None;
    }
    let mut raw_scanlines = Vec::with_capacity((row_bytes + 1) * (h as usize));
    for row in 0..(h as usize) {
        raw_scanlines.push(0_u8);
        let start = row * row_bytes;
        raw_scanlines.extend_from_slice(&pixels[start..start + row_bytes]);
    }
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    zlib.write_all(&raw_scanlines).ok()?;
    let idat = zlib.finish().ok()?;

    let mut png = Vec::with_capacity(64 + idat.len());
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(color_type);
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &idat);
    push_png_chunk(&mut png, b"IEND", &[]);
    Some(format!("data:image/png;base64,{}", b64_encode(&png)))
}

fn stream_filter_names(dict: &lopdf::Dictionary) -> Vec<String> {
    match dict.get(b"Filter").ok() {
        Some(Object::Name(n)) => vec![String::from_utf8_lossy(n).to_string()],
        Some(Object::Array(arr)) => arr
            .iter()
            .filter_map(|o| match o {
                Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn resolve_xobject_dict<'a>(
    doc: &'a Document,
    resources: &'a lopdf::Dictionary,
) -> Option<&'a lopdf::Dictionary> {
    match resources.get(b"XObject").ok()? {
        Object::Dictionary(d) => Some(d),
        Object::Reference(r) => doc.get_dictionary(*r).ok(),
        _ => None,
    }
}

fn resolve_resources<'a>(
    doc: &'a Document,
    dict: &'a lopdf::Dictionary,
) -> Option<&'a lopdf::Dictionary> {
    match dict.get(b"Resources").ok()? {
        Object::Dictionary(d) => Some(d),
        Object::Reference(r) => doc.get_dictionary(*r).ok(),
        _ => None,
    }
}

fn extract_image_data_uri(doc: &Document, stream: &Stream) -> Option<String> {
    let filters = stream_filter_names(&stream.dict);
    if filters.iter().any(|f| f == "DCTDecode") {
        // Raw JPEG stream
        return Some(format!("data:image/jpeg;base64,{}", b64_encode(&stream.content)));
    }
    let w = stream
        .dict
        .get(b"Width")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    let h = stream
        .dict
        .get(b"Height")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0) as u32;
    let bpc = stream
        .dict
        .get(b"BitsPerComponent")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(8);
    if bpc != 8 || w == 0 || h == 0 {
        return None;
    }
    let channels: u8 = match stream.dict.get(b"ColorSpace").ok() {
        Some(Object::Name(n)) if n == b"DeviceGray" => 1,
        Some(Object::Name(n)) if n == b"DeviceRGB" => 3,
        Some(Object::Name(n)) if n == b"DeviceCMYK" => 4,
        Some(Object::Reference(r)) => match doc.get_object(*r).ok() {
            Some(Object::Name(n)) if n == b"DeviceGray" => 1,
            _ => 3,
        },
        _ => 3,
    };
    let decoded = if filters.is_empty() {
        stream.content.clone()
    } else {
        stream.decompressed_content().ok()?
    };
    if channels == 4 {
        // Convert CMYK to RGB
        let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
        for cmyk in decoded.chunks_exact(4) {
            let c = cmyk[0] as f32 / 255.0;
            let m = cmyk[1] as f32 / 255.0;
            let y = cmyk[2] as f32 / 255.0;
            let k = cmyk[3] as f32 / 255.0;
            rgb.push((((1.0 - c) * (1.0 - k)) * 255.0).round() as u8);
            rgb.push((((1.0 - m) * (1.0 - k)) * 255.0).round() as u8);
            rgb.push((((1.0 - y) * (1.0 - k)) * 255.0).round() as u8);
        }
        raw_pixels_to_png_data_uri(&rgb, w, h, 3)
    } else {
        raw_pixels_to_png_data_uri(&decoded, w, h, channels)
    }
}

#[allow(clippy::too_many_arguments)]
fn interpret_content_stream(
    doc: &Document,
    raw_stream: &[u8],
    resources: Option<&lopdf::Dictionary>,
    page_w: f32,
    page_h: f32,
    initial_ctm: [f32; 6],
    depth: u8,
    images: &mut Vec<PdfImageItem>,
    vectors: &mut Vec<PdfVectorPath>,
    runs: &mut Vec<PdfTextRun>,
) {
    if depth > 4 {
        return;
    }
    let Ok(content) = Content::decode(raw_stream) else {
        return;
    };
    let font_maps = build_font_maps(doc, resources);
    let mut stack: Vec<PdfGraphicsState> = Vec::new();
    let mut gs = PdfGraphicsState {
        ctm: initial_ctm,
        ..Default::default()
    };
    let mut path_buf = String::new();
    let mut in_text = false;
    let mut text_matrix = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut text_line_matrix = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut leading = 14.0_f32;
    let mut font_size = 12.0_f32;
    let mut active_font: Option<Vec<u8>> = None;

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => stack.push(gs),
            "Q" => {
                if let Some(prev) = stack.pop() {
                    gs = prev;
                }
            }
            "cm" if op.operands.len() >= 6 => {
                let m = [
                    obj_to_f32(&op.operands[0]).unwrap_or(1.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[2]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[3]).unwrap_or(1.0),
                    obj_to_f32(&op.operands[4]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[5]).unwrap_or(0.0),
                ];
                gs.ctm = mat_mul(m, gs.ctm);
            }
            "w" if !op.operands.is_empty() => {
                gs.line_width = obj_to_f32(&op.operands[0]).unwrap_or(1.0).abs().clamp(0.4, 16.0);
            }
            "RG" if op.operands.len() >= 3 => {
                gs.stroke_color = (
                    obj_to_f32(&op.operands[0]).unwrap_or(0.0).clamp(0.0, 1.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0).clamp(0.0, 1.0),
                    obj_to_f32(&op.operands[2]).unwrap_or(0.0).clamp(0.0, 1.0),
                );
            }
            "rg" if op.operands.len() >= 3 => {
                gs.fill_color = (
                    obj_to_f32(&op.operands[0]).unwrap_or(0.0).clamp(0.0, 1.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0).clamp(0.0, 1.0),
                    obj_to_f32(&op.operands[2]).unwrap_or(0.0).clamp(0.0, 1.0),
                );
            }
            "G" if !op.operands.is_empty() => {
                let g = obj_to_f32(&op.operands[0]).unwrap_or(0.0).clamp(0.0, 1.0);
                gs.stroke_color = (g, g, g);
            }
            "g" if !op.operands.is_empty() => {
                let g = obj_to_f32(&op.operands[0]).unwrap_or(0.0).clamp(0.0, 1.0);
                gs.fill_color = (g, g, g);
            }
            "m" if op.operands.len() >= 2 => {
                let (x, y) = transform_pt(
                    gs.ctm,
                    obj_to_f32(&op.operands[0]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0),
                );
                path_buf.push_str(&format!("M {:.2} {:.2} ", x, page_h - y));
            }
            "l" if op.operands.len() >= 2 => {
                let (x, y) = transform_pt(
                    gs.ctm,
                    obj_to_f32(&op.operands[0]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0),
                );
                path_buf.push_str(&format!("L {:.2} {:.2} ", x, page_h - y));
            }
            "c" if op.operands.len() >= 6 => {
                let (x1, y1) = transform_pt(
                    gs.ctm,
                    obj_to_f32(&op.operands[0]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0),
                );
                let (x2, y2) = transform_pt(
                    gs.ctm,
                    obj_to_f32(&op.operands[2]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[3]).unwrap_or(0.0),
                );
                let (x3, y3) = transform_pt(
                    gs.ctm,
                    obj_to_f32(&op.operands[4]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[5]).unwrap_or(0.0),
                );
                path_buf.push_str(&format!(
                    "C {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} ",
                    x1,
                    page_h - y1,
                    x2,
                    page_h - y2,
                    x3,
                    page_h - y3
                ));
            }
            "re" if op.operands.len() >= 4 => {
                let rx = obj_to_f32(&op.operands[0]).unwrap_or(0.0);
                let ry = obj_to_f32(&op.operands[1]).unwrap_or(0.0);
                let rw = obj_to_f32(&op.operands[2]).unwrap_or(0.0);
                let rh = obj_to_f32(&op.operands[3]).unwrap_or(0.0);
                let p0 = transform_pt(gs.ctm, rx, ry);
                let p1 = transform_pt(gs.ctm, rx + rw, ry);
                let p2 = transform_pt(gs.ctm, rx + rw, ry + rh);
                let p3 = transform_pt(gs.ctm, rx, ry + rh);
                path_buf.push_str(&format!(
                    "M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} Z ",
                    p0.0,
                    page_h - p0.1,
                    p1.0,
                    page_h - p1.1,
                    p2.0,
                    page_h - p2.1,
                    p3.0,
                    page_h - p3.1
                ));
            }
            "h" => path_buf.push_str("Z "),
            "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" | "n" => {
                if op.operator == "s" || op.operator == "b" || op.operator == "b*" {
                    path_buf.push_str("Z ");
                }
                let do_stroke = matches!(op.operator.as_str(), "S" | "s" | "B" | "B*" | "b" | "b*");
                let do_fill = matches!(
                    op.operator.as_str(),
                    "f" | "F" | "f*" | "B" | "B*" | "b" | "b*"
                );
                if (do_stroke || do_fill) && !path_buf.is_empty() && vectors.len() < 4000 {
                    vectors.push(PdfVectorPath {
                        svg_d: path_buf.trim().to_string(),
                        stroke: do_stroke.then_some(gs.stroke_color),
                        fill: do_fill.then_some(gs.fill_color),
                        stroke_width: gs.line_width,
                    });
                }
                path_buf.clear();
            }
            "Do" if !op.operands.is_empty() => {
                if let (Some(res), Object::Name(name)) = (resources, &op.operands[0]) {
                    if let Some(xobjs) = resolve_xobject_dict(doc, res) {
                        if let Ok(obj) = xobjs.get(name) {
                            let target_stream = match obj {
                                Object::Reference(r) => doc.get_object(*r).ok(),
                                other => Some(other),
                            };
                            if let Some(Object::Stream(xstream)) = target_stream {
                                let subtype = xstream
                                    .dict
                                    .get(b"Subtype")
                                    .ok()
                                    .and_then(|o| o.as_name().ok());
                                if subtype == Some(b"Image") && images.len() < 64 {
                                    if let Some(data_uri) = extract_image_data_uri(doc, xstream) {
                                        let corners = [
                                            transform_pt(gs.ctm, 0.0, 0.0),
                                            transform_pt(gs.ctm, 1.0, 0.0),
                                            transform_pt(gs.ctm, 0.0, 1.0),
                                            transform_pt(gs.ctm, 1.0, 1.0),
                                        ];
                                        let min_x = corners.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                                        let max_x = corners.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
                                        let min_y = corners.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
                                        let max_y = corners.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
                                        let iw = ((max_x - min_x) / page_w.max(1.0)).clamp(0.01, 1.0);
                                        let ih = ((max_y - min_y) / page_h.max(1.0)).clamp(0.01, 1.0);
                                        let ix = (min_x / page_w.max(1.0)).clamp(0.0, 1.0 - iw);
                                        let iy = (1.0 - (max_y / page_h.max(1.0))).clamp(0.0, 1.0 - ih);
                                        images.push(PdfImageItem {
                                            x: ix,
                                            y: iy,
                                            width: iw,
                                            height: ih,
                                            data_uri,
                                        });
                                    }
                                } else if subtype == Some(b"Form") {
                                    let form_res = resolve_resources(doc, &xstream.dict).or(resources);
                                    let form_m = match xstream.dict.get(b"Matrix").ok() {
                                        Some(Object::Array(arr)) if arr.len() >= 6 => [
                                            obj_to_f32(&arr[0]).unwrap_or(1.0),
                                            obj_to_f32(&arr[1]).unwrap_or(0.0),
                                            obj_to_f32(&arr[2]).unwrap_or(0.0),
                                            obj_to_f32(&arr[3]).unwrap_or(1.0),
                                            obj_to_f32(&arr[4]).unwrap_or(0.0),
                                            obj_to_f32(&arr[5]).unwrap_or(0.0),
                                        ],
                                        _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                                    };
                                    let form_bytes = xstream
                                        .decompressed_content()
                                        .unwrap_or_else(|_| xstream.content.clone());
                                    interpret_content_stream(
                                        doc,
                                        &form_bytes,
                                        form_res,
                                        page_w,
                                        page_h,
                                        mat_mul(form_m, gs.ctm),
                                        depth + 1,
                                        images,
                                        vectors,
                                        runs,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            "BT" => {
                in_text = true;
                text_matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                text_line_matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
            }
            "ET" => {
                in_text = false;
            }
            "Tf" if op.operands.len() >= 2 => {
                if let Object::Name(fname) = &op.operands[0] {
                    active_font = Some(fname.clone());
                }
                if let Some(sz) = obj_to_f32(&op.operands[1]) {
                    font_size = sz.abs().clamp(1.0, 200.0);
                }
            }
            "TL" if !op.operands.is_empty() => {
                if let Some(tl) = obj_to_f32(&op.operands[0]) {
                    leading = tl.abs().max(4.0);
                }
            }
            "Tm" if in_text && op.operands.len() >= 6 => {
                text_matrix = [
                    obj_to_f32(&op.operands[0]).unwrap_or(1.0),
                    obj_to_f32(&op.operands[1]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[2]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[3]).unwrap_or(1.0),
                    obj_to_f32(&op.operands[4]).unwrap_or(0.0),
                    obj_to_f32(&op.operands[5]).unwrap_or(0.0),
                ];
                text_line_matrix = text_matrix;
            }
            "Td" | "TD" if in_text && op.operands.len() >= 2 => {
                let dx = obj_to_f32(&op.operands[0]).unwrap_or(0.0);
                let dy = obj_to_f32(&op.operands[1]).unwrap_or(0.0);
                text_line_matrix = mat_mul([1.0, 0.0, 0.0, 1.0, dx, dy], text_line_matrix);
                text_matrix = text_line_matrix;
                if op.operator == "TD" {
                    leading = (-dy).abs().max(4.0);
                }
            }
            "T*" if in_text => {
                text_line_matrix = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -leading], text_line_matrix);
                text_matrix = text_line_matrix;
            }
            "Tj" | "'" | "\"" if in_text && !op.operands.is_empty() => {
                if op.operator == "'" || op.operator == "\"" {
                    text_line_matrix = mat_mul([1.0, 0.0, 0.0, 1.0, 0.0, -leading], text_line_matrix);
                    text_matrix = text_line_matrix;
                }
                if let Some(Object::String(bytes, _)) = op.operands.last() {
                    let f_map = active_font.as_ref().and_then(|n| font_maps.get(n));
                    let s = decode_pdf_text_with_font(bytes, f_map);
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        let rm = mat_mul(text_matrix, gs.ctm);
                        let eff_fs = (font_size * rm[1].hypot(rm[3]).max(0.01)).clamp(6.0, 96.0);
                        let y_top = rm[5] + eff_fs * 0.85;
                        runs.push(PdfTextRun {
                            x: (rm[4] / page_w.max(1.0)).clamp(0.0, 0.96),
                            y: (1.0 - (y_top / page_h.max(1.0))).clamp(0.0, 0.98),
                            font_size: eff_fs,
                            color: gs.fill_color,
                            text: trimmed.to_string(),
                        });
                    }
                }
            }
            "TJ" if in_text && !op.operands.is_empty() => {
                if let Object::Array(arr) = &op.operands[0] {
                    let f_map = active_font.as_ref().and_then(|n| font_maps.get(n));
                    let mut buf = String::new();
                    for item in arr {
                        match item {
                            Object::String(bytes, _) => {
                                buf.push_str(&decode_pdf_text_with_font(bytes, f_map));
                            }
                            Object::Integer(kern) if *kern < -180 => buf.push(' '),
                            Object::Real(kern) if *kern < -180.0 => buf.push(' '),
                            _ => {}
                        }
                    }
                    let trimmed = buf.trim();
                    if !trimmed.is_empty() {
                        let rm = mat_mul(text_matrix, gs.ctm);
                        let eff_fs = (font_size * rm[1].hypot(rm[3]).max(0.01)).clamp(6.0, 96.0);
                        let y_top = rm[5] + eff_fs * 0.85;
                        runs.push(PdfTextRun {
                            x: (rm[4] / page_w.max(1.0)).clamp(0.0, 0.96),
                            y: (1.0 - (y_top / page_h.max(1.0))).clamp(0.0, 0.98),
                            font_size: eff_fs,
                            color: gs.fill_color,
                            text: trimmed.to_string(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_page_from_doc(
    doc: &Document,
    page_id: lopdf::ObjectId,
    page_num: u32,
) -> PdfPageContent {
    let (width, height) = page_media_box(doc, page_id).unwrap_or((612.0, 792.0));
    let rotation = page_rotation(doc, page_id);
    let resources = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| resolve_resources(doc, d));

    let mut images = Vec::new();
    let mut vectors = Vec::new();
    let mut runs = Vec::new();
    if let Ok(raw_stream) = doc.get_page_content(page_id) {
        interpret_content_stream(
            doc,
            &raw_stream,
            resources,
            width,
            height,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            0,
            &mut images,
            &mut vectors,
            &mut runs,
        );
    }

    // Only run full font-table extract_text fallback if content-stream runs are empty,
    // saving significant CPU and memory on every page turn.
    let plain_text = if runs.is_empty() {
        doc.extract_text(&[page_num])
            .unwrap_or_default()
            .trim()
            .to_string()
    } else {
        String::new()
    };

    PdfPageContent {
        page_num,
        width,
        height,
        rotation,
        images,
        vectors,
        runs,
        plain_text,
    }
}

/// Extract embedded images, vector paths, positioned text spans, and plain text for a single 1-indexed PDF page.
pub fn read_pdf_page_from_path(path: &Path, page_num: u32) -> Result<PdfPageContent, String> {
    let doc = Document::load(path).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();
    let Some(&page_id) = pages.get(&page_num) else {
        return Err(format!("Page {page_num} not found"));
    };
    Ok(extract_page_from_doc(&doc, page_id, page_num))
}

/// Extract a small window of 1-indexed PDF pages in a single file load for smooth continuous scrolling.
pub fn read_pdf_pages_window_from_path(
    path: &Path,
    page_nums: &[u32],
) -> Result<Vec<PdfPageContent>, String> {
    if page_nums.is_empty() {
        return Ok(Vec::new());
    }
    let doc = Document::load(path).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();
    let mut out = Vec::with_capacity(page_nums.len());
    for &page_num in page_nums {
        if let Some(&page_id) = pages.get(&page_num) {
            out.push(extract_page_from_doc(&doc, page_id, page_num));
        }
    }
    Ok(out)
}

/// Search across all pages in a PDF on disk and return `(page_num, snippet)` matches.
pub fn search_pdf_in_path(
    path: &Path,
    query: &str,
    max_hits: usize,
) -> Result<Vec<(u32, String)>, String> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let doc = Document::load(path).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let page_nums: Vec<u32> = doc.get_pages().keys().copied().collect();
    let mut hits = Vec::new();
    for p in page_nums {
        if hits.len() >= max_hits {
            break;
        }
        if let Ok(txt) = doc.extract_text(&[p]) {
            let lower = txt.to_ascii_lowercase();
            if let Some(pos) = lower.find(&q) {
                let start = txt.floor_char_boundary(pos.saturating_sub(36));
                let end = txt.ceil_char_boundary((pos + q.len() + 48).min(txt.len()));
                let snippet = txt[start..end].replace(['\r', '\n'], " ").trim().to_string();
                hits.push((p, snippet));
            }
        }
    }
    Ok(hits)
}

/// Extract up to `max_chars` of plain text from a PDF using `lopdf` (used for vault indexing & preview).
pub fn extract_pdf_text_for_index(path: &Path, max_chars: usize) -> Result<String, String> {
    let doc = Document::load(path).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let mut page_nums: Vec<u32> = doc.get_pages().keys().copied().collect();
    page_nums.sort_unstable();
    let mut out = String::new();
    let mut count = 0usize;
    for p in page_nums {
        if count >= max_chars {
            break;
        }
        if let Ok(txt) = doc.extract_text(&[p]) {
            for word in txt.split_whitespace() {
                if count >= max_chars {
                    break;
                }
                if !out.is_empty() {
                    out.push(' ');
                    count += 1;
                }
                for ch in word.chars() {
                    if count >= max_chars {
                        break;
                    }
                    out.push(ch);
                    count += 1;
                }
            }
        }
    }
    Ok(out)
}

/// Rotate a single 1-indexed page in `bytes` by `delta_deg` (e.g. `90` or `-90`).
pub fn rotate_pdf_page(bytes: &[u8], page_num: u32, delta_deg: i32) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(bytes).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();
    let Some(&page_id) = pages.get(&page_num) else {
        return Err(format!("Page {page_num} not found"));
    };
    let cur = page_rotation(&doc, page_id);
    let next = (cur + delta_deg).rem_euclid(360);
    if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
        page_dict.set("Rotate", Object::Integer(next as i64));
    }
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| format!("Failed to save rotated PDF: {e}"))?;
    Ok(out)
}

/// Delete a single 1-indexed page from `bytes` (requires at least 2 pages).
pub fn delete_pdf_page(bytes: &[u8], page_num: u32) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(bytes).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();
    if pages.len() <= 1 {
        return Err("Cannot delete the only remaining page".to_string());
    }
    if !pages.contains_key(&page_num) {
        return Err(format!("Page {page_num} not found"));
    }
    doc.delete_pages(&[page_num]);
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| format!("Failed to save PDF after deleting page: {e}"))?;
    Ok(out)
}

/// Read `(width, height)` in PDF points for each page in `bytes`.
pub fn get_pdf_page_sizes(bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let doc = Document::load_mem(bytes).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();
    let mut sizes = Vec::with_capacity(pages.len());
    for (_page_num, page_id) in pages {
        let (w, h) = page_media_box(&doc, page_id).unwrap_or((612.0, 792.0));
        sizes.push((w, h));
    }
    if sizes.is_empty() {
        sizes.push((612.0, 792.0));
    }
    Ok(sizes)
}

fn page_media_box(doc: &Document, page_id: lopdf::ObjectId) -> Option<(f32, f32)> {
    let page_dict = doc.get_dictionary(page_id).ok()?;
    let media_box = page_dict.get(b"MediaBox").ok()?;
    let arr = match media_box {
        Object::Array(a) => a,
        Object::Reference(r) => match doc.get_object(*r).ok()? {
            Object::Array(a) => a,
            _ => return None,
        },
        _ => return None,
    };
    if arr.len() < 4 {
        return None;
    }
    let num = |o: &Object| -> f32 {
        match o {
            Object::Integer(i) => *i as f32,
            Object::Real(f) => *f,
            _ => 0.0,
        }
    };
    let w = (num(&arr[2]) - num(&arr[0])).abs().max(100.0);
    let h = (num(&arr[3]) - num(&arr[1])).abs().max(100.0);
    Some((w, h))
}

fn escape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\r' | '\n' => out.push(' '),
            c if c.is_ascii() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// Bake annotations and signatures into a PDF document and return the updated PDF bytes.
pub fn apply_pdf_annotations(
    bytes: &[u8],
    annotations: &[PdfAnnotation],
) -> Result<Vec<u8>, String> {
    if annotations.is_empty() {
        return Ok(bytes.to_vec());
    }

    let mut doc = Document::load_mem(bytes).map_err(|e| format!("Failed to parse PDF: {e}"))?;
    let pages = doc.get_pages();

    // Group annotations by 1-indexed page number.
    let mut by_page: BTreeMap<u32, Vec<&PdfAnnotation>> = BTreeMap::new();
    for ann in annotations {
        by_page.entry(ann.page).or_default().push(ann);
    }

    // Create shared Helvetica font and translucent ExtGState for highlights.
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let gs_alpha_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => 0.35_f32,
        "CA" => 0.35_f32,
    });

    for (page_num, page_anns) in by_page {
        let Some(&page_id) = pages.get(&page_num) else {
            continue;
        };
        let (pw, ph) = page_media_box(&doc, page_id).unwrap_or((612.0, 792.0));

        // Ensure page Resources has our font & ExtGState.
        ensure_page_resources(&mut doc, page_id, font_id, gs_alpha_id)?;

        let mut ops = String::new();
        for ann in page_anns {
            match &ann.kind {
                PdfAnnotationKind::Highlight {
                    width,
                    height,
                    color,
                } => {
                    let rx = ann.x * pw;
                    let rw = width * pw;
                    let rh = height * ph;
                    let ry = (1.0 - ann.y) * ph - rh;
                    ops.push_str(&format!(
                        "q /GS_ORY gs {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f Q\n",
                        color.0, color.1, color.2, rx, ry, rw, rh
                    ));
                }
                PdfAnnotationKind::Whiteout { width, height } => {
                    let rx = ann.x * pw;
                    let rw = width * pw;
                    let rh = height * ph;
                    let ry = (1.0 - ann.y) * ph - rh;
                    ops.push_str(&format!(
                        "q 1.000 1.000 1.000 rg {:.2} {:.2} {:.2} {:.2} re f Q\n",
                        rx, ry, rw, rh
                    ));
                }
                PdfAnnotationKind::Text {
                    text,
                    font_size,
                    color,
                } => {
                    let tx = ann.x * pw;
                    let ty = (1.0 - ann.y) * ph - *font_size;
                    let safe = escape_pdf_literal(text);
                    ops.push_str(&format!(
                        "q BT /F_ORY 1 Tf {:.2} Tf {:.3} {:.3} {:.3} rg 1 0 0 1 {:.2} {:.2} Tm ({safe}) Tj ET Q\n",
                        font_size, color.0, color.1, color.2, tx, ty
                    ));
                }
                PdfAnnotationKind::Freehand {
                    points,
                    stroke_width,
                    color,
                } => {
                    if points.len() >= 2 {
                        ops.push_str(&format!(
                            "q 1 J 1 j {:.2} w {:.3} {:.3} {:.3} RG ",
                            stroke_width, color.0, color.1, color.2
                        ));
                        let (x0, y0) = points[0];
                        ops.push_str(&format!("{:.2} {:.2} m ", x0 * pw, (1.0 - y0) * ph));
                        for &(px, py) in &points[1..] {
                            ops.push_str(&format!("{:.2} {:.2} l ", px * pw, (1.0 - py) * ph));
                        }
                        ops.push_str("S Q\n");
                    }
                }
                PdfAnnotationKind::Signature {
                    strokes,
                    typed,
                    width,
                    height,
                    color,
                } => {
                    let bx = ann.x * pw;
                    let bw = width * pw;
                    let bh = height * ph;
                    let by_top = (1.0 - ann.y) * ph;

                    if !strokes.is_empty() {
                        ops.push_str(&format!(
                            "q 1 J 1 j 1.8 w {:.3} {:.3} {:.3} RG ",
                            color.0, color.1, color.2
                        ));
                        for stroke in strokes {
                            if stroke.len() >= 2 {
                                let (sx0, sy0) = stroke[0];
                                ops.push_str(&format!(
                                    "{:.2} {:.2} m ",
                                    bx + sx0 * bw,
                                    by_top - sy0 * bh
                                ));
                                for &(sx, sy) in &stroke[1..] {
                                    ops.push_str(&format!(
                                        "{:.2} {:.2} l ",
                                        bx + sx * bw,
                                        by_top - sy * bh
                                    ));
                                }
                            }
                        }
                        ops.push_str("S Q\n");
                    } else if let Some(sig_text) = typed {
                        let safe = escape_pdf_literal(sig_text);
                        let fs = (bh * 0.55).clamp(12.0, 32.0);
                        let ty = by_top - bh * 0.68;
                        ops.push_str(&format!(
                            "q BT /F_ORY {:.2} Tf {:.3} {:.3} {:.3} rg 1 0 -0.22 1 {:.2} {:.2} Tm ({safe}) Tj ET Q\n",
                            fs, color.0, color.1, color.2, bx + 4.0, ty
                        ));
                    }
                }
            }
        }

        if !ops.is_empty() {
            let stream = Stream::new(dictionary! {}, ops.into_bytes());
            let stream_id = doc.add_object(stream);
            append_content_stream(&mut doc, page_id, stream_id)?;
        }
    }

    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| format!("Failed to save PDF: {e}"))?;
    Ok(out)
}

fn ensure_page_resources(
    doc: &mut Document,
    page_id: lopdf::ObjectId,
    font_id: lopdf::ObjectId,
    gs_id: lopdf::ObjectId,
) -> Result<(), String> {
    let res_obj = doc
        .get_dictionary(page_id)
        .map_err(|e| e.to_string())?
        .get(b"Resources")
        .cloned()
        .ok();

    let mut res_dict = match res_obj {
        Some(Object::Dictionary(d)) => d,
        Some(Object::Reference(r)) => doc
            .get_dictionary(r)
            .cloned()
            .unwrap_or_else(|_| dictionary! {}),
        _ => dictionary! {},
    };

    let mut font_dict = match res_dict.get(b"Font").ok() {
        Some(Object::Dictionary(d)) => d.clone(),
        Some(Object::Reference(r)) => doc
            .get_dictionary(*r)
            .cloned()
            .unwrap_or_else(|_| dictionary! {}),
        _ => dictionary! {},
    };
    font_dict.set("F_ORY", Object::Reference(font_id));
    res_dict.set("Font", Object::Dictionary(font_dict));

    let mut gs_dict = match res_dict.get(b"ExtGState").ok() {
        Some(Object::Dictionary(d)) => d.clone(),
        Some(Object::Reference(r)) => doc
            .get_dictionary(*r)
            .cloned()
            .unwrap_or_else(|_| dictionary! {}),
        _ => dictionary! {},
    };
    gs_dict.set("GS_ORY", Object::Reference(gs_id));
    res_dict.set("ExtGState", Object::Dictionary(gs_dict));

    if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
        page_dict.set("Resources", Object::Dictionary(res_dict));
    }
    Ok(())
}

fn append_content_stream(
    doc: &mut Document,
    page_id: lopdf::ObjectId,
    new_stream_id: lopdf::ObjectId,
) -> Result<(), String> {
    let existing = doc
        .get_dictionary(page_id)
        .map_err(|e| e.to_string())?
        .get(b"Contents")
        .cloned()
        .ok();

    let next_contents = match existing {
        Some(Object::Reference(r)) => Object::Array(vec![
            Object::Reference(r),
            Object::Reference(new_stream_id),
        ]),
        Some(Object::Array(mut arr)) => {
            arr.push(Object::Reference(new_stream_id));
            Object::Array(arr)
        }
        _ => Object::Reference(new_stream_id),
    };

    if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
        page_dict.set("Contents", next_contents);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::Content;

    #[test]
    fn applies_text_highlight_and_signature_to_pdf() {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(dictionary! {}, Content { operations: vec![] }.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Count" => 1,
            "Kids" => vec![page_id.into()],
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut raw = Vec::new();
        doc.save_to(&mut raw).unwrap();

        let sizes = get_pdf_page_sizes(&raw).unwrap();
        assert_eq!(sizes, vec![(612.0, 792.0)]);

        let anns = vec![
            PdfAnnotation {
                id: "a1".into(),
                page: 1,
                x: 0.1,
                y: 0.2,
                kind: PdfAnnotationKind::Text {
                    text: "Approved".into(),
                    font_size: 14.0,
                    color: (0.0, 0.0, 0.0),
                },
            },
            PdfAnnotation {
                id: "a2".into(),
                page: 1,
                x: 0.5,
                y: 0.7,
                kind: PdfAnnotationKind::Signature {
                    strokes: vec![vec![(0.0, 0.5), (0.5, 0.2), (1.0, 0.6)]],
                    typed: None,
                    width: 0.25,
                    height: 0.08,
                    color: (0.07, 0.1, 0.5),
                },
            },
        ];
        let edited = apply_pdf_annotations(&raw, &anns).unwrap();
        assert!(edited.len() > raw.len());
        let reloaded = Document::load_mem(&edited).unwrap();
        assert_eq!(reloaded.get_pages().len(), 1);

        let rotated = rotate_pdf_page(&edited, 1, 90).unwrap();
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), &rotated).unwrap();
        let summary = get_pdf_summary_from_path(tmp.path()).unwrap();
        assert_eq!(summary.page_sizes, vec![(612.0, 792.0)]);
        let page = read_pdf_page_from_path(tmp.path(), 1).unwrap();
        assert_eq!(page.rotation, 90);
        assert!(page.runs.iter().any(|r| r.text.contains("Approved")));
    }
}
