//! The door: which design applies to a request.
//!
//! `pieces` is a folder with one git checkout per piece, named by the piece.
//! `cdsa` holds the loading declaration, `cds` the style catalogue. Everything
//! is read from the `HEAD` commit of its checkout, so a bundle names exactly
//! what it was made from. A client's design, a campaign and the document are
//! laid on top ([`crate::layers`]).

use crate::files::{self, EntryFile, Font, Shelved, WithoutFile};
use crate::git::Checkout;
use crate::layers::{self, Above, Kind, Layer, Origin, Stack};
use crate::layout::{
    self, EntryState, Fallback, ResolvedField, ResolvedPart, ShowExample, ShowWords, USUAL,
};
use crate::loading::{DECLARATION, KindsUsual, Loading};
use crate::shape::{self, Exemplar, Rules, Text};
use crate::styles::{self, Style};
use crate::{CONTRACT, Refusal, Result, is_name, is_plain_name, tree};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;

/// What was asked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Query {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Repeated as asked; no design preset format exists yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
}

/// The commit of a checkout the answer was read from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pin {
    pub piece: String,
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: String,
}

/// What one piece says about the request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Loaded {
    pub piece: String,
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: String,
    /// The piece's rule files merged, the asked style's included.
    pub rules: Map<String, Value>,
    pub context: Vec<Text>,
    pub exemplars: Vec<Exemplar>,
}

/// The asked style.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Chosen {
    pub id: String,
    /// Of the catalogue's checkout.
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: String,
    pub intent: String,
}

/// One resolved category entry included in the bundle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoadedEntry {
    /// The category repository name, e.g. `cdsv`.
    pub piece: String,
    /// The `HEAD` commit of that repository the entry was read from.
    #[schemars(regex(pattern = r"^[0-9a-f]{40,64}$"))]
    pub commit: String,
    /// `sha256:` digest of the resolved entry.
    #[schemars(regex(pattern = r"^sha256:[0-9a-f]{64}$"))]
    pub digest: String,
    pub asked: String,
    pub resolved: String,
    pub about: String,
    pub state: EntryState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallbacks: Vec<Fallback>,
    pub fields: Vec<ResolvedField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ResolvedPart>,
    pub words: Vec<ShowWords>,
    pub examples: Vec<ShowExample>,
    /// What the entry keeps in `files/`: a brand's logo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<EntryFile>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub references: BTreeMap<String, LoadedEntry>,
}

/// The answer of the door.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bundle {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    pub query: Query,
    /// The declaration that chose the pieces.
    pub loading: Pin,
    /// The stack, bottom first: own pieces, then what the request lays on top.
    pub layers: Vec<Layer>,
    pub pieces: Vec<Loaded>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Chosen>,
    /// The rules of all layers merged.
    pub rules: Map<String, Value>,
    /// For every merged key (as TOML writes it, `a.b`) the layer that set it.
    pub provenance: BTreeMap<String, Origin>,
    /// Resolved entries from the style and `--entry`, keyed by category.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, LoadedEntry>,
    /// What counts for a field that nothing above sets, by category and field.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub usual: layout::Values,
    /// What of it differs on a dark ground.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub usual_dark: layout::Values,
    /// The fonts that the faces of the design name, chosen or usual.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<Font>,
    /// Families that are named and that no shelf holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts_without_file: Vec<WithoutFile>,
}

/// Answers a query from the checkouts in `pieces`.
pub fn ask(pieces: &Path, query: Query, above: &Above) -> Result<Bundle> {
    ask_with_entries(pieces, query, above, &BTreeMap::new())
}

/// Answers a query from `pieces`, adding `--entry` selections on top of the style's `[entries]`.
pub fn ask_with_entries(
    pieces: &Path,
    query: Query,
    above: &Above,
    cli_entries: &BTreeMap<String, String>,
) -> Result<Bundle> {
    ask_with_files(pieces, query, above, cli_entries, None)
}

