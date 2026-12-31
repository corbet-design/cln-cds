//! What a finished work is checked against (`cds checks`): for one design, every check of `cdsq`
//! that applies to it, together with what was wanted.
//!
//! The checks lie in `cdsq/checks/<category>.toml` and never contain a value; the values are in the
//! entries. This is the one place that hands over both together, so that a program can decide
//! whether a result kept its description.

use crate::door::{self, Chosen, LoadedEntry, Pin, Query};
use crate::git::Checkout;
use crate::layers::{Above, Layer};
use crate::layout::{self, CheckWho, ResolvedField, ShowExample};
use crate::loop_check::{ParsedCheck, parse_checks_file};
use crate::tree::{self, Node};
use crate::{CONTRACT, Refusal, Result, shape};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt::Write as _;
use std::path::Path;

/// The repository of the family that holds the checks.
const QUALITY: &str = "cdsq";

/// The answer of `cds checks`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Checklist {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    pub kind: String,
    pub provenance: Provenance,
    /// By category as the door orders them, then as the check file does.
    pub checks: Vec<Check>,
    /// Fields that are set and that `cdsq` has no check for: nobody can say whether they were kept.
    pub unchecked: Vec<Unchecked>,
}

/// Which commits the answer was read from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    /// As in the door's answer.
    pub loading: Pin,
    /// As in the door's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Chosen>,
    /// The door's layers, without their words and exemplars: those are for making a work.
    pub layers: Vec<Layer>,
    /// The description that was checked against, by category.
    pub entries: BTreeMap<String, Described>,
    /// The checks themselves.
    pub cdsq: Pin,
}

/// Where the description of one category was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Described {
    pub piece: String,
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: String,
    /// Of the resolved entry, as the door gives it.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: String,
}

/// One check of one field, or of the whole work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Check {
    /// The id generators know it by.
    #[schemars(regex(pattern = r"^cdsq\."))]
    pub id: String,
    pub category: String,
    /// The path that was named; absent where only a client or a campaign decided something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    /// A field of the form, or `whole`.
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Where an example shows the field it wins over a value: then these are what was wanted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ShowExample>,
    /// For a field of the parts of an outline, a story and the like, instead of `value` and
    /// `examples`: what each part wants, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartWanted>,
    pub who: CheckWho,
    pub how: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<String>,
    /// Where the check can be run today; absent: nowhere yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    pub kept: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartWanted {
    pub part: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ShowExample>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unchecked {
    pub category: String,
    pub field: String,
}

/// Resolves the design as the door does and pairs every applicable check with what it wants.
/// Usual values are never read here: they are nobody's order.
pub fn ask(
    pieces: &Path,
    query: Query,
    above: &Above,
    entries: &BTreeMap<String, String>,
) -> Result<Checklist> {
    let bundle = door::ask_with_entries(pieces, query, above, entries)?;
    let described = described(&bundle.entries);
    let (cdsq, mut files) = read_checks(pieces, described.keys().copied())?;

    let mut checks = Vec::new();
    let mut unchecked = Vec::new();
    for (category, entry) in &described {
        let file = files.remove(*category).unwrap_or_default();
        let set = set_fields(entry);
        for field in &set {
            if !file.iter().any(|check| check.field == *field) {
                unchecked.push(Unchecked {
                    category: (*category).to_owned(),
                    field: (*field).to_owned(),
                });
            }
        }
        checks.extend(
            file.into_iter()
                .filter(|check| check.field == "whole" || set.contains(&check.field.as_str()))
                .map(|check| paired(category, entry, check, &described)),
        );
    }

    let mut layers = bundle.layers;
    for layer in &mut layers {
        layer.context.clear();
        layer.exemplars.clear();
    }
    let provenance = Provenance {
        loading: bundle.loading,
        style: bundle.style,
        layers,
        entries: described
            .iter()
            .map(|(category, entry)| {
                let at = Described {
                    piece: entry.piece.clone(),
                    commit: entry.commit.clone(),
                    digest: entry.digest.clone(),
                };
                ((*category).to_owned(), at)
            })
            .collect(),
        cdsq,
    };
    Ok(Checklist {
        contract: CONTRACT,
        kind: bundle.query.kind,
        provenance,
        checks,
        unchecked,
    })
}

/// The category of a reference, which the door keys `<category>/<path asked>`.
fn category_of(reference: &str) -> &str {
    reference
        .split_once('/')
        .map_or(reference, |(category, _)| category)
}

