//! The loading declaration, `cdsa/loading.toml`: per generator letter the
//! design pieces it loads. `LOADING.md` is rendered from it.

use crate::layout::{self, USUAL, Values};
use crate::{Refusal, Result, check_contract, is_name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

pub const DECLARATION: &str = "loading.toml";
pub const RENDERED: &str = "LOADING.md";

/// Where a row comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// Confirmed by the project owner for the pieces in `covers`.
    Owner,
    /// Nobody but its writer has decided it.
    Proposal,
}

/// One generator letter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    #[schemars(regex(pattern = r"^[a-z]$"))]
    pub letter: String,
    /// The letter's meaning.
    pub meaning: String,
    /// The kinds this generator takes; a kind also covers those below it.
    /// None: the letter is not a generator and loads nothing.
    pub kinds: Vec<String>,
    /// Besides the pieces of `always`.
    pub pieces: Vec<String>,
    pub source: Source,
    /// The pieces covered by the confirmation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<String>,
    /// Confirmation wording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Where the wording is recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Loading {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    /// The pieces every generator loads.
    pub always: Vec<String>,
    /// Markdown above the table.
    pub intro: String,
    /// Markdown below the table.
    pub outro: String,
    pub rows: Vec<Row>,
}

/// `usual.toml` of `cdsa`: what the works of one kind want instead, by kind, category and field.
///
/// A medium can hold works that are read differently: a printed page and a blog are both pages, and
/// paper is read closer than a screen. A kind also covers those below it, and the longer name counts
/// more. The file is optional; an older `cds` passes it over.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
pub struct KindsUsual {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    #[serde(flatten)]
    pub kinds: BTreeMap<String, Values>,
}

impl KindsUsual {
    /// Reads the file; every kind in it must be one that a generator takes.
    pub fn parse(source: &str, loading: &Loading) -> Result<KindsUsual> {
        let read: KindsUsual = toml::from_str(source).map_err(|e| {
            let why = e.message().lines().next().unwrap_or_default();
            Refusal::invalid(format!("cdsa: {USUAL}: {why}"))
        })?;
        check_contract(read.contract, USUAL)?;
        match read.kinds.keys().find(|kind| loading.row(kind).is_none()) {
            Some(kind) => Err(Refusal::invalid(format!(
                "cdsa: {USUAL}: no generator takes the kind {kind}"
            ))),
            None => Ok(read),
        }
    }

    /// What works of `kind` want, the shorter names first.
    pub fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Values> {
        // The names of a map come sorted, and a name sorts before those that begin with it.
        self.kinds
            .iter()
            .filter(|(name, _)| covers(name, kind))
            .map(|(_, values)| values)
    }
}

