//! A copy of the whole family on a machine, so that a name can be looked up there from anywhere.
//!
//! The copy belongs to this program: nobody works in it. It is brought up to date by asking
//! (`cds pull`), never by itself, so a lookup answers the same with and without a network, and
//! nothing has to run in the background. A folder somebody changed is reported and left alone.

use crate::git::{self, Checkout};
use crate::{CONTRACT, Refusal, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Where the family lives.
pub const FORGE: &str = "https://git.corbet.ch/corbet-design";

/// The repositories of the family: the root and one for each letter.
fn family() -> impl Iterator<Item = String> {
    std::iter::once("cds".to_owned()).chain(('a'..='z').map(|letter| format!("cds{letter}")))
}

/// The folder of this machine's copy: `cds/pieces` in the user's data folder.
pub fn folder() -> Result<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".local/share")))
        .map(|data| data.join("cds/pieces"))
        .ok_or_else(|| Refusal::invalid("neither XDG_DATA_HOME nor HOME says where data lies"))
}

/// The copy to look names up in, when the caller names no folder.
pub fn copy() -> Result<PathBuf> {
    let dir = folder()?;
    if dir.is_dir() {
        Ok(dir)
    } else {
        Err(Refusal::not_found(
            "this machine has no copy of the design family yet: run `cds pull`, or name a folder with --pieces",
        ))
    }
}

/// What `cds pull` did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pulled {
    pub contract: u32,
    pub pieces: PathBuf,
    /// Repositories that were there and current.
    pub current: usize,
    pub changed: Vec<Change>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub piece: String,
    /// Absent when the repository is new here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub now: String,
}

/// Brings every repository of the family in `pieces` to the state of `from`, all at once. One that
/// cannot be brought there does not keep the others back; the refusal then names each.
pub fn pull(pieces: &Path, from: &str) -> Result<Pulled> {
    std::fs::create_dir_all(pieces)
        .map_err(|e| Refusal::unavailable(format!("{}: {e}", pieces.display())))?;
    let done: Vec<(String, Result<Option<Change>>)> = std::thread::scope(|scope| {
        let running: Vec<_> = family()
            .map(|piece| {
                let name = piece.clone();
                (name, scope.spawn(move || one(pieces, from, &piece)))
            })
            .collect();
        running
            .into_iter()
            .map(|(name, thread)| {
                let ended = thread
                    .join()
                    .unwrap_or_else(|_| Err(Refusal::unavailable("the copy broke off")));
                (name, ended)
            })
            .collect()
    });
    let mut report = Pulled {
        contract: CONTRACT,
        pieces: pieces.to_owned(),
        current: 0,
        changed: Vec::new(),
    };
    let mut faults = Vec::new();
    for (piece, ended) in done {
        match ended {
            Ok(None) => report.current += 1,
            Ok(Some(change)) => report.changed.push(change),
            Err(refusal) => faults.push(format!("{piece}: {}", refusal.reason)),
        }
    }
    if faults.is_empty() {
        Ok(report)
    } else {
        Err(Refusal::unavailable(format!(
            "{} of the family are current; not brought up to date: {}",
            report.current + report.changed.len(),
            faults.join("; ")
        )))
    }
}

fn one(pieces: &Path, from: &str, piece: &str) -> Result<Option<Change>> {
    let dir = pieces.join(piece);
    if !dir.exists() {
        git::fetched(
            pieces,
            &["clone", "--quiet", &format!("{from}/{piece}.git"), piece],
        )?;
        return Ok(Some(Change {
            piece: piece.to_owned(),
            before: None,
            now: Checkout::open(&dir)?.commit,
        }));
    }
    let before = Checkout::open(&dir)?.commit;
    if !git::clean(&dir)? {
        return Err(Refusal::conflict("changed here; left as it is"));
    }
    git::fetched(&dir, &["fetch", "--quiet", "origin", "main"])?;
    let there = git::commit_of(&dir, "FETCH_HEAD")?;
    if there == before {
        return Ok(None);
    }
    // Only forward: a commit that exists only here, or a rewritten main, needs a person.
    git::fetched(&dir, &["merge", "--quiet", "--ff-only", "FETCH_HEAD"])
        .map_err(|_| Refusal::conflict("has commits of its own; left as it is"))?;
    let now = Checkout::open(&dir)?.commit;
    if now != there {
        return Err(Refusal::conflict("has commits of its own; left as it is"));
    }
    Ok(Some(Change {
        piece: piece.to_owned(),
        before: Some(before),
        now,
    }))
}
