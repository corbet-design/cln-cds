//! The copy of the family on a machine: made and brought up to date by asking, never over
//! somebody's work.

use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::pull::pull;
use std::path::PathBuf;
use std::process::Command;

/// A stand-in forge with all repositories of the family.
fn forge(name: &str) -> PathBuf {
    let root = scratch(name);
    let first = root.join("cds.git");
    write(&first, "README.md", "# one of the family\n");
    commit(&first);
    for letter in 'a'..='z' {
        git(
            &root,
            &["clone", "-q", "cds.git", &format!("cds{letter}.git")],
        );
    }
    root
}

#[test]
fn a_machines_copy_is_made_and_brought_forward() {
    let forge = forge("pull-forge");
    let from = forge.to_str().unwrap();
    let copy = scratch("pull-copy").join("data/pieces");

    let first = pull(&copy, from).unwrap();
    assert_eq!((first.current, first.changed.len()), (0, 27));
    assert!(first.changed.iter().all(|c| c.before.is_none()));
    assert_eq!(pull(&copy, from).unwrap().current, 27);

    write(&forge, "cdsv.git/README.md", "# voices\n");
    let head = commit(&forge.join("cdsv.git"));
    let next = pull(&copy, from).unwrap();
    assert_eq!((next.current, next.changed.len()), (26, 1));
    assert_eq!(next.changed[0].piece, "cdsv");
    assert_eq!(next.changed[0].now, head);
    assert_eq!(git(&copy.join("cdsv"), &["rev-parse", "HEAD"]), head);

    // Somebody's changes and commits stay; the others are brought forward all the same.
    write(&copy, "cdsi/README.md", "# changed here\n");
    write(&copy, "cdsz/more.md", "x\n");
    let own = commit(&copy.join("cdsz"));
    write(&forge, "cdsz.git/README.md", "# sounds\n");
    commit(&forge.join("cdsz.git"));
    write(&forge, "cdst.git/README.md", "# tone\n");
    let tone = commit(&forge.join("cdst.git"));
    let refused = pull(&copy, from).unwrap_err();
    assert!(refused.reason.contains("cdsi: changed here"), "{refused:?}");
    assert!(refused.reason.contains("cdsz: has commits"), "{refused:?}");
    assert_eq!(git(&copy.join("cdst"), &["rev-parse", "HEAD"]), tone);
    assert_eq!(git(&copy.join("cdsz"), &["rev-parse", "HEAD"]), own);
    assert_eq!(
        std::fs::read_to_string(copy.join("cdsi/README.md")).unwrap(),
        "# changed here\n"
    );
}

/// Without `--pieces` the program looks in this machine's copy, and says so when there is none.
#[test]
fn a_name_is_looked_up_in_the_machines_copy() {
    let data = scratch("pull-data");
    let call = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_cds"))
            .args(args)
            .env("XDG_DATA_HOME", &data)
            .output()
            .unwrap()
    };
    let none = refusal(&call(&["list"]));
    assert_eq!(none.code, Code::NotFound);
    assert!(none.reason.contains("cds pull"), "{}", none.reason);

    let forge = forge("pull-data-forge");
    let made = call(&["pull", "--from", forge.to_str().unwrap()]);
    assert!(made.status.success(), "{made:?}");
    let place = call(&["pieces"]);
    let place = String::from_utf8(place.stdout).unwrap();
    assert_eq!(place.trim(), data.join("cds/pieces").to_str().unwrap());
    // No category in these stand-ins, so there is nothing to list; but it was looked for there.
    assert!(!String::from_utf8_lossy(&call(&["list"]).stderr).contains("cds pull"));
}
