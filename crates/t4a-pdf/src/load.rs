//! Encrypted PDF normalization and loading helpers for official blanks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::SystemTime;

use lopdf::{Document, Object, xref::XrefEntry};

use crate::Result;

const STANDARD_HASH_BYTES: usize = 48;

type PdfLoadKey = (PathBuf, u64, SystemTime);
static PDF_LOAD_CACHE: OnceLock<RwLock<HashMap<PdfLoadKey, Document>>> = OnceLock::new();

/// Load an official PDF from disk, normalizing Adobe PDF 2.0 `/O` and `/U` zero-padding
/// and clearing any stale `/Encrypt` trailer left after empty-password decryption.
pub fn load(path: impl AsRef<Path>) -> Result<Document> {
    let path = path.as_ref();
    let cache_key = std::fs::metadata(path).ok().and_then(|meta| {
        let modified = meta.modified().ok()?;
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Some((canonical, meta.len(), modified))
    });
    if let Some(ref key) = cache_key
        && let Some(cache) = PDF_LOAD_CACHE.get()
        && let Ok(guard) = cache.read()
        && let Some(doc) = guard.get(key)
    {
        return Ok(doc.clone());
    }
    let bytes = std::fs::read(path).map_err(lopdf::Error::from)?;
    let doc = load_mem(&bytes)?;
    if let Some(key) = cache_key {
        let cache = PDF_LOAD_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
        if let Ok(mut guard) = cache.write() {
            guard.insert(key, doc.clone());
        }
    }
    Ok(doc)
}

/// Load an official PDF from memory, normalizing Adobe PDF 2.0 `/O` and `/U` zero-padding
/// and clearing any stale `/Encrypt` trailer left after empty-password decryption.
pub fn load_mem(bytes: &[u8]) -> Result<Document> {
    let mut doc = Document::load_mem(bytes)?;
    if doc.is_encrypted()
        && doc.encryption_state.is_none()
        && let Some(normalized) = normalize_r6_encrypt_padding(bytes, &doc)
        && let Ok(reloaded) = Document::load_mem(&normalized)
        && reloaded.encryption_state.is_some()
    {
        doc = reloaded;
    }
    strip_stale_encrypt_trailer(&mut doc);
    Ok(doc)
}

pub(crate) fn strip_stale_encrypt_trailer(doc: &mut Document) {
    if doc.encryption_state.is_some() {
        if let Some(enc) = doc.trailer.remove(b"Encrypt")
            && let Ok(id) = enc.as_reference()
        {
            doc.objects.remove(&id);
        }
        doc.encryption_state = None;
    }
}

