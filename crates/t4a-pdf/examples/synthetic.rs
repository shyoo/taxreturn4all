//! Writes only synthetic demonstration data to a caller-selected local output path.
use lopdf::Document;
use std::{collections::BTreeMap, path::Path};
use t4a_money::Money;
use t4a_pdf::{Cover, FieldMap, Value, assemble, fill};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .ok_or("supply an output PDF path outside tracked sources")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut forms = Vec::new();
    for name in ["sch1", "f1040", "f8949"] {
        let map = FieldMap::parse(&std::fs::read_to_string(
            root.join(format!("forms/2025/{name}.fields.toml")),
        )?)?;
        let mut values = BTreeMap::new();
        if name == "f1040" {
            values.insert("id.taxpayer.ssn".into(), Value::Text("000000000".into()));
            values.insert(
                "id.taxpayer.name.first".into(),
                Value::Text("SYNTHETIC".into()),
            );
            values.insert(
                "id.taxpayer.name.last".into(),
                Value::Text("EXAMPLE".into()),
            );
            values.insert("us.f1040.l0.filing.single".into(), Value::Checkbox(true));
            values.insert(
                "us.f1040.l1a".into(),
                Value::Money(Money::from_dollars(42000)),
            );
            values.insert(
                "us.f1040.l7a".into(),
                Value::Money(Money::from_dollars(-1235)),
            );
        } else if name == "f8949" {
            values.insert(
                "us.f8949.short.l1.0.a".into(),
                Value::Text("SYNTHETIC STOCK".into()),
            );
            values.insert(
                "us.f8949.short.l1.0.d".into(),
                Value::Money(Money::from_dollars(42)),
            );
            values.insert("us.f8949.l0.short.boxa".into(), Value::Checkbox(true));
        } else {
            values.insert(
                "id.taxpayer.name".into(),
                Value::Text("SYNTHETIC EXAMPLE".into()),
            );
            values.insert("us.sch1.l8a".into(), Value::Money(Money::from_dollars(-42)));
        }
        forms.push(fill(Document::load(root.join(&map.pdf))?, &map, &values)?.flatten()?);
    }
    let mut doc = assemble(
        "us",
        forms,
        &Cover {
            mailing_address: vec!["SYNTHETIC DEMONSTRATION - DO NOT MAIL".into()],
            attachments: vec!["Incomplete demonstration values; this is not a tax return.".into()],
        },
    )?;
    doc.save(output)?;
    Ok(())
}
