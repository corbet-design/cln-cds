//! The files of a design piece that the shape speaks about, read either from
//! the folder as it is (for the check) or from a commit (for the door).

use crate::git::Checkout;
use crate::{Refusal, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The top-level names the shape speaks about. Everything else in a piece is
/// its own business.
const PARTS: [&str; 5] = ["README.md", "rules", "context", "exemplars", "styles"];

pub(crate) enum Node {
    File(Vec<u8>),
    Symlink,
    /// A submodule or a special file.
    Other,
}

/// Path (relative, `/`-separated) to node. Folders are not listed: as in git,
/// a folder exists when a file is under it.
pub(crate) type Tree = BTreeMap<String, Node>;

/// Files plus all directories seen (including empty directories on disk).
pub(crate) struct Scan {
    pub tree: Tree,
    pub dirs: BTreeSet<String>,
}

pub(crate) fn from_folder(dir: &Path) -> Result<Tree> {
    Ok(from_folder_parts(dir, &PARTS)?.tree)
}

pub(crate) fn from_folder_parts(dir: &Path, parts: &[&str]) -> Result<Scan> {
    if !dir.is_dir() {
        if dir.exists() {
            return Err(Refusal::invalid(format!("{}: not a folder", dir.display())));
        }
        return Err(Refusal::not_found(format!(
            "{}: no such folder",
            dir.display()
        )));
    }
    let mut scan = Scan {
        tree: Tree::new(),
        dirs: BTreeSet::new(),
    };
    for part in parts {
        walk(&dir.join(part), part, &mut scan)?;
    }
    Ok(scan)
}

fn walk(path: &Path, name: &str, scan: &mut Scan) -> Result<()> {
    let failed = |e: std::io::Error| Refusal::unavailable(format!("{}: {e}", path.display()));
    let kind = match path.symlink_metadata() {
        Ok(meta) => meta.file_type(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(failed(e)),
    };
    if kind.is_symlink() {
        scan.tree.insert(name.to_owned(), Node::Symlink);
    } else if kind.is_file() {
        scan.tree.insert(
            name.to_owned(),
            Node::File(std::fs::read(path).map_err(failed)?),
        );
    } else if kind.is_dir() {
        scan.dirs.insert(name.to_owned());
        for entry in std::fs::read_dir(path).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let child = entry.file_name().into_string().map_err(|n| {
                Refusal::invalid(format!(
                    "{}: a file name is not UTF-8: {}",
                    path.display(),
                    n.to_string_lossy()
                ))
            })?;
            walk(&entry.path(), &format!("{name}/{child}"), scan)?;
        }
    } else {
        scan.tree.insert(name.to_owned(), Node::Other);
    }
    Ok(())
}

/// The committed files of the shape; of those, only the ones `wanted` takes.
pub(crate) fn from_commit(checkout: &Checkout, wanted: impl Fn(&str) -> bool) -> Result<Tree> {
    Ok(from_commit_parts(checkout, &PARTS, wanted)?.tree)
}

pub(crate) fn from_commit_parts(
    checkout: &Checkout,
    parts: &[&str],
    wanted: impl Fn(&str) -> bool,
) -> Result<Scan> {
    let mut listed = checkout.list(parts)?;
    listed.retain(|f| wanted(&f.path));
    let objects: Vec<&str> = listed
        .iter()
        .filter(|f| f.mode.starts_with("100"))
        .map(|f| f.object.as_str())
        .collect();
    let mut blobs = checkout.blobs(&objects)?.into_iter();
    let mut scan = Scan {
        tree: Tree::new(),
        dirs: BTreeSet::new(),
    };
    for file in &listed {
        let mut prefix = file.path.as_str();
        while let Some((parent, _)) = prefix.rsplit_once('/') {
            scan.dirs.insert(parent.to_owned());
            prefix = parent;
        }
        let node = match file.mode.as_str() {
            "120000" => Node::Symlink,
            mode if mode.starts_with("100") => Node::File(blobs.next().unwrap_or_default()),
            _ => Node::Other,
        };
        scan.tree.insert(file.path.clone(), node);
    }
    Ok(scan)
}
