//! The shape every design piece follows:
//!
//! | Path | Holds |
//! |---|---|
//! | `README.md` | what the piece is |
//! | `rules/` | rules as data, TOML |
//! | `context/` | what an AI must know, in words, Markdown |
//! | `exemplars/<id>/` | the files and `note.md`: why it is good |
//! | `styles/<style>/` | optional: the same three folders for one style |
//!
//! A `README.md` inside a folder describes the folder and is not content, so a
//! folder holding only one is valid and empty.

use crate::styles::Catalogue;
use crate::tree::{self, Node, Tree};
use crate::{CONTRACT, Refusal, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FOLDERS: [&str; 3] = ["rules", "context", "exemplars"];

/// Files that serve git and say nothing about the design.
pub(crate) const IGNORED: [&str; 3] = [".gitattributes", ".gitignore", ".gitkeep"];

/// The core of the OCI content descriptor: a reference to a file by content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Descriptor {
    pub media_type: String,
    /// `sha256:<64 hex>` of the file's bytes.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: String,
    /// In bytes.
    pub size: u64,
}

/// A text of `context/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Text {
    /// Relative to the piece.
    pub path: String,
    pub text: String,
}

/// One file of an exemplar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct File {
    /// Relative to the piece.
    pub path: String,
    pub descriptor: Descriptor,
}

/// A finished example that shows the design.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exemplar {
    /// The name of its folder.
    pub id: String,
    pub files: Vec<File>,
    /// Why it is good.
    pub note: String,
}

/// Rule keys with their values and the file that set each.
#[derive(Clone, Default)]
pub(crate) struct Rules(BTreeMap<Vec<String>, (Value, String)>);

/// Two settings of one key.
pub(crate) struct Clash {
    pub key: String,
    pub first: String,
    pub second: String,
}

impl Clash {
    pub fn message(&self) -> String {
        format!(
            "rule key `{}` is set twice ({} and {})",
            self.key, self.first, self.second
        )
    }
}

impl Rules {
    /// Sets one key. A key and a table below it count as the same key.
    fn set(
        &mut self,
        path: Vec<String>,
        value: Value,
        origin: &str,
    ) -> std::result::Result<(), Clash> {
        let above = (1..path.len()).find_map(|n| self.0.get_key_value(&path[..n]));
        let below = self
            .0
            .range(path.clone()..)
            .next()
            .filter(|(key, _)| key.starts_with(&path));
        if let Some((key, (_, first))) = above.or(below) {
            return Err(Clash {
                key: key.join("."),
                first: first.clone(),
                second: origin.to_owned(),
            });
        }
        self.0.insert(path, (value, origin.to_owned()));
        Ok(())
    }

    /// Adds all of `other`; `origin` of each key is prefixed with `prefix`.
    pub(crate) fn merge(&mut self, other: &Rules, prefix: &str) -> Vec<Clash> {
        other
            .0
            .iter()
            .filter_map(|(path, (value, origin))| {
                let origin = if prefix.is_empty() {
                    origin.clone()
                } else {
                    format!("{prefix} {origin}")
                };
                self.set(path.clone(), value.clone(), &origin).err()
            })
            .collect()
    }

