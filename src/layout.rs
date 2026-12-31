//! The category layout (`docs/LAYOUT.md`): `form.toml`, `entries/` with
//! sublevels to any depth, `shared/` entries, and `examples/`.

use crate::files::{self, EntryFile, FILES, FilesDef, Held, SHELF};
use crate::git::{self, Checkout};
use crate::shape::{self, File, IGNORED};
use crate::styles::{self, Catalogue};
use crate::tree::{self, Node, Scan};
use crate::{CONTRACT, Refusal, Result, is_plain_name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const PARTS: [&str; 6] = [
    "README.md",
    "form.toml",
    USUAL,
    "guide.md",
    "entries",
    "shared",
];

/// The file of the values that count when nobody says anything.
pub(crate) const USUAL: &str = "usual.toml";
/// Its table of what differs on a dark ground.
const DARK: &str = "dark";

/// Whether `dir` follows the category layout (determined by `form.toml`).
pub fn has_form(dir: &Path) -> bool {
    dir.join("form.toml").symlink_metadata().is_ok()
}

pub(crate) fn has_form_in_commit(checkout: &Checkout) -> Result<bool> {
    Ok(checkout
        .list(&["form.toml"])?
        .iter()
        .any(|f| f.path == "form.toml"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FormShape {
    Fields,
    Parts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Number,
    Range,
    Choice,
    Choices,
    Text,
    List,
    Colour,
    Ref,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CheckWho {
    Code,
    Model,
    Person,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EntryState {
    #[default]
    Draft,
    Agreed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChoiceValue {
    pub id: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    pub id: String,
    pub group: String,
    pub about: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub identity: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
    pub check: CheckWho,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ChoiceValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// `fonts`: the field is a list of font families, served from the shelves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf: Option<String>,
}

/// A category's `form.toml`: what can be decided in this category.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Form {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    pub category: String,
    pub shape: FormShape,
    pub about: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<Group>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field: Vec<FieldDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub part_field: Vec<FieldDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source: Vec<Source>,
    /// Present where an entry of this category may hold files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<FilesDef>,
}

/// Values by category and field.
pub type Values = BTreeMap<String, Map<String, Value>>;

/// A category's `usual.toml`: what counts when no entry, no style and no word sets a field.
///
/// One table per category. The category's own table holds its own fields; any other one says what
/// a work of this category wants of that category instead of its own usual value: a slide is read
/// from afar, so `[look]` in `cdsd` sets a larger type than `cdsl` does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Usual {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    /// The same tables again, only with what differs on a dark ground.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dark: Values,
    #[serde(flatten)]
    pub values: Values,
}

/// One part of an entry when `shape = "parts"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryPart {
    pub id: String,
    pub about: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
}

/// Source reference for a mixed entry (`from` in `entry.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FromRef {
    pub entry: String,
    pub takes: String,
}

/// An entry's `entry.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryToml {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    pub about: String,
    #[serde(default)]
    pub state: EntryState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<FromRef>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub part: Vec<EntryPart>,
}

/// An example's `example.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExampleToml {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<String>,
    #[serde(default = "default_true")]
    pub like: bool,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example {
    pub id: String,
    pub meta: ExampleToml,
    pub files: Vec<File>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryNode {
    pub name: String,
    pub path: String,
    pub meta: EntryToml,
    pub words_path: Option<String>,
    pub words: Option<String>,
    pub examples: Vec<Example>,
    pub files: Vec<Held>,
    pub children: BTreeMap<String, EntryNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub form: Form,
    pub usual: Usual,
    pub entries: BTreeMap<String, EntryNode>,
    pub shared: BTreeMap<String, EntryNode>,
    /// What a client and a campaign decide in this category, bottom first, with the level's name
    /// (`client/<name>`). It lies over every entry read from here, also over one that another
    /// category refers to: a client's colours reach the look through its brand.
    pub above: Vec<(String, EntryNode)>,
}

/// What `cds check` reports for a valid category repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Report {
    pub contract: u32,
    pub category: String,
    pub shape: FormShape,
    pub fields: usize,
    pub sources: usize,
    pub entries: usize,
    pub shared: usize,
    pub examples: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreviewed_entries: Vec<String>,
}

fn count_entries(nodes: &BTreeMap<String, EntryNode>) -> (usize, usize) {
    let mut entries = 0;
    let mut examples = 0;
    for node in nodes.values() {
        entries += 1;
        examples += node.examples.len();
        let (sub_entries, sub_examples) = count_entries(&node.children);
        entries += sub_entries;
        examples += sub_examples;
    }
    (entries, examples)
}

/// A category may still hold the `rules/` of the older shape. Nothing reads their keys here, but
/// a file that is not TOML fails whoever does.
fn check_old_rules(dir: &Path) -> Result<()> {
    let scan = tree::from_folder_parts(dir, &["rules"])?;
    let mut faults = Vec::new();
    for (path, node) in &scan.tree {
        if let Node::File(bytes) = node
            && path.ends_with(".toml")
            && let Some(source) = shape::utf8(path, bytes, &mut faults)
            && let Err(e) = source.parse::<toml::Table>()
        {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{path}: not valid TOML: {why}"));
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )))
    }
}

/// Checks a category repository on disk against `docs/LAYOUT.md`.
pub fn check(dir: &Path) -> Result<Report> {
    check_with_pieces(dir, None)
}

/// Checks a category repository and, when `--pieces` holds `cdsr`, validates reviews
/// and refuses if any entry or shared entry in production lacks a `graduate` review.
pub fn check_with_pieces(dir: &Path, pieces: Option<&Path>) -> Result<Report> {
    let cat = read_folder(dir)?;
    check_old_rules(dir)?;
    let (entries, entry_examples) = count_entries(&cat.entries);
    let (shared, shared_examples) = count_entries(&cat.shared);
    let mut unreviewed_entries = Vec::new();
    if let Some(pieces_dir) = pieces {
        let mut faults = Vec::new();
        let others: BTreeSet<&String> = cat
            .usual
            .values
            .keys()
            .chain(cat.usual.dark.keys())
            .collect();
        for other in others {
            let other = read_folder(&find_category_dir(pieces_dir, other)?)?;
            check_usual(&cat.usual, &other.form, &mut faults);
        }
        if !faults.is_empty() {
            return Err(Refusal::invalid(format!(
                "{}: {}",
                dir.display(),
                faults.join("; ")
            )));
        }
        let cdsr = pieces_dir.join("cdsr");
        if cdsr.join("reviews").is_dir() {
            let reviewed = crate::loop_check::graduated_entries_in(
                &cdsr,
                Some(pieces_dir),
                Some(&cat.form.category),
            )?;
            collect_unreviewed(
                &cat.form.category,
                "",
                &cat.entries,
                &reviewed,
                &mut unreviewed_entries,
            );
            collect_unreviewed(
                &cat.form.category,
                "shared/",
                &cat.shared,
                &reviewed,
                &mut unreviewed_entries,
            );
            if !unreviewed_entries.is_empty() {
                return Err(Refusal::invalid(format!(
                    "{}: unreviewed production entries: {}",
                    dir.display(),
                    unreviewed_entries.join(", ")
                )));
            }
        }
    }
    Ok(Report {
        contract: CONTRACT,
        category: cat.form.category,
        shape: cat.form.shape,
        fields: cat.form.field.len() + cat.form.part_field.len(),
        sources: cat.form.source.len(),
        entries,
        shared,
        examples: entry_examples + shared_examples,
        unreviewed_entries,
    })
}

fn collect_unreviewed(
    category: &str,
    prefix: &str,
    nodes: &BTreeMap<String, EntryNode>,
    reviewed: &BTreeSet<(String, String)>,
    out: &mut Vec<String>,
) {
    for node in nodes.values() {
        let entry = format!("{prefix}{}", node.path);
        if !reviewed.contains(&(category.to_owned(), entry.clone())) {
            out.push(entry);
        }
        collect_unreviewed(category, prefix, &node.children, reviewed, out);
    }
}

pub(crate) fn show_digest(report: &ShowReport) -> String {
    let stripped = strip_commit_in_show(report.clone());
    shape::digest(&serde_json::to_vec(&stripped).unwrap_or_default())
}

fn strip_commit_in_show(mut report: ShowReport) -> ShowReport {
    report.commit = None;
    report.from = Vec::new();
    report.references = report
        .references
        .into_iter()
        .map(|(k, child)| (k, strip_commit_in_show(child)))
        .collect();
    report
}

