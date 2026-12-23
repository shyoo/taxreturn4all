//! Embedded TrueType/CID (`CIDFontType2` + `Identity-H` + `/ToUnicode`) Unicode font support.
//! Rendering uses floating-point PDF points and font metrics, never floating-point tax amounts.
#![allow(clippy::float_arithmetic)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::{Compression, write::ZlibEncoder};
use lopdf::{Document, Object, ObjectId, Stream, content::Operation, dictionary};
use ttf_parser::{Face, name_id};

use crate::fields::resolve;
use crate::{Error, Result};

/// PDF resource key registered for Unicode Type0 text operations.
pub const UNICODE_FONT_RESOURCE: &str = "T4AUnicodeFont";

/// Owned TrueType font used to render non-WinAnsi Unicode text via `CIDFontType2`.
#[derive(Debug, Clone)]
pub struct UnicodeFont {
    bytes: Vec<u8>,
    postscript_name: String,
    units_per_em: u16,
    ascent: i16,
    descent: i16,
    cap_height: i16,
    bbox: [i16; 4],
    italic_angle: f32,
}

/// Measured and glyph-encoded Unicode text ready for PDF content stream emission.
#[derive(Debug, Clone)]
pub struct EncodedUnicodeText {
    pub glyphs: Vec<(u16, char, f32)>,
    pub total_width_1000: f32,
}

impl EncodedUnicodeText {
    /// Returns raw big-endian UTF-16-sized GID pairs for an `Identity-H` `Tj` hex string.
    pub fn gid_be_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.glyphs.len() * 2);
        for &(gid, _, _) in &self.glyphs {
            out.extend_from_slice(&gid.to_be_bytes());
        }
        out
    }
}

impl UnicodeFont {
    /// Parses and validates an owned TrueType (`sfnt`) binary for PDF embedding.
    pub fn from_ttf_bytes(bytes: Vec<u8>) -> Result<Self> {
        let face = Face::parse(&bytes, 0)
            .map_err(|e| Error::Invalid(format!("invalid TrueType font: {e}")))?;
        let units_per_em = face.units_per_em();
        if units_per_em == 0 {
            return Err(Error::Invalid("TrueType font has zero units_per_em".into()));
        }

        let ps_raw = face
            .names()
            .into_iter()
            .find(|n| n.name_id == name_id::POST_SCRIPT_NAME)
            .and_then(|n| n.to_string())
            .unwrap_or_else(|| "T4AUnicodeSans".to_string());
        let postscript_name = sanitize_pdf_name(&ps_raw);

        let global = face.global_bounding_box();
        let bbox = [global.x_min, global.y_min, global.x_max, global.y_max];
        let ascent = face.ascender();
        let descent = face.descender();
        let cap_height = face.capital_height().unwrap_or(ascent);
        let italic_angle = face.italic_angle();

        Ok(Self {
            bytes,
            postscript_name,
            units_per_em,
            ascent,
            descent,
            cap_height,
            bbox,
            italic_angle,
        })
    }

    /// Loads a TrueType font file from disk.
    pub fn from_ttf_file(path: impl AsRef<Path>) -> Result<Self> {
        let bytes = std::fs::read(path.as_ref()).map_err(|e| {
            Error::Invalid(format!(
                "failed to read TrueType font {}: {e}",
                path.as_ref().display()
            ))
        })?;
        Self::from_ttf_bytes(bytes)
    }

