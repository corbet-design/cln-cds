//! Read-only git plumbing: the commit of a checkout and the files in it.

use crate::{Refusal, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Variables that would point git at another repository than the one asked.
const REDIRECTS: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
];

/// The host names of the forge the family is published on.
const FORGE: [&str; 2] = ["git.corbet.ch", "forge.corbet.ch"];

/// Whether `host` is a forge whose repositories are named `<org>/<repo>`: the family's own, or one
/// listed in the `CDS_FORGE_HOSTS` environment variable (comma-separated, ASCII case-insensitive).
fn is_forge_host(host: &str) -> bool {
    if FORGE.iter().any(|name| name.eq_ignore_ascii_case(host)) {
        return true;
    }
    let Ok(raw) = std::env::var("CDS_FORGE_HOSTS") else {
        return false;
    };
    raw.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .any(|name| name.eq_ignore_ascii_case(host))
}

/// `<org>/<repo>` when `address` (a URL, or `[user@]host:path`) names a
/// repository on a forge host (see `is_forge_host`). User information and ports are dropped.
fn on_forge(address: &str) -> Option<String> {
    let (authority, path) = match address.split_once("://") {
        Some(("https" | "http" | "ssh" | "git", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => address.split_once(':')?,
    };
    let host = authority.rsplit('@').next()?.split(':').next()?;
    if !is_forge_host(host) {
        return None;
    }
    let path = path.trim_matches('/');
    let (org, repo) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    let plain = |name: &str| {
        !matches!(name, "" | "." | "..")
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    };
    (plain(org) && plain(repo)).then(|| format!("{org}/{repo}"))
}

/// A git checkout at its `HEAD` commit.
pub(crate) struct Checkout {
    dir: PathBuf,
    /// The full id of the commit that was `HEAD` when the checkout was opened.
    pub commit: String,
    /// The folder's path in the repository; empty at its top.
    pub path: String,
    /// The tree of that commit the files are read from: the commit itself, or
    /// one folder of it.
    tree: String,
}

/// One file of a commit.
pub(crate) struct Listed {
    pub mode: String,
    pub object: String,
    pub path: String,
}

fn command(dir: &Path) -> Command {
    let mut git = Command::new("git");
    for name in REDIRECTS {
        git.env_remove(name);
    }
    // The content is the commit's: no replaced objects, nothing fetched.
    git.env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir);
    git
}

fn unavailable(dir: &Path, error: impl std::fmt::Display) -> Refusal {
    Refusal::unavailable(format!("{}: git cannot be run: {error}", dir.display()))
}

fn run(dir: &Path, args: &[&str]) -> Result<Output> {
    command(dir)
        .args(args)
        .output()
        .map_err(|e| unavailable(dir, e))
}

/// Git could not answer. Only its first line is passed on; what follows is
/// advice for whoever runs git.
fn failed(dir: &Path, args: &[&str], out: &Output) -> Refusal {
    let stderr = String::from_utf8_lossy(&out.stderr);
    Refusal::unavailable(format!(
        "{}: git {} failed: {}",
        dir.display(),
        args.first().copied().unwrap_or_default(),
        stderr.lines().next().unwrap_or_default().trim()
    ))
}

fn output(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = run(dir, args)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(failed(dir, args, &out))
    }
}

/// Runs a git command that may change the checkout or ask the network (`cds pull`). It never waits
/// for a person at the terminal, and gives up on a server that sends nothing for a minute.
pub(crate) fn fetched(dir: &Path, args: &[&str]) -> Result<()> {
    let out = command(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=60"])
        .args(args)
        .output()
        .map_err(|e| unavailable(dir, e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(failed(dir, args, &out))
    }
}

/// Whether nothing was changed or added since the last commit.
pub(crate) fn clean(dir: &Path) -> Result<bool> {
    Ok(output(dir, &["status", "--porcelain"])?.is_empty())
}

/// The commit `name` stands for.
pub(crate) fn commit_of(dir: &Path, name: &str) -> Result<String> {
    find(dir, &format!("{name}^{{commit}}"))?
        .ok_or_else(|| Refusal::unavailable(format!("{}: no {name}", dir.display())))
}

/// The object `name` stands for; `None` when it names nothing.
fn find(dir: &Path, name: &str) -> Result<Option<String>> {
    let args = ["rev-parse", "--verify", "--quiet", name];
    let out = run(dir, &args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())),
        // With `--quiet`, 1 says there is no such object; anything else is a
        // failure of git.
        Some(1) => Ok(None),
        _ => Err(failed(dir, &args, &out)),
    }
}