    /// Every key with its value, in key order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = (&Vec<String>, &Value)> {
        self.0.iter().map(|(path, (value, _))| (path, value))
    }

    /// The keys of a JSON object; objects nest, everything else is a value.
    pub(crate) fn from_json(object: &Map<String, Value>, file: &str) -> (Rules, Vec<String>) {
        fn walk(
            object: &Map<String, Value>,
            above: &mut Vec<String>,
            file: &str,
            rules: &mut Rules,
            faults: &mut Vec<String>,
        ) {
            for (key, value) in object {
                above.push(key.clone());
                match value {
                    Value::Object(inner) => walk(inner, above, file, rules, faults),
                    Value::Null => faults.push(format!(
                        "{file}: {}: null; an empty string or an empty array clears a key",
                        above.join(".")
                    )),
                    _ => {
                        if let Err(clash) = rules.set(above.clone(), value.clone(), file) {
                            faults.push(clash.message());
                        }
                    }
                }
                above.pop();
            }
        }
        let (mut rules, mut faults) = (Rules::default(), Vec::new());
        walk(object, &mut Vec::new(), file, &mut rules, &mut faults);
        (rules, faults)
    }

    /// The keys of a TOML document.
    pub(crate) fn from_toml(source: &str, file: &str) -> (Rules, Vec<String>) {
        let (mut rules, mut faults) = (Rules::default(), Vec::new());
        match source.parse::<toml::Table>() {
            Ok(table) => leaves(&table, &mut Vec::new(), file, &mut rules, &mut faults),
            Err(error) => {
                let why = error.message().lines().next().unwrap_or_default();
                faults.push(format!("{file}: not valid TOML: {why}"));
            }
        }
        (rules, faults)
    }

    /// The nested object the keys describe.
    pub(crate) fn object(&self) -> Map<String, Value> {
        let mut object = Map::new();
        for (path, (value, _)) in &self.0 {
            insert(&mut object, path, value);
        }
        object
    }
}

pub(crate) fn insert(object: &mut Map<String, Value>, path: &[String], value: &Value) {
    match path {
        [] => {}
        [last] => {
            object.insert(last.clone(), value.clone());
        }
        [first, rest @ ..] => {
            let child = object
                .entry(first.clone())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Value::Object(child) = child {
                insert(child, rest, value);
            }
        }
    }
}

/// The content of `rules/`, `context/` and `exemplars/`, of the piece itself
/// or of one style.
#[derive(Clone, Default)]
pub(crate) struct Part {
    pub rules: Rules,
    pub rule_files: usize,
    pub context: Vec<Text>,
    pub exemplars: Vec<Exemplar>,
}

/// What is wrong with a piece.
#[derive(Default)]
pub(crate) struct Faults {
    /// Breaks of the shape.
    pub shape: Vec<String>,
    /// Keys a style part sets again that its folder's `rules/` sets.
    pub again: Vec<String>,
}

/// The folders that make a folder a piece. One that has any of them is held to the whole shape.
pub(crate) const PIECE_FOLDERS: [&str; 4] = ["rules", "context", "exemplars", "styles"];

/// A client's or campaign's folder may hold only what it decides in entries and fonts. `has` says
/// whether the folder holds anything under a name.
pub(crate) fn only_described(has: impl Fn(&str) -> bool) -> bool {
    !PIECE_FOLDERS.iter().any(|name| has(name)) && ["entries", "fonts"].iter().any(|name| has(name))
}

/// A piece that follows the shape.
#[derive(Default)]
pub(crate) struct Piece {
    pub base: Part,
    pub styles: BTreeMap<String, Part>,
}

/// What `cds check` says about a piece that follows the shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Report {
    pub contract: u32,
    /// The name of the folder.
    pub piece: String,
    /// No rules, context or exemplars anywhere.
    pub empty: bool,
    /// Numbers of rule files, context texts and exemplars, styles included.
    pub rules: usize,
    pub context: usize,
    pub exemplars: usize,
    pub styles: Vec<String>,
}

