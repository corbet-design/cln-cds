//! The JSON Schemas (2020-12), generated from the Rust types and committed
//! under `schema/`.

use crate::checks::Checklist;
use crate::door::Bundle;
use crate::files::FontToml;
use crate::layout::{EntryToml, ExampleToml, Form, Usual};
use crate::loading::Loading;
use crate::styles::Style;
use crate::{Refusal, Result};
use serde_json::Value;
use std::path::Path;

/// File name and text of every schema.
pub fn all() -> Vec<(&'static str, String)> {
    let text = |schema: schemars::Schema| {
        let value: Value = schema.into();
        format!("{value:#}\n")
    };
    vec![
        ("bundle.schema.json", text(schemars::schema_for!(Bundle))),
        ("checks.schema.json", text(schemars::schema_for!(Checklist))),
        ("entry.schema.json", text(schemars::schema_for!(EntryToml))),
        (
            "example.schema.json",
            text(schemars::schema_for!(ExampleToml)),
        ),
        ("font.schema.json", text(schemars::schema_for!(FontToml))),
        ("form.schema.json", text(schemars::schema_for!(Form))),
        ("loading.schema.json", text(schemars::schema_for!(Loading))),
        ("style.schema.json", text(schemars::schema_for!(Style))),
        ("usual.schema.json", text(schemars::schema_for!(Usual))),
    ]
}

/// Writes the schemas into `dir`, or with `check` refuses (`conflict`) a
/// committed one that is stale.
pub fn sync(dir: &Path, check: bool) -> Result<()> {
    let mut stale = Vec::new();
    for (name, text) in all() {
        let path = dir.join(name);
        if check {
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                stale.push(name);
            }
        } else {
            std::fs::write(&path, text)
                .map_err(|e| Refusal::unavailable(format!("{}: {e}", path.display())))?;
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(Refusal::conflict(format!(
            "stale schemas in {}: {}; write them again with `cds schema {}`",
            dir.display(),
            stale.join(", "),
            dir.display()
        )))
    }
}