/// One source of a mixed entry (`from` in `entry.toml`), with the level that names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MixedFrom {
    pub level: String,
    pub entry: String,
    pub takes: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fallback {
    pub asked: String,
    pub used: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExampleOverride {
    pub id: String,
    pub level: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedField {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub level: String,
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<ExampleOverride>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedPart {
    pub id: String,
    pub about: String,
    pub level: String,
    pub fields: Vec<ResolvedField>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShowWords {
    pub level: String,
    pub path: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShowExample {
    pub level: String,
    pub id: String,
    pub shows: Vec<String>,
    pub like: bool,
    pub note: String,
    pub files: Vec<File>,
}

/// Output of `cds show --json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShowReport {
    pub contract: u32,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub asked: String,
    pub resolved: String,
    pub about: String,
    pub state: EntryState,
    /// Of a mixed entry: what it was mixed from, by level. Only for the reader: the values stand in
    /// `fields` already, so the digest leaves this out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<MixedFrom>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallbacks: Vec<Fallback>,
    pub fields: Vec<ResolvedField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ResolvedPart>,
    pub words: Vec<ShowWords>,
    pub examples: Vec<ShowExample>,
    /// The files of all levels, a deeper one in place of a higher one of the same name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<EntryFile>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub references: BTreeMap<String, ShowReport>,
}

/// Finds all category directories (`form.toml`) directly under `pieces`.
/// When `strict` is true, broken `form.toml` files fail instead of being skipped.
pub(crate) fn scan_category_dirs(pieces: &Path, strict: bool) -> Result<BTreeMap<String, PathBuf>> {
    let failed = |e: std::io::Error| {
        let text = format!("{}: {e}", pieces.display());
        if e.kind() == std::io::ErrorKind::NotFound {
            Refusal::not_found(text)
        } else {
            Refusal::unavailable(text)
        }
    };
    if !pieces.exists() {
        return Err(Refusal::not_found(format!(
            "{}: no such folder",
            pieces.display()
        )));
    }
    if !pieces.is_dir() {
        return Err(Refusal::invalid(format!(
            "{}: not a folder",
            pieces.display()
        )));
    }
    let mut found = BTreeMap::new();
    for item in std::fs::read_dir(pieces).map_err(failed)? {
        let item = item.map_err(failed)?;
        let Ok(ft) = item.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let dir = item.path();
        if !has_form(&dir) {
            continue;
        }
        let form_path = dir.join("form.toml");
        if form_path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            if strict {
                return Err(Refusal::invalid(format!(
                    "{}: form.toml: a symbolic link",
                    dir.display()
                )));
            }
            continue;
        }
        let src = match std::fs::read_to_string(&form_path) {
            Ok(s) => s,
            Err(e) if strict => {
                return Err(Refusal::unavailable(format!(
                    "{}: form.toml: {e}",
                    dir.display()
                )));
            }
            Err(_) => continue,
        };
        let table = match src.parse::<toml::Table>() {
            Ok(t) => t,
            Err(e) if strict => {
                let why = e.message().lines().next().unwrap_or_default();
                return Err(Refusal::invalid(format!(
                    "{}: form.toml: not valid TOML: {why}",
                    dir.display()
                )));
            }
            Err(_) => continue,
        };
        let Some(cat) = table.get("category").and_then(toml::Value::as_str) else {
            if strict {
                return Err(Refusal::invalid(format!(
                    "{}: form.toml: category: missing",
                    dir.display()
                )));
            }
            continue;
        };
        if !is_plain_name(cat) {
            if strict {
                return Err(Refusal::invalid(format!(
                    "{}: form.toml: category {cat:?} invalid",
                    dir.display()
                )));
            }
            continue;
        }
        if found.insert(cat.to_owned(), dir.clone()).is_some() {
            return Err(Refusal::conflict(format!(
                "{}: category {cat} appears in two folders",
                pieces.display()
            )));
        }
    }
    Ok(found)
}

pub(crate) fn category_dirs(pieces: &Path) -> Result<BTreeMap<String, PathBuf>> {
    scan_category_dirs(pieces, false)
}

/// Finds the repository in `pieces` for `category`.
pub fn find_category_dir(pieces: &Path, category: &str) -> Result<PathBuf> {
    if !is_plain_name(category) {
        return Err(Refusal::invalid(format!("{category:?} is not a category")));
    }
    let dirs = category_dirs(pieces)?;
    dirs.get(category).cloned().ok_or_else(|| {
        let available = if dirs.is_empty() {
            "none".to_owned()
        } else {
            dirs.keys().cloned().collect::<Vec<_>>().join(", ")
        };
        Refusal::not_found(format!(
            "no category {category:?} in {} (categories: {available})",
            pieces.display()
        ))
    })
}

/// Resolves `<path> + <shared>` in `pieces`, following cross-category `ref`s and
/// inheriting unset non-essence fields with matching names from referenced entries.
pub fn show(pieces: &Path, category: &str, expr_str: &str) -> Result<ShowReport> {
    let mut cache: BTreeMap<String, (Category, Option<String>)> = BTreeMap::new();
    let mut load = |cat_name: &str| -> Result<(Category, Option<String>)> {
        if let Some(found) = cache.get(cat_name) {
            return Ok(found.clone());
        }
        let dir = find_category_dir(pieces, cat_name)?;
        let cat = look_folder(&dir)?;
        let commit = git::clean_head_commit(&dir, &["form.toml", "entries", "shared"])?;
        cache.insert(cat_name.to_owned(), (cat.clone(), commit.clone()));
        Ok((cat, commit))
    };
    let (mut root_cat, mut root_commit) = load(category)?;
    if let Some(trial) = parse_wanted(expr_str)?.trial {
        let dir = pieces.join(TRIALS_PIECE);
        let folder = trial.folder(category);
        let scan = tree::from_folder_parts(&dir, &[&folder])?;
        trial.put_into(&mut root_cat, &scan)?;
        root_commit = git::clean_head_commit(&dir, &[&folder])?;
    }
    let mut stack = Vec::new();
    let (report, _) = resolve_graph(&root_cat, expr_str, root_commit, &mut load, &mut stack)?;
    Ok(report)
}

/// The repository of the experiments.
pub(crate) const TRIALS_PIECE: &str = "cdse";
const TRIAL_PREFIX: &str = "trial:";

/// One candidate of an experiment: `trial:<name>/<letter>` is `cdse/trials/<category>/<name>/candidates/<letter>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trial {
    name: String,
    letter: String,
}

impl Trial {
    fn key(&self) -> String {
        format!("{TRIAL_PREFIX}{}/{}", self.name, self.letter)
    }

    pub(crate) fn folder(&self, category: &str) -> String {
        format!("trials/{category}/{}/candidates/{}", self.name, self.letter)
    }

    /// Adds the candidate to the entries of its category, read by the category's own form. It gets
    /// the name it is asked by, which no entry can have, so production never meets it by chance.
    pub(crate) fn put_into(&self, cat: &mut Category, scan: &Scan) -> Result<()> {
        let folder = self.folder(&cat.form.category);
        if !scan.dirs.contains(&folder) {
            return Err(Refusal::not_found(format!(
                "no experiment candidate {TRIALS_PIECE}/{folder}; `cds list --trials` names the experiments"
            )));
        }
        let above = folder
            .strip_suffix(self.letter.as_str())
            .unwrap_or_default();
        let mut faults = Vec::new();
        let node = parse_entry_subtree(
            scan,
            above,
            &self.letter,
            "",
            Some(&cat.form),
            false,
            &mut faults,
        );
        if let Some(node) = &node {
            files::check_names([node], &cat.form, &mut faults);
        }
        refuse_known(TRIALS_PIECE, faults)?;
        let Some(mut node) = node else {
            return Err(Refusal::invalid(format!(
                "{TRIALS_PIECE}: {folder}: unreadable"
            )));
        };
        // Nobody has agreed to an experiment, whatever its file says. One draft level makes the
        // whole answer a draft.
        node.meta.state = EntryState::Draft;
        cat.entries.insert(self.key(), node);
        Ok(())
    }
}

pub(crate) fn resolve_graph<F>(
    cat: &Category,
    expr_str: &str,
    commit: Option<String>,
    loader: &mut F,
    stack: &mut Vec<(String, String)>,
) -> Result<(ShowReport, BTreeSet<String>)>
where
    F: FnMut(&str) -> Result<(Category, Option<String>)>,
{
    let (mut report, local) = resolve_local(cat, expr_str)?;
    report.commit = commit;
    let visit_key = (cat.form.category.clone(), report.resolved.clone());
    if stack.contains(&visit_key) {
        let mut chain: Vec<String> = stack.iter().map(|(c, e)| format!("{c}/{e}")).collect();
        chain.push(format!("{}/{}", visit_key.0, visit_key.1));
        return Err(Refusal::invalid(format!(
            "circular reference: {}",
            chain.join(" -> ")
        )));
    }
    stack.push(visit_key);

    let result = (|| -> Result<(ShowReport, BTreeSet<String>)> {
        let mut ref_targets: Vec<(String, String, bool)> = Vec::new();
        for f in &report.fields {
            if let (Some(target_cat), Some(Value::String(ref_expr))) = (&f.category, &f.value) {
                ref_targets.push((target_cat.clone(), ref_expr.clone(), true));
            }
        }
        for part in &report.parts {
            for f in &part.fields {
                if let (Some(target_cat), Some(Value::String(ref_expr))) = (&f.category, &f.value) {
                    ref_targets.push((target_cat.clone(), ref_expr.clone(), false));
                }
            }
        }

        let mut inherited_fields = BTreeSet::new();
        let mut field_by_id: BTreeMap<String, ResolvedField> = report
            .fields
            .iter()
            .cloned()
            .map(|f| (f.id.clone(), f))
            .collect();

        for (target_cat, ref_expr, is_top_level) in ref_targets {
            let (t_cat, t_commit) = loader(&target_cat)?;
            let (target_report, target_inherited) =
                resolve_graph(&t_cat, &ref_expr, t_commit, loader, stack)?;
            let ref_key = format!("{target_cat}/{}", target_report.asked);
            if is_top_level {
                let target_map: BTreeMap<&str, &ResolvedField> = target_report
                    .fields
                    .iter()
                    .map(|f| (f.id.as_str(), f))
                    .collect();
                for def in &cat.form.field {
                    if def.group == "essence"
                        || def.kind == FieldType::Ref
                        || local.cleared.contains(&def.id)
                    {
                        continue;
                    }
                    let already_set = field_by_id
                        .get(&def.id)
                        .is_some_and(|existing| existing.value.is_some());
                    if already_set {
                        continue;
                    }
                    let Some(tf) = target_map.get(def.id.as_str()).copied() else {
                        continue;
                    };
                    let Some(t_val) = &tf.value else {
                        continue;
                    };
                    let Some(t_def) = t_cat.form.field.iter().find(|d| d.id == def.id) else {
                        continue;
                    };
                    if t_def.kind != def.kind
                        || t_def.unit != def.unit
                        || !value_fits_def(t_val, def)
                    {
                        continue;
                    }
                    let already_inherited = target_inherited.contains(&def.id);
                    let source_level = if already_inherited {
                        tf.level.clone()
                    } else {
                        format!("{}/{}", target_report.category, tf.level)
                    };
                    let qualified_example = tf.example.clone().map(|mut ex| {
                        if !already_inherited {
                            ex.level = format!("{}/{}", target_report.category, ex.level);
                        }
                        ex
                    });
                    inherited_fields.insert(def.id.clone());
                    field_by_id
                        .entry(def.id.clone())
                        .and_modify(|existing| {
                            existing.value = Some(t_val.clone());
                            existing.level = source_level.clone();
                            existing.value_about = tf.value_about.clone();
                            if existing.example.is_none() {
                                existing.example = qualified_example.clone();
                            }
                        })
                        .or_insert_with(|| {
                            let mut built = build_field(def, t_val, &source_level);
                            built.example = qualified_example;
                            built
                        });
                }
            }
            report.references.insert(ref_key, target_report);
        }

        let mut ordered = Vec::new();
        for def in &cat.form.field {
            if let Some(rf) = field_by_id.remove(&def.id) {
                ordered.push(rf);
            }
        }
        report.fields = ordered;
        Ok((report, inherited_fields))
    })();
    stack.pop();
    result
}

struct LocalResolved {
    cleared: BTreeSet<String>,
}

fn resolve_local(cat: &Category, expr_str: &str) -> Result<(ShowReport, LocalResolved)> {
    let above = || cat.above.iter().map(|(label, node)| (label.clone(), node));
    if let (true, Some((_, top))) = (expr_str.is_empty(), cat.above.last()) {
        // Nobody chose an entry here, but the client or the campaign decides something.
        let levels: Vec<_> = above().collect();
        let names: Vec<&str> = levels.iter().map(|(label, _)| label.as_str()).collect();
        let name = names.join(" + ");
        let about = top.meta.about.clone();
        return Ok(resolve_levels(
            cat,
            &levels,
            &name,
            &name,
            about,
            Vec::new(),
        ));
    }
    let expr = parse_wanted(expr_str)?.expr;
    let mut fallbacks = Vec::new();
    let mut levels: Vec<(String, &EntryNode)> = Vec::new();

    // Resolve entry path (refuse missing root entry; fall back on missing sublevel).
    let root_name = &expr.path[0];
    let Some(root_entry) = cat.entries.get(root_name) else {
        return Err(Refusal::not_found(format!(
            "no entry {root_name:?} in {}; entries: {}",
            cat.form.category,
            names_list(&cat.entries)
        )));
    };
    let mut used_path = vec![root_name.clone()];
    levels.push((root_name.clone(), root_entry));
    let mut current = root_entry;
    for seg in &expr.path[1..] {
        if let Some(child) = current.children.get(seg) {
            used_path.push(seg.clone());
            levels.push((used_path.join("/"), child));
            current = child;
        } else {
            fallbacks.push(Fallback {
                asked: expr.path.join("/"),
                used: used_path.join("/"),
            });
            break;
        }
    }
    let resolved_path_str = used_path.join("/");
    let about = current.meta.about.clone();

    // Resolve shared entries left to right.
    let mut used_shared = Vec::new();
    for shared_segs in &expr.shared {
        let sroot_name = &shared_segs[0];
        let Some(sroot) = cat.shared.get(sroot_name) else {
            return Err(Refusal::not_found(format!(
                "no shared entry {sroot_name:?} in {}; shared: {}",
                cat.form.category,
                names_list(&cat.shared)
            )));
        };
        let mut s_used = vec![sroot_name.clone()];
        levels.push((format!("shared/{sroot_name}"), sroot));
        let mut s_cur = sroot;
        for seg in &shared_segs[1..] {
            if let Some(child) = s_cur.children.get(seg) {
                s_used.push(seg.clone());
                levels.push((format!("shared/{}", s_used.join("/")), child));
                s_cur = child;
            } else {
                fallbacks.push(Fallback {
                    asked: format!("+ {}", shared_segs.join("/")),
                    used: format!("+ {}", s_used.join("/")),
                });
                break;
            }
        }
        used_shared.push(s_used.join("/"));
    }

    let resolved = if used_shared.is_empty() {
        resolved_path_str
    } else {
        format!("{resolved_path_str} + {}", used_shared.join(" + "))
    };
    levels.extend(above());
    Ok(resolve_levels(
        cat, &levels, expr_str, &resolved, about, fallbacks,
    ))
}

fn resolve_shared(cat: &Category, path: &str) -> Result<ShowReport> {
    let segs: Vec<&str> = path.split('/').collect();
    let Some(mut cur) = segs.first().and_then(|s| cat.shared.get(*s)) else {
        return Err(Refusal::not_found(format!(
            "no shared entry {path:?} in {}",
            cat.form.category
        )));
    };
    let mut levels = vec![(format!("shared/{}", segs[0]), cur)];
    let mut prefix = vec![segs[0]];
    for seg in &segs[1..] {
        cur = cur.children.get(*seg).ok_or_else(|| {
            Refusal::not_found(format!("no shared entry {path:?} in {}", cat.form.category))
        })?;
        prefix.push(*seg);
        levels.push((format!("shared/{}", prefix.join("/")), cur));
    }
    let (report, _) = resolve_levels(cat, &levels, path, path, cur.meta.about.clone(), Vec::new());
    Ok(report)
}

fn resolve_levels(
    cat: &Category,
    levels: &[(String, &EntryNode)],
    asked: &str,
    resolved: &str,
    about: String,
    fallbacks: Vec<Fallback>,
) -> (ShowReport, LocalResolved) {
    let state = if levels
        .iter()
        .all(|(_, n)| n.meta.state == EntryState::Agreed)
    {
        EntryState::Agreed
    } else {
        EntryState::Draft
    };

    let mut field_map: BTreeMap<String, ResolvedField> = BTreeMap::new();
    let mut cleared_fields: BTreeSet<String> = BTreeSet::new();
    let mut parts: Vec<ResolvedPart> = Vec::new();
    let mut words = Vec::new();
    let mut examples = Vec::new();
    let mut files: BTreeMap<&str, EntryFile> = BTreeMap::new();

    for (label, node) in levels {
        for held in &node.files {
            files.insert(&held.name, EntryFile::new(held, label));
        }
        for cleared in &node.meta.clear {
            field_map.remove(cleared);
            cleared_fields.insert(cleared.clone());
        }
        for (id, value) in &node.meta.fields {
            if let Some(def) = cat.form.field.iter().find(|f| f.id == *id) {
                cleared_fields.remove(id);
                field_map.insert(id.clone(), build_field(def, value, label));
            }
        }
        for p in &node.meta.part {
            let existing = if let Some(pos) = parts.iter().position(|x| x.id == p.id) {
                &mut parts[pos]
            } else {
                parts.push(ResolvedPart {
                    id: p.id.clone(),
                    about: p.about.clone(),
                    level: label.clone(),
                    fields: Vec::new(),
                });
                parts.last_mut().expect("pushed")
            };
            existing.about = p.about.clone();
            existing.level = label.clone();
            for (id, value) in &p.fields {
                if let Some(def) = cat.form.part_field.iter().find(|f| f.id == *id) {
                    let rf = build_field(def, value, label);
                    if let Some(at) = existing.fields.iter().position(|f| f.id == *id) {
                        existing.fields[at] = rf;
                    } else {
                        existing.fields.push(rf);
                    }
                }
            }
        }
        if let (Some(wpath), Some(wtext)) = (&node.words_path, &node.words) {
            words.push(ShowWords {
                level: label.clone(),
                path: wpath.clone(),
                text: wtext.clone(),
            });
        }
        for ex in &node.examples {
            // Positive examples win over field values at their own level and above.
            // Counter-examples (like = false) warn rather than replacing a value.
            if ex.meta.like {
                let ov = ExampleOverride {
                    id: ex.id.clone(),
                    level: label.clone(),
                    note: ex.meta.note.clone(),
                };
                for shown in &ex.meta.shows {
                    if let Some(def) = cat.form.field.iter().find(|f| f.id == *shown) {
                        field_map
                            .entry(shown.clone())
                            .and_modify(|f| f.example = Some(ov.clone()))
                            .or_insert_with(|| ResolvedField {
                                id: def.id.clone(),
                                value: None,
                                unit: def.unit.clone(),
                                category: def.category.clone(),
                                level: label.clone(),
                                about: def.about.clone(),
                                value_about: None,
                                example: Some(ov.clone()),
                            });
                    }
                    if cat.form.part_field.iter().any(|f| f.id == *shown) {
                        for part in &mut parts {
                            if let Some(f) = part.fields.iter_mut().find(|f| f.id == *shown) {
                                f.example = Some(ov.clone());
                            }
                        }
                    }
                }
            }
            examples.push(ShowExample {
                level: label.clone(),
                id: ex.id.clone(),
                shows: ex.meta.shows.clone(),
                like: ex.meta.like,
                note: ex.meta.note.clone(),
                files: ex.files.clone(),
            });
        }
    }

    // Present fields and part fields in the form's declared order.
    let mut fields = Vec::new();
    for def in &cat.form.field {
        if let Some(rf) = field_map.remove(&def.id) {
            fields.push(rf);
        }
    }
    for part in &mut parts {
        let mut ordered = Vec::with_capacity(part.fields.len());
        for def in &cat.form.part_field {
            if let Some(pos) = part.fields.iter().position(|f| f.id == def.id) {
                ordered.push(part.fields.swap_remove(pos));
            }
        }
        part.fields = ordered;
    }

    let report = ShowReport {
        contract: CONTRACT,
        category: cat.form.category.clone(),
        commit: None,
        asked: asked.to_owned(),
        resolved: resolved.to_owned(),
        about,
        state,
        from: levels
            .iter()
            .flat_map(|(label, node)| {
                node.meta.from.iter().map(|f| MixedFrom {
                    level: label.clone(),
                    entry: f.entry.clone(),
                    takes: f.takes.clone(),
                })
            })
            .collect(),
        fallbacks,
        fields,
        parts,
        words,
        examples,
        files: files.into_values().collect(),
        references: BTreeMap::new(),
    };
    (
        report,
        LocalResolved {
            cleared: cleared_fields,
        },
    )
}

fn names_list(map: &BTreeMap<String, EntryNode>) -> String {
    if map.is_empty() {
        "none".to_owned()
    } else {
        map.keys().cloned().collect::<Vec<_>>().join(", ")
    }
}

fn build_field(def: &FieldDef, value: &Value, level: &str) -> ResolvedField {
    let value_about = match def.kind {
        FieldType::Choice => value
            .as_str()
            .and_then(|s| def.values.iter().find(|v| v.id == s))
            .map(|v| format!("{}: {}", v.id, v.about)),
        FieldType::Choices => value.as_array().and_then(|arr| {
            let notes: Vec<String> = arr
                .iter()
                .filter_map(|item| item.as_str())
                .filter_map(|s| def.values.iter().find(|v| v.id == s))
                .map(|v| format!("{}: {}", v.id, v.about))
                .collect();
            (!notes.is_empty()).then(|| notes.join("; "))
        }),
        _ => None,
    };
    ResolvedField {
        id: def.id.clone(),
        value: Some(value.clone()),
        unit: def.unit.clone(),
        category: def.category.clone(),
        level: level.to_owned(),
        about: def.about.clone(),
        value_about,
        example: None,
    }
}

/// Renders a resolved entry as short plain text for a person and an agent.
pub fn render_show(report: &ShowReport) -> String {
    let mut out = String::new();
    write_show_body(&mut out, "", report);
    out
}

fn write_show_body(out: &mut String, indent: &str, report: &ShowReport) {
    for fb in &report.fallbacks {
        let _ = writeln!(
            out,
            "{indent}note: missing sublevel {:?}; showing nearest level above {:?}",
            fb.asked, fb.used
        );
    }
    let state = match report.state {
        EntryState::Draft => "draft",
        EntryState::Agreed => "agreed",
    };
    let _ = writeln!(out, "{indent}category: {}", report.category);
    if let Some(commit) = &report.commit {
        let _ = writeln!(
            out,
            "{indent}entry: {} ({state}, commit {commit})",
            report.resolved
        );
    } else {
        let _ = writeln!(out, "{indent}entry: {} ({state})", report.resolved);
    }
    let _ = writeln!(out, "{indent}about: {}", report.about);
    if !report.from.is_empty() {
        let _ = writeln!(out, "{indent}mixed from:");
        for f in &report.from {
            let _ = writeln!(out, "{indent}  {}: {} (from {})", f.entry, f.takes, f.level);
        }
    }

    if !report.fields.is_empty() {
        let _ = writeln!(out, "{indent}fields:");
        let field_indent = format!("{indent}  ");
        for f in &report.fields {
            write_field_line(out, &field_indent, f);
        }
    }
    if !report.parts.is_empty() {
        let _ = writeln!(out, "{indent}parts:");
        let part_field_indent = format!("{indent}    ");
        for p in &report.parts {
            let _ = writeln!(out, "{indent}  {} (from {}) — {}", p.id, p.level, p.about);
            for f in &p.fields {
                write_field_line(out, &part_field_indent, f);
            }
        }
    }
    if !report.words.is_empty() {
        let _ = writeln!(out, "{indent}words:");
        for w in &report.words {
            let _ = writeln!(out, "{indent}  [{}] {}", w.level, w.path);
            for line in w.text.lines() {
                let _ = writeln!(out, "{indent}  {line}");
            }
        }
    }
    if !report.examples.is_empty() {
        let _ = writeln!(out, "{indent}examples:");
        for ex in &report.examples {
            let kind = if ex.like { "like" } else { "not like" };
            let shows = if ex.shows.is_empty() {
                "whole".to_owned()
            } else {
                ex.shows.join(", ")
            };
            let _ = writeln!(
                out,
                "{indent}  {} (from {}, {kind}, shows: {shows})",
                ex.id, ex.level
            );
            let _ = writeln!(out, "{indent}    note: {}", ex.note.trim());
            for file in &ex.files {
                let _ = writeln!(out, "{indent}    {}", file.path);
            }
        }
    }
    if !report.files.is_empty() {
        let _ = writeln!(out, "{indent}files:");
        for file in &report.files {
            let _ = writeln!(out, "{indent}  {} (from {})", file.path, file.level);
        }
    }
    if !report.references.is_empty() {
        let _ = writeln!(out, "{indent}references:");
        let child_indent = format!("{indent}    ");
        for (key, target) in &report.references {
            let _ = writeln!(out, "{indent}  {key}:");
            write_show_body(out, &child_indent, target);
        }
    }
}

fn write_field_line(out: &mut String, indent: &str, f: &ResolvedField) {
    let val = f
        .value
        .as_ref()
        .map(format_value)
        .unwrap_or_else(|| "none".to_owned());
    let unit = f
        .unit
        .as_deref()
        .map(|u| format!(" {u}"))
        .unwrap_or_default();
    let ref_note = f
        .category
        .as_deref()
        .map(|c| format!("ref {c}, "))
        .unwrap_or_default();
    let from = match (&f.value, &f.example) {
        (Some(_), Some(ex)) => format!(
            "{val}{unit} ({ref_note}from {}; overridden by example {} from {})",
            f.level, ex.id, ex.level
        ),
        (Some(_), None) => format!("{val}{unit} ({ref_note}from {})", f.level),
        (None, Some(ex)) => format!("by example {} ({ref_note}from {})", ex.id, ex.level),
        (None, None) => format!("unset ({ref_note}from {})", f.level),
    };
    let meaning = match &f.value_about {
        Some(va) => format!("{} [{va}]", f.about),
        None => f.about.clone(),
    };
    let _ = writeln!(out, "{indent}{} = {from} — {meaning}", f.id);
}

pub(crate) fn format_value(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Array(items) => {
            let joined = items
                .iter()
                .map(format_value)
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{joined}]")
        }
        other => other.to_string(),
    }
}