/// The folder git keeps a repository's data in, where Git LFS keeps its files.
pub(crate) fn common_dir(dir: &Path) -> Result<PathBuf> {
    let raw = output(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?;
    Ok(PathBuf::from(
        String::from_utf8_lossy(&raw).trim_end_matches('\n'),
    ))
}

/// Returns `true` when `commit` exists in the repo at `dir` and its tree holds `path`.
pub(crate) fn commit_has_path(dir: &Path, commit: &str, path: &str) -> Result<bool> {
    let spec = format!("{commit}^{{commit}}");
    if find(dir, &spec)?.is_none() {
        return Ok(false);
    }
    let tree_spec = format!("{commit}:{path}");
    Ok(find(dir, &tree_spec)?.is_some())
}

/// Returns `Some(HEAD commit)` when `dir` is a git repo with a commit and no
/// uncommitted or untracked changes under `paths`; `None` when non-git, unborn, or dirty.
pub(crate) fn clean_head_commit(dir: &Path, paths: &[&str]) -> Result<Option<String>> {
    if !dir.join(".git").exists() {
        return Ok(None);
    }
    let checkout = match Checkout::open(dir) {
        Ok(co) => co,
        Err(err) if err.reason.contains("no commit yet") => return Ok(None),
        Err(err) => return Err(err),
    };
    let mut args = vec!["status", "--porcelain", "--untracked-files=all", "--"];
    args.extend_from_slice(paths);
    let raw = output(dir, &args)?;
    if raw.is_empty() {
        Ok(Some(checkout.commit))
    } else {
        Ok(None)
    }
}

/// Refuses what is not a folder.
fn folder(dir: &Path) -> Result<()> {
    if dir.is_dir() {
        Ok(())
    } else if dir.exists() {
        Err(Refusal::invalid(format!("{}: not a folder", dir.display())))
    } else {
        Err(Refusal::not_found(format!(
            "{}: no such folder",
            dir.display()
        )))
    }
}

impl Checkout {
    /// The folder that was opened.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Opens `dir`, which must itself be the top of a git checkout.
    pub fn open(dir: &Path) -> Result<Checkout> {
        folder(dir)?;
        let not_one = || Refusal::invalid(format!("{}: not a git checkout", dir.display()));
        // Without this, git would answer for a repository further up.
        if !dir.join(".git").exists() {
            return Err(not_one());
        }
        let checkout = Checkout::open_folder(dir)?;
        // Git passes over a `.git` that is none and looks further up.
        if !checkout.path.is_empty() {
            return Err(not_one());
        }
        Ok(checkout)
    }

    /// Opens a folder of a git checkout, at any depth; its files are those the
    /// `HEAD` commit holds below it.
    pub fn open_folder(dir: &Path) -> Result<Checkout> {
        folder(dir)?;
        let invalid = |why: &str| Refusal::invalid(format!("{}: {why}", dir.display()));
        // Told apart here: to git, no repository is a failure like any other.
        let inside = dir
            .canonicalize()
            .map_err(|e| unavailable(dir, e))?
            .ancestors()
            .any(|above| above.join(".git").exists());
        if !inside {
            return Err(invalid("not inside a git checkout"));
        }
        let prefix = output(dir, &["rev-parse", "--show-prefix"])?;
        let path = String::from_utf8_lossy(&prefix)
            .trim_end_matches('\n')
            .trim_end_matches('/')
            .to_owned();
        let commit = find(dir, "HEAD^{commit}")?.ok_or_else(|| invalid("no commit yet"))?;
        let tree = if path.is_empty() {
            commit.clone()
        } else {
            let tree = format!("{commit}:{path}");
            find(dir, &tree)?.ok_or_else(|| invalid("not committed"))?;
            tree
        };
        Ok(Checkout {
            dir: dir.to_owned(),
            commit,
            path,
            tree,
        })
    }

    /// The repository as `<org>/<repo>` when its `origin` is on a configured forge host,
    /// else the name of its top folder. Never an address, a path or a user.
    pub fn repository(&self) -> Result<String> {
        // The address as configured, not as `url.*.insteadOf` rewrites it. No
        // `origin` is not a fault.
        let origin = output(&self.dir, &["config", "--get", "remote.origin.url"])
            .ok()
            .and_then(|raw| on_forge(String::from_utf8_lossy(&raw).trim()));
        if let Some(name) = origin {
            return Ok(name);
        }
        let top = output(&self.dir, &["rev-parse", "--show-toplevel"])?;
        let top = String::from_utf8_lossy(&top);
        Ok(Path::new(top.trim_end_matches('\n'))
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default())
    }

    /// The files of the commit under the given paths.
    pub fn list(&self, paths: &[&str]) -> Result<Vec<Listed>> {
        let mut args = vec!["ls-tree", "-r", "-z", "--full-tree", &self.tree, "--"];
        args.extend_from_slice(paths);
        let raw = output(&self.dir, &args)?;
        let mut files = Vec::new();
        for record in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let text = std::str::from_utf8(record).map_err(|_| {
                Refusal::invalid(format!(
                    "{}: a file name is not UTF-8: {}",
                    self.dir.display(),
                    String::from_utf8_lossy(record)
                ))
            })?;
            let parsed = text.split_once('\t').and_then(|(meta, path)| {
                let mut meta = meta.split(' ');
                let mode = meta.next()?;
                let _type = meta.next()?;
                let object = meta.next()?;
                Some(Listed {
                    mode: mode.to_owned(),
                    object: object.to_owned(),
                    path: path.to_owned(),
                })
            });
            files.push(parsed.ok_or_else(|| {
                Refusal::unavailable(format!(
                    "{}: unreadable ls-tree line {text:?}",
                    self.dir.display()
                ))
            })?);
        }
        Ok(files)
    }

    /// The bytes of the given blobs, in the order asked.
    pub fn blobs(&self, objects: &[&str]) -> Result<Vec<Vec<u8>>> {
        let mut child = command(&self.dir)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| unavailable(&self.dir, e))?;
        let mut stdin = child.stdin.take().expect("piped");
        let mut stdout = BufReader::new(child.stdout.take().expect("piped"));
        let request: String = objects.iter().map(|o| format!("{o}\n")).collect();
        // The closure owns our end of the output: after a failed read it is
        // dropped, git stops, and the writing thread can end.
        let read = std::thread::scope(move |scope| {
            // A thread writes, so that neither pipe can fill up and stall.
            scope.spawn(move || {
                let _ = stdin.write_all(request.as_bytes());
            });
            let mut blobs = Vec::with_capacity(objects.len());
            for object in objects {
                let mut header = String::new();
                stdout.read_line(&mut header)?;
                let size = header
                    .trim_end()
                    .rsplit(' ')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(|| std::io::Error::other(format!("object {object}: {header:?}")))?;
                let mut bytes = vec![0; size + 1];
                stdout.read_exact(&mut bytes)?;
                bytes.pop();
                blobs.push(bytes);
            }
            Ok::<_, std::io::Error>(blobs)
        });
        let _ = child.wait();
        read.map_err(|e| Refusal::unavailable(format!("{}: {e}", self.dir.display())))
    }

    /// The text of one file of the commit; `not_found` when it has none.
    pub fn text(&self, path: &str) -> Result<String> {
        let listed = self.list(&[path])?;
        let file = listed.iter().find(|f| f.path == path).ok_or_else(|| {
            Refusal::not_found(format!(
                "{}: no {path} in commit {}",
                self.dir.display(),
                self.commit
            ))
        })?;
        let bytes = self.blobs(&[&file.object])?.pop().unwrap_or_default();
        String::from_utf8(bytes)
            .map_err(|_| Refusal::invalid(format!("{}: {path} is not UTF-8", self.dir.display())))
    }
}
