//! PDF text token extraction with 2D user-space positions.
#![allow(clippy::float_arithmetic)]

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeMap;

use crate::matrix::{Matrix, Rect};

#[derive(Debug, Clone, PartialEq)]
pub struct TextToken {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl TextToken {
    pub fn bounds(&self) -> Rect {
        Rect {
            left: self.x,
            bottom: self.y,
            right: self.x + self.width,
            top: self.y + self.height,
        }
    }
}

#[derive(Debug, Clone)]
struct Glyph {
    ch: char,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn decode_string_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xfe, 0xff]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8(bytes.to_vec())
            .unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect())
    }
}

fn as_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Real(f) => Some(*f),
        Object::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    match obj {
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Dictionary(d) => Some(d),
        _ => None,
    }
}

fn page_resources(doc: &Document, page_id: ObjectId) -> Option<&Dictionary> {
    let mut cur = page_id;
    for _ in 0..32 {
        let dict = doc.get_dictionary(cur).ok()?;
        if let Ok(res_obj) = dict.get(b"Resources")
            && let Some(res) = resolve_dict(doc, res_obj)
        {
            return Some(res);
        }
        cur = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn resource_encodings<'a>(
    doc: &'a Document,
    resources: Option<&'a Dictionary>,
) -> BTreeMap<Vec<u8>, lopdf::Encoding<'a>> {
    let mut map = BTreeMap::new();
    if let Some(res) = resources
        && let Ok(font_obj) = res.get(b"Font")
        && let Some(font_dict) = resolve_dict(doc, font_obj)
    {
        for (name, val) in font_dict.iter() {
            if let Some(fdict) = resolve_dict(doc, val)
                && let Ok(enc) = fdict.get_font_encoding(doc)
            {
                map.insert(name.clone(), enc);
            }
        }
    }
    map
}

/// Extracts positioned text tokens from a page's content stream (and Form XObjects via `Do`).
pub fn extract_page_tokens(doc: &Document, page_id: ObjectId) -> Vec<TextToken> {
    let Ok(content_bytes) = doc.get_page_content(page_id) else {
        return Vec::new();
    };

    let page_fonts = doc.get_page_fonts(page_id).unwrap_or_default();
    let page_encodings: BTreeMap<Vec<u8>, lopdf::Encoding> = page_fonts
        .iter()
        .filter_map(|(name, font)| {
            font.get_font_encoding(doc)
                .ok()
                .map(|enc| (name.clone(), enc))
        })
        .collect();

    let mut glyphs = Vec::new();
    let mut stroked_diagonals: Vec<Segment> = Vec::new();
    let res = page_resources(doc, page_id);
    let local_encodings = resource_encodings(doc, res);
    extract_stream_tokens(
        doc,
        &content_bytes,
        res,
        &[&local_encodings, &page_encodings],
        Matrix::identity(),
        0,
        &mut glyphs,
        &mut stroked_diagonals,
    );

    let mut tokens = group_glyphs_into_tokens(glyphs);
    tokens.extend(crossed_diagonal_tokens(&stroked_diagonals));
    tokens
}