/// Lists the entry tree for one category or every category in `pieces`.
pub fn list(pieces: &Path, category: Option<&str>) -> Result<String> {
    let mut out = String::new();
    match category {
        Some(name) => {
            let dir = find_category_dir(pieces, name)?;
            let cat = look_folder(&dir)?;
            write_category_tree(&mut out, &cat);
        }
        None => {
            for dir in category_dirs(pieces)?.into_values() {
                let cat = look_folder(&dir)?;
                write_category_tree(&mut out, &cat);
            }
        }
    }
    Ok(out)
}

fn write_category_tree(out: &mut String, cat: &Category) {
    let _ = writeln!(out, "{} — {}", cat.form.category, one_line(&cat.form.about));
    write_entry_tree(out, &cat.entries, "", 1);
    write_entry_tree(out, &cat.shared, "+ ", 1);
}

fn write_entry_tree(
    out: &mut String,
    nodes: &BTreeMap<String, EntryNode>,
    prefix: &str,
    depth: usize,
) {
    let indent = "  ".repeat(depth);
    for node in nodes.values() {
        let _ = writeln!(
            out,
            "{indent}{prefix}{} — {}",
            node.path,
            one_line(&node.meta.about)
        );
        write_entry_tree(out, &node.children, prefix, depth + 1);
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Entry,
    Shared,
    Style,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeKind {
    Sublevel,
    Includes,
    Uses,
    From,
}

/// One directed edge in `cds list --json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListEdge {
    pub to: String,
    #[serde(rename = "as")]
    pub kind: EdgeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
}

/// One node in `cds list --json` ("The list for programs" in `docs/LAYOUT.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListNode {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: NodeKind,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub digest: String,
    pub edges: Vec<ListEdge>,
    pub was: Vec<String>,
}

