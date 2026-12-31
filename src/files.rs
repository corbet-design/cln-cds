//! The files a description holds: what an entry keeps in `files/` (a brand's logo), and the shelf
//! of fonts, `fonts/<family>/`, that the faces of a look are taken from (`docs/LAYOUT.md`).
//!
//! No category and no field is named here. A form says that its entries hold files (`[files]`) and
//! which of its fields name a font (`shelf = "fonts"`).

use crate::door::LoadedEntry;
use crate::git::{self, Checkout};
use crate::layout::{self, EntryNode, FieldType, Form, Values};
use crate::shape::{self, IGNORED};
use crate::tree::{self, Node, Scan};
use crate::{Refusal, Result, is_plain_name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The second reserved folder of an entry, beside `examples`.
pub(crate) const FILES: &str = "files";
/// The folder of a shelf, and what a field says to be served from it.
pub(crate) const SHELF: &str = "fonts";
const FONT_TOML: &str = "font.toml";
const FONT_TYPES: [&str; 4] = ["font/ttf", "font/otf", "font/woff", "font/woff2"];

/// `[files]` of a form: the files an entry of this category may hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(deny_unknown_fields)]
pub struct FilesDef {
    pub about: String,
    pub media_types: Vec<String>,
    /// The fields whose values, joined by `-`, are a file's name before its ending.
    pub name: Vec<String>,
}

/// A file of an entry as it was read: as committed, so perhaps a Git LFS pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub name: String,
    pub path: String,
    pub bytes: Vec<u8>,
}

/// One file of a resolved entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntryFile {
    pub name: String,
    /// Relative to the repository or folder it lies in.
    pub path: String,
    pub media_type: String,
    /// Of the file itself, also where the repository keeps it in Git LFS.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: String,
    pub size: u64,
    /// The level of the entry that holds it.
    pub level: String,
}

impl EntryFile {
    pub(crate) fn new(held: &Held, level: &str) -> EntryFile {
        let found = shape::describe(&held.path, &held.bytes);
        EntryFile {
            name: held.name.clone(),
            path: held.path.clone(),
            media_type: found.media_type,
            digest: found.digest,
            size: found.size,
            level: level.to_owned(),
        }
    }
}

/// Reads `[files]` of a form.
pub(crate) fn parse_def(
    value: &toml::Value,
    fields: &[layout::FieldDef],
    faults: &mut Vec<String>,
) -> Option<FilesDef> {
    let ctx = "form.toml: files";
    let Some(table) = value.as_table() else {
        faults.push(format!("{ctx}: must be a table"));
        return None;
    };
    layout::check_allowed(ctx, table, &["about", "media-types", "name"], faults);
    let about = layout::need_str(ctx, table, "about", faults);
    let media_types = layout::opt_str_list(ctx, table, "media-types", faults);
    if media_types.is_empty() {
        faults.push(format!("{ctx}: media-types: missing"));
    }
    for media_type in media_types.iter().filter(|t| !shape::is_media_type(t)) {
        faults.push(format!(
            "{ctx}: media-types: {media_type:?}{}",
            layout::NOT_KNOWN
        ));
    }
    let name = layout::opt_str_list(ctx, table, "name", faults);
    if name.is_empty() {
        faults.push(format!("{ctx}: name: missing"));
    }
    for id in &name {
        let choice = fields
            .iter()
            .any(|f| f.id == *id && matches!(f.kind, FieldType::Choice | FieldType::Choices));
        if !choice {
            faults.push(format!(
                "{ctx}: name: {id:?} is not a field of type choice or choices"
            ));
        }
    }
    Some(FilesDef {
        about,
        media_types,
        name,
    })
}