    /// Attempts to load a broad-coverage system Unicode TrueType font at runtime.
    ///
    /// Returns `None` cleanly if none of the standard OS font locations exist.
    pub fn from_system_fallback() -> Option<Self> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(env_path) = std::env::var_os("T4A_UNICODE_FONT") {
            candidates.push(PathBuf::from(env_path));
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(windir) = std::env::var_os("WINDIR") {
                let fonts = PathBuf::from(windir).join("Fonts");
                for name in [
                    "seguisym.ttf",
                    "DejaVuSans.ttf",
                    "NotoSans-Regular.ttf",
                    "LiberationSans-Regular.ttf",
                    "arial.ttf",
                    "cour.ttf",
                ] {
                    candidates.push(fonts.join(name));
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            for p in [
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
                "/Library/Fonts/Arial Unicode.ttf",
                "/System/Library/Fonts/Supplemental/Courier New.ttf",
            ] {
                candidates.push(PathBuf::from(p));
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            for p in [
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            ] {
                candidates.push(PathBuf::from(p));
            }
        }

        for path in candidates {
            if path.is_file()
                && let Ok(font) = Self::from_ttf_file(&path)
            {
                return Some(font);
            }
        }
        None
    }

    pub fn postscript_name(&self) -> &str {
        &self.postscript_name
    }

    /// Maps every Unicode scalar value in `text` to its glyph ID and width in 1000-unit em space.
    ///
    /// Rejects control characters and missing glyphs (GID 0) explicitly so tofu never appears silently.
    pub fn measure_and_encode(&self, text: &str) -> Result<EncodedUnicodeText> {
        let face = Face::parse(&self.bytes, 0)
            .map_err(|e| Error::Invalid(format!("invalid TrueType font: {e}")))?;
        let mut glyphs = Vec::with_capacity(text.chars().count());
        let mut total_width_1000 = 0.0_f32;
        for ch in text.chars() {
            if ch.is_control() {
                return Err(Error::Invalid(
                    "control characters are not supported in PDF fields".into(),
                ));
            }
            let gid = face.glyph_index(ch).filter(|g| g.0 != 0).ok_or_else(|| {
                Error::Invalid(format!(
                    "TrueType font {} has no glyph for U+{:04X}",
                    self.postscript_name, ch as u32
                ))
            })?;
            let advance = face.glyph_hor_advance(gid).unwrap_or(self.units_per_em / 2);
            let width_1000 = f32::from(advance) * 1000.0 / f32::from(self.units_per_em);
            glyphs.push((gid.0, ch, width_1000));
            total_width_1000 += width_1000;
        }
        Ok(EncodedUnicodeText {
            glyphs,
            total_width_1000,
        })
    }

    /// Builds clipping, color, font selection, matrix positioning, and `Tj` operations for a field.
    pub fn text_ops(
        &self,
        text: &str,
        rect: [f32; 4],
        right: bool,
        cells: Option<i64>,
        used_glyphs: &mut BTreeMap<u16, (char, f32)>,
    ) -> Result<Vec<Operation>> {
        let encoded = self.measure_and_encode(text)?;
        for &(gid, ch, w) in &encoded.glyphs {
            used_glyphs.entry(gid).or_insert((ch, w));
        }

        let [rx0, ry0, rx1, ry1] = rect;
        let (x, y, x2, y2) = (rx0.min(rx1), ry0.min(ry1), rx0.max(rx1), ry0.max(ry1));
        let height = y2 - y;

        let mut ops = vec![
            Operation::new("q", vec![]),
            Operation::new(
                "re",
                vec![x.into(), y.into(), (x2 - x).into(), height.into()],
            ),
            Operation::new("W", vec![]),
            Operation::new("n", vec![]),
            Operation::new("BT", vec![]),
            Operation::new("g", vec![0.into()]),
        ];

        if let Some(cell_count) = cells.filter(|n| *n > 0) {
            let cell = (x2 - x) / cell_count as f32;
            let max_em = encoded
                .glyphs
                .iter()
                .map(|&(_, _, w)| w / 1000.0)
                .fold(0.6_f32, f32::max);
            let size = 10.0_f32.min(height - 2.0).min(cell / max_em.max(0.1));
            if size < 5.0 {
                return Err(Error::Invalid("comb cells are too narrow".into()));
            }
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(UNICODE_FONT_RESOURCE.as_bytes().to_vec()),
                    size.into(),
                ],
            ));
            for (idx, &(gid, _, w_1000)) in encoded.glyphs.iter().enumerate() {
                let gw = (w_1000 / 1000.0) * size;
                let cx = x + idx as f32 * cell + (cell - gw) / 2.0;
                ops.push(Operation::new(
                    "Tm",
                    vec![
                        1.into(),
                        0.into(),
                        0.into(),
                        1.into(),
                        cx.into(),
                        (y + 2.0).into(),
                    ],
                ));
                ops.push(Operation::new(
                    "Tj",
                    vec![Object::String(
                        gid.to_be_bytes().to_vec(),
                        lopdf::StringFormat::Hexadecimal,
                    )],
                ));
            }
        } else {
            let width = x2 - x - 4.0;
            let total_em = (encoded.total_width_1000 / 1000.0).max(0.1);
            let size = 10.0_f32.min(height - 2.0).min(width / total_em);
            if size < 5.0 {
                return Err(Error::Invalid("text does not fit field".into()));
            }
            let tx = if right {
                x2 - 2.0 - total_em * size
            } else {
                x + 2.0
            };
            ops.push(Operation::new(
                "Tf",
                vec![
                    Object::Name(UNICODE_FONT_RESOURCE.as_bytes().to_vec()),
                    size.into(),
                ],
            ));
            ops.push(Operation::new(
                "Tm",
                vec![
                    1.into(),
                    0.into(),
                    0.into(),
                    1.into(),
                    tx.into(),
                    (y + 2.0).into(),
                ],
            ));
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(
                    encoded.gid_be_bytes(),
                    lopdf::StringFormat::Hexadecimal,
                )],
            ));
        }

        ops.push(Operation::new("ET", vec![]));
        ops.push(Operation::new("Q", vec![]));
        Ok(ops)
    }

    /// Embeds this TrueType font once into `doc` as Type0 + `CIDFontType2` + `/ToUnicode` CMap
    /// for all `used_glyphs` and returns the root Type0 font object ID.
    pub fn embed_in_document(
        &self,
        doc: &mut Document,
        used_glyphs: &BTreeMap<u16, (char, f32)>,
    ) -> Result<ObjectId> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(&self.bytes)
            .map_err(|e| Error::Invalid(format!("failed to compress font stream: {e}")))?;
        let compressed = encoder
            .finish()
            .map_err(|e| Error::Invalid(format!("failed to finish font compression: {e}")))?;

        let font_file2 = doc.add_object(Stream::new(
            dictionary! {
                "Filter" => "FlateDecode",
                "Length1" => self.bytes.len() as i64,
            },
            compressed,
        ));

        let scale = |v: i16| -> i64 {
            (f32::from(v) * 1000.0 / f32::from(self.units_per_em)).round() as i64
        };
        let font_descriptor = doc.add_object(dictionary! {
            "Type" => "FontDescriptor",
            "FontName" => Object::Name(self.postscript_name.as_bytes().to_vec()),
            "Flags" => 4_i64,
            "FontBBox" => vec![
                scale(self.bbox[0]).into(),
                scale(self.bbox[1]).into(),
                scale(self.bbox[2]).into(),
                scale(self.bbox[3]).into(),
            ],
            "ItalicAngle" => self.italic_angle,
            "Ascent" => scale(self.ascent),
            "Descent" => scale(self.descent),
            "CapHeight" => scale(self.cap_height),
            "StemV" => 80_i64,
            "FontFile2" => font_file2,
        });

        let mut widths_array: Vec<Object> = Vec::with_capacity(used_glyphs.len() * 2);
        for (&gid, &(_, w_1000)) in used_glyphs {
            widths_array.push(i64::from(gid).into());
            widths_array.push(vec![Object::Integer(w_1000.round() as i64)].into());
        }

        let cid_font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "CIDFontType2",
            "BaseFont" => Object::Name(self.postscript_name.as_bytes().to_vec()),
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"),
                "Supplement" => 0_i64,
            },
            "FontDescriptor" => font_descriptor,
            "DW" => 1000_i64,
            "W" => widths_array,
            "CIDToGIDMap" => "Identity",
        });

        let tounicode_bytes = build_tounicode_cmap(used_glyphs);
        let tounicode_stream = doc.add_object(Stream::new(dictionary! {}, tounicode_bytes));

        let type0_font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type0",
            "BaseFont" => Object::Name(self.postscript_name.as_bytes().to_vec()),
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![cid_font.into()],
            "ToUnicode" => tounicode_stream,
        });

        Ok(type0_font)
    }
}

