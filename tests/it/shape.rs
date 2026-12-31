use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::shape::check;
use cds::styles::Catalogue;
use std::collections::BTreeSet;
use std::path::Path;

fn valid(name: &str) -> std::path::PathBuf {
    let dir = scratch(name);
    empty_piece(&dir);
    write(
        &dir,
        "rules/a.toml",
        "[card]\nmargin = 48\nwhen = 2025-01-15\n",
    );
    write(&dir, "context/words.md", "Words.\n");
    write(&dir, "exemplars/one/card.svg", "<svg/>\n");
    write(&dir, "exemplars/one/note.md", "Why it is good.\n");
    style_part(&dir, "quiet-card");
    // What a piece keeps besides the shape is its own business.
    write(&dir, "registry.md", "kept\n");
    dir
}

#[test]
fn a_valid_piece_passes() {
    let dir = valid("shape-valid");
    let styles = test_styles("shape-valid-styles");
    let catalogue = Catalogue::read(&styles).unwrap();
    let report = check(&dir, &catalogue).unwrap();
    assert!(!report.empty);
    assert_eq!((report.rules, report.context, report.exemplars), (2, 2, 2));
    assert_eq!(report.styles, ["quiet-card"]);
    let out = cds(args![
        "check",
        dir.to_str().unwrap(),
        "--styles",
        styles.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn folders_with_only_a_readme_are_a_valid_empty_piece() {
    let dir = scratch("shape-empty");
    empty_piece(&dir);
    let report = check(&dir, &Catalogue::built_in().unwrap()).unwrap();
    assert!(report.empty);
    assert_eq!((report.rules, report.context, report.exemplars), (0, 0, 0));
}

fn remove(dir: &Path, path: &str) {
    let path = dir.join(path);
    if path.is_dir() {
        std::fs::remove_dir_all(path).unwrap();
    } else {
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn each_kind_of_fault_is_refused_with_its_own_message() {
    type Break = fn(&Path);
    let faults: [(Break, &str); 19] = [
        (|d| remove(d, "README.md"), "missing README.md"),
        (|d| remove(d, "rules"), "missing rules/ "),
        (|d| remove(d, "context"), "missing context/ "),
        (|d| remove(d, "exemplars"), "missing exemplars/ "),
        (
            |d| write(d, "rules/b.yaml", "a: 1\n"),
            "rules/b.yaml: a rules file is TOML",
        ),
        (
            |d| write(d, "rules/b.toml", "a =\n"),
            "rules/b.toml: not valid TOML",
        ),
        (
            |d| write(d, "rules/b.toml", "a = inf\n"),
            "rules/b.toml: a: a number that JSON cannot hold",
        ),
        (
            |d| write(d, "rules/b.toml", "[card]\nmargin = 1\n"),
            "rule key `card.margin` is set twice (rules/a.toml and rules/b.toml)",
        ),
        (
            |d| write(d, "context/notes.txt", "x\n"),
            "context/notes.txt: context is Markdown",
        ),
        (
            |d| write(d, "context/notes.md", [0xff, 0xfe]),
            "context/notes.md: not UTF-8",
        ),
        (
            |d| remove(d, "exemplars/one/note.md"),
            "exemplars/one: no note.md",
        ),
        (
            |d| write(d, "exemplars/one/note.md", "\n"),
            "exemplars/one/note.md: empty",
        ),
        (
            |d| remove(d, "exemplars/one/card.svg"),
            "exemplars/one: no file besides note.md",
        ),
        (
            |d| write(d, "exemplars/loose.svg", "<svg/>"),
            "exemplars/loose.svg: a loose file; an exemplar",
        ),
        (
            |d| std::os::unix::fs::symlink("words.md", d.join("context/link.md")).unwrap(),
            "context/link.md: a symbolic link",
        ),
        (
            |d| style_part(d, "farewell"),
            "styles/farewell: not in the style catalogue",
        ),
        (
            |d| remove(d, "styles/quiet-card/exemplars"),
            "missing styles/quiet-card/exemplars/ ",
        ),
        (
            |d| write(d, "styles/quiet-card/extra/x.md", "x"),
            "a style part holds only",
        ),
        (
            |d| write(d, "styles/loose.toml", "x = 1"),
            "styles/loose.toml: a loose file; a style part",
        ),
    ];
    let styles = test_styles("shape-fault-styles");
    let catalogue = Catalogue::read(&styles).unwrap();
    let mut messages = BTreeSet::new();
    for (number, (fault, expected)) in faults.into_iter().enumerate() {
        let dir = valid(&format!("shape-fault-{number}"));
        fault(&dir);
        let refusal = check(&dir, &catalogue).unwrap_err();
        assert_eq!(refusal.code, Code::Invalid);
        assert!(
            refusal.reason.contains(expected),
            "{expected:?} is not in {:?}",
            refusal.reason
        );
        messages.insert(refusal.reason.split_once(": ").unwrap().1.to_owned());
    }
    assert_eq!(messages.len(), 19, "each fault has its own message");
}

/// The same rule in every folder layer; here a piece's own check.
#[test]
fn a_style_part_setting_a_key_of_its_folder_again_is_a_conflict() {
    let dir = valid("shape-again");
    write(
        &dir,
        "styles/quiet-card/rules/c.toml",
        "[card]\nmargin = 1\n",
    );
    let styles = test_styles("shape-again-styles");
    let catalogue = Catalogue::read(&styles).unwrap();
    let refused = check(&dir, &catalogue).unwrap_err();
    assert_eq!(refused.code, Code::Conflict);
    assert!(
        refused.reason.contains(
            "rule key `card.margin` is set twice (rules/a.toml and styles/quiet-card/rules/c.toml)"
        ),
        "{}",
        refused.reason
    );
    let out = cds(args![
        "check",
        dir.to_str().unwrap(),
        "--styles",
        styles.to_str().unwrap(),
    ]);
    assert_eq!(refusal(&out).code, Code::Conflict);

    // With a break of the shape beside it, the piece is invalid.
    remove(&dir, "README.md");
    let refused = check(&dir, &catalogue).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(refused.reason.contains("set twice"));
}

#[test]
fn a_file_is_not_a_piece() {
    let dir = valid("shape-file");
    let out = cds(args!["check", dir.join("README.md").to_str().unwrap()]);
    assert_eq!(refusal(&out).code, Code::Invalid);
}

#[test]
fn the_program_prints_a_refusal_as_problem_details() {
    let dir = valid("shape-cli");
    remove(&dir, "rules");
    let out = cds(args!["check", dir.to_str().unwrap()]);
    assert_eq!(refusal(&out).code, Code::Invalid);
    assert_eq!(
        refusal(&cds(args!["check", "no-such-folder"])).code,
        Code::NotFound
    );
    assert_eq!(refusal(&cds(args!["mend"])).code, Code::Invalid);
}

#[test]
fn another_catalogue_can_be_given() {
    let dir = valid("shape-catalogue");
    style_part(&dir, "farewell");
    let styles = scratch("shape-catalogue-styles");
    for (id, kinds) in [("farewell", "\"*\""), ("quiet-card", "[\"image\"]")] {
        write(
            &styles,
            &format!("{id}.toml"),
            format!(
                "contract = 1\nid = \"{id}\"\nintent = \"x\"\nkinds = {kinds}\npieces = []\n\
                 state = \"draft\"\n"
            ),
        );
    }
    let out = cds(args![
        "check",
        dir.to_str().unwrap(),
        "--styles",
        styles.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
}

#[test]
fn every_style_of_the_repository_is_built_in() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("styles");
    let read = Catalogue::read(&folder).unwrap();
    let built = Catalogue::built_in().unwrap();
    assert!(read.styles().eq(built.styles()));
}

#[test]
fn the_program_says_its_version() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_cds"))
        .arg("--version")
        .output()
        .unwrap();
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said, format!("cds {}\n", env!("CARGO_PKG_VERSION")));
}