/// The files directly in `files/` of the entry folder `entry` (which ends in `/`).
pub(crate) fn parse_files(
    scan: &Scan,
    entry: &str,
    form: Option<&Form>,
    faults: &mut Vec<String>,
) -> Vec<Held> {
    let root = format!("{entry}{FILES}/");
    let mut out = Vec::new();
    for (path, node) in scan.tree.range(root.clone()..) {
        let Some(name) = path.strip_prefix(&root) else {
            break;
        };
        let last = name.rsplit('/').next().unwrap_or_default();
        if last == "README.md" || IGNORED.contains(&last) {
            continue;
        }
        if name.contains('/') {
            faults.push(format!("{path}: {FILES}/ holds files, no folders"));
        } else if let Node::File(bytes) = node {
            out.push(Held {
                name: name.to_owned(),
                path: path.clone(),
                bytes: bytes.clone(),
            });
        }
    }
    if let Some(form) = form
        && form.files.is_none()
        && !out.is_empty()
    {
        faults.push(format!(
            "{root}: entries of {} hold no files (form.toml has no [files])",
            form.category
        ));
    }
    out
}

/// Holds the name of every file against what its level allows: one value of each field that
/// `[files]` names, as set there or above, else any value the form lists.
pub(crate) fn check_names<'a>(
    nodes: impl IntoIterator<Item = &'a EntryNode>,
    form: &Form,
    faults: &mut Vec<String>,
) {
    if let Some(def) = &form.files {
        for node in nodes {
            names_of(node, def, form, BTreeMap::new(), faults);
        }
    }
}

fn names_of<'a>(
    node: &'a EntryNode,
    def: &'a FilesDef,
    form: &Form,
    mut allowed: BTreeMap<&'a str, Vec<String>>,
    faults: &mut Vec<String>,
) {
    for cleared in &node.meta.clear {
        allowed.remove(cleared.as_str());
    }
    for id in &def.name {
        if let Some(value) = node.meta.fields.get(id) {
            allowed.insert(id, strings(value));
        }
    }
    if !node.files.is_empty() {
        let mut names = vec![String::new()];
        for id in &def.name {
            let values = allowed.get(id.as_str()).cloned().unwrap_or_else(|| {
                let listed = form.field.iter().filter(|f| f.id == *id);
                listed
                    .flat_map(|f| f.values.iter().map(|v| v.id.clone()))
                    .collect()
            });
            names = names
                .iter()
                .flat_map(|start| {
                    values.iter().map(move |value| match start.as_str() {
                        "" => value.clone(),
                        _ => format!("{start}-{value}"),
                    })
                })
                .collect();
        }
        for file in &node.files {
            let stem = file.name.rsplit_once('.').map_or("", |(stem, _)| stem);
            if !names.iter().any(|name| name == stem) {
                faults.push(format!(
                    "{}: not named <{}> as this entry allows: {}",
                    file.path,
                    def.name.join(">-<"),
                    names.join(", ")
                ));
            }
            let media_type = shape::describe(&file.path, &[]).media_type;
            if !def.media_types.contains(&media_type) {
                faults.push(format!(
                    "{}: a file here is one of {}",
                    file.path,
                    def.media_types.join(", ")
                ));
            }
        }
    }
    for child in node.children.values() {
        names_of(child, def, form, allowed.clone(), faults);
    }
}