/// Registers `T4AUnicodeFont -> font_id` inside `page_id`'s `/Resources /Font` dictionary.
pub(crate) fn install_unicode_font_on_page(
    doc: &mut Document,
    page_id: ObjectId,
    font_id: ObjectId,
) -> Result<()> {
    let resources = crate::fill::inherited_page(doc, page_id, b"Resources")?
        .unwrap_or(Object::Dictionary(dictionary! {}));
    let mut resources = resolve(doc, &resources)?.as_dict()?.clone();
    let mut fonts = match resources.get(b"Font") {
        Ok(f) => resolve(doc, f)?.as_dict()?.clone(),
        Err(_) => dictionary! {},
    };
    fonts.set(UNICODE_FONT_RESOURCE, font_id);
    resources.set("Font", fonts);
    doc.get_dictionary_mut(page_id)?.set("Resources", resources);
    Ok(())
}

/// Registers `T4AUnicodeFont -> font_id` inside an `/AP` Form XObject's `/Resources /Font`.
pub(crate) fn install_unicode_font_on_xobject(
    doc: &mut Document,
    xobject_id: ObjectId,
    font_id: ObjectId,
) -> Result<()> {
    let stream = doc.get_object_mut(xobject_id)?.as_stream_mut()?;
    let mut resources = match stream.dict.get(b"Resources") {
        Ok(Object::Dictionary(d)) => d.clone(),
        _ => dictionary! {},
    };
    let mut fonts = match resources.get(b"Font") {
        Ok(Object::Dictionary(d)) => d.clone(),
        _ => dictionary! {},
    };
    fonts.set(UNICODE_FONT_RESOURCE, font_id);
    resources.set("Font", fonts);
    stream.dict.set("Resources", resources);
    Ok(())
}

