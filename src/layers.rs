//! Design is a stack of sparse layers: own design pieces at the bottom,
//! then the client's styling, then a campaign, then the document.
//!
//! * A layer records only what it changes; what it omits is inherited.
//! * The upper layer wins.
//! * An empty string or an empty array clears a key, and everything below it.
//! * The merged result is never written anywhere, so removing a layer restores
//!   what lies below.

use crate::files::{self, Family};
use crate::git::Checkout;
use crate::shape::{self, Exemplar, Part, Rules, Text};
use crate::{Refusal, Result, layout, tree};
use schemars::JsonSchema;
use serde::de::{Error as _, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a layer is, bottom first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// One of the own design pieces. Among them no key may be set twice.
    Own,
    /// The client's design repository.
    Client,
    Campaign,
    /// The document's own overrides.
    Document,
}

/// One source of the stack and the version of it that was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("anyOf" = [
    {"required": ["commit"], "properties": {"commit": {"type": "string"}}},
    {"required": ["digest"], "properties": {"digest": {"type": "string"}}}
]))]
pub struct Layer {
    pub kind: Kind,
    /// The piece; for a folder its repository, `<org>/<repo>` when the
    /// checkout's `origin` is on a known forge host (more in `CDS_FORGE_HOSTS`)
    /// and the checkout's folder name otherwise; for a file its name. Never
    /// an address or a local path.
    pub source: String,
    /// Of a client or campaign layer: the last component of the path it was
    /// asked by, as given (a link is not followed, a file keeps its
    /// extension), so a caller can tell whose layer it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// For a git checkout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: Option<String>,
    /// For a client or campaign folder: where it is in its repository, empty
    /// at the top. With `commit` it is enough to read the layer again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// For a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: Option<String>,
    /// Words of a client or campaign layer. Those of the own pieces are in the
    /// bundle's `pieces`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context: Vec<Text>,
    /// Exemplars of a client or campaign layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exemplars: Vec<Exemplar>,
}

/// Which layer set a merged key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Origin {
    pub layer: Kind,
    pub source: String,
}

/// The layers above the own pieces that a request names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Above {
    /// A committed folder of the client's repository, in the piece shape.
    pub client: Option<PathBuf>,
    /// A committed folder in the piece shape, or a file of overrides.
    pub campaign: Option<PathBuf>,
    /// A file of overrides.
    pub document: Option<PathBuf>,
}

/// A layer as read: what the bundle says of it and the keys it sets.
pub(crate) struct Read {
    pub layer: Layer,
    pub rules: Rules,
    /// The `entries/` of a client or campaign folder; read by the forms of the categories.
    pub entries: Option<tree::Scan>,
    /// The `fonts/` of such a folder, and where the folder is.
    pub shelf: Vec<Family>,
    pub dir: PathBuf,
}

impl Read {
    /// The name of this layer among the levels of an entry.
    pub(crate) fn level(&self) -> String {
        let kind = match self.layer.kind {
            Kind::Own => "own",
            Kind::Client => "client",
            Kind::Campaign => "campaign",
            Kind::Document => "document",
        };
        format!(
            "{kind}/{}",
            self.layer.name.as_deref().unwrap_or(&self.layer.source)
        )
    }
}

impl Above {
    /// Reads the named layers, bottom first. Of a folder's `styles/` only the
    /// part of `style` is read.
    pub(crate) fn read(&self, style: Option<&str>) -> Result<Vec<Read>> {
        let mut layers = Vec::new();
        if let Some(dir) = &self.client {
            layers.push(folder(Kind::Client, dir, style)?);
        }
        if let Some(path) = &self.campaign {
            layers.push(if path.is_dir() {
                folder(Kind::Campaign, path, style)?
            } else {
                file(Kind::Campaign, path)?
            });
        }
        if let Some(path) = &self.document {
            layers.push(file(Kind::Document, path)?);
        }
        Ok(layers)
    }
}