fn is_pdf_whitespace(b: u8) -> bool {
    matches!(b, 0x00 | 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

fn is_pdf_delimiter(b: u8) -> bool {
    is_pdf_whitespace(b)
        || matches!(
            b,
            b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
        )
}

fn find_encrypt_dict_range(bytes: &[u8], doc: &Document) -> Option<(usize, usize)> {
    if let Ok(enc_ref) = doc.trailer.get(b"Encrypt").and_then(Object::as_reference)
        && let Some(XrefEntry::Normal { offset, .. }) = doc.reference_table.get(enc_ref.0)
    {
        let start = (*offset as usize).min(bytes.len());
        let search_end = (start + 16_384).min(bytes.len());
        let rel_end = bytes[start..search_end]
            .windows(b"endobj".len())
            .position(|w| w == b"endobj")
            .unwrap_or(search_end - start);
        return Some((start, start + rel_end));
    }

    let filter_pos = bytes
        .windows(b"/Filter/Standard".len())
        .position(|w| w == b"/Filter/Standard")
        .or_else(|| {
            bytes
                .windows(b"/Filter /Standard".len())
                .position(|w| w == b"/Filter /Standard")
        })?;
    let start = filter_pos.saturating_sub(1024);
    let end = (filter_pos + 4096).min(bytes.len());
    Some((start, end))
}

/// Adobe Acrobat writes 127-byte `/O` and `/U` strings (`48` hash/salt bytes + `79` NUL bytes) in
/// some PDF 2.0 `/V 5 /R 6` documents. Truncate those strings in place to 48 decoded bytes and fill
/// the remaining bytes before the original delimiter with ASCII spaces so every byte offset in the
/// PDF cross-reference table stays unchanged.
fn normalize_r6_encrypt_padding(bytes: &[u8], doc: &Document) -> Option<Vec<u8>> {
    let (range_start, range_end) = find_encrypt_dict_range(bytes, doc)?;
    let slice = bytes.get(range_start..range_end)?;
    let dict_start = slice.windows(2).position(|w| w == b"<<")?;

    let mut out = bytes.to_vec();
    let mut modified = false;
    let mut i = range_start + dict_start + 2;
    let mut dict_depth = 1usize;

    while i < range_end && dict_depth > 0 {
        let b = out[i];
        if is_pdf_whitespace(b) {
            i += 1;
            continue;
        }
        if out.get(i..i + 2) == Some(b"<<") {
            dict_depth += 1;
            i += 2;
            continue;
        }
        if out.get(i..i + 2) == Some(b">>") {
            dict_depth -= 1;
            i += 2;
            continue;
        }
        if b == b'(' {
            i = skip_literal_string(&out, i, range_end);
            continue;
        }
        if b == b'<' {
            i = skip_hex_string(&out, i, range_end);
            continue;
        }
        if b == b'/' {
            let name_start = i + 1;
            let mut name_end = name_start;
            while name_end < range_end && !is_pdf_delimiter(out[name_end]) {
                name_end += 1;
            }
            let is_ou = dict_depth == 1
                && (out.get(name_start..name_end) == Some(b"O")
                    || out.get(name_start..name_end) == Some(b"U"));
            i = name_end;
            if is_ou {
                while i < range_end && is_pdf_whitespace(out[i]) {
                    i += 1;
                }
                if i < range_end && out[i] == b'(' {
                    let (next_i, did_patch) = truncate_literal_string_to_48(&mut out, i, range_end);
                    modified |= did_patch;
                    i = next_i;
                } else if i < range_end && out[i] == b'<' && out.get(i..i + 2) != Some(b"<<") {
                    let (next_i, did_patch) = truncate_hex_string_to_48(&mut out, i, range_end);
                    modified |= did_patch;
                    i = next_i;
                }
            }
            continue;
        }
        i += 1;
    }

    modified.then_some(out)
}

fn skip_literal_string(buf: &[u8], start: usize, limit: usize) -> usize {
    let mut i = start + 1;
    let mut depth = 1usize;
    while i < limit && depth > 0 {
        match buf[i] {
            b'\\' => i = (i + 2).min(limit),
            b'(' => {
                depth += 1;
                i += 1;
            }
            b')' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    i
}

fn skip_hex_string(buf: &[u8], start: usize, limit: usize) -> usize {
    let mut i = start + 1;
    while i < limit {
        if buf[i] == b'>' {
            return i + 1;
        }
        i += 1;
    }
    limit
}

fn truncate_literal_string_to_48(buf: &mut [u8], start: usize, limit: usize) -> (usize, bool) {
    let mut i = start + 1;
    let mut depth = 1usize;
    let mut decoded_len = 0usize;
    let mut cut_info: Option<(usize, usize)> = None;
    let mut trailing_all_zero = true;

    while i < limit && depth > 0 {
        let b = buf[i];
        let (emitted_zero, emitted_count, next_i) = match b {
            b'\\' => {
                let Some(&c) = buf.get(i + 1) else {
                    break;
                };
                if (b'0'..=b'7').contains(&c) {
                    let mut val = c - b'0';
                    let mut end = i + 2;
                    for _ in 0..2 {
                        if let Some(&d) = buf.get(end)
                            && (b'0'..=b'7').contains(&d)
                        {
                            val = val.wrapping_mul(8).wrapping_add(d - b'0');
                            end += 1;
                        } else {
                            break;
                        }
                    }
                    (val == 0, 1usize, end)
                } else if c == b'\r' {
                    let end = if buf.get(i + 2) == Some(&b'\n') {
                        i + 3
                    } else {
                        i + 2
                    };
                    (true, 0usize, end)
                } else if c == b'\n' {
                    (true, 0usize, i + 2)
                } else {
                    // n, r, t, b, f, (, ), \, or literal char: none of those decode to 0x00.
                    (false, 1usize, i + 2)
                }
            }
            b'(' => {
                depth += 1;
                (false, 1usize, i + 1)
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    let closing = i;
                    let patched = if decoded_len > STANDARD_HASH_BYTES
                        && trailing_all_zero
                        && let Some((cut, 1)) = cut_info
                        && cut < closing
                    {
                        buf[cut] = b')';
                        buf[cut + 1..=closing].fill(b' ');
                        true
                    } else {
                        false
                    };
                    return (closing + 1, patched);
                }
                (false, 1usize, i + 1)
            }
            b'\r' => {
                if buf.get(i + 1) == Some(&b'\n') {
                    (false, 2usize, i + 2)
                } else {
                    (false, 1usize, i + 1)
                }
            }
            other => (other == 0, 1usize, i + 1),
        };

        if emitted_count > 0 {
            if decoded_len >= STANDARD_HASH_BYTES && !emitted_zero {
                trailing_all_zero = false;
            }
            decoded_len += emitted_count;
            if decoded_len == STANDARD_HASH_BYTES && cut_info.is_none() {
                cut_info = Some((next_i, depth));
            } else if decoded_len > STANDARD_HASH_BYTES && cut_info.is_none() {
                trailing_all_zero = false;
            }
        }
        i = next_i;
    }

    (i, false)
}

fn truncate_hex_string_to_48(buf: &mut [u8], start: usize, limit: usize) -> (usize, bool) {
    let mut i = start + 1;
    let mut nibbles = 0usize;
    let mut cut: Option<usize> = None;
    let mut trailing_all_zero = true;

    while i < limit {
        let b = buf[i];
        if b == b'>' {
            let patched = if nibbles > STANDARD_HASH_BYTES * 2
                && trailing_all_zero
                && let Some(cut_pos) = cut
                && cut_pos < i
            {
                buf[cut_pos] = b'>';
                buf[cut_pos + 1..=i].fill(b' ');
                true
            } else {
                false
            };
            return (i + 1, patched);
        }
        if b.is_ascii_hexdigit() {
            if nibbles >= STANDARD_HASH_BYTES * 2 && b != b'0' {
                trailing_all_zero = false;
            }
            nibbles += 1;
            if nibbles == STANDARD_HASH_BYTES * 2 {
                cut = Some(i + 1);
            }
        }
        i += 1;
    }

    (limit, false)
}