/// The texts of a value: itself, or its items.
fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// How heavy a face is: one weight, or the range of a variable font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Weight {
    One(u16),
    Range([u16; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum FontStyle {
    Normal,
    Italic,
}

/// One `[[face]]` of a `font.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct FaceToml {
    pub file: String,
    pub weight: Weight,
    pub style: FontStyle,
}

/// `fonts/<family>/font.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(deny_unknown_fields)]
pub struct FontToml {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    /// Exactly as a look names it.
    pub family: String,
    /// An SPDX identifier.
    pub licence: String,
    /// Where the files come from.
    pub source: String,
    /// The file beside this one that holds the licence's text.
    pub licence_file: String,
    /// Names in a list of families that this one answers for where no shelf holds them, such as
    /// `sans-serif` or `Arial`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stands_for: Vec<String>,
    pub face: Vec<FaceToml>,
}

/// One folder of a shelf.
#[derive(Clone, Debug)]
pub(crate) struct Family {
    /// `fonts/<folder>`.
    pub path: String,
    pub font: FontToml,
    /// The faces' files and the licence, by name.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Reads the folders of `fonts/`.
pub(crate) fn parse_shelf(scan: &Scan, faults: &mut Vec<String>) -> Vec<Family> {
    let root = format!("{SHELF}/");
    for (path, node) in scan.tree.range(root.clone()..) {
        let Some(rest) = path.strip_prefix(&root) else {
            break;
        };
        let loose = !rest.contains('/') && matches!(node, Node::File(_));
        if loose && rest != "README.md" && !IGNORED.contains(&rest) {
            faults.push(format!("{path}: a loose file; a font family is a folder"));
        }
    }
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    // Which folder stands for a name: one of a shelf, so that the answer does not hang on order.
    let mut standing: BTreeMap<String, String> = BTreeMap::new();
    for folder in layout::direct_child_dirs(scan, &root) {
        let dir = format!("{SHELF}/{folder}");
        if !is_plain_name(&folder) {
            faults.push(format!("{dir}: name is not lowercase/digits/hyphens"));
        }
        let prefix = format!("{dir}/");
        let mut files = BTreeMap::new();
        for (path, node) in scan.tree.range(prefix.clone()..) {
            let Some(name) = path.strip_prefix(&prefix) else {
                break;
            };
            let last = name.rsplit('/').next().unwrap_or_default();
            if last == "README.md" || IGNORED.contains(&last) {
                continue;
            }
            if name.contains('/') {
                faults.push(format!("{path}: a family's folder holds no folders"));
            } else if let Node::File(bytes) = node {
                files.insert(name.to_owned(), bytes.clone());
            }
        }
        let Some(source) = files.remove(FONT_TOML) else {
            faults.push(format!("{prefix}{FONT_TOML}: missing"));
            continue;
        };
        let Some(font) = parse_font(&format!("{prefix}{FONT_TOML}"), &source, faults) else {
            continue;
        };
        let mut named = BTreeSet::from([font.licence_file.as_str()]);
        for face in &font.face {
            named.insert(face.file.as_str());
            let media_type = shape::describe(&face.file, &[]).media_type;
            if !FONT_TYPES.contains(&media_type.as_str()) {
                faults.push(format!(
                    "{prefix}{}: a face is a ttf, otf, woff or woff2 file",
                    face.file
                ));
            }
        }
        for name in &named {
            if !files.contains_key(*name) {
                faults.push(format!(
                    "{prefix}{name}: named in {FONT_TOML} and not there"
                ));
            }
        }
        for name in files.keys() {
            if !named.contains(name.as_str()) {
                faults.push(format!("{prefix}{name}: not named in {FONT_TOML}"));
            }
        }
        if let Some(other) = seen.insert(font.family.clone(), dir.clone()) {
            faults.push(format!(
                "{dir}: the family {:?} is already held by {other}",
                font.family
            ));
        }
        for name in font.stands_for.iter().collect::<BTreeSet<_>>() {
            if let Some(other) = standing.insert(name.clone(), dir.clone()) {
                faults.push(format!("{dir}: {other} already stands for {name:?}"));
            }
        }
        out.push(Family {
            path: dir,
            font,
            files,
        });
    }
    out
}

fn parse_font(where_str: &str, bytes: &[u8], faults: &mut Vec<String>) -> Option<FontToml> {
    let source = shape::utf8(where_str, bytes, faults)?;
    let table: toml::Table = match source.parse() {
        Ok(table) => table,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return None;
        }
    };
    layout::check_allowed(
        where_str,
        &table,
        &[
            "contract",
            "family",
            "licence",
            "source",
            "licence-file",
            "stands-for",
            "face",
        ],
        faults,
    );
    for face in table
        .get("face")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
    {
        layout::check_allowed(where_str, face, &["file", "weight", "style"], faults);
    }
    layout::need_contract(where_str, &table, faults);
    for key in ["family", "licence", "source", "licence-file"] {
        layout::need_str(where_str, &table, key, faults);
    }
    // Keys it does not know are passed over here; they were named above.
    let font: FontToml = match toml::Value::Table(table).try_into() {
        Ok(font) => font,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: {why}"));
            return None;
        }
    };
    if font.face.is_empty() {
        faults.push(format!("{where_str}: face: missing"));
    }
    let weighs = |w: u16| (1..=1000).contains(&w);
    for face in &font.face {
        let good = match face.weight {
            Weight::One(w) => weighs(w),
            Weight::Range([low, high]) => weighs(low) && weighs(high) && low <= high,
        };
        if !good {
            faults.push(format!(
                "{where_str}: face {}: weight: from 1 to 1000, a range with the lower one first",
                face.file
            ));
        }
    }
    Some(font)
}