/// Like [`ask_with_entries`], and with `files_to` also puts the files of the design there: those
/// of the entries in `files/<category>/`, the fonts and their licences in `fonts/<folder>/`.
pub fn ask_with_files(
    pieces: &Path,
    query: Query,
    above: &Above,
    cli_entries: &BTreeMap<String, String>,
    files_to: Option<&Path>,
) -> Result<Bundle> {
    if let Some(dir) = files_to {
        files::want_empty(dir)?;
    }
    if !is_name(&query.kind) {
        return Err(Refusal::invalid(format!("{:?} is not a kind", query.kind)));
    }
    let (style_id, style_sublevel) = match query.style.as_deref() {
        Some(raw) => match raw.split_once('/') {
            Some((id, sub)) => {
                if !is_name(id) || sub.is_empty() || !sub.split('/').all(is_plain_name) {
                    return Err(Refusal::invalid(format!("{raw:?} is not a style id")));
                }
                (Some(id), Some(sub))
            }
            None => {
                if !is_name(raw) {
                    return Err(Refusal::invalid(format!("{raw:?} is not a style id")));
                }
                (Some(raw), None)
            }
        },
        None => (None, None),
    };
    if query.preset.as_deref().is_some_and(|p| p.trim().is_empty()) {
        return Err(Refusal::invalid("an empty preset"));
    }
    for (category, expr) in cli_entries {
        if !is_plain_name(category) {
            return Err(Refusal::invalid(format!("{category:?} is not a category")));
        }
        layout::parse_wanted(expr)?;
    }

    let agents = Checkout::open(&crate::piece_dir(pieces, "cdsa"))?;
    let loading = Loading::parse(&agents.text(DECLARATION)?)?;
    let row = loading
        .row(&query.kind)
        .ok_or_else(|| Refusal::not_found(format!("no generator takes the kind {}", query.kind)))?;

    let of_kinds = if agents.list(&[USUAL])?.is_empty() {
        KindsUsual::default()
    } else {
        KindsUsual::parse(&agents.text(USUAL)?, &loading)?
    };

    let (style, mut style_entries) = match style_id {
        Some(id) => {
            let (chosen, entries) = chosen(pieces, id, &query.kind)?;
            (Some(chosen), entries)
        }
        None => (None, BTreeMap::new()),
    };
    if let Some(sub) = style_sublevel {
        for expr in style_entries.values_mut() {
            *expr = append_style_sublevel(expr, sub)?;
        }
    }

    let mut wanted_entries = style_entries;
    for (category, expr) in cli_entries {
        wanted_entries.insert(category.clone(), expr.clone());
    }

    let asked = style.as_ref().map(|s| s.id.as_str());
    // Own pieces are the bottom of the stack; among them a key has one
    // setting.
    let mut own = Rules::default();
    let mut stack = Stack::default();
    let mut layers = Vec::new();
    let mut loaded = Vec::new();
    let mut usuals = Vec::new();
    for name in loading.pieces(row) {
        let checkout = Checkout::open(&crate::piece_dir(pieces, name))?;
        let part = if layout::has_form_in_commit(&checkout)? {
            let category = layout::read_commit(&checkout)?;
            // The row begins with the piece of the generator's own medium.
            let medium = row.pieces.first().is_some_and(|first| first == name);
            usuals.push((medium, category.form.category, category.usual));
            layers::PartLike::empty()
        } else {
            let (piece, faults) = shape::parse(&tree::from_commit(&checkout, |_| true)?);
            shape::refuse(name, faults)?;
            // Only the piece itself and the asked style: never another style.
            let part = layers::part_for(piece, asked);
            if let Some(clash) = own.merge(&part.rules, name).first() {
                return Err(Refusal::conflict(format!(
                    "{}; own pieces may not override each other",
                    clash.message()
                )));
            }
            stack.lay(
                &part.rules,
                &Origin {
                    layer: Kind::Own,
                    source: name.to_owned(),
                },
            );
            layers::PartLike::from(part)
        };
        layers.push(Layer {
            kind: Kind::Own,
            source: name.to_owned(),
            name: None,
            commit: Some(checkout.commit.clone()),
            path: None,
            digest: None,
            context: Vec::new(),
            exemplars: Vec::new(),
        });
        loaded.push(Loaded {
            piece: name.to_owned(),
            commit: checkout.commit,
            rules: part.rules,
            context: part.context,
            exemplars: part.exemplars,
        });
    }
    let uppers = above.read(asked)?;
    let entries = resolve_entries(pieces, &wanted_entries, &uppers)?;
    // The highest layer's shelf counts first.
    let mut shelves: Vec<Shelved> = Vec::new();
    for upper in uppers.iter().rev() {
        shelves.extend(upper.shelf.iter().map(|family| Shelved {
            level: upper.level(),
            repository: upper.dir.clone(),
            family: family.clone(),
        }));
    }
    for upper in uppers {
        stack.lay(
            &upper.rules,
            &Origin {
                layer: upper.layer.kind,
                source: upper.layer.source.clone(),
            },
        );
        layers.push(upper.layer);
    }

    let (rules, provenance) = stack.finish();
    let mut usual_values = usual(
        usuals
            .iter()
            .map(|(medium, own, u)| (*medium, own, &u.values)),
    );
    for wants in of_kinds.of(&query.kind) {
        lay(&mut usual_values, wants);
    }
    let usual_dark = usual(
        usuals
            .iter()
            .map(|(medium, own, u)| (*medium, own, &u.dark)),
    );

    let described = described(&entries);
    let checkouts = if described.is_empty() && usual_values.is_empty() {
        BTreeMap::new()
    } else {
        layout::category_checkouts(pieces)?
    };
    let faces = files::wanted(&checkouts, &described, &usual_values)?;
    if !faces.is_empty() {
        shelves.extend(own_shelves(&checkouts)?);
    }
    let (fonts, fonts_without_file) = files::resolve(&faces, &shelves);
    if let Some(dir) = files_to {
        // Every repository an entry's files can have been read from.
        let mut others = Vec::new();
        let trials = pieces.join(layout::TRIALS_PIECE);
        if trials.join(".git").exists() {
            others.push(Checkout::open(&trials)?);
        }
        for folder in [&above.client, &above.campaign].into_iter().flatten() {
            if folder.is_dir() {
                others.push(Checkout::open_folder(folder)?);
            }
        }
        let repositories: Vec<&Checkout> = checkouts
            .values()
            .map(|(_, checkout)| checkout)
            .chain(&others)
            .collect();
        files::put(dir, &described, &repositories, &fonts, &shelves)?;
    }
    drop(described);

    Ok(Bundle {
        contract: CONTRACT,
        query,
        loading: Pin {
            piece: "cdsa".to_owned(),
            commit: agents.commit,
        },
        layers,
        pieces: loaded,
        style,
        rules,
        provenance,
        entries,
        usual: usual_values,
        usual_dark,
        fonts,
        fonts_without_file,
    })
}