/// Summary of a trial in `cdse/trials/` (`cds list --trials`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrialSummary {
    pub id: String,
    pub category: String,
    pub name: String,
    pub lines: [String; 2],
}

fn read_category_for_list(dir: &Path) -> Result<(Category, Option<String>)> {
    if dir.join(".git").exists() {
        let checkout = Checkout::open(dir)?;
        let cat = read_commit(&checkout)?;
        Ok((cat, Some(checkout.commit)))
    } else {
        Ok((look_folder(dir)?, None))
    }
}

/// Lists entries, shared entries and styles as a graph of nodes (`cds list --json`).
pub fn list_nodes(pieces: &Path, category: Option<&str>) -> Result<Vec<ListNode>> {
    let mut nodes = Vec::new();
    let mut loaded_cats: BTreeMap<String, (Category, Option<String>)> = BTreeMap::new();
    match category {
        Some(name) => {
            let dir = find_category_dir(pieces, name)?;
            let loaded = read_category_for_list(&dir)?;
            loaded_cats.insert(loaded.0.form.category.clone(), loaded);
            let mut load = |cat_name: &str| -> Result<(Category, Option<String>)> {
                if let Some(found) = loaded_cats.get(cat_name) {
                    return Ok(found.clone());
                }
                let ref_dir = find_category_dir(pieces, cat_name)?;
                let loaded = read_category_for_list(&ref_dir)?;
                loaded_cats.insert(cat_name.to_owned(), loaded.clone());
                Ok(loaded)
            };
            let (cat, commit) = load(name)?;
            collect_category_nodes(&cat, commit.as_deref(), &mut load, &mut nodes)?;
        }
        None => {
            for dir in scan_category_dirs(pieces, true)?.into_values() {
                let loaded = read_category_for_list(&dir)?;
                loaded_cats.insert(loaded.0.form.category.clone(), loaded);
            }
            let cat_order: Vec<(Category, Option<String>)> =
                loaded_cats.values().cloned().collect();
            let mut load = |cat_name: &str| -> Result<(Category, Option<String>)> {
                loaded_cats.get(cat_name).cloned().ok_or_else(|| {
                    Refusal::not_found(format!("no category {cat_name:?} in {}", pieces.display()))
                })
            };
            for (cat, commit) in &cat_order {
                collect_category_nodes(cat, commit.as_deref(), &mut load, &mut nodes)?;
            }
            let cds_dir = crate::piece_dir(pieces, "cds");
            let styles_dir = cds_dir.join("styles");
            let (catalogue, cds_commit) = if cds_dir.join(".git").exists() {
                let checkout = Checkout::open(&cds_dir)?;
                let cat = Catalogue::read_commit(&checkout)?;
                (Some(cat), Some(checkout.commit))
            } else if styles_dir.is_dir() {
                (Some(Catalogue::read(&styles_dir)?), None)
            } else {
                (None, None)
            };
            if let Some(catalogue) = catalogue {
                for style in catalogue.styles() {
                    let (_, resolved_entries) = styles::resolve_entries(&style.id, |name| {
                        catalogue.get(name).cloned().ok_or_else(|| {
                            Refusal::not_found(format!("style {:?}: unknown style", name))
                        })
                    })?;
                    let mut entry_digests = BTreeMap::new();
                    for (cat_name, expr_str) in &resolved_entries {
                        if let Ok((cat, _)) = load(cat_name) {
                            let (resolved, _) =
                                resolve_graph(&cat, expr_str, None, &mut load, &mut Vec::new())?;
                            entry_digests.insert(cat_name.clone(), show_digest(&resolved));
                        } else {
                            entry_digests.insert(cat_name.clone(), expr_str.clone());
                        }
                    }
                    let payload = serde_json::json!({
                        "id": style.id,
                        "intent": style.intent,
                        "kinds": style.kinds,
                        "state": style.state,
                        "entries": entry_digests,
                    });
                    let digest = shape::digest(&serde_json::to_vec(&payload).unwrap_or_default());
                    let mut edges = Vec::new();
                    for inc in &style.include {
                        edges.push(ListEdge {
                            to: format!("style/{inc}"),
                            kind: EdgeKind::Includes,
                            takes: None,
                        });
                    }
                    for (cat_name, expr_str) in &style.entries {
                        push_uses(&mut edges, cat_name, expr_str)?;
                    }
                    let state = match style.state {
                        styles::State::Draft => "draft",
                        styles::State::Agreed => "agreed",
                    };
                    nodes.push(ListNode {
                        id: format!("style/{}", style.id),
                        kind: NodeKind::Style,
                        state: state.to_owned(),
                        commit: cds_commit.clone(),
                        digest,
                        edges,
                        was: Vec::new(),
                    });
                }
            }
        }
    }
    Ok(nodes)
}

/// Adds a `uses` edge to the entry and to each shared entry of `<path> + <shared>`, each once:
/// several parts of a keynote may refer to the same deck.
fn push_uses(edges: &mut Vec<ListEdge>, category: &str, expr: &str) -> Result<()> {
    let expr = parse_expr(expr)?;
    let targets = std::iter::once(format!("{category}/{}", expr.path.join("/"))).chain(
        expr.shared
            .iter()
            .map(|s| format!("{category}/shared/{}", s.join("/"))),
    );
    for to in targets {
        if !edges.iter().any(|e| e.kind == EdgeKind::Uses && e.to == to) {
            edges.push(ListEdge {
                to,
                kind: EdgeKind::Uses,
                takes: None,
            });
        }
    }
    Ok(())
}