/// The shelf in the `HEAD` commit of a checkout; empty where there is none.
pub(crate) fn read_shelf(checkout: &Checkout) -> Result<Vec<Family>> {
    let scan = tree::from_commit_parts(checkout, &[SHELF], |_| true)?;
    let mut faults = Vec::new();
    for (path, node) in &scan.tree {
        match node {
            Node::File(_) => {}
            Node::Symlink => faults.push(format!("{path}: a symbolic link")),
            Node::Other => faults.push(format!("{path}: not a plain file")),
        }
    }
    let shelf = parse_shelf(&scan, &mut faults);
    layout::refuse_known(&checkout.repository()?, faults)?;
    Ok(shelf)
}

/// A family on the shelf of one level.
#[derive(Clone, Debug)]
pub(crate) struct Shelved {
    /// `own/<piece>`, or the level of the client's or campaign's folder.
    pub level: String,
    /// Where its repository is, for the files Git LFS keeps.
    pub repository: PathBuf,
    pub family: Family,
}

/// A font the design needs, with its files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Font {
    pub family: String,
    /// The fields it serves, as `<category>.<field>`.
    pub fields: Vec<String>,
    pub licence: String,
    /// Whose shelf it is from: `own/<piece>`, or a client's or campaign's level.
    pub level: String,
    pub faces: Vec<FontFace>,
    /// Where it came in place of a name that no shelf holds as a family.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stands_for: Vec<StandsFor>,
}

/// A name of a field's list that another family answers for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StandsFor {
    pub field: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFace {
    /// Relative to the repository or folder of its shelf.
    pub path: String,
    pub weight: Weight,
    pub style: FontStyle,
    pub media_type: String,
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: String,
    pub size: u64,
}

/// A family that a field names and that no file was found for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WithoutFile {
    pub field: String,
    pub family: String,
}

/// A field that names fonts.
pub(crate) struct Wanted {
    /// As `<category>.<field>`.
    pub field: String,
    /// What the described entry sets, else the usual value, in its order.
    pub families: Vec<String>,
    /// The usual value of the field's own category: what serves when none of `families` does.
    /// Not the medium's wishes, which may name faces that nobody holds either.
    pub usual: Vec<String>,
}