#[allow(clippy::too_many_arguments)]
fn extract_stream_tokens<'a>(
    doc: &'a Document,
    content_bytes: &[u8],
    resources: Option<&'a Dictionary>,
    encoding_scopes: &[&BTreeMap<Vec<u8>, lopdf::Encoding<'a>>],
    initial_ctm: Matrix,
    depth: u8,
    glyphs: &mut Vec<Glyph>,
    stroked_diagonals: &mut Vec<Segment>,
) {
    if depth > 8 {
        return;
    }
    let Ok(content) = Content::decode(content_bytes) else {
        return;
    };

    let mut path_start: Option<(f32, f32)> = None;
    let mut path_cur: Option<(f32, f32)> = None;
    let mut pending_segments: Vec<Segment> = Vec::new();

    #[derive(Clone)]
    struct GState {
        ctm: Matrix,
        current_font: Option<Vec<u8>>,
        font_size: f32,
        char_spacing: f32,
        word_spacing: f32,
        horizontal_scaling: f32,
        leading: f32,
        text_rise: f32,
    }

    let mut ctm = initial_ctm;
    let mut gstate_stack: Vec<GState> = Vec::new();

    let mut text_matrix = Matrix::identity();
    let mut text_line_matrix = Matrix::identity();
    let mut current_font: Option<Vec<u8>> = None;
    let mut font_size: f32 = 1.0;
    let mut char_spacing: f32 = 0.0;
    let mut word_spacing: f32 = 0.0;
    let mut horizontal_scaling: f32 = 100.0;
    let mut leading: f32 = 0.0;
    let mut text_rise: f32 = 0.0;

    let decode_bytes = |bytes: &[u8], cur_font: &Option<Vec<u8>>| -> String {
        if let Some(font_name) = cur_font {
            for scope in encoding_scopes {
                if let Some(enc) = scope.get(font_name)
                    && let Ok(decoded) = Document::decode_text(enc, bytes)
                {
                    return decoded;
                }
            }
        }
        decode_string_bytes(bytes)
    };

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => {
                gstate_stack.push(GState {
                    ctm,
                    current_font: current_font.clone(),
                    font_size,
                    char_spacing,
                    word_spacing,
                    horizontal_scaling,
                    leading,
                    text_rise,
                });
            }
            "Q" => {
                if let Some(prev) = gstate_stack.pop() {
                    ctm = prev.ctm;
                    current_font = prev.current_font;
                    font_size = prev.font_size;
                    char_spacing = prev.char_spacing;
                    word_spacing = prev.word_spacing;
                    horizontal_scaling = prev.horizontal_scaling;
                    leading = prev.leading;
                    text_rise = prev.text_rise;
                }
            }
            "cm" => {
                if op.operands.len() >= 6 {
                    if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                        as_f32(&op.operands[0]),
                        as_f32(&op.operands[1]),
                        as_f32(&op.operands[2]),
                        as_f32(&op.operands[3]),
                        as_f32(&op.operands[4]),
                        as_f32(&op.operands[5]),
                    ) {
                        let m = Matrix::new(a, b, c, d, e, f);
                        ctm = m.concat(&ctm);
                    }
                }
            }
            "BT" => {
                text_matrix = Matrix::identity();
                text_line_matrix = Matrix::identity();
            }
            "ET" => {
                text_matrix = Matrix::identity();
                text_line_matrix = Matrix::identity();
            }
            "Tf" => {
                if let Some(name_obj) = op.operands.first() {
                    if let Ok(name) = name_obj.as_name() {
                        current_font = Some(name.to_vec());
                    }
                }
                if op.operands.len() >= 2 {
                    if let Some(size) = as_f32(&op.operands[1]) {
                        font_size = size;
                    }
                }
            }
            "Tm" => {
                if op.operands.len() >= 6 {
                    if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                        as_f32(&op.operands[0]),
                        as_f32(&op.operands[1]),
                        as_f32(&op.operands[2]),
                        as_f32(&op.operands[3]),
                        as_f32(&op.operands[4]),
                        as_f32(&op.operands[5]),
                    ) {
                        text_matrix = Matrix::new(a, b, c, d, e, f);
                        text_line_matrix = text_matrix;
                    }
                }
            }
            "Td" => {
                if op.operands.len() >= 2 {
                    if let (Some(tx), Some(ty)) = (as_f32(&op.operands[0]), as_f32(&op.operands[1]))
                    {
                        let trans = Matrix::translation(tx, ty);
                        text_line_matrix = trans.concat(&text_line_matrix);
                        text_matrix = text_line_matrix;
                    }
                }
            }
            "TD" => {
                if op.operands.len() >= 2 {
                    if let (Some(tx), Some(ty)) = (as_f32(&op.operands[0]), as_f32(&op.operands[1]))
                    {
                        leading = -ty;
                        let trans = Matrix::translation(tx, ty);
                        text_line_matrix = trans.concat(&text_line_matrix);
                        text_matrix = text_line_matrix;
                    }
                }
            }
            "T*" => {
                let trans = Matrix::translation(0.0, -leading);
                text_line_matrix = trans.concat(&text_line_matrix);
                text_matrix = text_line_matrix;
            }
            "TL" => {
                if let Some(l) = op.operands.first().and_then(as_f32) {
                    leading = l;
                }
            }
            "Tc" => {
                if let Some(c) = op.operands.first().and_then(as_f32) {
                    char_spacing = c;
                }
            }
            "Tw" => {
                if let Some(w) = op.operands.first().and_then(as_f32) {
                    word_spacing = w;
                }
            }
            "Tz" => {
                if let Some(z) = op.operands.first().and_then(as_f32) {
                    horizontal_scaling = z;
                }
            }
            "Ts" => {
                if let Some(s) = op.operands.first().and_then(as_f32) {
                    text_rise = s;
                }
            }
            "Tj" => {
                if let Some(Object::String(bytes, _)) = op.operands.first() {
                    let text = decode_bytes(bytes, &current_font);
                    emit_string(
                        &text,
                        &mut text_matrix,
                        &ctm,
                        font_size,
                        char_spacing,
                        word_spacing,
                        horizontal_scaling,
                        text_rise,
                        glyphs,
                    );
                }
            }
            "TJ" => {
                if let Some(Object::Array(items)) = op.operands.first() {
                    for item in items {
                        match item {
                            Object::String(bytes, _) => {
                                let text = decode_bytes(bytes, &current_font);
                                emit_string(
                                    &text,
                                    &mut text_matrix,
                                    &ctm,
                                    font_size,
                                    char_spacing,
                                    word_spacing,
                                    horizontal_scaling,
                                    text_rise,
                                    glyphs,
                                );
                            }
                            Object::Integer(n) => {
                                let delta = (-*n as f32 / 1000.0) * (horizontal_scaling / 100.0);
                                let trans = Matrix::translation(delta, 0.0);
                                text_matrix = trans.concat(&text_matrix);
                            }
                            Object::Real(r) => {
                                let delta = (-*r / 1000.0) * (horizontal_scaling / 100.0);
                                let trans = Matrix::translation(delta, 0.0);
                                text_matrix = trans.concat(&text_matrix);
                            }
                            _ => {}
                        }
                    }
                }
            }
            "'" => {
                let trans = Matrix::translation(0.0, -leading);
                text_line_matrix = trans.concat(&text_line_matrix);
                text_matrix = text_line_matrix;
                if let Some(Object::String(bytes, _)) = op.operands.first() {
                    let text = decode_string_bytes(bytes);
                    emit_string(
                        &text,
                        &mut text_matrix,
                        &ctm,
                        font_size,
                        char_spacing,
                        word_spacing,
                        horizontal_scaling,
                        text_rise,
                        glyphs,
                    );
                }
            }
            "\"" if op.operands.len() >= 3 => {
                if let Some(w) = as_f32(&op.operands[0]) {
                    word_spacing = w;
                }
                if let Some(c) = as_f32(&op.operands[1]) {
                    char_spacing = c;
                }
                let trans = Matrix::translation(0.0, -leading);
                text_line_matrix = trans.concat(&text_line_matrix);
                text_matrix = text_line_matrix;
                if let Some(Object::String(bytes, _)) = op.operands.get(2) {
                    let text = decode_bytes(bytes, &current_font);
                    emit_string(
                        &text,
                        &mut text_matrix,
                        &ctm,
                        font_size,
                        char_spacing,
                        word_spacing,
                        horizontal_scaling,
                        text_rise,
                        glyphs,
                    );
                }
            }
            "m" if op.operands.len() >= 2 => {
                if let (Some(x), Some(y)) = (as_f32(&op.operands[0]), as_f32(&op.operands[1])) {
                    let pt = ctm.transform_point(x, y);
                    path_start = Some(pt);
                    path_cur = Some(pt);
                }
            }
            "l" if op.operands.len() >= 2 => {
                if let (Some(x), Some(y)) = (as_f32(&op.operands[0]), as_f32(&op.operands[1])) {
                    let pt = ctm.transform_point(x, y);
                    if let Some(cur) = path_cur {
                        pending_segments.push((cur, pt));
                    }
                    path_cur = Some(pt);
                }
            }
            "c" if op.operands.len() >= 6 => {
                if let (Some(x), Some(y)) = (as_f32(&op.operands[4]), as_f32(&op.operands[5])) {
                    path_cur = Some(ctm.transform_point(x, y));
                }
            }
            "v" | "y" if op.operands.len() >= 4 => {
                if let (Some(x), Some(y)) = (as_f32(&op.operands[2]), as_f32(&op.operands[3])) {
                    path_cur = Some(ctm.transform_point(x, y));
                }
            }
            "h" => {
                if let (Some(cur), Some(start)) = (path_cur, path_start) {
                    pending_segments.push((cur, start));
                    path_cur = Some(start);
                }
            }
            "re" => {
                path_start = None;
                path_cur = None;
            }
            "S" | "s" | "B" | "B*" | "b" | "b*" => {
                if matches!(op.operator.as_str(), "s" | "b" | "b*") {
                    if let (Some(cur), Some(start)) = (path_cur, path_start) {
                        pending_segments.push((cur, start));
                    }
                }
                for (p0, p1) in pending_segments.drain(..) {
                    let dx = p1.0 - p0.0;
                    let dy = p1.1 - p0.1;
                    let adx = dx.abs();
                    let ady = dy.abs();
                    if (2.5..=16.0).contains(&adx)
                        && (2.5..=16.0).contains(&ady)
                        && (0.4..=2.5).contains(&(adx / ady))
                    {
                        stroked_diagonals.push((p0, p1));
                    }
                }
                path_start = None;
                path_cur = None;
            }
            "f" | "F" | "f*" | "n" => {
                pending_segments.clear();
                path_start = None;
                path_cur = None;
            }
            "Do" => {
                if let Some(Object::Name(xobj_name)) = op.operands.first()
                    && let Some(res) = resources
                    && let Ok(xo_obj) = res.get(b"XObject")
                    && let Some(xo_dict) = resolve_dict(doc, xo_obj)
                    && let Ok(target_ref) = xo_dict.get(xobj_name).and_then(Object::as_reference)
                    && let Ok(stream) = doc.get_object(target_ref).and_then(Object::as_stream)
                    && stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Form")
                {
                    let xobj_matrix = match stream.dict.get(b"Matrix") {
                        Ok(Object::Array(arr)) if arr.len() >= 6 => Matrix::new(
                            as_f32(&arr[0]).unwrap_or(1.0),
                            as_f32(&arr[1]).unwrap_or(0.0),
                            as_f32(&arr[2]).unwrap_or(0.0),
                            as_f32(&arr[3]).unwrap_or(1.0),
                            as_f32(&arr[4]).unwrap_or(0.0),
                            as_f32(&arr[5]).unwrap_or(0.0),
                        ),
                        _ => Matrix::identity(),
                    };
                    let child_ctm = xobj_matrix.concat(&ctm);
                    let child_res = stream
                        .dict
                        .get(b"Resources")
                        .ok()
                        .and_then(|r| resolve_dict(doc, r))
                        .or(resources);
                    let child_encodings = resource_encodings(doc, child_res);
                    let mut next_scopes = Vec::with_capacity(encoding_scopes.len() + 1);
                    next_scopes.push(&child_encodings);
                    next_scopes.extend_from_slice(encoding_scopes);
                    if let Ok(child_bytes) = stream
                        .decompressed_content()
                        .or_else(|_| Ok::<Vec<u8>, lopdf::Error>(stream.content.clone()))
                    {
                        extract_stream_tokens(
                            doc,
                            &child_bytes,
                            child_res,
                            &next_scopes,
                            child_ctm,
                            depth + 1,
                            glyphs,
                            stroked_diagonals,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

/// A stroked straight path segment in page space, from one end point to the other.
type Segment = ((f32, f32), (f32, f32));

/// Flattened PDF printouts often draw checked boxes as two crossed stroked diagonal segments
/// rather than a text glyph. Pair opposite-slope checkbox-sized diagonals whose centres coincide.
fn crossed_diagonal_tokens(diagonals: &[Segment]) -> Vec<TextToken> {
    let mut used = vec![false; diagonals.len()];
    let mut out = Vec::new();
    for i in 0..diagonals.len() {
        if used[i] {
            continue;
        }
        let (a0, a1) = diagonals[i];
        let slope_a = (a1.0 - a0.0) * (a1.1 - a0.1);
        let cx_a = (a0.0 + a1.0) / 2.0;
        let cy_a = (a0.1 + a1.1) / 2.0;
        for j in (i + 1)..diagonals.len() {
            if used[j] {
                continue;
            }
            let (b0, b1) = diagonals[j];
            let slope_b = (b1.0 - b0.0) * (b1.1 - b0.1);
            if slope_a * slope_b >= 0.0 {
                continue;
            }
            let cx_b = (b0.0 + b1.0) / 2.0;
            let cy_b = (b0.1 + b1.1) / 2.0;
            if (cx_a - cx_b).abs() <= 2.5 && (cy_a - cy_b).abs() <= 2.5 {
                used[i] = true;
                used[j] = true;
                let left = a0.0.min(a1.0).min(b0.0.min(b1.0));
                let right = a0.0.max(a1.0).max(b0.0.max(b1.0));
                let bottom = a0.1.min(a1.1).min(b0.1.min(b1.1));
                let top = a0.1.max(a1.1).max(b0.1.max(b1.1));
                out.push(TextToken {
                    text: "X".to_string(),
                    x: left,
                    y: bottom,
                    width: right - left,
                    height: top - bottom,
                });
                break;
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_string(
    text: &str,
    text_matrix: &mut Matrix,
    ctm: &Matrix,
    font_size: f32,
    char_spacing: f32,
    word_spacing: f32,
    horizontal_scaling: f32,
    text_rise: f32,
    glyphs: &mut Vec<Glyph>,
) {
    let scale_factor = horizontal_scaling / 100.0;
    // Base character advance in text units, scaled by font size
    let base_text_width = 0.55 * font_size * scale_factor;

    for ch in text.chars() {
        let current_trm = text_matrix.concat(ctm);
        let (user_x, user_y) = current_trm.transform_point(0.0, text_rise);

        let is_space = ch == ' ';
        let text_width = if is_space {
            0.28 * font_size * scale_factor + word_spacing
        } else {
            base_text_width
        };

        let p_adv = current_trm.transform_point(text_width, text_rise);
        let p_top = current_trm.transform_point(0.0, text_rise + font_size);

        let user_w = (p_adv.0 - user_x).abs().max(font_size * 0.4);
        let user_h = (p_top.1 - user_y).abs().max(font_size);

        if !is_space && !ch.is_control() {
            glyphs.push(Glyph {
                ch,
                x: user_x,
                y: user_y,
                width: user_w,
                height: user_h,
            });
        }

        let adv = text_width + char_spacing;
        let trans = Matrix::translation(adv, 0.0);
        *text_matrix = trans.concat(text_matrix);
    }
}

fn group_glyphs_into_tokens(glyphs: Vec<Glyph>) -> Vec<TextToken> {
    if glyphs.is_empty() {
        return Vec::new();
    }

    let mut tokens = Vec::new();
    let mut current_text = String::new();
    let mut token_x = glyphs[0].x;
    let mut token_y = glyphs[0].y;
    let mut max_right = glyphs[0].x + glyphs[0].width;
    let mut max_height = glyphs[0].height;

    for g in glyphs {
        if current_text.is_empty() {
            current_text.push(g.ch);
            token_x = g.x;
            token_y = g.y;
            max_right = g.x + g.width;
            max_height = g.height;
            continue;
        }

        let same_line = (g.y - token_y).abs() <= 2.5;
        let gap = g.x - max_right;

        // For digits, allow comb cell spacing (up to ~14 pt) so numbers in comb fields group together
        let is_digit_pair = g.ch.is_ascii_digit()
            && current_text
                .chars()
                .last()
                .is_some_and(|c| c.is_ascii_digit() || c == ',' || c == '.');
        let max_gap = if is_digit_pair {
            14.0_f32
        } else {
            (g.width.max(max_height) * 0.75).max(4.0)
        };

        let contiguous = gap >= -2.0 && gap <= max_gap;

        if same_line && contiguous {
            current_text.push(g.ch);
            max_right = max_right.max(g.x + g.width);
            max_height = max_height.max(g.height);
        } else {
            tokens.push(TextToken {
                text: std::mem::take(&mut current_text),
                x: token_x,
                y: token_y,
                width: max_right - token_x,
                height: max_height,
            });
            current_text.push(g.ch);
            token_x = g.x;
            token_y = g.y;
            max_right = g.x + g.width;
            max_height = g.height;
        }
    }

    if !current_text.is_empty() {
        tokens.push(TextToken {
            text: current_text,
            x: token_x,
            y: token_y,
            width: max_right - token_x,
            height: max_height,
        });
    }

    tokens
}
