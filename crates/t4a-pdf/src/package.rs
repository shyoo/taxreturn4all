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

fn cover_page(forms: &[PrintedForm], cover: &Cover, options: &FillOptions<'_>) -> Result<Document> {
    let mut lines = vec![
        "Tax Return 4 All - paper filing package".to_string(),
        "Sign and date your return before mailing.".to_string(),
        "Review all pages and keep a copy for your records.".to_string(),
        "Forms included:".to_string(),
    ];
    lines.extend(forms.iter().map(|f| f.form.clone()));
    lines.push("Mailing address (provided by caller):".into());
    lines.extend(cover.mailing_address.iter().cloned());
    lines.push("What to attach (provided by caller):".into());
    lines.extend(cover.attachments.iter().cloned());
    if lines.len() > 43 || cover.mailing_address.is_empty() {
        return Err(Error::Invalid(
            "cover is too long or missing mailing address".into(),
        ));
    }
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let page = doc.add_object(dictionary! {"Type"=>"Page", "Parent"=>pages,
    "MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()]});
    let mut operations = Vec::new();
    let mut used_unicode: BTreeMap<u16, (char, f32)> = BTreeMap::new();
    for (i, line) in lines.iter().enumerate() {
        let y = 744 - i as i32 * 16;
        let rect = [36.0, y as f32, 576.0, (y + 14) as f32];
        match text_ops(line, rect, false) {
            Ok(ops) => operations.extend(ops),
            Err(winansi_err) => {
                if let Some(unicode_font) = options.unicode_font
                    && encode_winansi(line).is_err()
                {
                    operations.extend(unicode_font.text_ops(
                        line,
                        rect,
                        false,
                        None,
                        &mut used_unicode,
                    )?);
                } else {
                    return Err(winansi_err);
                }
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