/// The shelves of the category repositories. Between them a family is held once.
fn own_shelves(checkouts: &BTreeMap<String, (String, Checkout)>) -> Result<Vec<Shelved>> {
    let mut out: Vec<Shelved> = Vec::new();
    for (piece, checkout) in checkouts.values() {
        for family in files::read_shelf(checkout)? {
            // Our shelves count as one: a family is held once, and one family stands for a name.
            let twice = family.font.stands_for.iter().find_map(|stood| {
                out.iter()
                    .find(|s| s.family.font.stands_for.contains(stood))
                    .filter(|s| s.level != format!("own/{piece}"))
                    .map(|s| (stood, s.level.trim_start_matches("own/").to_owned()))
            });
            if let Some((stood, other)) = twice {
                return Err(Refusal::conflict(format!(
                    "{stood:?} is stood for on the shelf of {other} and by {piece}/{}",
                    family.path
                )));
            }
            let name = &family.font.family;
            if let Some(other) = out.iter().find(|s| s.family.font.family == *name) {
                return Err(Refusal::conflict(format!(
                    "the font family {name:?} is held by {} and by {piece}/{}",
                    other.level.trim_start_matches("own/"),
                    family.path
                )));
            }
            out.push(Shelved {
                level: format!("own/{piece}"),
                repository: checkout.dir().to_owned(),
                family,
            });
        }
    }
    Ok(out)
}

/// The description that counts in each category: the door's own entry, else the one another entry
/// refers to. A page that names a look takes that look's colours and fonts from there. As
/// generators read a design, an entry of the door's takes the place of one referred to, and the
/// nearer reference that of one further off.
pub(crate) fn described(entries: &BTreeMap<String, LoadedEntry>) -> BTreeMap<&str, &LoadedEntry> {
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

/// The category of a reference, which is keyed `<category>/<path asked>`.
pub(crate) fn category_of(reference: &str) -> &str {
    reference
        .split_once('/')
        .map_or(reference, |(category, _)| category)
}

/// Lays these values over those.
fn lay(under: &mut layout::Values, over: &layout::Values) {
    for (category, fields) in over {
        under
            .entry(category.clone())
            .or_default()
            .extend(fields.clone());
    }
}

/// Lays the usual values of the loaded categories together. Every category says its own; only the
/// one of the generator's medium also says what its works want of the others, and that wins.
fn usual<'a>(
    categories: impl Iterator<Item = (bool, &'a String, &'a layout::Values)>,
) -> layout::Values {
    let mut out = layout::Values::new();
    let mut medium_wants = Vec::new();
    for (medium, own, values) in categories {
        for (category, fields) in values {
            if category == own {
                out.entry(category.clone())
                    .or_default()
                    .extend(fields.clone());
            } else if medium {
                medium_wants.push((category, fields));
            }
        }
    }
    for (category, fields) in medium_wants {
        out.entry(category.clone())
            .or_default()
            .extend(fields.clone());
    }
    out
}