fn collect_category_nodes<F>(
    cat: &Category,
    commit: Option<&str>,
    loader: &mut F,
    out: &mut Vec<ListNode>,
) -> Result<()>
where
    F: FnMut(&str) -> Result<(Category, Option<String>)>,
{
    collect_nodes_in_map(
        cat,
        &cat.entries,
        NodeKind::Entry,
        "",
        None,
        commit,
        loader,
        out,
    )?;
    collect_nodes_in_map(
        cat,
        &cat.shared,
        NodeKind::Shared,
        "shared/",
        None,
        commit,
        loader,
        out,
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn collect_nodes_in_map<F>(
    cat: &Category,
    nodes: &BTreeMap<String, EntryNode>,
    kind: NodeKind,
    id_prefix: &str,
    parent_id: Option<&str>,
    commit: Option<&str>,
    loader: &mut F,
    out: &mut Vec<ListNode>,
) -> Result<()>
where
    F: FnMut(&str) -> Result<(Category, Option<String>)>,
{
    let category = &cat.form.category;
    for node in nodes.values() {
        let id = format!("{category}/{id_prefix}{}", node.path);
        let resolved = match kind {
            NodeKind::Entry => resolve_graph(cat, &node.path, None, loader, &mut Vec::new())?.0,
            NodeKind::Shared => resolve_shared(cat, &node.path)?,
            NodeKind::Style => unreachable!(),
        };
        let digest = show_digest(&resolved);
        let mut edges = Vec::new();
        if let Some(parent) = parent_id {
            edges.push(ListEdge {
                to: parent.to_owned(),
                kind: EdgeKind::Sublevel,
                takes: None,
            });
        }
        let cat_prefix = format!("{category}/");
        for f in &node.meta.from {
            let target = if f.entry.starts_with(&cat_prefix) {
                f.entry.clone()
            } else {
                format!("{cat_prefix}{}", f.entry)
            };
            edges.push(ListEdge {
                to: target,
                kind: EdgeKind::From,
                takes: Some(f.takes.clone()),
            });
        }
        // What this level itself refers to in other categories. An inherited reference stays an
        // edge of the level that made it: the sublevel edge leads there.
        for def in &cat.form.field {
            if let (FieldType::Ref, Some(target), Some(Value::String(expr))) =
                (def.kind, &def.category, node.meta.fields.get(&def.id))
            {
                push_uses(&mut edges, target, expr)?;
            }
        }
        for part in &node.meta.part {
            for def in &cat.form.part_field {
                if let (FieldType::Ref, Some(target), Some(Value::String(expr))) =
                    (def.kind, &def.category, part.fields.get(&def.id))
                {
                    push_uses(&mut edges, target, expr)?;
                }
            }
        }
        let state = match resolved.state {
            EntryState::Draft => "draft",
            EntryState::Agreed => "agreed",
        };
        out.push(ListNode {
            id: id.clone(),
            kind,
            state: state.to_owned(),
            commit: commit.map(str::to_owned),
            digest,
            edges,
            was: Vec::new(),
        });
        collect_nodes_in_map(
            cat,
            &node.children,
            kind,
            id_prefix,
            Some(&id),
            commit,
            loader,
            out,
        )?;
    }
    Ok(())
}

/// Reads trials under `<pieces>/cdse/trials/` with the first two lines of each `learned.md`.
pub fn list_trials(pieces: &Path, category: Option<&str>) -> Result<Vec<TrialSummary>> {
    let trials_dir = crate::piece_dir(pieces, "cdse").join("trials");
    if !trials_dir.is_dir() {
        return Err(Refusal::not_found(format!(
            "{}: no cdse/trials folder",
            pieces.display()
        )));
    }
    let categories: Vec<String> = match category {
        Some(cat) => {
            if !is_plain_name(cat) {
                return Err(Refusal::invalid(format!("{cat:?} is not a category")));
            }
            if !trials_dir.join(cat).is_dir() {
                let _ = find_category_dir(pieces, cat)?;
                return Ok(Vec::new());
            }
            vec![cat.to_owned()]
        }
        None => sorted_subdirs(&trials_dir)?,
    };

    let mut out = Vec::new();
    for cat in categories {
        let cat_dir = trials_dir.join(&cat);
        if !cat_dir.is_dir() {
            continue;
        }
        for name in sorted_subdirs(&cat_dir)? {
            let learned_path = cat_dir.join(&name).join("learned.md");
            if learned_path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink())
            {
                return Err(Refusal::invalid(format!(
                    "trials/{cat}/{name}/learned.md: a symbolic link"
                )));
            }
            let text = std::fs::read_to_string(&learned_path).map_err(|e| {
                let msg = format!("trials/{cat}/{name}/learned.md: {e}");
                if e.kind() == std::io::ErrorKind::NotFound {
                    Refusal::invalid(msg)
                } else {
                    Refusal::unavailable(msg)
                }
            })?;
            let mut lines = text.lines();
            let l1 = lines.next().unwrap_or("").trim().to_owned();
            let l2 = lines.next().unwrap_or("").trim().to_owned();
            if l1.is_empty() || l2.is_empty() {
                return Err(Refusal::invalid(format!(
                    "trials/{cat}/{name}/learned.md: first two lines must both be non-empty"
                )));
            }
            out.push(TrialSummary {
                id: format!("{cat}/{name}"),
                category: cat.clone(),
                name,
                lines: [l1, l2],
            });
        }
    }
    Ok(out)
}

/// Renders trial summaries as short plain text (`cds list --trials`).
pub fn render_trials(trials: &[TrialSummary]) -> String {
    let mut out = String::new();
    for t in trials {
        let _ = writeln!(out, "{}", t.id);
        let _ = writeln!(out, "  {}", t.lines[0]);
        let _ = writeln!(out, "  {}", t.lines[1]);
    }
    out
}

fn sorted_subdirs(dir: &Path) -> Result<Vec<String>> {
    let failed = |e: std::io::Error| Refusal::unavailable(format!("{}: {e}", dir.display()));
    let mut names = BTreeSet::new();
    for item in std::fs::read_dir(dir).map_err(failed)? {
        let item = item.map_err(failed)?;
        let Ok(ft) = item.file_type() else {
            continue;
        };
        if ft.is_dir()
            && let Some(name) = item.file_name().to_str()
        {
            names.insert(name.to_owned());
        }
    }
    Ok(names.into_iter().collect())
}

/// Reads and validates a category repository from a folder on disk.
pub fn read_folder(dir: &Path) -> Result<Category> {
    let mut parts = PARTS.to_vec();
    parts.push(SHELF);
    let scan = tree::from_folder_parts(dir, &parts)?;
    let (cat, faults) = parse(&scan);
    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )));
    }
    cat.ok_or_else(|| Refusal::invalid(format!("{}: unreadable category", dir.display())))
}

/// Reads a category repository on disk for a lookup: without the shelf, and passing over what a
/// later version added, as [`read_commit`] does. [`read_folder`] is the strict one, for checks.
fn look_folder(dir: &Path) -> Result<Category> {
    let (cat, faults) = parse(&tree::from_folder_parts(dir, &PARTS)?);
    if !faults.is_empty() {
        refuse_known(&dir.display().to_string(), faults)?;
    }
    cat.ok_or_else(|| Refusal::invalid(format!("{}: unreadable category", dir.display())))
}

/// Reads and validates a category repository from a git checkout's `HEAD`.
pub(crate) fn read_commit(checkout: &Checkout) -> Result<Category> {
    let scan = tree::from_commit_parts(checkout, &PARTS, |_| true)?;
    let (cat, faults) = parse(&scan);
    if !faults.is_empty() {
        refuse_known(&checkout.repository()?, faults)?;
    }
    cat.ok_or_else(|| Refusal::invalid("unreadable category"))
}

/// Resolves requested category entries from git `HEAD` checkouts in `pieces`.
pub(crate) fn category_checkouts(pieces: &Path) -> Result<BTreeMap<String, (String, Checkout)>> {
    let failed = |e: std::io::Error| {
        let text = format!("{}: {e}", pieces.display());
        if e.kind() == std::io::ErrorKind::NotFound {
            Refusal::not_found(text)
        } else {
            Refusal::unavailable(text)
        }
    };
    if !pieces.exists() {
        return Err(Refusal::not_found(format!(
            "{}: no such folder",
            pieces.display()
        )));
    }
    if !pieces.is_dir() {
        return Err(Refusal::invalid(format!(
            "{}: not a folder",
            pieces.display()
        )));
    }
    let mut found = BTreeMap::new();
    for item in std::fs::read_dir(pieces).map_err(failed)? {
        let item = item.map_err(failed)?;
        let Ok(ft) = item.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let dir = item.path();
        if !dir.join(".git").exists() {
            continue;
        }
        let Ok(checkout) = Checkout::open(&dir) else {
            continue;
        };
        if !matches!(has_form_in_commit(&checkout), Ok(true)) {
            continue;
        }
        let Ok(src) = checkout.text("form.toml") else {
            continue;
        };
        let Ok(table) = src.parse::<toml::Table>() else {
            continue;
        };
        let Some(cat) = table.get("category").and_then(toml::Value::as_str) else {
            continue;
        };
        let piece = item.file_name().to_string_lossy().into_owned();
        if is_plain_name(cat) && found.insert(cat.to_owned(), (piece, checkout)).is_some() {
            return Err(Refusal::conflict(format!(
                "{}: category {cat} appears in two folders",
                pieces.display()
            )));
        }
    }
    Ok(found)
}

pub(crate) fn parse(scan: &Scan) -> (Option<Category>, Vec<String>) {
    let mut faults = Vec::new();
    let tree = &scan.tree;
    for name in ["README.md", "guide.md"] {
        match tree.get(name) {
            Some(Node::File(bytes)) => {
                shape::utf8(name, bytes, &mut faults);
            }
            Some(Node::Symlink) => faults.push(format!("{name}: a symbolic link")),
            Some(Node::Other) => faults.push(format!("{name}: not a plain file")),
            None => faults.push(format!("{name}: missing")),
        }
    }
    for (path, node) in tree {
        match node {
            Node::File(_) => {}
            Node::Symlink => faults.push(format!("{path}: a symbolic link")),
            Node::Other => faults.push(format!("{path}: not a plain file")),
        }
    }

    let form = match tree.get("form.toml") {
        Some(Node::File(bytes)) => shape::utf8("form.toml", bytes, &mut faults)
            .and_then(|src| parse_form(src, &mut faults)),
        Some(Node::Symlink | Node::Other) => None,
        None => {
            faults.push("form.toml: missing".to_owned());
            None
        }
    };

    let entries = parse_top_entries(scan, "entries", form.as_ref(), &mut faults);
    let shared = parse_top_entries(scan, "shared", form.as_ref(), &mut faults);
    if let Some(form) = &form {
        files::check_names(entries.values().chain(shared.values()), form, &mut faults);
    }
    // Read only from a folder, to check it; a lookup reads the shelf when a field needs it.
    files::parse_shelf(scan, &mut faults);

    let usual = match tree.get(USUAL) {
        Some(Node::File(bytes)) => shape::utf8(USUAL, bytes, &mut faults)
            .and_then(|src| parse_usual(src, form.as_ref(), &mut faults)),
        _ => None,
    }
    .unwrap_or_default();

    // What a later version added does not stop a lookup (`refuse_known`).
    let category = if faults.iter().all(|fault| is_unknown(fault)) {
        form.map(|form| Category {
            form,
            usual,
            entries,
            shared,
            above: Vec::new(),
        })
    } else {
        None
    };
    (category, faults)
}