/// The description that counts in each category: the door's own entry, else the one another entry
/// refers to. A page that names a look wants that look's colours too, and without this they would
/// be neither checked nor named. As generators read a design, an entry of the door's takes the
/// place of one referred to, and the nearer reference that of one further off.
fn described(entries: &BTreeMap<String, LoadedEntry>) -> BTreeMap<&str, &LoadedEntry> {
    let mut out: BTreeMap<&str, &LoadedEntry> = entries
        .iter()
        .map(|(category, entry)| (category.as_str(), entry))
        .collect();
    let mut level: Vec<&LoadedEntry> = entries.values().collect();
    while !level.is_empty() {
        let mut further = Vec::new();
        for (reference, target) in level.into_iter().flat_map(|entry| &entry.references) {
            if let Entry::Vacant(free) = out.entry(category_of(reference)) {
                free.insert(target);
                further.push(target);
            }
        }
        level = further;
    }
    out
}

fn is_set(field: &ResolvedField) -> bool {
    field.value.as_ref().is_some_and(|value| !value.is_null()) || field.example.is_some()
}

/// The fields the resolved entry sets, its own first and then those of its parts, each once.
fn set_fields(entry: &LoadedEntry) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    let of_parts = entry.parts.iter().flat_map(|part| &part.fields);
    for field in entry.fields.iter().chain(of_parts).filter(|f| is_set(f)) {
        if !ids.contains(&field.id.as_str()) {
            ids.push(&field.id);
        }
    }
    ids
}

/// The examples that stand in for the value of `field`, found by the level the door names. A value
/// taken from a referred entry has its examples there, and its level begins with that category.
fn examples_at(entry: &LoadedEntry, field: &str, level: &str) -> Vec<ShowExample> {
    let own: Vec<ShowExample> = entry
        .examples
        .iter()
        .filter(|ex| ex.like && ex.level == level && ex.shows.iter().any(|shown| shown == field))
        .cloned()
        .collect();
    if !own.is_empty() {
        return own;
    }
    for (reference, target) in &entry.references {
        let below = level
            .strip_prefix(category_of(reference))
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(level);
        let mut found = examples_at(target, field, below);
        if !found.is_empty() {
            for example in &mut found {
                level.clone_into(&mut example.level);
            }
            return found;
        }
    }
    Vec::new()
}

/// What one set field wants: the examples that win over its value, else the value. Handing over
/// an overridden value would fail a work that did follow the example.
fn wanted(entry: &LoadedEntry, field: &ResolvedField) -> (Option<Value>, Vec<ShowExample>) {
    let examples = field
        .example
        .as_ref()
        .map(|over| examples_at(entry, &field.id, &over.level))
        .unwrap_or_default();
    let value = if examples.is_empty() {
        field.value.clone()
    } else {
        None
    };
    (value, examples)
}

fn paired(
    category: &str,
    entry: &LoadedEntry,
    check: ParsedCheck,
    described: &BTreeMap<&str, &LoadedEntry>,
) -> Check {
    // The same spelling as in `cgs`, so that both mean one check by one id. Several checks of the
    // whole work are told apart by what they measure.
    let id = match &check.measure {
        Some(measure) if check.field == "whole" => format!("cdsq.{category}.whole.{measure}"),
        _ => format!("cdsq.{category}.{}", check.field),
    };
    let mut value = None;
    let mut unit = None;
    let mut examples = Vec::new();
    let own = entry
        .fields
        .iter()
        .find(|f| f.id == check.field && is_set(f));
    if let Some(field) = own {
        (value, examples) = wanted(entry, field);
        if value.is_some() {
            unit.clone_from(&field.unit);
        }
        // A page may name one look while the order names another: the work follows the one that
        // counts, and asking for the other would fail it for doing so.
        let counts = field.category.as_deref().and_then(|c| described.get(c));
        if let Some(counts) = counts.filter(|c| value.is_some() && !c.asked.trim().is_empty()) {
            value = Some(Value::String(counts.asked.clone()));
        }
    }
    let mut parts = Vec::new();
    for part in &entry.parts {
        for field in part
            .fields
            .iter()
            .filter(|f| f.id == check.field && is_set(f))
        {
            let (value, examples) = wanted(entry, field);
            if value.is_some() {
                unit.clone_from(&field.unit);
            }
            parts.push(PartWanted {
                part: part.id.clone(),
                value,
                examples,
            });
        }
    }
    let filled = |text: Option<String>| text.filter(|text| !text.trim().is_empty());
    Check {
        id,
        category: category.to_owned(),
        entry: filled(Some(entry.asked.clone())),
        field: check.field,
        value,
        unit,
        examples,
        parts,
        who: check.who,
        how: check.how,
        ask: check.ask,
        measure: check.measure,
        tool: filled(check.tool),
        kept: check.kept,
        reason: filled(check.reason),
    }
}