/// The name of the file, without the way to it.
fn name(path: &Path) -> String {
    path.canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// The name a client or campaign layer was asked by; no other layer has one.
fn asked_name(kind: Kind, path: &Path) -> Option<String> {
    matches!(kind, Kind::Client | Kind::Campaign)
        .then(|| path.file_name()?.to_str().map(str::to_owned))
        .flatten()
}

/// The base of a piece plus the asked style's part.
pub(crate) fn part_for(piece: shape::Piece, style: Option<&str>) -> Part {
    let asked = style.and_then(|s| piece.styles.get(s));
    let mut part = piece.base;
    if let Some(asked) = asked {
        // A key set in both has been refused with the piece.
        part.rules.merge(&asked.rules, "");
        part.context.extend(asked.context.iter().cloned());
        part.exemplars.extend(asked.exemplars.iter().cloned());
    }
    part
}

/// Extracted fields of a `Part` for `door::Loaded`.
pub(crate) struct PartLike {
    pub rules: Map<String, Value>,
    pub context: Vec<Text>,
    pub exemplars: Vec<Exemplar>,
}

impl PartLike {
    pub fn empty() -> Self {
        Self {
            rules: Map::new(),
            context: Vec::new(),
            exemplars: Vec::new(),
        }
    }
}

impl From<Part> for PartLike {
    fn from(part: Part) -> Self {
        Self {
            rules: part.rules.object(),
            context: part.context,
            exemplars: part.exemplars,
        }
    }
}

fn folder(kind: Kind, dir: &Path, style: Option<&str>) -> Result<Read> {
    let checkout = Checkout::open_folder(dir)?;
    let source = checkout.repository()?;
    let asked = style.map(|s| format!("styles/{s}/"));
    let entries = tree::from_commit_parts(&checkout, &["entries"], |_| true)?;
    let shelf = files::read_shelf(&checkout)?;
    let mut held = Vec::new();
    for name in shape::PIECE_FOLDERS
        .into_iter()
        .chain(["entries", files::SHELF])
    {
        if !checkout.list(&[name])?.is_empty() {
            held.push(name);
        }
    }
    let piece = if shape::only_described(|name| held.contains(&name)) {
        shape::Piece::default()
    } else {
        let tree = tree::from_commit(&checkout, |path| {
            !path.starts_with("styles/") || asked.as_ref().is_some_and(|a| path.starts_with(a))
        })?;
        let (piece, faults) = shape::parse(&tree);
        shape::refuse(&source, faults)?;
        piece
    };
    let part = part_for(piece, style);
    Ok(Read {
        layer: Layer {
            kind,
            source,
            name: asked_name(kind, dir),
            commit: Some(checkout.commit),
            path: Some(checkout.path),
            digest: None,
            context: part.context,
            exemplars: part.exemplars,
        },
        rules: part.rules,
        entries: Some(entries),
        shelf,
        dir: dir.to_owned(),
    })
}

/// Checks the `fonts/` and `entries/` of a client's or campaign's folder as they are on disk now,
/// the entries by the forms of the categories in `pieces`.
pub fn check_entries(dir: &Path, pieces: Option<&Path>) -> Result<()> {
    let scan = tree::from_folder_parts(dir, &["entries", files::SHELF])?;
    let mut faults = Vec::new();
    files::parse_shelf(&scan, &mut faults);
    let named = layout::direct_child_dirs(&scan, "entries/");
    if !named.is_empty() {
        let pieces = pieces.ok_or_else(|| {
            Refusal::invalid(format!(
                "{}: entries/ is checked by the forms of the categories; name their folder with --pieces",
                dir.display()
            ))
        })?;
        for category in named {
            let form = layout::read_folder(&layout::find_category_dir(pieces, &category)?)?.form;
            faults.extend(layout::parse_above(&scan, &form).1);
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

/// A file of overrides: a TOML or JSON table of rule keys, nothing else.
fn file(kind: Kind, path: &Path) -> Result<Read> {
    let source = name(path);
    if path.is_dir() {
        return Err(Refusal::invalid(format!(
            "{source}: a folder; overrides are a file"
        )));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        let text = format!("{}: {e}", path.display());
        if e.kind() == std::io::ErrorKind::NotFound {
            Refusal::not_found(text)
        } else {
            Refusal::unavailable(text)
        }
    })?;
    let invalid = |why: &str| Refusal::invalid(format!("{source}: {why}"));
    let text = std::str::from_utf8(&bytes).map_err(|_| invalid("not UTF-8 text"))?;
    let (rules, faults) = match path.extension().and_then(|e| e.to_str()) {
        Some("toml") => Rules::from_toml(text, &source),
        Some("json") => match serde_json::from_str(text) {
            Ok(Once(Value::Object(object))) => Rules::from_json(&object, &source),
            Ok(_) => return Err(invalid("not a JSON object")),
            Err(error) => return Err(invalid(&format!("not a JSON object: {error}"))),
        },
        _ => return Err(invalid("overrides are a .toml or a .json file")),
    };
    if !faults.is_empty() {
        return Err(Refusal::invalid(faults.join("; ")));
    }
    Ok(Read {
        layer: Layer {
            kind,
            source,
            name: asked_name(kind, path),
            commit: None,
            path: None,
            digest: Some(shape::digest(&bytes)),
            context: Vec::new(),
            exemplars: Vec::new(),
        },
        rules,
        entries: None,
        shelf: Vec::new(),
        dir: PathBuf::new(),
    })
}

/// A JSON value in which no object gives a key twice; `Value` itself would keep
/// the last one and say nothing.
struct Once(Value);

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(from: D) -> std::result::Result<Once, D::Error> {
        from.deserialize_any(OnceVisitor).map(Once)
    }
}

struct OnceVisitor;

impl<'de> Visitor<'de> for OnceVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_i64<E>(self, value: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_u64<E>(self, value: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_f64<E>(self, value: f64) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_str<E>(self, value: &str) -> std::result::Result<Value, E> {
        Ok(Value::from(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut items = Vec::new();
        while let Some(Once(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let Once(value) = map.next_value()?;
            if object.insert(key.clone(), value).is_some() {
                return Err(A::Error::custom(format!("the key {key:?} twice")));
            }
        }
        Ok(Value::Object(object))
    }
}

fn clears(value: &Value) -> bool {
    match value {
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// The keys of the layers laid so far, each with the layer that set it.
#[derive(Default)]
pub(crate) struct Stack(BTreeMap<Vec<String>, (Value, Origin)>);

impl Stack {
    /// Lays the keys of one layer on top. A key replaces whatever was at it,
    /// below it or above it on its path; an empty value only removes what was
    /// at it and below it.
    pub fn lay(&mut self, rules: &Rules, origin: &Origin) {
        for (path, value) in rules.keys() {
            self.0.retain(|key, _| !key.starts_with(path));
            if !clears(value) {
                for above in 1..path.len() {
                    self.0.remove(&path[..above]);
                }
                self.0.insert(path.clone(), (value.clone(), origin.clone()));
            }
        }
    }

    /// The merged rules and, per key, the layer that set it.
    pub fn finish(self) -> (Map<String, Value>, BTreeMap<String, Origin>) {
        let mut rules = Map::new();
        let mut provenance = BTreeMap::new();
        for (path, (value, origin)) in self.0 {
            shape::insert(&mut rules, &path, &value);
            provenance.insert(dotted(&path), origin);
        }
        (rules, provenance)
    }
}

/// The key path as TOML writes it: joined by dots, a segment quoted when it is
/// not a bare key.
fn dotted(path: &[String]) -> String {
    path.iter()
        .map(|segment| {
            let bare = !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if bare {
                segment.clone()
            } else {
                Value::from(segment.as_str()).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}