/// Checks the folder `dir` as it is now against the shape and the catalogue.
pub fn check(dir: &Path, catalogue: &Catalogue) -> Result<Report> {
    // Reading comes first: a folder that is not there is "not found", whatever it lacks.
    let tree = tree::from_folder(dir)?;
    let name = dir
        .canonicalize()
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    // Its entries and fonts are checked by `layers::check_entries`; there is nothing else here.
    if only_described(|folder| dir.join(folder).exists()) {
        return Ok(Report {
            contract: CONTRACT,
            piece: name,
            empty: false,
            rules: 0,
            context: 0,
            exemplars: 0,
            styles: Vec::new(),
        });
    }
    // A repository that serves the others (cdsa, cdsn, cdsx, cdsy) is neither a category nor a
    // piece. Listing the folders of a piece it lacks sent people looking for a fault that is none.
    if !["rules", "context", "exemplars"]
        .iter()
        .any(|d| dir.join(d).exists())
    {
        return Err(Refusal::invalid(format!(
            "{}: no category (no form.toml) and no piece (no rules/, context/ or exemplars/), and no client's entries/ or fonts/, so there is nothing to check here; cdsa is checked with `cds loading --cdsa <dir> --check`",
            dir.display()
        )));
    }
    let (piece, mut faults) = parse(&tree);
    for style in piece.styles.keys() {
        if !catalogue.contains(style) {
            faults
                .shape
                .push(format!("styles/{style}: not in the style catalogue"));
        }
    }
    refuse(&name, faults)?;
    let parts = || std::iter::once(&piece.base).chain(piece.styles.values());
    let rules = parts().map(|p| p.rule_files).sum();
    let context = parts().map(|p| p.context.len()).sum();
    let exemplars = parts().map(|p| p.exemplars.len()).sum();
    Ok(Report {
        contract: CONTRACT,
        piece: name,
        empty: rules + context + exemplars == 0,
        rules,
        context,
        exemplars,
        styles: piece.styles.keys().cloned().collect(),
    })
}

/// One refusal that names every fault: `conflict` when keys set again are all
/// that is wrong, else `invalid`.
pub(crate) fn refuse(piece: &str, faults: Faults) -> Result<()> {
    if faults.shape.is_empty() && faults.again.is_empty() {
        return Ok(());
    }
    let only_again = faults.shape.is_empty();
    let all: Vec<String> = faults.shape.into_iter().chain(faults.again).collect();
    let why = format!(
        "piece {piece} does not follow the shape: {}",
        all.join("; ")
    );
    Err(if only_again {
        Refusal::conflict(why)
    } else {
        Refusal::invalid(why)
    })
}

/// Reads a tree; the faults are empty exactly when it follows the shape.
pub(crate) fn parse(tree: &Tree) -> (Piece, Faults) {
    let mut again = Vec::new();
    let mut faults = Vec::new();
    if !matches!(tree.get("README.md"), Some(Node::File(_))) {
        faults.push("missing README.md".to_owned());
    }
    for (path, node) in tree {
        match node {
            Node::File(_) => {}
            Node::Symlink => faults.push(format!("{path}: a symbolic link")),
            Node::Other => faults.push(format!("{path}: not a plain file")),
        }
    }
    let base = part(tree, "", &mut faults);

    let mut names = BTreeSet::new();
    for path in tree.keys() {
        let Some(rest) = path.strip_prefix("styles/") else {
            continue;
        };
        match rest.split_once('/') {
            Some((style, inner)) => {
                names.insert(style);
                let top = inner.split('/').next().unwrap_or_default();
                let allowed = (FOLDERS.contains(&top) && inner.contains('/'))
                    || inner == "README.md"
                    || IGNORED.contains(&inner);
                if !allowed {
                    faults.push(format!(
                        "{path}: a style part holds only rules/, context/, exemplars/ and README.md"
                    ));
                }
            }
            None if rest == "README.md" || IGNORED.contains(&rest) => {}
            None => faults.push(format!("{path}: a loose file; a style part is a folder")),
        }
    }
    let mut styles = BTreeMap::new();
    for style in names {
        let found = part(tree, &format!("styles/{style}/"), &mut faults);
        // A style's rules may not set again what its folder already sets.
        let mut merged = base.rules.clone();
        again.extend(merged.merge(&found.rules, "").iter().map(Clash::message));
        styles.insert(style.to_owned(), found);
    }
    let faults = Faults {
        shape: faults,
        again,
    };
    (Piece { base, styles }, faults)
}