/// The check files of these categories in the `HEAD` commit of `cdsq`, and that commit. A category
/// without a file has no checks. Files of other categories are not read: a fault there does not
/// concern this design.
fn read_checks<'a>(
    pieces: &Path,
    categories: impl Iterator<Item = &'a str>,
) -> Result<(Pin, BTreeMap<String, Vec<ParsedCheck>>)> {
    let dir = pieces.join(QUALITY);
    if !dir.exists() {
        return Err(Refusal::not_found(format!(
            "{}: no {QUALITY}, where the checks lie; `cds pull` brings the whole family \
             (`cds pull --pieces <dir>` into a folder of your own)",
            pieces.display()
        )));
    }
    let checkout = Checkout::open(&dir)?;
    let files: BTreeMap<String, &str> = categories
        .map(|category| (format!("checks/{category}.toml"), category))
        .collect();
    // `checks` itself is asked for so that a link or a file in place of the folder is not taken
    // for a repository without checks.
    let scan = tree::from_commit_parts(&checkout, &["checks"], |path| {
        path == "checks" || files.contains_key(path)
    })?;
    let mut faults = Vec::new();
    let mut out = BTreeMap::new();
    for (path, node) in &scan.tree {
        match (node, files.get(path)) {
            (Node::File(bytes), Some(category)) => {
                if let Some(source) = shape::utf8(path, bytes, &mut faults) {
                    let checks = parse_checks_file(path, category, source, &mut faults);
                    out.insert((*category).to_owned(), checks);
                }
            }
            (Node::File(_), None) => faults.push(format!("{path}: not a folder")),
            (Node::Symlink, _) => faults.push(format!("{path}: a symbolic link")),
            (Node::Other, _) => faults.push(format!("{path}: not a plain file")),
        }
    }
    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )));
    }
    let pin = Pin {
        piece: QUALITY.to_owned(),
        commit: checkout.commit,
    };
    Ok((pin, out))
}

/// The widest a wanted value is shown in the table; `--json` has all of it.
const SHOWN: usize = 48;

/// The wanted value of a check in a few words.
fn short(check: &Check) -> String {
    let one = |value: &Option<Value>, examples: &[ShowExample]| match value {
        Some(value) => layout::format_value(value),
        None => examples
            .iter()
            .map(|ex| format!("like {}/{}", ex.level, ex.id))
            .collect::<Vec<_>>()
            .join(", "),
    };
    let mut text = if check.parts.is_empty() {
        one(&check.value, &check.examples)
    } else {
        check
            .parts
            .iter()
            .map(|p| format!("{}: {}", p.part, one(&p.value, &p.examples)))
            .collect::<Vec<_>>()
            .join("; ")
    };
    if let Some(unit) = &check.unit {
        text = format!("{text} {unit}");
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        "-".to_owned()
    } else if text.chars().count() > SHOWN {
        let start: String = text.chars().take(SHOWN - 3).collect();
        format!("{start}...")
    } else {
        text
    }
}

/// The answer as a short table for a person.
pub fn render(list: &Checklist) -> String {
    let mut out = String::new();
    if list.provenance.entries.is_empty() {
        out.push_str(
            "Nothing to check: no entry was named by --entry, a style, a client or a campaign.\n",
        );
        return out;
    }
    let who = |who: CheckWho| match who {
        CheckWho::Code => "code",
        CheckWho::Model => "model",
        CheckWho::Person => "person",
    };
    let mut rows = vec![[
        "id".to_owned(),
        "wanted".to_owned(),
        "who".to_owned(),
        "tool".to_owned(),
    ]];
    rows.extend(list.checks.iter().map(|check| {
        [
            check.id.clone(),
            short(check),
            who(check.who).to_owned(),
            check.tool.as_deref().unwrap_or("nobody yet").to_owned(),
        ]
    }));
    let widths: [usize; 3] = std::array::from_fn(|column| {
        let cells = rows.iter().map(|row| row[column].chars().count());
        cells.max().unwrap_or_default()
    });
    let [id_width, wanted_width, who_width] = widths;
    for [id, wanted, who, tool] in &rows {
        let _ = writeln!(
            out,
            "{id:id_width$}  {wanted:wanted_width$}  {who:who_width$}  {tool}"
        );
    }
    if !list.unchecked.is_empty() {
        let names: Vec<String> = list
            .unchecked
            .iter()
            .map(|u| format!("{}.{}", u.category, u.field))
            .collect();
        let _ = writeln!(out, "set, but without a check: {}", names.join(", "));
    }
    out
}