/// Whether the kind `name` is `kind` or lies above it.
fn covers(name: &str, kind: &str) -> bool {
    kind.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Why a name cannot be loaded: it is no design piece, or the experiments.
fn unloadable(name: &str) -> Option<String> {
    let piece = name.len() == 4
        && name.starts_with("cds")
        && name.ends_with(|c: char| c.is_ascii_lowercase());
    if !piece {
        Some(format!("{name:?} is not a design piece"))
    } else if name == "cdse" {
        Some("experiments (cdse) are never loaded".to_owned())
    } else {
        None
    }
}

impl Loading {
    /// Reads and checks a declaration.
    pub fn parse(source: &str) -> Result<Loading> {
        let loading: Loading = toml::from_str(source)
            .map_err(|e| Refusal::invalid(format!("{DECLARATION}: {}", e.message())))?;
        loading.check()?;
        Ok(loading)
    }

    fn check(&self) -> Result<()> {
        check_contract(self.contract, DECLARATION)?;
        let mut faults = Vec::new();
        if !self.always.iter().any(|p| p == "cdsb") {
            faults.push("always: the brand piece cdsb is missing".to_owned());
        }
        // A name is also a folder below the pieces: nothing else may pass.
        let mut always = BTreeSet::new();
        for piece in &self.always {
            if let Some(why) = unloadable(piece) {
                faults.push(format!("always: {why}"));
            } else if !always.insert(piece) {
                faults.push(format!("always: {piece} is named twice"));
            }
        }
        let mut letters = BTreeSet::new();
        let mut kinds = BTreeSet::new();
        for row in &self.rows {
            let letter = &row.letter;
            if !letters.insert(letter.as_str()) {
                faults.push(format!("letter {letter} has two rows"));
            }
            for kind in &row.kinds {
                if !is_name(kind) {
                    faults.push(format!("letter {letter}: {kind:?} is not a kind"));
                } else if !kinds.insert(kind.as_str()) {
                    faults.push(format!("letter {letter}: kind {kind} is taken twice"));
                }
            }
            if row.kinds.is_empty() && !row.pieces.is_empty() {
                faults.push(format!("letter {letter}: takes no kind but loads pieces"));
            }
            let mut pieces = BTreeSet::new();
            for piece in &row.pieces {
                if let Some(why) = unloadable(piece) {
                    faults.push(format!("letter {letter}: {why}"));
                } else if !pieces.insert(piece) || self.always.contains(piece) {
                    faults.push(format!("letter {letter}: {piece} is named twice"));
                }
            }
            let words = row.words.as_deref().is_some_and(|w| !w.trim().is_empty());
            match row.source {
                Source::Owner if !words || row.covers.is_empty() => faults.push(format!(
                    "letter {letter}: an owner's row gives the words and the pieces they cover"
                )),
                Source::Proposal if words || !row.covers.is_empty() => {
                    faults.push(format!("letter {letter}: a proposal quotes no words"))
                }
                _ => {}
            }
            for piece in &row.covers {
                if !row.pieces.contains(piece) {
                    faults.push(format!(
                        "letter {letter}: covers {piece}, which the row does not load"
                    ));
                }
            }
        }
        let missing: String = ('a'..='z')
            .filter(|c| !letters.contains(c.to_string().as_str()))
            .collect();
        if !missing.is_empty() {
            faults.push(format!("no row for the letters {missing}"));
        }
        if let Some(other) = letters
            .iter()
            .find(|l| l.len() != 1 || !l.starts_with(|c: char| c.is_ascii_lowercase()))
        {
            faults.push(format!("{other:?} is not a letter"));
        }
        if faults.is_empty() {
            Ok(())
        } else {
            Err(Refusal::invalid(format!(
                "{DECLARATION}: {}",
                faults.join("; ")
            )))
        }
    }

    /// The row whose kind is the longest match for `kind`.
    pub fn row(&self, kind: &str) -> Option<&Row> {
        self.rows
            .iter()
            .flat_map(|row| row.kinds.iter().map(move |k| (k, row)))
            .filter(|(k, _)| covers(k, kind))
            .max_by_key(|(k, _)| k.len())
            .map(|(_, row)| row)
    }

    /// The pieces a row loads: those of `always`, then its own.
    pub fn pieces<'a>(&'a self, row: &'a Row) -> impl Iterator<Item = &'a str> {
        self.always.iter().chain(&row.pieces).map(String::as_str)
    }

    /// The text of `LOADING.md`.
    pub fn render(&self) -> String {
        let mut out = String::from(
            "<!-- Generated from loading.toml by `cds loading --cdsa <dir>`. Do not edit. -->\n\
             # Loading: which design pieces a generator loads\n\n",
        );
        let _ = writeln!(out, "{}\n", self.intro.trim());
        out.push_str(
            "## The table\n\n\
             | Letter | Generator | Meaning | Kinds | Design pieces it loads | Source |\n\
             |---|---|---|---|---|---|\n",
        );
        for row in &self.rows {
            let pieces = if row.kinds.is_empty() {
                "none".to_owned()
            } else {
                code_list(self.pieces(row))
            };
            let kinds = if row.kinds.is_empty() {
                "none".to_owned()
            } else {
                code_list(row.kinds.iter().map(String::as_str))
            };
            let mut source = match row.source {
                Source::Proposal => "proposal".to_owned(),
                Source::Owner => {
                    let covers = code_list(row.covers.iter().map(String::as_str));
                    let words = row.words.as_deref().unwrap_or_default();
                    let at = match &row.at {
                        Some(at) => format!(" ({at})"),
                        None => String::new(),
                    };
                    let rest = if row.pieces.len() > row.covers.len() {
                        ". The other pieces: proposal"
                    } else {
                        ""
                    };
                    format!("owner, for {covers}: \"{words}\"{at}{rest}")
                }
            };
            if let Some(note) = &row.note {
                let _ = write!(source, ". {note}");
            }
            let _ = writeln!(
                out,
                "| `{}` | `cgs{}` | {} | {kinds} | {pieces} | {} |",
                row.letter,
                row.letter,
                cell(&row.meaning),
                cell(&source),
            );
        }
        let _ = writeln!(out, "\n{}", self.outro.trim());
        out
    }
}

fn code_list<'a>(items: impl Iterator<Item = &'a str>) -> String {
    items
        .map(|i| format!("`{i}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| {
        let text = format!("{}: {e}", path.display());
        if e.kind() == std::io::ErrorKind::NotFound {
            Refusal::not_found(text)
        } else {
            Refusal::unavailable(text)
        }
    })
}

/// Writes `LOADING.md` of the checkout `cdsa` from its `loading.toml`.
pub fn write(cdsa: &Path) -> Result<()> {
    let loading = Loading::parse(&read(&cdsa.join(DECLARATION))?)?;
    let path = cdsa.join(RENDERED);
    std::fs::write(&path, loading.render())
        .map_err(|e| Refusal::unavailable(format!("{}: {e}", path.display())))
}

/// Refuses (`conflict`) a `LOADING.md` that differs from what `loading.toml`
/// renders, and a `usual.toml` that names what no generator takes. With `pieces` its values are held
/// against the forms of their categories.
pub fn check(cdsa: &Path, pieces: Option<&Path>) -> Result<()> {
    let loading = Loading::parse(&read(&cdsa.join(DECLARATION))?)?;
    if read(&cdsa.join(RENDERED))? != loading.render() {
        return Err(Refusal::conflict(format!(
            "{RENDERED} differs from {DECLARATION}; write it again with `cds loading --cdsa <dir>`"
        )));
    }
    if !cdsa.join(USUAL).exists() {
        return Ok(());
    }
    let usual = KindsUsual::parse(&read(&cdsa.join(USUAL))?, &loading)?;
    let Some(pieces) = pieces else {
        return Ok(());
    };
    let mut faults = Vec::new();
    for (kind, values) in &usual.kinds {
        for (category, values) in values {
            let form = layout::read_folder(&layout::find_category_dir(pieces, category)?)?.form;
            let ctx = format!("{USUAL}: {kind}: {category}");
            layout::check_usual_values(&ctx, values, &form, &mut faults);
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(Refusal::invalid(format!("cdsa: {}", faults.join("; "))))
    }
}