/// Resolves the chosen entries. What a client or a campaign decides in a category lies on top; in a
/// category nobody chose an entry for, it is the whole description.
fn resolve_entries(
    pieces: &Path,
    chosen: &BTreeMap<String, String>,
    uppers: &[layers::Read],
) -> Result<BTreeMap<String, LoadedEntry>> {
    let mut wanted = chosen.clone();
    for upper in uppers {
        for category in upper
            .entries
            .iter()
            .flat_map(|scan| layout::direct_child_dirs(scan, "entries/"))
        {
            wanted.entry(category).or_default();
        }
    }
    let mut out = BTreeMap::new();
    if wanted.is_empty() {
        return Ok(out);
    }
    let checkouts = layout::category_checkouts(pieces)?;
    let mut cache: BTreeMap<String, (String, String, layout::Category)> = BTreeMap::new();
    let mut pieces_by_cat = BTreeMap::new();
    for (cat_name, (piece, checkout)) in &checkouts {
        pieces_by_cat.insert(cat_name.clone(), piece.clone());
        let commit = checkout.commit.clone();
        // Only parse referenced categories lazily when requested.
        let _ = (commit, pieces_by_cat.get(cat_name));
    }

    for (category, expr) in &wanted {
        let mut load = |cat_name: &str| -> Result<(layout::Category, Option<String>)> {
            if let Some((_, commit, cat)) = cache.get(cat_name) {
                return Ok((cat.clone(), Some(commit.clone())));
            }
            let Some((piece, checkout)) = checkouts.get(cat_name) else {
                let available = if checkouts.is_empty() {
                    "none".to_owned()
                } else {
                    checkouts.keys().cloned().collect::<Vec<_>>().join(", ")
                };
                return Err(Refusal::not_found(format!(
                    "no category {cat_name:?} in {} (categories: {available})",
                    pieces.display()
                )));
            };
            let mut cat = layout::read_commit(checkout)?;
            for upper in uppers {
                let Some(scan) = &upper.entries else { continue };
                if !scan.dirs.contains(&format!("entries/{cat_name}")) {
                    continue;
                }
                let (node, faults) = layout::parse_above(scan, &cat.form);
                layout::refuse_known(&upper.level(), faults)?;
                cat.above.extend(node.map(|node| (upper.level(), node)));
            }
            cache.insert(
                cat_name.to_owned(),
                (piece.clone(), checkout.commit.clone(), cat.clone()),
            );
            Ok((cat, Some(checkout.commit.clone())))
        };
        let (mut root_cat, mut root_commit) = load(category)?;
        let trial = match expr.as_str() {
            "" => None,
            expr => layout::parse_wanted(expr)?.trial,
        };
        if let Some(trial) = &trial {
            let checkout = Checkout::open(&pieces.join(layout::TRIALS_PIECE))?;
            let scan =
                crate::tree::from_commit_parts(&checkout, &[&trial.folder(category)], |_| true)?;
            trial.put_into(&mut root_cat, &scan)?;
            root_commit = Some(checkout.commit);
        }
        let mut stack = Vec::new();
        let (resolved, _) =
            layout::resolve_graph(&root_cat, expr, root_commit, &mut load, &mut stack)?;
        let mut entry = to_loaded_entry(resolved, &pieces_by_cat);
        if trial.is_some() {
            // Piece and commit say where the description lies, so that a work can be traced back
            // to the experiment and not to the category it might enter one day.
            entry.piece = layout::TRIALS_PIECE.to_owned();
        }
        out.insert(category.clone(), entry);
    }
    Ok(out)
}

fn to_loaded_entry(
    show: layout::ShowReport,
    pieces_by_cat: &BTreeMap<String, String>,
) -> LoadedEntry {
    let digest = layout::show_digest(&show);
    let piece = pieces_by_cat
        .get(&show.category)
        .cloned()
        .unwrap_or_default();
    let commit = show.commit.unwrap_or_default();
    let references = show
        .references
        .into_iter()
        .map(|(k, child)| (k, to_loaded_entry(child, pieces_by_cat)))
        .collect();
    LoadedEntry {
        piece,
        commit,
        digest,
        asked: show.asked,
        resolved: show.resolved,
        about: show.about,
        state: show.state,
        fallbacks: show.fallbacks,
        fields: show.fields,
        parts: show.parts,
        words: show.words,
        examples: show.examples,
        files: show.files,
        references,
    }
}

fn chosen(pieces: &Path, id: &str, kind: &str) -> Result<(Chosen, BTreeMap<String, String>)> {
    let root = Checkout::open(&crate::piece_dir(pieces, "cds"))?;
    let (style, entries) = styles::resolve_entries(id, |name| {
        Style::parse(name, &root.text(&format!("styles/{name}.toml"))?)
    })?;
    if !style.covers(kind) {
        return Err(Refusal::invalid(format!(
            "the style {id} is not for the kind {kind}"
        )));
    }
    Ok((
        Chosen {
            id: style.id,
            commit: root.commit,
            intent: style.intent,
        },
        entries,
    ))
}

fn append_style_sublevel(expr_str: &str, sublevel: &str) -> Result<String> {
    let parsed = layout::parse_expr(expr_str)?;
    let mut out = format!("{}/{sublevel}", parsed.path.join("/"));
    for s in parsed.shared {
        out.push_str(" + ");
        out.push_str(&s.join("/"));
    }
    Ok(out)
}