/// The fields that name fonts. `checkouts` are the categories, by name.
pub(crate) fn wanted(
    checkouts: &BTreeMap<String, (String, Checkout)>,
    described: &BTreeMap<&str, &LoadedEntry>,
    usual: &Values,
) -> Result<Vec<Wanted>> {
    let mut out = Vec::new();
    for (category, (_, checkout)) in checkouts {
        // Only the marks are read: a fault in a form that this design does not load is not its
        // concern.
        let Ok(form) = checkout.text("form.toml")?.parse::<toml::Table>() else {
            continue;
        };
        let marked: Vec<&str> = form
            .get("field")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter(|f| f.get("shelf").and_then(toml::Value::as_str) == Some(SHELF))
            .filter_map(|f| f.get("id").and_then(toml::Value::as_str))
            .collect();
        if marked.is_empty() {
            continue;
        }
        let own_usual = own_usual(checkout, category)?;
        for id in marked {
            let chosen = described
                .get(category.as_str())
                .and_then(|entry| entry.fields.iter().find(|f| f.id == id))
                .and_then(|f| f.value.as_ref());
            let value = chosen.or_else(|| usual.get(category).and_then(|u| u.get(id)));
            let families = value.map(strings).unwrap_or_default();
            if !families.is_empty() {
                let usual = own_usual
                    .get(id)
                    .and_then(toml::Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(toml::Value::as_str)
                    .map(str::to_owned)
                    .collect();
                out.push(Wanted {
                    field: format!("{category}.{id}"),
                    families,
                    usual,
                });
            }
        }
    }
    Ok(out)
}

/// What a category's `usual.toml` says about its own fields; empty where it says nothing.
fn own_usual(checkout: &Checkout, category: &str) -> Result<toml::Table> {
    if checkout.list(&[layout::USUAL])?.is_empty() {
        return Ok(toml::Table::new());
    }
    let mut table = checkout
        .text(layout::USUAL)?
        .parse::<toml::Table>()
        .unwrap_or_default();
    Ok(match table.remove(category) {
        Some(toml::Value::Table(own)) => own,
        _ => toml::Table::new(),
    })
}

/// For each field the first name of its list that a shelf answers, else the first of its usual
/// list. `shelves` are in the order in which they count. Every name passed on the way is told:
/// whoever sets the work would otherwise get another font without knowing.
pub(crate) fn resolve(wanted: &[Wanted], shelves: &[Shelved]) -> (Vec<Font>, Vec<WithoutFile>) {
    let mut fonts: Vec<Font> = Vec::new();
    let mut without = Vec::new();
    for want in wanted {
        let mut passed = Vec::new();
        let found = first_held(&want.families, shelves, &mut passed)
            .or_else(|| first_held(&want.usual, shelves, &mut passed));
        without.extend(passed.into_iter().map(|name| WithoutFile {
            field: want.field.clone(),
            family: name.to_owned(),
        }));
        let Some((held, stood_for)) = found else {
            continue;
        };
        let known = fonts
            .iter()
            .position(|f| f.family == held.family.font.family && f.level == held.level);
        let at = match known {
            Some(at) => {
                fonts[at].fields.push(want.field.clone());
                at
            }
            None => {
                fonts.push(font(held, &want.field));
                fonts.len() - 1
            }
        };
        if let Some(name) = stood_for {
            fonts[at].stands_for.push(StandsFor {
                field: want.field.clone(),
                name: name.to_owned(),
            });
        }
    }
    (fonts, without)
}

/// The first of `names` that a shelf answers: with the family of that name, else with one that
/// stands for it, which is then also returned. The names before it are added to `passed`.
fn first_held<'a, 's>(
    names: &'a [String],
    shelves: &'s [Shelved],
    passed: &mut Vec<&'a str>,
) -> Option<(&'s Shelved, Option<&'a str>)> {
    for name in names {
        if let Some(held) = shelves.iter().find(|s| s.family.font.family == *name) {
            return Some((held, None));
        }
        if let Some(held) = shelves
            .iter()
            .find(|s| s.family.font.stands_for.contains(name))
        {
            return Some((held, Some(name)));
        }
        if !passed.contains(&name.as_str()) {
            passed.push(name);
        }
    }
    None
}

fn font(held: &Shelved, field: &str) -> Font {
    let family = &held.family;
    let faces = family.font.face.iter().map(|face| {
        let path = format!("{}/{}", family.path, face.file);
        let bytes = family.files.get(&face.file).map_or(&[][..], Vec::as_slice);
        let found = shape::describe(&path, bytes);
        FontFace {
            path,
            weight: face.weight,
            style: face.style,
            media_type: found.media_type,
            digest: found.digest,
            size: found.size,
        }
    });
    Font {
        family: family.font.family.clone(),
        fields: vec![field.to_owned()],
        licence: family.font.licence.clone(),
        level: held.level.clone(),
        faces: faces.collect(),
        stands_for: Vec::new(),
    }
}

/// Refuses a folder to put files into that holds something, before any work is done.
pub(crate) fn want_empty(dir: &Path) -> Result<()> {
    let failed = |e: std::io::Error| Refusal::unavailable(format!("{}: {e}", dir.display()));
    match std::fs::read_dir(dir) {
        Ok(mut entries) => match entries.next() {
            None => Ok(()),
            Some(_) => Err(Refusal::conflict(format!(
                "{}: not empty; --files takes a folder of its own",
                dir.display()
            ))),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => {
            Err(Refusal::invalid(format!("{}: not a folder", dir.display())))
        }
        Err(e) => Err(failed(e)),
    }
}

/// Puts the files of the described entries (`files/<category>/<name>`) and of the fonts, their
/// licences included (`fonts/<folder>/<file>`), into `dir`. `repositories` are all that entries
/// were read from. Nothing is written unless every file is at hand.
pub(crate) fn put(
    dir: &Path,
    described: &BTreeMap<&str, &LoadedEntry>,
    repositories: &[&Checkout],
    fonts: &[Font],
    shelves: &[Shelved],
) -> Result<()> {
    let held = if described.values().all(|entry| entry.files.is_empty()) {
        BTreeMap::new()
    } else {
        by_digest(repositories)?
    };
    let mut out: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for (category, entry) in described {
        for file in &entry.files {
            let Some((repository, bytes)) = held.get(&file.digest) else {
                return Err(Refusal::unavailable(format!(
                    "{}: changed while it was read; ask again",
                    file.path
                )));
            };
            let to = Path::new(FILES).join(category).join(&file.name);
            out.push((to, content(repository, bytes)?));
        }
    }
    for font in fonts {
        let found = shelves
            .iter()
            .find(|s| s.level == font.level && s.family.font.family == font.family);
        let Some(shelved) = found else {
            continue;
        };
        for (name, bytes) in &shelved.family.files {
            let to = Path::new(&shelved.family.path).join(name);
            out.push((to, content(&shelved.repository, bytes)?));
        }
    }
    let failed =
        |at: &Path, e: std::io::Error| Refusal::unavailable(format!("{}: {e}", at.display()));
    std::fs::create_dir_all(dir).map_err(|e| failed(dir, e))?;
    for (to, bytes) in out {
        let to = dir.join(to);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| failed(parent, e))?;
        }
        std::fs::write(&to, bytes).map_err(|e| failed(&to, e))?;
    }
    Ok(())
}

