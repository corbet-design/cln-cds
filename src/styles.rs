//! The style catalogue: one file per style, `styles/<style>.toml`.
//!
//! A style is the unit under which starting material is filed. The catalogue
//! says what a style is; the design pieces carry its rules, words and
//! exemplars under `styles/<style>/`.

use crate::git::Checkout;
use crate::tree::{self, Node};
use crate::{Refusal, Result, check_contract, is_name, is_plain_name, layout};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The catalogue of the commit this program was built from. Empty until a style is
/// named. `styles/` and this list are compared by a test, so a new file there has to
/// be added here as well.
const BUILT_IN: [(&str, &str); 0] = [];

/// Every kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Every {
    #[serde(rename = "*")]
    Star,
}

/// The kinds a style is for: a list, or `"*"`. A listed kind also covers the
/// kinds below it (`image` covers `image.photo`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Kinds {
    Every(Every),
    Listed(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Draft wording, not yet approved.
    Draft,
    Agreed,
}

/// One style.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Style {
    #[schemars(extend("const" = 1))]
    pub contract: u32,
    /// The name of the file, without `.toml`.
    pub id: String,
    /// What the style is, in words.
    pub intent: String,
    pub kinds: Kinds,
    /// Design pieces listed for this style (informational only; ignored by `cds door` and `cds check`).
    pub pieces: Vec<String>,
    pub state: State,
    /// Other styles whose `[entries]` this style inherits (later wins; own `[entries]` wins over all).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<String>,
    /// Entries named by category (`category = "path + shared"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<String, String>,
}

impl Style {
    /// Reads and checks the file of the style `id`.
    pub fn parse(id: &str, source: &str) -> Result<Style> {
        let what = format!("styles/{id}.toml");
        let style: Style = toml::from_str(source)
            .map_err(|e| Refusal::invalid(format!("{what}: {}", e.message())))?;
        check_contract(style.contract, &what)?;
        if style.id != id || !is_name(id) {
            return Err(Refusal::invalid(format!(
                "{what}: id {:?} is not the file's name, in lowercase",
                style.id
            )));
        }
        if style.intent.trim().is_empty() {
            return Err(Refusal::invalid(format!("{what}: no intent")));
        }
        for inc in &style.include {
            if !is_name(inc) {
                return Err(Refusal::invalid(format!(
                    "{what}: include: {inc:?} is not a style id"
                )));
            }
            if inc == id {
                return Err(Refusal::invalid(format!(
                    "{what}: circular include of {id}"
                )));
            }
        }
        for (category, expr) in &style.entries {
            if !is_plain_name(category) {
                return Err(Refusal::invalid(format!(
                    "{what}: entries: {category:?} is not a category"
                )));
            }
            layout::parse_expr(expr).map_err(|e| {
                Refusal::invalid(format!("{what}: entries.{category}: {}", e.reason))
            })?;
        }
        Ok(style)
    }

    /// Whether the style is for `kind`.
    pub fn covers(&self, kind: &str) -> bool {
        match &self.kinds {
            Kinds::Every(_) => true,
            Kinds::Listed(kinds) => kinds.iter().any(|k| {
                kind.strip_prefix(k.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            }),
        }
    }
}

/// Resolves `id`'s `[entries]` across its `include` chain, refusing circles.
pub(crate) fn resolve_entries<F>(id: &str, mut load: F) -> Result<(Style, BTreeMap<String, String>)>
where
    F: FnMut(&str) -> Result<Style>,
{
    fn visit<F>(
        id: &str,
        load: &mut F,
        visiting: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
    ) -> Result<(Style, BTreeMap<String, String>)>
    where
        F: FnMut(&str) -> Result<Style>,
    {
        if visiting.iter().any(|v| v == id) {
            return Err(Refusal::invalid(format!(
                "style {id}: circular include ({} -> {id})",
                visiting.join(" -> ")
            )));
        }
        visiting.push(id.to_owned());
        let style = load(id)?;
        let mut merged = BTreeMap::new();
        for inc in &style.include {
            let (_, inc_entries) = visit(inc, load, visiting, seen)?;
            for (cat, expr) in inc_entries {
                merged.insert(cat, expr);
            }
        }
        for (cat, expr) in &style.entries {
            merged.insert(cat.clone(), expr.clone());
        }
        visiting.pop();
        seen.insert(id.to_owned());
        Ok((style, merged))
    }

    let mut visiting = Vec::new();
    let mut seen = BTreeSet::new();
    visit(id, &mut load, &mut visiting, &mut seen)
}

/// All styles by id.
#[derive(Clone, Debug, Default)]
pub struct Catalogue(BTreeMap<String, Style>);

impl Catalogue {
    /// The catalogue built into this program.
    pub fn built_in() -> Result<Catalogue> {
        let mut styles = BTreeMap::new();
        for (id, source) in BUILT_IN {
            styles.insert(id.to_owned(), Style::parse(id, source)?);
        }
        validate_includes(&styles)?;
        Ok(Catalogue(styles))
    }

    /// The catalogue of the `*.toml` files of a folder.
    pub fn read(dir: &Path) -> Result<Catalogue> {
        let failed = |e: std::io::Error| {
            let text = format!("{}: {e}", dir.display());
            if e.kind() == std::io::ErrorKind::NotFound {
                Refusal::not_found(text)
            } else {
                Refusal::unavailable(text)
            }
        };
        let mut styles = BTreeMap::new();
        for entry in std::fs::read_dir(dir).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            let id = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let source = std::fs::read_to_string(&path).map_err(failed)?;
            styles.insert(id.clone(), Style::parse(&id, &source)?);
        }
        validate_includes(&styles)?;
        Ok(Catalogue(styles))
    }

    /// The catalogue read from `styles/*.toml` in a git checkout's `HEAD`.
    pub(crate) fn read_commit(checkout: &Checkout) -> Result<Catalogue> {
        let scan = tree::from_commit_parts(checkout, &["styles"], |_| true)?;
        let mut styles = BTreeMap::new();
        for (path, node) in scan.tree.range("styles/".to_owned()..) {
            let Some(rest) = path.strip_prefix("styles/") else {
                break;
            };
            if rest.contains('/') {
                continue;
            }
            match node {
                Node::Symlink => {
                    return Err(Refusal::invalid(format!("{path}: a symbolic link")));
                }
                Node::Other => {
                    return Err(Refusal::invalid(format!("{path}: not a plain file")));
                }
                Node::File(bytes) => {
                    let Some(id) = rest.strip_suffix(".toml") else {
                        continue;
                    };
                    let source = std::str::from_utf8(bytes)
                        .map_err(|_| Refusal::invalid(format!("{path}: not UTF-8")))?;
                    styles.insert(id.to_owned(), Style::parse(id, source)?);
                }
            }
        }
        validate_includes(&styles)?;
        Ok(Catalogue(styles))
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    pub fn get(&self, id: &str) -> Option<&Style> {
        self.0.get(id)
    }

    pub fn styles(&self) -> impl Iterator<Item = &Style> {
        self.0.values()
    }
}

fn validate_includes(styles: &BTreeMap<String, Style>) -> Result<()> {
    for id in styles.keys() {
        let _ = resolve_entries(id, |name| {
            styles.get(name).cloned().ok_or_else(|| {
                Refusal::invalid(format!("style {id:?}: includes unknown style {name:?}"))
            })
        })?;
    }
    Ok(())
}
