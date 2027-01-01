#![allow(clippy::float_arithmetic)] // PDF geometry only; money is integer cents.

use std::collections::BTreeMap;

use lopdf::{Document, Object, Stream, content::Content, dictionary};

use crate::fill::{FillOptions, encode_winansi, inherited_page, install_font, text_ops};
use crate::unicode_font::install_unicode_font_on_page;
use crate::{Error, PrintedForm, Result};

/// Mailing address and attachment instructions are supplied by researched caller data.
pub struct Cover {
    pub mailing_address: Vec<String>,
    pub attachments: Vec<String>,
}

fn wrap_cover_line(text: &str, max_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let max_chars = max_chars.max(8);
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in trimmed.split_whitespace() {
        let word_len = word.chars().count();
        if current.is_empty() {
            if word_len <= max_chars {
                current.push_str(word);
            } else {
                let mut chunk = String::new();
                for ch in word.chars() {
                    if chunk.chars().count() >= max_chars {
                        lines.push(std::mem::take(&mut chunk));
                    }
                    chunk.push(ch);
                }
                if !chunk.is_empty() {
                    current = chunk;
                }
            }
        } else if current.chars().count() + 1 + word_len <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            if word_len <= max_chars {
                current.push_str(word);
            } else {
                let mut chunk = String::new();
                for ch in word.chars() {
                    if chunk.chars().count() >= max_chars {
                        lines.push(std::mem::take(&mut chunk));
                    }
                    chunk.push(ch);
                }
                if !chunk.is_empty() {
                    current = chunk;
                }
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

enum CoverRow {
    Title(String),
    Heading(String),
    Plain(String),
    Indented(String),
    FormCode(String),
    CheckFirst(String),
    CheckCont(String),
}

fn cover_page(forms: &[PrintedForm], cover: &Cover, options: &FillOptions<'_>) -> Result<Document> {
    if cover.mailing_address.is_empty() {
        return Err(Error::Invalid(
            "cover is too long or missing mailing address".into(),
        ));
    }
    let mut rows = vec![
        CoverRow::Title(
            "Tax Return 4 All - Filled Tax Forms Summary & Reference Checklist".to_string(),
        ),
        CoverRow::Heading(
            "NOTICE: FOR VERIFICATION & REFERENCE ONLY - NOT RECOMMENDED FOR FILING".to_string(),
        ),
    ];
    for wrapped in wrap_cover_line(
        "Not CPA/EA-reviewed; e-file is not supported; edge cases may be out of scope. Provided AS IS with no warranty. Use to cross-check your separately prepared return.",
        86,
    ) {
        rows.push(CoverRow::Plain(wrapped));
    }
    rows.push(CoverRow::Heading(
        "Forms included (in mailing order):".to_string(),
    ));
    for form in forms {
        rows.push(CoverRow::FormCode(form.form.clone()));
    }
    rows.push(CoverRow::Heading("Mailing address:".to_string()));
    for addr_line in &cover.mailing_address {
        for wrapped in wrap_cover_line(addr_line, 86) {
            rows.push(CoverRow::Indented(wrapped));
        }
    }
    rows.push(CoverRow::Heading(
        "Reference mailing checklist (optional - only if you choose to mail paper forms):"
            .to_string(),
    ));
    let has_sign_item = cover
        .attachments
        .iter()
        .any(|line| line.to_ascii_lowercase().contains("sign"));
    let mut checklist_items: Vec<&str> = Vec::new();
    if !has_sign_item {
        checklist_items.push("Sign and date your return in ink before mailing.");
    }
    for line in &cover.attachments {
        if !line.trim().is_empty() {
            checklist_items.push(line.as_str());
        }
    }
    for item in checklist_items {
        let wrapped = wrap_cover_line(item, 86);
        for (idx, part) in wrapped.into_iter().enumerate() {
            if idx == 0 {
                rows.push(CoverRow::CheckFirst(part));
            } else {
                rows.push(CoverRow::CheckCont(part));
            }
        }
    }
    let (step, line_h) = match rows.len() {
        0..=50 => (13.5_f32, 12.0_f32),
        51..=60 => (11.5_f32, 11.0_f32),
        61..=72 => (9.8_f32, 9.5_f32),
        _ => {
            return Err(Error::Invalid(
                "cover is too long or missing mailing address".into(),
            ));
        }
    };
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let page = doc.add_object(dictionary! {"Type"=>"Page", "Parent"=>pages,
    "MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()]});
    let mut operations = Vec::new();
    let mut used_unicode: BTreeMap<u16, (char, f32)> = BTreeMap::new();
    let render_text = |ops: &mut Vec<lopdf::content::Operation>,
                       used: &mut BTreeMap<u16, (char, f32)>,
                       line: &str,
                       rect: [f32; 4]|
     -> Result<()> {
        match text_ops(line, rect, false) {
            Ok(rendered) => {
                ops.extend(rendered);
                Ok(())
            }
            Err(winansi_err) => {
                if let Some(unicode_font) = options.unicode_font
                    && encode_winansi(line).is_err()
                {
                    ops.extend(unicode_font.text_ops(line, rect, false, None, used)?);
                    Ok(())
                } else {
                    Err(winansi_err)
                }
            }
        }
    };
    for (i, row) in rows.iter().enumerate() {
        let y = 750.0 - i as f32 * step;
        match row {
            CoverRow::Title(text) => {
                let rect = [36.0, y, 576.0, y + line_h + 2.0];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
                operations.extend([
                    lopdf::content::Operation::new("q", vec![]),
                    lopdf::content::Operation::new("w", vec![0.4_f32.into()]),
                    lopdf::content::Operation::new("G", vec![0.into()]),
                    lopdf::content::Operation::new("m", vec![36.0_f32.into(), (y - 1.5).into()]),
                    lopdf::content::Operation::new("l", vec![576.0_f32.into(), (y - 1.5).into()]),
                    lopdf::content::Operation::new("S", vec![]),
                    lopdf::content::Operation::new("Q", vec![]),
                ]);
            }
            CoverRow::Heading(text) => {
                let rect = [36.0, y, 576.0, y + line_h];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
            }
            CoverRow::Plain(text) => {
                let rect = [36.0, y, 576.0, y + line_h];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
            }
            CoverRow::Indented(text) | CoverRow::FormCode(text) => {
                let rect = [46.0, y, 576.0, y + line_h];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
            }
            CoverRow::CheckFirst(text) => {
                let box_size = 7.5_f32;
                let box_y = y + 2.0;
                operations.extend([
                    lopdf::content::Operation::new("q", vec![]),
                    lopdf::content::Operation::new("w", vec![0.75_f32.into()]),
                    lopdf::content::Operation::new("G", vec![0.into()]),
                    lopdf::content::Operation::new(
                        "re",
                        vec![
                            38.0_f32.into(),
                            box_y.into(),
                            box_size.into(),
                            box_size.into(),
                        ],
                    ),
                    lopdf::content::Operation::new("S", vec![]),
                    lopdf::content::Operation::new("Q", vec![]),
                ]);
                let rect = [52.0, y, 576.0, y + line_h];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
            }
            CoverRow::CheckCont(text) => {
                let rect = [52.0, y, 576.0, y + line_h];
                render_text(&mut operations, &mut used_unicode, text, rect)?;
            }
        }
    }
    let content = doc.add_object(Stream::new(
        dictionary! {},
        Content { operations }.encode()?,
    ));
    doc.get_dictionary_mut(page)?.set("Contents", content);
    doc.objects.insert(
        pages,
        dictionary! {"Type"=>"Pages", "Kids"=>vec![page.into()], "Count"=>1}.into(),
    );
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog", "Pages"=>pages});
    doc.trailer.set("Root", catalog);
    install_font(&mut doc, page)?;
    if !used_unicode.is_empty()
        && let Some(unicode_font) = options.unicode_font
    {
        let font_id = unicode_font.embed_in_document(&mut doc, &used_unicode)?;
        install_unicode_font_on_page(&mut doc, page, font_id)?;
    }
    Ok(doc)
}

/// Assemble one jurisdiction at a time, preserving order among copies of the same form.
pub fn assemble(jurisdiction: &str, forms: Vec<PrintedForm>, cover: &Cover) -> Result<Document> {
    assemble_with_options(jurisdiction, forms, cover, &FillOptions::default())
}

/// Assemble one jurisdiction at a time with explicit [`FillOptions`] for cover-sheet rendering.
pub fn assemble_with_options(
    jurisdiction: &str,
    mut forms: Vec<PrintedForm>,
    cover: &Cover,
    options: &FillOptions<'_>,
) -> Result<Document> {
    if forms.is_empty() || forms.iter().any(|f| f.jurisdiction != jurisdiction) {
        return Err(Error::Invalid("empty or mixed-jurisdiction package".into()));
    }
    forms.sort_by_cached_key(|f| {
        let digits: String = f
            .sequence
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (
            digits.parse::<u16>().unwrap_or(u16::MAX),
            f.sequence[digits.len()..].to_string(),
        )
    });
    let first = cover_page(&forms, cover, options)?;
    let docs = std::iter::once(first)
        .chain(forms.into_iter().map(|f| f.doc))
        .collect();
    merge_documents(docs)
}

pub fn merge_documents(docs: Vec<Document>) -> Result<Document> {
    if docs.is_empty() {
        return Err(Error::Invalid("empty document list".into()));
    }
    let mut output = Document::with_version("1.7");
    let mut kids = Vec::new();
    let mut merged_ocgs: Vec<Object> = Vec::new();
    let mut merged_ocg_off: Vec<Object> = Vec::new();
    let mut merged_ocg_on: Vec<Object> = Vec::new();
    for mut input in docs {
        input.renumber_objects_with(output.max_id + 1);
        if let Ok(catalog) = input.catalog()
            && let Ok(oc_obj) = catalog.get(b"OCProperties")
            && let Some(oc_dict) = crate::fields::resolve(&input, oc_obj)
                .ok()
                .and_then(|o| o.as_dict().ok())
        {
            if let Some(ocgs) = oc_dict
                .get(b"OCGs")
                .ok()
                .and_then(|o| crate::fields::resolve(&input, o).ok())
                .and_then(|o| o.as_array().ok())
            {
                for item in ocgs {
                    if !merged_ocgs.contains(item) {
                        merged_ocgs.push(item.clone());
                    }
                }
            }
            if let Some(d_dict) = oc_dict
                .get(b"D")
                .ok()
                .and_then(|o| crate::fields::resolve(&input, o).ok())
                .and_then(|o| o.as_dict().ok())
            {
                if let Some(off) = d_dict
                    .get(b"OFF")
                    .ok()
                    .and_then(|o| crate::fields::resolve(&input, o).ok())
                    .and_then(|o| o.as_array().ok())
                {
                    for item in off {
                        if !merged_ocg_off.contains(item) {
                            merged_ocg_off.push(item.clone());
                        }
                    }
                }
                if let Some(on) = d_dict
                    .get(b"ON")
                    .ok()
                    .and_then(|o| crate::fields::resolve(&input, o).ok())
                    .and_then(|o| o.as_array().ok())
                {
                    for item in on {
                        if !merged_ocg_on.contains(item) {
                            merged_ocg_on.push(item.clone());
                        }
                    }
                }
            }
        }
        for page in input.get_pages().values() {
            // Materialize inherited attributes before replacing the original page tree.
            for key in [b"Resources".as_slice(), b"MediaBox", b"CropBox", b"Rotate"] {
                if let Some(value) = inherited_page(&input, *page, key)? {
                    input.get_dictionary_mut(*page)?.set(key.to_vec(), value);
                }
            }
            kids.push(Object::Reference(*page));
        }
        output.max_id = input.max_id;
        output.objects.extend(input.objects);
    }
    let pages_id = output.new_object_id();
    for page in &kids {
        output
            .get_dictionary_mut(page.as_reference()?)?
            .set("Parent", pages_id);
    }
    let count = kids.len() as i64;
    output.objects.insert(
        pages_id,
        dictionary! {"Type"=>"Pages", "Kids"=>kids, "Count"=>count}.into(),
    );
    let mut catalog_dict = dictionary! {"Type"=>"Catalog", "Pages"=>pages_id};
    if !merged_ocgs.is_empty() {
        let mut default_cfg = dictionary! {
            "BaseState" => "ON",
            "Order" => merged_ocgs.clone(),
        };
        if !merged_ocg_off.is_empty() {
            default_cfg.set("OFF", merged_ocg_off);
        }
        if !merged_ocg_on.is_empty() {
            default_cfg.set("ON", merged_ocg_on);
        }
        catalog_dict.set(
            "OCProperties",
            dictionary! {
                "OCGs" => merged_ocgs,
                "D" => default_cfg,
            },
        );
    }
    let catalog = output.add_object(catalog_dict);
    output.trailer.set("Root", catalog);
    output.prune_objects();
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_wraps_long_items_and_draws_vector_checkboxes() {
        let long_item = "BANK DIRECT DEPOSIT (Form 1040, Page 2 - Lines 35b-35d): For direct deposit of your refund, write your 9-digit routing number (Line 35b), check Checking or Savings (Line 35c), and write your account number (Line 35d). Leave blank for a paper check.";
        let cover = Cover {
            mailing_address: vec![
                "Department of the Treasury".into(),
                "Internal Revenue Service".into(),
                "Ogden, UT 84201-0002".into(),
            ],
            attachments: vec![long_item.into()],
        };
        let doc = cover_page(&[], &cover, &FillOptions::default()).unwrap();
        let page_id = *doc.get_pages().values().next().unwrap();
        let content_bytes = doc.get_page_content(page_id).unwrap();
        let content = Content::decode(&content_bytes).unwrap();
        // Expect at least 2 checkbox squares (auto-prepended Sign item + direct deposit item),
        // each drawn with a 7.5 x 7.5 stroked rectangle (`re` followed by `S`).
        let stroke_boxes = content
            .operations
            .windows(2)
            .filter(|w| w[0].operator == "re" && w[1].operator == "S")
            .count();
        assert_eq!(stroke_boxes, 2, "expected 2 vector checkbox rectangles");
        let text = doc.extract_text(&[1]).unwrap();
        assert!(text.contains("NOT RECOMMENDED FOR FILING"), "got:\n{text}");
        assert!(text.contains("Reference mailing checklist"), "got:\n{text}");
        assert!(text.contains("Sign and date"), "got:\n{text}");
        assert!(text.contains("Lines 35b-35d"), "got:\n{text}");
        assert!(text.contains("Ogden, UT 84201-0002"), "got:\n{text}");
    }

    #[test]
    fn cover_rejects_empty_address_and_overflow() {
        let empty = Cover {
            mailing_address: vec![],
            attachments: vec!["Item".into()],
        };
        assert!(cover_page(&[], &empty, &FillOptions::default()).is_err());

        let overflow = Cover {
            mailing_address: vec!["PO Box 1".into()],
            attachments: (0..75).map(|i| format!("Checklist item {i}")).collect(),
        };
        assert!(cover_page(&[], &overflow, &FillOptions::default()).is_err());
    }
}
