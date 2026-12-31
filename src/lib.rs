//! The root of the design family.
//!
//! | Module | What |
//! |---|---|
//! | [`shape`] | the shape every design piece follows, and its check |
//! | [`layout`] | the category layout: forms, entries with sublevels, shared entries, examples |
//! | [`loop_check`] | checks (`cdsq`) and reviews (`cdsr`) of the improvement loop |
//! | [`styles`] | the style catalogue, `styles/<style>.toml` |
//! | [`door`] | what a generator asks: which design applies to a request |
//! | [`files`] | what descriptions hold as files: an entry's logos, the shelf of fonts |
//! | [`checks`] | what a finished work is checked against, with what was wanted |
//! | [`layers`] | the stack: own design, the client's, a campaign, the document |
//! | [`loading`] | the loading declaration of `cdsa` and its `LOADING.md` |
//! | [`pull`] | the copy of the family on a machine |
//! | [`schema`] | the JSON Schemas of the bundle, a style and the declaration |
//!
//! Refusals are `cal`'s [`Refusal`] with its six codes.

#![forbid(unsafe_code)]

pub mod checks;
pub mod door;
pub mod files;
mod git;
pub mod layers;
pub mod layout;
pub mod loading;
pub mod loop_check;
pub mod pull;
pub mod schema;
pub mod shape;
pub mod styles;
mod tree;

pub use cal::convention::{Result, agent::Refusal};

use std::path::{Path, PathBuf};

/// The version of the data shapes of this crate.
pub const CONTRACT: u32 = 1;

fn check_contract(contract: u32, what: &str) -> Result<()> {
    if contract == CONTRACT {
        Ok(())
    } else {
        Err(Refusal::invalid(format!(
            "{what}: contract {contract}, this build reads {CONTRACT}"
        )))
    }
}

/// Resolves a named repository under `pieces`, accepting either `<name>` or `cln-<name>`.
pub(crate) fn piece_dir(pieces: &Path, name: &str) -> PathBuf {
    let direct = pieces.join(name);
    if direct.exists() {
        return direct;
    }
    let clean = pieces.join(format!("cln-{name}"));
    if clean.exists() {
        return clean;
    }
    direct
}

/// A kind, style or preset-like name: dot-separated segments, each a
/// lowercase letter followed by lowercase letters, digits or `-`. It is used
/// in paths, so nothing else passes.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|segment| {
            segment.starts_with(|c: char| c.is_ascii_lowercase())
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// A layout folder, field, group or source name: lowercase letters, digits
/// and hyphens (`[a-z0-9]+(-[a-z0-9]+)*`).
pub(crate) fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}