fn sanitize_pdf_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if cleaned.is_empty() {
        "T4AUnicodeSans".to_string()
    } else {
        cleaned
    }
}

fn build_tounicode_cmap(used_glyphs: &BTreeMap<u16, (char, f32)>) -> Vec<u8> {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );

    let entries: Vec<(u16, char)> = used_glyphs
        .iter()
        .map(|(&gid, &(ch, _))| (gid, ch))
        .collect();
    for chunk in entries.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for &(gid, ch) in chunk {
            let mut utf16 = [0_u16; 2];
            let units = ch.encode_utf16(&mut utf16);
            let mut hex = String::with_capacity(units.len() * 4);
            for unit in units {
                hex.push_str(&format!("{unit:04X}"));
            }
            out.push_str(&format!("<{gid:04X}> <{hex}>\n"));
        }
        out.push_str("endbfchar\n");
    }

    out.push_str(
        "endcmap\n\
         CMapName currentdict /CMap defineresource pop\n\
         end\n\
         end\n",
    );
    out.into_bytes()
}

#[cfg(test)]
pub(crate) mod test_util {
    /// Builds a valid minimal TrueType (`sfnt`) binary containing glyphs for:
    /// ASCII (`A-Z`, `a-z`, `0-9`, space, `-`, `/`, `.`, `(`, `)`, `,`),
    /// accented Latin (`é`), Cyrillic (`И`, `в`, `а`, `н`), Hangul (`김`, `철`, `수`),
    /// and Kanji (`田`, `中`).
    pub fn build_minimal_unicode_ttf() -> Vec<u8> {
        let mut chars: Vec<char> = Vec::new();
        for b in b' '..=b'~' {
            chars.push(char::from(b));
        }
        for ch in ['é', '€', 'И', 'в', 'а', 'н', '김', '철', '수', '田', '中'] {
            if !chars.contains(&ch) {
                chars.push(ch);
            }
        }
        chars.sort_by_key(|&c| c as u32);

        // Glyph 0 = .notdef, glyphs 1..=chars.len() match sorted chars.
        let num_glyphs = 1 + chars.len() as u16;
        let units_per_em: u16 = 1000;

        // 1. cmap (format 4, single BMP table for platform 3 encoding 1)
        let mut cmap_sub = Vec::new();
        let seg_count = chars.len() + 1;
        let seg_count_x2 = (seg_count * 2) as u16;
        cmap_sub.extend_from_slice(&4_u16.to_be_bytes()); // format
        let sub_len = (16 + seg_count * 8) as u16;
        cmap_sub.extend_from_slice(&sub_len.to_be_bytes()); // length
        cmap_sub.extend_from_slice(&0_u16.to_be_bytes()); // language
        cmap_sub.extend_from_slice(&seg_count_x2.to_be_bytes());
        cmap_sub.extend_from_slice(&2_u16.to_be_bytes()); // searchRange (approx ok for ttf-parser)
        cmap_sub.extend_from_slice(&0_u16.to_be_bytes()); // entrySelector
        cmap_sub.extend_from_slice(&(seg_count_x2 - 2).to_be_bytes()); // rangeShift
        for &c in &chars {
            cmap_sub.extend_from_slice(&(c as u16).to_be_bytes()); // endCode
        }
        cmap_sub.extend_from_slice(&0xFFFF_u16.to_be_bytes());
        cmap_sub.extend_from_slice(&0_u16.to_be_bytes()); // reservedPad
        for &c in &chars {
            cmap_sub.extend_from_slice(&(c as u16).to_be_bytes()); // startCode
        }
        cmap_sub.extend_from_slice(&0xFFFF_u16.to_be_bytes());
        for (idx, &c) in chars.iter().enumerate() {
            let gid = (idx + 1) as i16;
            let delta = gid.wrapping_sub(c as u16 as i16);
            cmap_sub.extend_from_slice(&delta.to_be_bytes()); // idDelta
        }
        cmap_sub.extend_from_slice(&1_i16.to_be_bytes()); // sentinel idDelta
        for _ in 0..seg_count {
            cmap_sub.extend_from_slice(&0_u16.to_be_bytes()); // idRangeOffset
        }

        let mut cmap = Vec::new();
        cmap.extend_from_slice(&0_u16.to_be_bytes()); // version
        cmap.extend_from_slice(&1_u16.to_be_bytes()); // numTables
        cmap.extend_from_slice(&3_u16.to_be_bytes()); // platformID
        cmap.extend_from_slice(&1_u16.to_be_bytes()); // encodingID
        cmap.extend_from_slice(&12_u32.to_be_bytes()); // offset
        cmap.extend_from_slice(&cmap_sub);

        // 2. head
        let mut head = vec![0_u8; 54];
        head[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes()); // major/minor
        head[12..16].copy_from_slice(&0x5F0F_3CF5_u32.to_be_bytes()); // magicNumber
        head[16..18].copy_from_slice(&0x000B_u16.to_be_bytes()); // flags
        head[18..20].copy_from_slice(&units_per_em.to_be_bytes());
        head[36..38].copy_from_slice(&0_i16.to_be_bytes()); // xMin
        head[38..40].copy_from_slice(&(-200_i16).to_be_bytes()); // yMin
        head[40..42].copy_from_slice(&1000_i16.to_be_bytes()); // xMax
        head[42..44].copy_from_slice(&900_i16.to_be_bytes()); // yMax
        head[50..52].copy_from_slice(&0_i16.to_be_bytes()); // indexToLocFormat = 0 (short)

        // 3. hhea
        let mut hhea = vec![0_u8; 36];
        hhea[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
        hhea[4..6].copy_from_slice(&800_i16.to_be_bytes()); // ascender
        hhea[6..8].copy_from_slice(&(-200_i16).to_be_bytes()); // descender
        hhea[10..12].copy_from_slice(&1000_u16.to_be_bytes()); // advanceWidthMax
        hhea[34..36].copy_from_slice(&num_glyphs.to_be_bytes()); // numberOfHMetrics

        // 4. maxp
        let mut maxp = vec![0_u8; 32];
        maxp[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
        maxp[4..6].copy_from_slice(&num_glyphs.to_be_bytes());

        // 5. OS/2 (minimal v2 so sCapHeight is readable)
        let mut os2 = vec![0_u8; 96];
        os2[0..2].copy_from_slice(&2_u16.to_be_bytes());
        os2[2..4].copy_from_slice(&600_i16.to_be_bytes()); // xAvgCharWidth
        os2[4..6].copy_from_slice(&400_u16.to_be_bytes()); // usWeightClass
        os2[6..8].copy_from_slice(&5_u16.to_be_bytes()); // usWidthClass
        os2[68..70].copy_from_slice(&800_i16.to_be_bytes()); // sTypoAscender
        os2[70..72].copy_from_slice(&(-200_i16).to_be_bytes()); // sTypoDescender
        os2[88..90].copy_from_slice(&700_i16.to_be_bytes()); // sCapHeight

        // 6. hmtx (width 600 for Latin/ASCII, 1000 for wide CJK glyphs)
        let mut hmtx = Vec::with_capacity(usize::from(num_glyphs) * 4);
        hmtx.extend_from_slice(&600_u16.to_be_bytes()); // .notdef
        hmtx.extend_from_slice(&0_i16.to_be_bytes());
        for &c in &chars {
            let w: u16 = if (c as u32) >= 0x3000 { 1000 } else { 600 };
            hmtx.extend_from_slice(&w.to_be_bytes());
            hmtx.extend_from_slice(&0_i16.to_be_bytes());
        }

        // 7. loca & glyf (all glyphs empty outlines — valid SFNT for PDF CIDFontType2)
        let loca = vec![0_u8; (usize::from(num_glyphs) + 1) * 2];
        let glyf = vec![0_u8; 4];

        // 8. name (PostScript nameId = 6 -> "T4ATestUnicode")
        let ps_utf16: Vec<u8> = "T4ATestUnicode"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let mut name = Vec::new();
        name.extend_from_slice(&0_u16.to_be_bytes()); // format
        name.extend_from_slice(&1_u16.to_be_bytes()); // count
        name.extend_from_slice(&18_u16.to_be_bytes()); // stringOffset = 6 + 12
        name.extend_from_slice(&3_u16.to_be_bytes()); // platformID
        name.extend_from_slice(&1_u16.to_be_bytes()); // encodingID
        name.extend_from_slice(&0x0409_u16.to_be_bytes()); // languageID
        name.extend_from_slice(&6_u16.to_be_bytes()); // nameID = PostScript name
        name.extend_from_slice(&(ps_utf16.len() as u16).to_be_bytes());
        name.extend_from_slice(&0_u16.to_be_bytes()); // offset
        name.extend_from_slice(&ps_utf16);

        // 9. post (format 3.0)
        let mut post = vec![0_u8; 32];
        post[0..4].copy_from_slice(&0x0003_0000_u32.to_be_bytes());

        let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
            (*b"OS/2", os2),
            (*b"cmap", cmap),
            (*b"glyf", glyf),
            (*b"head", head),
            (*b"hhea", hhea),
            (*b"hmtx", hmtx),
            (*b"loca", loca),
            (*b"maxp", maxp),
            (*b"name", name),
            (*b"post", post),
        ];
        tables.sort_by_key(|(tag, _)| *tag);

        let num_tables = tables.len() as u16;
        let header_size = 12 + tables.len() * 16;
        let mut sfnt = Vec::new();
        sfnt.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
        sfnt.extend_from_slice(&num_tables.to_be_bytes());
        sfnt.extend_from_slice(&128_u16.to_be_bytes());
        sfnt.extend_from_slice(&3_u16.to_be_bytes());
        sfnt.extend_from_slice(&(num_tables * 16 - 128).to_be_bytes());

        let mut offset = header_size;
        let mut dir_entries = Vec::new();
        let mut body = Vec::new();
        for (tag, data) in &tables {
            let sum = sfnt_checksum(data);
            dir_entries.push((*tag, sum, offset as u32, data.len() as u32));
            body.extend_from_slice(data);
            while !body.len().is_multiple_of(4) {
                body.push(0);
            }
            offset = header_size + body.len();
        }
        for (tag, sum, off, len) in dir_entries {
            sfnt.extend_from_slice(&tag);
            sfnt.extend_from_slice(&sum.to_be_bytes());
            sfnt.extend_from_slice(&off.to_be_bytes());
            sfnt.extend_from_slice(&len.to_be_bytes());
        }
        sfnt.extend_from_slice(&body);
        sfnt
    }

    fn sfnt_checksum(data: &[u8]) -> u32 {
        let mut sum = 0_u32;
        for chunk in data.chunks(4) {
            let mut buf = [0_u8; 4];
            buf[..chunk.len()].copy_from_slice(chunk);
            sum = sum.wrapping_add(u32::from_be_bytes(buf));
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::build_minimal_unicode_ttf;
    use super::*;

    #[test]
    fn parses_synthetic_ttf_and_maps_cjk_cyrillic_and_latin() {
        let font = UnicodeFont::from_ttf_bytes(build_minimal_unicode_ttf()).unwrap();
        assert_eq!(font.postscript_name(), "T4ATestUnicode");

        let encoded = font.measure_and_encode("김철수 / Иван / José").unwrap();
        assert_eq!(encoded.glyphs.len(), "김철수 / Иван / José".chars().count());
        assert_eq!(encoded.gid_be_bytes().len(), encoded.glyphs.len() * 2);

        // Missing glyph fails explicitly instead of emitting .notdef silently.
        let err = font.measure_and_encode("José😀").unwrap_err();
        assert!(err.to_string().contains("no glyph"));

        // Control chars fail explicitly.
        assert!(font.measure_and_encode("A\nB").is_err());
    }
}
