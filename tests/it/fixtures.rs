use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// An empty folder below `target/`, its own for one test.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn write(root: &Path, path: &str, content: impl AsRef<[u8]>) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, content).unwrap();
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let mut git = Command::new("git");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ] {
        git.env_remove(name);
    }
    let out = git
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@localhost",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Commits everything in `dir`, making it a repository first.
pub fn commit(dir: &Path) -> String {
    if !dir.join(".git").exists() {
        git(dir, &["init", "-q"]);
    }
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "fixture"]);
    git(dir, &["rev-parse", "HEAD"])
}

/// What a quality repository holds besides its checks and findings.
pub fn quality_root(dir: &Path) {
    for name in [
        "README.md",
        "guide.md",
        "tracing.md",
        "checks/README.md",
        "findings/README.md",
    ] {
        write(dir, name, "# cdsq\n");
    }
}

/// What a reviews repository holds besides its reviews.
pub fn reviews_root(dir: &Path) {
    write(dir, "README.md", "# cdsr\n");
    write(dir, "guide.md", "# Reviews\n");
    write(dir, "template.toml", REVIEW_TEMPLATE);
}

/// What an experiments repository holds besides its trials.
pub fn experiments_root(dir: &Path) {
    for name in [
        "README.md",
        "guide.md",
        "trials/README.md",
        "studies/README.md",
    ] {
        write(dir, name, "# cdse\n");
    }
}

pub const REVIEW_TEMPLATE: &str = r#"
contract = 1
category = ""
entry = ""
trial = ""
commit = ""
chosen = ""
decision = ""
by = ""
said = ""
about = ""
[[offer]]
label = ""
media = ""
line = ""
[[remark]]
candidate = ""
said = ""
field = ""
note = ""
"#;

/// A still empty piece.
pub fn empty_piece(root: &Path) {
    write(root, "README.md", "# a piece\n");
    for folder in ["rules", "context", "exemplars"] {
        write(root, &format!("{folder}/README.md"), "folder\n");
    }
}

/// The part of one style, with a marker in every file name and text.
pub fn style_part(root: &Path, style: &str) {
    let marker = style.to_uppercase();
    let at = format!("styles/{style}");
    for folder in ["rules", "context", "exemplars"] {
        write(root, &format!("{at}/{folder}/README.md"), "folder\n");
    }
    write(
        root,
        &format!("{at}/rules/{style}.toml"),
        format!("[card]\nmood = \"{marker}\"\n"),
    );
    write(
        root,
        &format!("{at}/context/{style}.md"),
        format!("The {marker} words.\n"),
    );
    write(
        root,
        &format!("{at}/exemplars/{style}-card/card.svg"),
        format!("<svg><title>{marker}</title></svg>\n"),
    );
    write(
        root,
        &format!("{at}/exemplars/{style}-card/note.md"),
        format!("Why the {marker} card is good.\n"),
    );
}

/// A declaration with a row for every letter: `g` takes graphics, `i`
/// images, the rest nothing.
pub fn declaration() -> String {
    let mut text = String::from(
        "contract = 1\nalways = [\"cdsb\"]\nintro = \"The way in.\"\noutro = \"The end.\"\n",
    );
    for letter in 'a'..='z' {
        let (kinds, pieces) = match letter {
            'g' => (r#"["graphic"]"#, r#"["cdsg", "cdsl", "cdst"]"#),
            'i' => (r#"["image"]"#, r#"["cdsi"]"#),
            _ => ("[]", "[]"),
        };
        text.push_str(&format!(
            "\n[[rows]]\nletter = \"{letter}\"\nmeaning = \"letter {letter}\"\nkinds = {kinds}\n\
             pieces = {pieces}\nsource = \"proposal\"\n"
        ));
    }
    text
}

pub const TEST_STYLE_WARM: &str = r#"# Invented test style.
contract = 1
id = "warm-card"
intent = "Warm cards with generous whitespace."
kinds = ["graphic.card", "image"]
pieces = []
state = "draft"
"#;

pub const TEST_STYLE_QUIET: &str = r#"# Invented test style.
contract = 1
id = "quiet-card"
intent = "Restrained cards with quiet typography."
kinds = ["graphic.card", "image"]
pieces = []
state = "draft"
"#;

/// Writes the invented test styles into a temporary catalogue folder.
pub fn test_styles(name: &str) -> PathBuf {
    let dir = scratch(name);
    write(&dir, "warm-card.toml", TEST_STYLE_WARM);
    write(&dir, "quiet-card.toml", TEST_STYLE_QUIET);
    dir
}

/// A pieces folder: the declaration, the catalogue, the brand and the pieces
/// of a graphic. Every one is committed.
pub fn world(name: &str) -> PathBuf {
    let pieces = scratch(name);
    let at = |piece: &str| pieces.join(piece);

    write(&at("cdsa"), "loading.toml", declaration());
    write(&at("cds"), "styles/warm-card.toml", TEST_STYLE_WARM);
    write(&at("cds"), "styles/quiet-card.toml", TEST_STYLE_QUIET);

    let brand = at("cdsb");
    empty_piece(&brand);
    write(
        &brand,
        "rules/brand.toml",
        "[palette]\naccent = \"#15803D\"\n",
    );
    write(&brand, "context/brand.md", "Brand signature.\n");
    write(&brand, "exemplars/mark/mark.svg", "<svg/>\n");
    write(
        &brand,
        "exemplars/mark/note.md",
        "The mark with its clear space.\n",
    );

    let graphics = at("cdsg");
    empty_piece(&graphics);
    write(
        &graphics,
        "rules/layout.toml",
        "[palette]\ninks = 2\n\n[card]\nmargin = 48\n",
    );
    write(&graphics, "context/layout.md", "One thing per card.\n");
    write(
        &graphics,
        "exemplars/plain/card.svg",
        "<svg><rect/></svg>\n",
    );
    write(&graphics, "exemplars/plain/note.md", "Plain and clear.\n");
    style_part(&graphics, "warm-card");
    style_part(&graphics, "quiet-card");

    empty_piece(&at("cdsl"));
    empty_piece(&at("cdst"));
    write(&at("cdst"), "context/tone.md", "Short sentences.\n");

    for piece in ["cds", "cdsa", "cdsb", "cdsg", "cdsl", "cdst"] {
        commit(&at(piece));
    }
    pieces
}

/// Runs the built program.
pub fn cds(args: &[&std::ffi::OsStr]) -> Output {
    cds_with_env(args, &[])
}

/// Runs the built program with explicit environment variables.
pub fn cds_with_env(args: &[&std::ffi::OsStr], envs: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cds"));
    cmd.args(args);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

/// The refusal a failed run printed.
pub fn refusal(out: &Output) -> cds::Refusal {
    assert_eq!(out.status.code(), Some(1), "a refusal exits 1");
    assert!(out.stdout.is_empty());
    serde_json::from_slice(&out.stderr).unwrap()
}

#[macro_export]
macro_rules! args {
    ($($arg:expr),* $(,)?) => {
        &[$(std::ffi::OsStr::new($arg)),*]
    };
}