fn parse_top_entries(
    scan: &Scan,
    top: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> BTreeMap<String, EntryNode> {
    let mut out = BTreeMap::new();
    if !scan.dirs.contains(top) {
        if !matches!(
            scan.tree.get(top),
            Some(Node::Symlink | Node::Other | Node::File(_))
        ) {
            faults.push(format!("{top}/: missing"));
        } else if matches!(scan.tree.get(top), Some(Node::File(_))) {
            faults.push(format!("{top}: not a folder"));
        }
        return out;
    }

    let prefix = format!("{top}/");
    // Direct files under `entries/` or `shared/` (only README.md and git files allowed).
    for (path, node) in scan.tree.range(prefix.clone()..) {
        let Some(rest) = path.strip_prefix(&prefix) else {
            break;
        };
        if !rest.contains('/')
            && matches!(node, Node::File(_))
            && rest != "README.md"
            && !IGNORED.contains(&rest)
        {
            faults.push(format!("{path}: a loose file; entries are folders"));
        }
    }

    // Direct child directories under `entries/` or `shared/`.
    let children = direct_child_dirs(scan, &prefix);
    for child in children {
        if let Some(node) = parse_entry(scan, &prefix, &child, "", form, faults) {
            out.insert(child, node);
        }
    }
    out
}

pub(crate) fn direct_child_dirs(scan: &Scan, prefix: &str) -> Vec<String> {
    let mut names = BTreeSet::new();
    for dir in scan.dirs.range(prefix.to_owned()..) {
        let Some(rest) = dir.strip_prefix(prefix) else {
            break;
        };
        if let Some((first, _)) = rest.split_once('/') {
            names.insert(first.to_owned());
        } else if !rest.is_empty() {
            names.insert(rest.to_owned());
        }
    }
    names.into_iter().collect()
}

fn parse_entry(
    scan: &Scan,
    folder_prefix: &str,
    name: &str,
    logical_above: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> Option<EntryNode> {
    parse_entry_subtree(scan, folder_prefix, name, logical_above, form, true, faults)
}

pub(crate) fn parse_entry_subtree(
    scan: &Scan,
    folder_prefix: &str,
    name: &str,
    logical_above: &str,
    form: Option<&Form>,
    check_name: bool,
    faults: &mut Vec<String>,
) -> Option<EntryNode> {
    let dir_path = format!("{folder_prefix}{name}");
    let logical_path = if logical_above.is_empty() {
        name.to_owned()
    } else {
        format!("{logical_above}/{name}")
    };
    if check_name && !is_plain_name(name) {
        faults.push(format!("{dir_path}: name is not lowercase/digits/hyphens"));
    }

    let entry_file = format!("{dir_path}/entry.toml");
    let meta = match scan.tree.get(&entry_file) {
        Some(Node::File(bytes)) => shape::utf8(&entry_file, bytes, faults)
            .and_then(|src| parse_entry_toml(&entry_file, src, form, faults)),
        Some(Node::Symlink | Node::Other) => None,
        None => {
            if scan.dirs.contains(&entry_file) {
                faults.push(format!("{entry_file}: not a file"));
            } else {
                faults.push(format!("{entry_file}: missing"));
            }
            None
        }
    };

    let words_file = format!("{dir_path}/words.md");
    let (words_path, words) = match scan.tree.get(&words_file) {
        Some(Node::File(bytes)) => match shape::utf8(&words_file, bytes, faults) {
            Some(text) => (Some(words_file), Some(text.to_owned())),
            None => (None, None),
        },
        Some(Node::Symlink | Node::Other) => (None, None),
        None => {
            if scan.dirs.contains(&words_file) {
                faults.push(format!("{words_file}: not a file"));
            }
            (None, None)
        }
    };

    let dir_prefix = format!("{dir_path}/");
    let child_dirs = direct_child_dirs(scan, &dir_prefix);
    let mut held = Vec::new();
    let mut examples = Vec::new();
    let mut children = BTreeMap::new();
    for child in child_dirs {
        let entry_file = format!("{dir_prefix}{child}/entry.toml");
        if child == "examples" {
            examples = parse_examples(scan, &format!("{dir_prefix}examples/"), form, faults);
        } else if child == FILES {
            held = files::parse_files(scan, &dir_prefix, form, faults);
        } else if !scan.tree.contains_key(&entry_file) && !scan.dirs.contains(&entry_file) {
            // No sublevel: perhaps a folder that a later version gives a meaning, so a lookup
            // passes over all of it.
            faults.push(format!(
                "{entry_file}: missing; a sublevel has one, else this is a folder{NOT_KNOWN}"
            ));
        } else if let Some(sub) =
            parse_entry(scan, &dir_prefix, &child, &logical_path, form, faults)
        {
            children.insert(child, sub);
        }
    }

    meta.map(|meta| EntryNode {
        name: name.to_owned(),
        path: logical_path,
        meta,
        words_path,
        words,
        examples,
        files: held,
        children,
    })
}

/// Reads what a client's or campaign's folder decides in one category (`entries/<category>/`):
/// one level, an `entry.toml` and perhaps `words.md`, checked by the category's own form.
pub(crate) fn parse_above(scan: &Scan, form: &Form) -> (Option<EntryNode>, Vec<String>) {
    let mut faults = Vec::new();
    let node = parse_entry(
        scan,
        "entries/",
        &form.category,
        "",
        Some(form),
        &mut faults,
    );
    if let Some(node) = &node {
        files::check_names([node], form, &mut faults);
        if !node.examples.is_empty() {
            faults.push(format!(
                "entries/{}/examples: examples of a client or a campaign go into exemplars/",
                form.category
            ));
        }
        if !node.children.is_empty() {
            faults.push(format!(
                "entries/{}: one level only; it lies over every sublevel of ours",
                form.category
            ));
        }
    }
    (node, faults)
}

fn parse_examples(
    scan: &Scan,
    root: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> Vec<Example> {
    let mut out = Vec::new();
    // Loose files directly under `examples/`.
    for (path, node) in scan.tree.range(root.to_owned()..) {
        let Some(rest) = path.strip_prefix(root) else {
            break;
        };
        if !rest.contains('/') && matches!(node, Node::File(_)) && !IGNORED.contains(&rest) {
            faults.push(format!(
                "{path}: a loose file; an example is a folder with example.toml"
            ));
        }
    }

    for id in direct_child_dirs(scan, root) {
        let ex_dir = format!("{root}{id}");
        if !is_plain_name(&id) {
            faults.push(format!("{ex_dir}: name is not lowercase/digits/hyphens"));
        }
        let ex_toml_path = format!("{ex_dir}/example.toml");
        let meta = match scan.tree.get(&ex_toml_path) {
            Some(Node::File(bytes)) => shape::utf8(&ex_toml_path, bytes, faults)
                .and_then(|src| parse_example_toml(&ex_toml_path, src, form, faults)),
            Some(Node::Symlink | Node::Other) => None,
            None => {
                faults.push(format!("{ex_toml_path}: missing"));
                None
            }
        };

        let ex_prefix = format!("{ex_dir}/");
        let mut files = Vec::new();
        for (path, node) in scan.tree.range(ex_prefix.clone()..) {
            let Some(rest) = path.strip_prefix(&ex_prefix) else {
                break;
            };
            let file_name = rest.rsplit('/').next().unwrap_or_default();
            if rest == "example.toml" || IGNORED.contains(&file_name) {
                continue;
            }
            if let Node::File(bytes) = node {
                files.push(File {
                    path: path.clone(),
                    descriptor: shape::describe(path, bytes),
                });
            }
        }
        if files.is_empty() {
            faults.push(format!("{ex_dir}: no file besides example.toml"));
        }
        if let Some(meta) = meta {
            out.push(Example { id, meta, files });
        }
    }
    out
}

/// Ends a fault that says a later version added something here.
pub(crate) const NOT_KNOWN: &str = " that this version does not know";

/// Whether a fault only says that something is new to this version. `cds check` refuses it like
/// any other; a lookup passes over it, because the pieces reach a machine before the next
/// program does.
pub(crate) fn is_unknown(fault: &str) -> bool {
    fault.contains(": unknown key ") || fault.ends_with(NOT_KNOWN)
}

static PASSED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// What lookups passed over since this was last asked, so that the program can say it once.
pub fn passed_over() -> Vec<String> {
    let mut passed = PASSED.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut *passed).into_iter().collect()
}

/// For a lookup: refuses the faults of `source` that are faults to every version, and notes the
/// rest.
pub(crate) fn refuse_known(source: &str, faults: Vec<String>) -> Result<()> {
    let (unknown, faults): (Vec<String>, Vec<String>) =
        faults.into_iter().partition(|fault| is_unknown(fault));
    if !faults.is_empty() {
        return Err(Refusal::invalid(format!("{source}: {}", faults.join("; "))));
    }
    let mut passed = PASSED.lock().unwrap_or_else(PoisonError::into_inner);
    passed.extend(unknown.iter().map(|fault| format!("{source}: {fault}")));
    Ok(())
}

pub(crate) fn check_allowed(
    where_str: &str,
    table: &toml::Table,
    allowed: &[&str],
    faults: &mut Vec<String>,
) {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) {
            faults.push(format!("{where_str}: unknown key {key}"));
        }
    }
}

pub(crate) fn need_contract(where_str: &str, table: &toml::Table, faults: &mut Vec<String>) -> u32 {
    match table.get("contract").and_then(toml::Value::as_integer) {
        Some(c) if c == i64::from(CONTRACT) => CONTRACT,
        _ => {
            faults.push(format!("{where_str}: contract: must be {CONTRACT}"));
            CONTRACT
        }
    }
}