/// Reads the three folders below `prefix`.
fn part(tree: &Tree, prefix: &str, faults: &mut Vec<String>) -> Part {
    let mut part = Part::default();
    for folder in FOLDERS {
        let root = format!("{prefix}{folder}/");
        let files: Vec<(&str, &str, &[u8])> = tree
            .range(root.clone()..)
            .take_while(|(path, _)| path.starts_with(&root))
            .filter_map(|(path, node)| match node {
                Node::File(bytes) => Some((path.as_str(), &path[root.len()..], bytes.as_slice())),
                _ => None,
            })
            .collect();
        if !tree.keys().any(|path| path.starts_with(&root)) {
            faults.push(format!(
                "missing {root} (a folder holds at least its README.md)"
            ));
            continue;
        }
        let content = files.into_iter().filter(|(path, _, _)| {
            let name = path.rsplit('/').next().unwrap_or_default();
            name != "README.md" && !IGNORED.contains(&name)
        });
        match folder {
            "rules" => content.for_each(|(path, _, bytes)| rule(path, bytes, &mut part, faults)),
            "context" => {
                content.for_each(|(path, _, bytes)| text(path, bytes, &mut part, faults));
            }
            _ => exemplars(content.collect(), &root, &mut part, faults),
        }
    }
    part
}

pub(crate) fn utf8<'a>(path: &str, bytes: &'a [u8], faults: &mut Vec<String>) -> Option<&'a str> {
    if lfs_pointer(bytes).is_some() {
        faults.push(format!("{path}: a Git LFS pointer, not the text itself"));
        return None;
    }
    let text = std::str::from_utf8(bytes).ok();
    if text.is_none() {
        faults.push(format!("{path}: not UTF-8 text"));
    }
    text
}

fn rule(path: &str, bytes: &[u8], part: &mut Part, faults: &mut Vec<String>) {
    if !path.ends_with(".toml") {
        faults.push(format!("{path}: a rules file is TOML (.toml)"));
        return;
    }
    let Some(source) = utf8(path, bytes, faults) else {
        return;
    };
    let (found, wrong) = Rules::from_toml(source, path);
    faults.extend(wrong);
    part.rule_files += 1;
    faults.extend(part.rules.merge(&found, "").iter().map(Clash::message));
}

/// Sets every key that is not itself a table.
fn leaves(
    table: &toml::Table,
    above: &mut Vec<String>,
    file: &str,
    rules: &mut Rules,
    faults: &mut Vec<String>,
) {
    for (key, value) in table {
        above.push(key.clone());
        if let toml::Value::Table(inner) = value {
            leaves(inner, above, file, rules, faults);
        } else {
            match json(value) {
                Some(value) => {
                    if let Err(clash) = rules.set(above.clone(), value, file) {
                        faults.push(clash.message());
                    }
                }
                None => faults.push(format!(
                    "{file}: {}: a number that JSON cannot hold",
                    above.join(".")
                )),
            }
        }
        above.pop();
    }
}