/// Every file below a `files/` folder in these commits, by the digest of the file itself.
fn by_digest(repositories: &[&Checkout]) -> Result<BTreeMap<String, (PathBuf, Vec<u8>)>> {
    let folder = format!("/{FILES}/");
    let mut out = BTreeMap::new();
    for checkout in repositories {
        let mut listed = checkout.list(&["entries", "shared", "trials"])?;
        listed.retain(|f| f.path.contains(&folder) && f.mode.starts_with("100"));
        let objects: Vec<&str> = listed.iter().map(|f| f.object.as_str()).collect();
        for (file, bytes) in listed.iter().zip(checkout.blobs(&objects)?) {
            let digest = shape::describe(&file.path, &bytes).digest;
            out.insert(digest, (checkout.dir().to_owned(), bytes));
        }
    }
    Ok(out)
}

/// The file itself: what was committed, or for a Git LFS pointer what it points at, from the
/// repository's own store. A pointer is never handed over, and nothing is fetched here.
fn content(repository: &Path, committed: &[u8]) -> Result<Vec<u8>> {
    let Some((digest, _)) = shape::lfs_pointer(committed) else {
        return Ok(committed.to_vec());
    };
    let hex = digest.trim_start_matches("sha256:");
    let kept = git::common_dir(repository)?
        .join("lfs/objects")
        .join(&hex[..2])
        .join(&hex[2..4])
        .join(hex);
    match std::fs::read(&kept) {
        Ok(bytes) if shape::digest(&bytes) == digest => Ok(bytes),
        _ => Err(Refusal::not_found(format!(
            "{}: a file kept in Git LFS is not on this machine; `git -C {} lfs pull` fetches it",
            repository.display(),
            repository.display()
        ))),
    }
}