pub(crate) fn need_str(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> String {
    match table.get(key) {
        Some(toml::Value::String(s)) if !s.trim().is_empty() => s.clone(),
        Some(toml::Value::String(_)) => {
            faults.push(format!("{where_str}: {key}: empty"));
            String::new()
        }
        Some(_) => {
            faults.push(format!("{where_str}: {key}: must be a string"));
            String::new()
        }
        None => {
            faults.push(format!("{where_str}: {key}: missing"));
            String::new()
        }
    }
}

pub(crate) fn opt_str(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Option<String> {
    match table.get(key) {
        None => None,
        Some(toml::Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        Some(toml::Value::String(_)) => {
            faults.push(format!("{where_str}: {key}: empty"));
            None
        }
        Some(_) => {
            faults.push(format!("{where_str}: {key}: must be a string"));
            None
        }
    }
}

pub(crate) fn need_plain_name(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> String {
    let s = need_str(where_str, table, key, faults);
    if !s.is_empty() && !is_plain_name(&s) {
        faults.push(format!(
            "{where_str}: {key}: {s:?} is not lowercase/digits/hyphens"
        ));
    }
    s
}

pub(crate) fn opt_bool(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    default: bool,
    faults: &mut Vec<String>,
) -> bool {
    match table.get(key) {
        None => default,
        Some(toml::Value::Boolean(b)) => *b,
        Some(_) => {
            faults.push(format!("{where_str}: {key}: must be a boolean"));
            default
        }
    }
}

fn opt_num(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Option<f64> {
    match table.get(key) {
        None => None,
        Some(toml::Value::Integer(i)) => Some(*i as f64),
        Some(toml::Value::Float(f)) if f.is_finite() => Some(*f),
        Some(_) => {
            faults.push(format!("{where_str}: {key}: must be a finite number"));
            None
        }
    }
}

pub(crate) fn opt_str_list(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Vec<String> {
    let Some(val) = table.get(key) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        faults.push(format!("{where_str}: {key}: must be an array"));
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(s) = item.as_str() {
            out.push(s.to_owned());
        } else {
            faults.push(format!("{where_str}: {key}: items must be strings"));
        }
    }
    out
}

pub(crate) fn opt_table_list<'a>(
    where_str: &str,
    table: &'a toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Vec<&'a toml::Table> {
    let Some(val) = table.get(key) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        faults.push(format!("{where_str}: {key}: must be an array of tables"));
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        if let Some(t) = item.as_table() {
            out.push(t);
        } else {
            faults.push(format!("{where_str}: {key}: each item must be a table"));
        }
    }
    out
}

fn opt_json_map(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Map<String, Value> {
    let Some(val) = table.get(key) else {
        return Map::new();
    };
    let Some(tbl) = val.as_table() else {
        faults.push(format!("{where_str}: {key}: must be a table"));
        return Map::new();
    };
    let mut map = Map::new();
    for (k, v) in tbl {
        match shape::json(v) {
            Some(jv) => {
                map.insert(k.clone(), jv);
            }
            None => faults.push(format!(
                "{where_str}: {key}.{k}: a number that JSON cannot hold"
            )),
        }
    }
    map
}

fn parse_form(source: &str, faults: &mut Vec<String>) -> Option<Form> {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("form.toml: not valid TOML: {why}"));
            return None;
        }
    };
    check_allowed(
        "form.toml",
        &table,
        &[
            "contract",
            "category",
            "shape",
            "about",
            "group",
            "field",
            "part_field",
            "source",
            "files",
        ],
        faults,
    );
    let contract = need_contract("form.toml", &table, faults);
    let category = need_plain_name("form.toml", &table, "category", faults);
    let shape = match table.get("shape").and_then(toml::Value::as_str) {
        Some("fields") => FormShape::Fields,
        Some("parts") => FormShape::Parts,
        _ => {
            faults.push("form.toml: shape: must be \"fields\" or \"parts\"".to_owned());
            FormShape::Fields
        }
    };
    let about = need_str("form.toml", &table, "about", faults);

    let mut groups = Vec::new();
    let mut group_ids = BTreeSet::new();
    for (idx, g) in opt_table_list("form.toml", &table, "group", faults)
        .into_iter()
        .enumerate()
    {
        let label = g
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("group[{idx}]"));
        let ctx = format!("form.toml: group {label}");
        check_allowed(&ctx, g, &["id", "about"], faults);
        let id = need_plain_name(&ctx, g, "id", faults);
        if !id.is_empty() && !group_ids.insert(id.clone()) {
            faults.push(format!("form.toml: group {id}: duplicate id"));
        }
        let about = need_str(&ctx, g, "about", faults);
        groups.push(Group { id, about });
    }

    let mut sources = Vec::new();
    let mut source_ids = BTreeSet::new();
    for (idx, s) in opt_table_list("form.toml", &table, "source", faults)
        .into_iter()
        .enumerate()
    {
        let label = s
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("source[{idx}]"));
        let ctx = format!("form.toml: source {label}");
        check_allowed(&ctx, s, &["id", "title", "url", "about"], faults);
        let id = need_plain_name(&ctx, s, "id", faults);
        if !id.is_empty() && !source_ids.insert(id.clone()) {
            faults.push(format!("form.toml: source {id}: duplicate id"));
        }
        let title = need_str(&ctx, s, "title", faults);
        let url = need_str(&ctx, s, "url", faults);
        let about = opt_str(&ctx, s, "about", faults);
        sources.push(Source {
            id,
            title,
            url,
            about,
        });
    }

    let field = parse_field_list(&table, "field", &group_ids, &source_ids, faults);
    let part_field = parse_field_list(&table, "part_field", &group_ids, &source_ids, faults);
    if !part_field.is_empty() && shape != FormShape::Parts {
        faults.push("form.toml: part_field: needs shape = \"parts\"".to_owned());
    }
    if groups.first().map(|g| g.id.as_str()) != Some("essence") {
        faults.push("form.toml: first group must be \"essence\"".to_owned());
    }
    for (req_id, req_type, type_name) in [
        ("character", FieldType::List, "list"),
        ("signature", FieldType::Text, "text"),
        ("never", FieldType::List, "list"),
    ] {
        match field.iter().find(|f| f.id == req_id) {
            None => faults.push(format!(
                "form.toml: the group essence has no field {req_id}"
            )),
            Some(f) if f.group != "essence" => faults.push(format!(
                "form.toml: the group essence has no field {req_id}"
            )),
            Some(f) if f.kind != req_type => faults.push(format!(
                "form.toml: field {req_id} must have type {type_name:?}"
            )),
            Some(_) => {}
        }
    }

    let files = table
        .get("files")
        .and_then(|value| files::parse_def(value, &field, faults));

    Some(Form {
        files,
        contract,
        category,
        shape,
        about,
        group: groups,
        field,
        part_field,
        source: sources,
    })
}

/// Reads `usual.toml`. Values of the category's own fields must fit its form; those of other
/// categories are held against their forms by [`check_with_pieces`], which has them at hand.
fn parse_usual(source: &str, form: Option<&Form>, faults: &mut Vec<String>) -> Option<Usual> {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{USUAL}: not valid TOML: {why}"));
            return None;
        }
    };
    let mut usual = Usual {
        contract: need_contract(USUAL, &table, faults),
        ..Usual::default()
    };
    for key in table.keys().filter(|key| *key != "contract") {
        if key != DARK {
            let values = opt_json_map(USUAL, &table, key, faults);
            usual.values.insert(key.clone(), values);
        } else if let Some(dark) = table[key].as_table() {
            for key in dark.keys() {
                let values = opt_json_map("usual.toml: dark", dark, key, faults);
                usual.dark.insert(key.clone(), values);
            }
        } else {
            faults.push(format!("{USUAL}: {DARK}: must hold tables"));
        }
    }
    if let Some(form) = form {
        check_usual(&usual, form, faults);
    }
    Some(usual)
}

/// Holds the usual values of the fields of `form`'s category against it.
fn check_usual(usual: &Usual, form: &Form, faults: &mut Vec<String>) {
    for (table, values) in [("", &usual.values), ("dark.", &usual.dark)] {
        let Some(values) = values.get(&form.category) else {
            continue;
        };
        let ctx = format!("{USUAL}: {table}{}", form.category);
        check_usual_values(&ctx, values, form, faults);
    }
}

/// Holds usual values of one category against its form.
pub(crate) fn check_usual_values(
    ctx: &str,
    values: &Map<String, Value>,
    form: &Form,
    faults: &mut Vec<String>,
) {
    check_field_values(ctx, values, &form.field, faults);
    // What makes an entry recognisable cannot be usual.
    for def in form.field.iter().filter(|def| def.group == "essence") {
        if values.contains_key(&def.id) {
            faults.push(format!("{ctx}: {}: only an entry has it", def.id));
        }
    }
}

fn parse_field_list(
    table: &toml::Table,
    key: &str,
    groups: &BTreeSet<String>,
    sources: &BTreeSet<String>,
    faults: &mut Vec<String>,
) -> Vec<FieldDef> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (idx, f) in opt_table_list("form.toml", table, key, faults)
        .into_iter()
        .enumerate()
    {
        let label = f
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{key}[{idx}]"));
        let ctx = format!("form.toml: {key} {label}");
        check_allowed(
            &ctx,
            f,
            &[
                "id", "group", "about", "type", "unit", "min", "max", "identity", "open", "check",
                "source", "values", "category", "shelf",
            ],
            faults,
        );
        let id = need_plain_name(&ctx, f, "id", faults);
        if !id.is_empty() && !seen.insert(id.clone()) {
            faults.push(format!("form.toml: {key} {id}: duplicate id"));
        }
        let group = need_str(&ctx, f, "group", faults);
        if !group.is_empty() && !groups.contains(&group) {
            faults.push(format!("{ctx}: group: unknown group {group:?}"));
        }
        let about = need_str(&ctx, f, "about", faults);
        let kind = match f.get("type").and_then(toml::Value::as_str) {
            Some("number") => FieldType::Number,
            Some("range") => FieldType::Range,
            Some("choice") => FieldType::Choice,
            Some("choices") => FieldType::Choices,
            Some("text") => FieldType::Text,
            Some("list") => FieldType::List,
            Some("colour") => FieldType::Colour,
            Some("ref") => FieldType::Ref,
            _ => {
                faults.push(format!(
                    "{ctx}: type: must be one of number, range, choice, choices, text, list, colour, ref"
                ));
                FieldType::Text
            }
        };
        let check = match f.get("check").and_then(toml::Value::as_str) {
            Some("code") => CheckWho::Code,
            Some("model") => CheckWho::Model,
            Some("person") => CheckWho::Person,
            _ => {
                faults.push(format!("{ctx}: check: must be code, model or person"));
                CheckWho::Person
            }
        };
        let unit = opt_str(&ctx, f, "unit", faults);
        let min = opt_num(&ctx, f, "min", faults);
        let max = opt_num(&ctx, f, "max", faults);
        if let (Some(lo), Some(hi)) = (min, max)
            && lo > hi
        {
            faults.push(format!("{ctx}: min: {lo} is greater than max {hi}"));
        }
        if (min.is_some() || max.is_some()) && !matches!(kind, FieldType::Number | FieldType::Range)
        {
            faults.push(format!("{ctx}: min/max: only for number or range"));
        }
        let identity = opt_bool(&ctx, f, "identity", false, faults);
        let open = opt_bool(&ctx, f, "open", false, faults);
        if open && !matches!(kind, FieldType::Choice | FieldType::Choices) {
            faults.push(format!("{ctx}: open: only for choice or choices"));
        }
        let src_refs = opt_str_list(&ctx, f, "source", faults);
        for s in &src_refs {
            if !sources.contains(s) {
                faults.push(format!("{ctx}: source: unknown source {s:?}"));
            }
        }
        let mut values = Vec::new();
        let mut val_ids = BTreeSet::new();
        for (vidx, v) in opt_table_list(&ctx, f, "values", faults)
            .into_iter()
            .enumerate()
        {
            let vlabel = v
                .get("id")
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("values[{vidx}]"));
            let vctx = format!("{ctx}: value {vlabel}");
            check_allowed(&vctx, v, &["id", "about"], faults);
            let vid = need_str(&vctx, v, "id", faults);
            if !vid.is_empty() && !val_ids.insert(vid.clone()) {
                faults.push(format!("{vctx}: duplicate id"));
            }
            let vabout = need_str(&vctx, v, "about", faults);
            values.push(ChoiceValue {
                id: vid,
                about: vabout,
            });
        }
        if matches!(kind, FieldType::Choice | FieldType::Choices) && values.is_empty() {
            faults.push(format!("{ctx}: values: a choice needs values"));
        } else if !matches!(kind, FieldType::Choice | FieldType::Choices) && !values.is_empty() {
            faults.push(format!("{ctx}: values: only for choice or choices"));
        }
        let category = opt_str(&ctx, f, "category", faults);
        if kind == FieldType::Ref {
            match &category {
                Some(c) if !is_plain_name(c) => {
                    faults.push(format!("{ctx}: category: {c:?} is not a plain name"));
                }
                None => faults.push(format!("{ctx}: category: ref needs category")),
                _ => {}
            }
        } else if category.is_some() {
            faults.push(format!("{ctx}: category: only for ref"));
        }
        let shelf = opt_str(&ctx, f, "shelf", faults);
        match shelf.as_deref() {
            Some(SHELF) if kind != FieldType::List => {
                faults.push(format!(
                    "{ctx}: shelf: only a field of type \"list\" has one"
                ));
            }
            Some(SHELF) | None => {}
            Some(other) => faults.push(format!("{ctx}: shelf: {other:?}{NOT_KNOWN}")),
        }
        out.push(FieldDef {
            id,
            group,
            about,
            kind,
            unit,
            min,
            max,
            identity,
            open,
            check,
            source: src_refs,
            values,
            category,
            shelf,
        });
    }
    out
}