/// A TOML value as JSON; dates and times become their text.
pub(crate) fn json(value: &toml::Value) -> Option<Value> {
    Some(match value {
        toml::Value::String(s) => Value::from(s.as_str()),
        toml::Value::Integer(i) => Value::from(*i),
        toml::Value::Float(f) => Value::Number(serde_json::Number::from_f64(*f)?),
        toml::Value::Boolean(b) => Value::from(*b),
        toml::Value::Datetime(d) => Value::from(d.to_string()),
        toml::Value::Array(a) => Value::Array(a.iter().map(json).collect::<Option<_>>()?),
        toml::Value::Table(t) => Value::Object(
            t.iter()
                .map(|(k, v)| Some((k.clone(), json(v)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

fn text(path: &str, bytes: &[u8], part: &mut Part, faults: &mut Vec<String>) {
    if !path.ends_with(".md") {
        faults.push(format!("{path}: context is Markdown (.md)"));
        return;
    }
    if let Some(text) = utf8(path, bytes, faults) {
        part.context.push(Text {
            path: path.to_owned(),
            text: text.to_owned(),
        });
    }
}

/// A file below `exemplars/`: its path, the path below some folder, its bytes.
type Found<'a> = (&'a str, &'a str, &'a [u8]);

fn exemplars(files: Vec<Found<'_>>, root: &str, part: &mut Part, faults: &mut Vec<String>) {
    let mut folders: BTreeMap<&str, Vec<Found<'_>>> = BTreeMap::new();
    for (path, below, bytes) in files {
        match below.split_once('/') {
            Some((id, inner)) => folders.entry(id).or_default().push((path, inner, bytes)),
            None => faults.push(format!(
                "{path}: a loose file; an exemplar is a folder with its files and note.md"
            )),
        }
    }
    for (id, files) in folders {
        let mut note = None;
        let mut others = Vec::new();
        for (path, inner, bytes) in files {
            if inner == "note.md" {
                note = Some((path, bytes));
            } else {
                others.push(File {
                    path: path.to_owned(),
                    descriptor: describe(path, bytes),
                });
            }
        }
        let Some((path, bytes)) = note else {
            faults.push(format!("{root}{id}: no note.md"));
            continue;
        };
        let Some(note) = utf8(path, bytes, faults) else {
            continue;
        };
        if note.trim().is_empty() {
            faults.push(format!("{path}: empty; it says why the exemplar is good"));
        } else if others.is_empty() {
            faults.push(format!("{root}{id}: no file besides note.md"));
        } else {
            part.exemplars.push(Exemplar {
                id: id.to_owned(),
                files: others,
                note: note.to_owned(),
            });
        }
    }
}

/// The digest and size named by a Git LFS pointer, if `bytes` are one.
pub(crate) fn lfs_pointer(bytes: &[u8]) -> Option<(String, u64)> {
    let text = std::str::from_utf8(bytes.get(..bytes.len().min(1024))?).ok()?;
    if !text.starts_with("version https://git-lfs.github.com/spec/") {
        return None;
    }
    let line = |prefix: &str| text.lines().find_map(|l| l.strip_prefix(prefix));
    let oid = line("oid sha256:")?;
    let hex = oid.len() == 64 && oid.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let size = line("size ")?.parse().ok()?;
    hex.then(|| (format!("sha256:{oid}"), size))
}

/// `sha256:<hex>` of the bytes.
pub(crate) fn digest(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}

/// Describes the file; for a Git LFS pointer, the file it points at.
pub(crate) fn describe(path: &str, bytes: &[u8]) -> Descriptor {
    let (digest, size) = lfs_pointer(bytes).unwrap_or_else(|| (digest(bytes), bytes.len() as u64));
    Descriptor {
        media_type: media_type(path).to_owned(),
        digest,
        size,
    }
}

/// The endings of file names that are known, with their media types.
const MEDIA_TYPES: [(&str, &str); 24] = [
    ("css", "text/css"),
    ("gif", "image/gif"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("json", "application/json"),
    ("md", "text/markdown"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("otf", "font/otf"),
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("svg", "image/svg+xml"),
    ("toml", "application/toml"),
    ("ttf", "font/ttf"),
    ("txt", "text/plain"),
    ("wav", "audio/wav"),
    ("webm", "video/webm"),
    ("webp", "image/webp"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
    ("yaml", "application/yaml"),
    ("yml", "application/yaml"),
];

fn media_type(path: &str) -> &'static str {
    let extension = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    MEDIA_TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or("application/octet-stream", |(_, media_type)| media_type)
}

/// Whether some ending of a file name stands for this media type.
pub(crate) fn is_media_type(media_type: &str) -> bool {
    MEDIA_TYPES.iter().any(|(_, known)| *known == media_type)
}