/// Holds names of fields against the shape of a name, where no form says which there are.
fn check_field_names(where_str: &str, key: &str, names: &[String], faults: &mut Vec<String>) {
    for name in names.iter().filter(|name| !is_plain_name(name)) {
        faults.push(format!("{where_str}: {key}: {name:?} is not a field name"));
    }
}

fn parse_entry_toml(
    where_str: &str,
    source: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> Option<EntryToml> {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return None;
        }
    };
    check_allowed(
        where_str,
        &table,
        &[
            "contract", "about", "state", "clear", "from", "fields", "part",
        ],
        faults,
    );
    let contract = need_contract(where_str, &table, faults);
    let about = need_str(where_str, &table, "about", faults);
    let state = match table.get("state") {
        None => EntryState::Draft,
        Some(toml::Value::String(s)) if s == "draft" => EntryState::Draft,
        Some(toml::Value::String(s)) if s == "agreed" => EntryState::Agreed,
        Some(_) => {
            faults.push(format!(
                "{where_str}: state: must be \"draft\" or \"agreed\""
            ));
            EntryState::Draft
        }
    };
    let clear = opt_str_list(where_str, &table, "clear", faults);
    let mut from = Vec::new();
    for (idx, item) in opt_table_list(where_str, &table, "from", faults)
        .into_iter()
        .enumerate()
    {
        let fctx = format!("{where_str}: from[{idx}]");
        check_allowed(&fctx, item, &["entry", "takes"], faults);
        let entry = need_str(&fctx, item, "entry", faults);
        if !entry.is_empty() && entry.split('/').any(|s| !is_plain_name(s)) {
            faults.push(format!("{fctx}: entry: {entry:?} is not a plain path"));
        }
        let takes = need_str(&fctx, item, "takes", faults);
        from.push(FromRef { entry, takes });
    }
    let fields = opt_json_map(where_str, &table, "fields", faults);

    let mut parts = Vec::new();
    let mut seen_part_ids = BTreeSet::new();
    for (idx, p) in opt_table_list(where_str, &table, "part", faults)
        .into_iter()
        .enumerate()
    {
        let label = p
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("part[{idx}]"));
        let pctx = format!("{where_str}: part {label}");
        check_allowed(&pctx, p, &["id", "about", "fields"], faults);
        let id = need_plain_name(&pctx, p, "id", faults);
        if !id.is_empty() && !seen_part_ids.insert(id.clone()) {
            faults.push(format!("{pctx}: duplicate part id {id:?}"));
        }
        let pabout = need_str(&pctx, p, "about", faults);
        let pfields = opt_json_map(&pctx, p, "fields", faults);
        parts.push(EntryPart {
            id,
            about: pabout,
            fields: pfields,
        });
    }

    if let Some(form) = form {
        for name in &clear {
            if !form.field.iter().any(|f| f.id == *name) {
                faults.push(format!("{where_str}: clear: {name} is not in form.toml"));
            }
            if fields.contains_key(name) {
                faults.push(format!(
                    "{where_str}: {name}: both cleared and set in fields"
                ));
            }
        }
        check_field_values(where_str, &fields, &form.field, faults);
        if !parts.is_empty() && form.shape != FormShape::Parts {
            faults.push(format!("{where_str}: part: needs shape = \"parts\""));
        }
        for part in &parts {
            let pctx = format!("{where_str}: part {}", part.id);
            check_field_values(&pctx, &part.fields, &form.part_field, faults);
        }
    } else {
        check_field_names(where_str, "clear", &clear, faults);
    }

    Some(EntryToml {
        contract,
        about,
        state,
        clear,
        from,
        fields,
        part: parts,
    })
}

fn check_field_values(
    where_str: &str,
    given: &Map<String, Value>,
    known: &[FieldDef],
    faults: &mut Vec<String>,
) {
    for (name, value) in given {
        let Some(def) = known.iter().find(|f| f.id == *name) else {
            faults.push(format!("{where_str}: {name}: not in form.toml"));
            continue;
        };
        let ctx = format!("{where_str}: {name}");
        check_one_field_value(&ctx, value, def, faults);
    }
}

fn value_fits_def(value: &Value, def: &FieldDef) -> bool {
    let mut faults = Vec::new();
    check_one_field_value("", value, def, &mut faults);
    faults.is_empty()
}

fn check_one_field_value(ctx: &str, value: &Value, def: &FieldDef, faults: &mut Vec<String>) {
    match def.kind {
        FieldType::Number => match value.as_f64() {
            Some(n) if n.is_finite() => check_bounds(ctx, n, def, faults),
            _ => faults.push(format!("{ctx}: must be a number")),
        },
        FieldType::Range => match value.as_array() {
            Some(arr) if arr.len() == 2 => match (arr[0].as_f64(), arr[1].as_f64()) {
                (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() => {
                    if lo > hi {
                        faults.push(format!("{ctx}: range {lo} > {hi}"));
                    }
                    check_bounds(ctx, lo, def, faults);
                    check_bounds(ctx, hi, def, faults);
                }
                _ => faults.push(format!("{ctx}: range items must be numbers")),
            },
            _ => faults.push(format!("{ctx}: range must be a two-number array")),
        },
        FieldType::Choice => match value.as_str() {
            Some(s) if !s.trim().is_empty() => {
                if !def.open && !def.values.iter().any(|v| v.id == s) {
                    faults.push(format!("{ctx}: {s:?} is not a listed value"));
                }
            }
            _ => faults.push(format!("{ctx}: must be a non-empty string")),
        },
        FieldType::Choices => match value.as_array() {
            Some(arr) => {
                for item in arr {
                    match item.as_str() {
                        Some(s) if !s.trim().is_empty() => {
                            if !def.open && !def.values.iter().any(|v| v.id == s) {
                                faults.push(format!("{ctx}: {s:?} is not a listed value"));
                            }
                        }
                        _ => faults.push(format!("{ctx}: choices items must be strings")),
                    }
                }
            }
            None => faults.push(format!("{ctx}: must be an array of strings")),
        },
        FieldType::Text => {
            if !value.is_string() {
                faults.push(format!("{ctx}: must be a string"));
            }
        }
        FieldType::List => {
            if !value.is_array() {
                faults.push(format!("{ctx}: must be an array"));
            }
        }
        FieldType::Colour => match value.as_str() {
            Some(s) if !s.trim().is_empty() => {}
            _ => faults.push(format!("{ctx}: must be a non-empty string")),
        },
        FieldType::Ref => match value.as_str() {
            Some(s) => {
                if let Err(err) = parse_expr(s) {
                    faults.push(format!("{ctx}: {}", err.reason));
                }
            }
            None => faults.push(format!("{ctx}: must be an entry reference string")),
        },
    }
}

fn check_bounds(ctx: &str, n: f64, def: &FieldDef, faults: &mut Vec<String>) {
    if let Some(min) = def.min
        && n < min
    {
        faults.push(format!("{ctx}: {n} is below min {min}"));
    }
    if let Some(max) = def.max
        && n > max
    {
        faults.push(format!("{ctx}: {n} is above max {max}"));
    }
}

fn parse_example_toml(
    where_str: &str,
    source: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> Option<ExampleToml> {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return None;
        }
    };
    check_allowed(
        where_str,
        &table,
        &["contract", "shows", "like", "note"],
        faults,
    );
    let contract = need_contract(where_str, &table, faults);
    let shows = opt_str_list(where_str, &table, "shows", faults);
    let like = opt_bool(where_str, &table, "like", true, faults);
    let note = need_str(where_str, &table, "note", faults);
    if let Some(form) = form {
        for s in &shows {
            let known =
                form.field.iter().any(|f| f.id == *s) || form.part_field.iter().any(|f| f.id == *s);
            if !known {
                faults.push(format!("{where_str}: shows: {s} is not in form.toml"));
            }
        }
    } else {
        check_field_names(where_str, "shows", &shows, faults);
    }
    Some(ExampleToml {
        contract,
        shows,
        like,
        note,
    })
}

/// An entry query expression: `<path>` plus zero or more `+ <shared>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Expr {
    pub path: Vec<String>,
    pub shared: Vec<Vec<String>>,
}

pub(crate) fn parse_expr(expr: &str) -> Result<Expr> {
    let mut parts = expr.split('+').map(str::trim);
    let first = parts.next().unwrap_or_default();
    let path = parse_segments(first, expr)?;
    let mut shared = Vec::new();
    for part in parts {
        shared.push(parse_segments(part, expr)?);
    }
    Ok(Expr { path, shared })
}

/// What a person or a generator asks for by name: an entry, or a candidate of an experiment, so that
/// a first work can be made from it before anybody reviews it (`docs/LOOP.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub expr: Expr,
    pub trial: Option<Trial>,
}

/// Reads such a name. Descriptions themselves (entries, styles, reviews) go through `parse_expr`,
/// which knows no experiments: production never leans on one.
pub(crate) fn parse_wanted(text: &str) -> Result<Wanted> {
    let Some(rest) = text.trim_start().strip_prefix(TRIAL_PREFIX) else {
        return Ok(Wanted {
            expr: parse_expr(text)?,
            trial: None,
        });
    };
    let mut expr = parse_expr(rest)?;
    let trial = match expr.path.as_slice() {
        [name, letter, ..] if letter.len() == 1 && letter.as_bytes()[0].is_ascii_lowercase() => {
            Trial {
                name: name.clone(),
                letter: letter.clone(),
            }
        }
        _ => {
            return Err(Refusal::invalid(format!(
                "{text:?}: an experiment is asked for as {TRIAL_PREFIX}<name>/<letter of the candidate>"
            )));
        }
    };
    expr.path.splice(0..2, [trial.key()]);
    Ok(Wanted {
        expr,
        trial: Some(trial),
    })
}

fn parse_segments(part: &str, full: &str) -> Result<Vec<String>> {
    if part.is_empty() {
        return Err(Refusal::invalid(format!(
            "{full:?}: empty entry or shared name"
        )));
    }
    let segments: Vec<String> = part.split('/').map(str::to_owned).collect();
    if segments.iter().any(|s| !is_plain_name(s)) {
        return Err(Refusal::invalid(format!(
            "{full:?}: {part:?} is not a plain path"
        )));
    }
    Ok(segments)
}
