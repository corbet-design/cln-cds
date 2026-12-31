//! What descriptions hold as files: an entry's logos in `files/`, the shelf of fonts in `fonts/`.
//! The files are small made-up bytes; nothing here reads them as pictures or fonts.

use crate::args;
use crate::fixtures::{cds, commit, empty_piece, git, refusal, scratch, world, write};
use cds::door::{Bundle, Query, ask_with_entries, ask_with_files};
use cds::layers::Above;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const BRAND_FORM: &str = r#"contract = 1
category = "brand"
shape = "fields"
about = "A name."

[files]
about = "The logo, one file for each form it is allowed in."
media-types = ["image/svg+xml", "image/png"]
name = ["mark-variants", "mark-colour-modes"]

[[group]]
id = "essence"
about = "Essence."

[[field]]
id = "character"
group = "essence"
about = "character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "never."
type = "list"
check = "person"

[[group]]
id = "mark"
about = "The mark."

[[field]]
id = "mark-variants"
group = "mark"
about = "Which forms are allowed."
type = "choices"
open = true
values = [{ id = "horizontal", about = "Wide." }, { id = "icon", about = "Square." }]
check = "model"

[[field]]
id = "mark-colour-modes"
group = "mark"
about = "Which colour modes are allowed."
type = "choices"
values = [{ id = "light", about = "For light ground." }, { id = "dark", about = "For dark ground." }]
check = "model"
"#;

const LOOK_FORM: &str = r#"contract = 1
category = "look"
shape = "fields"
about = "How it looks."

[[group]]
id = "essence"
about = "Essence."

[[field]]
id = "character"
group = "essence"
about = "character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "never."
type = "list"
check = "person"

[[group]]
id = "type"
about = "Type."

[[field]]
id = "brand"
group = "type"
about = "The brand this look serves."
type = "ref"
category = "brand"
check = "model"

[[field]]
id = "body-face"
group = "type"
about = "Faces for running text."
type = "list"
shelf = "fonts"
check = "code"

[[field]]
id = "mono-face"
group = "type"
about = "Faces for code."
type = "list"
shelf = "fonts"
check = "code"
"#;

const LOOK_USUAL: &str = "contract = 1\n\n[look]\nbody-face = [\"Plain Sans\", \"sans-serif\"]\n\
                          mono-face = [\"Plain Mono\", \"monospace\"]\n";

fn category(pieces: &Path, piece: &str, form: &str) -> PathBuf {
    let dir = pieces.join(piece);
    std::fs::remove_dir_all(&dir).unwrap();
    write(&dir, "README.md", "# a category\n");
    write(&dir, "form.toml", form);
    write(&dir, "guide.md", "# Guide\n");
    write(&dir, "entries/README.md", "entries\n");
    write(&dir, "shared/README.md", "shared\n");
    dir
}

fn entry(dir: &Path, at: &str, more: &str) {
    write(
        dir,
        &format!("{at}/entry.toml"),
        format!("contract = 1\nabout = \"An entry.\"\n{more}"),
    );
}

fn font_toml(family: &str, face: &str) -> String {
    format!(
        "contract = 1\nfamily = \"{family}\"\nlicence = \"OFL-1.1\"\n\
         source = \"https://example.org/fonts\"\nlicence-file = \"OFL.txt\"\n\n\
         [[face]]\nfile = \"{face}\"\nweight = 400\nstyle = \"normal\"\n"
    )
}

fn family(dir: &Path, folder: &str, name: &str, bytes: &str) {
    let face = format!("{folder}.ttf");
    write(
        dir,
        &format!("fonts/{folder}/font.toml"),
        font_toml(name, &face),
    );
    write(dir, &format!("fonts/{folder}/OFL.txt"), "the licence\n");
    write(dir, &format!("fonts/{folder}/{face}"), bytes);
}

/// The world, with `cdsb` and `cdsl` as categories that hold files and fonts. Nothing is
/// committed yet in the two.
fn with_categories(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let pieces = world(name);
    let brand = category(&pieces, "cdsb", BRAND_FORM);
    let look = category(&pieces, "cdsl", LOOK_FORM);
    write(&look, "usual.toml", LOOK_USUAL);
    (pieces, brand, look)
}

fn chosen(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(c, e)| ((*c).to_owned(), (*e).to_owned()))
        .collect()
}

fn graphic() -> Query {
    Query {
        kind: "graphic.card".to_owned(),
        style: None,
        preset: None,
    }
}

fn ask(pieces: &Path, above: &Above, entries: &[(&str, &str)]) -> Bundle {
    ask_with_entries(pieces, graphic(), above, &chosen(entries)).unwrap()
}

#[test]
fn an_entry_hands_over_its_files_and_the_deeper_level_counts() {
    let (pieces, brand, look) = with_categories("files-levels");
    entry(&brand, "entries/acme", "");
    write(
        &brand,
        "entries/acme/files/icon-light.svg",
        "<svg>top</svg>",
    );
    write(
        &brand,
        "entries/acme/files/horizontal-dark.png",
        "top picture",
    );
    write(&brand, "entries/acme/files/README.md", "not a logo\n");
    entry(&brand, "entries/acme/press", "");
    write(
        &brand,
        "entries/acme/press/files/icon-light.svg",
        "<svg>press</svg>",
    );
    entry(&look, "entries/quiet", "[fields]\nbrand = \"acme/press\"\n");
    commit(&brand);
    commit(&look);
    cds::layout::check(&brand).unwrap();

    let files = |bundle: &Bundle, entry: &cds::door::LoadedEntry| {
        assert!(bundle.fonts.is_empty());
        entry
            .files
            .iter()
            .map(|f| {
                (
                    f.name.clone(),
                    f.path.clone(),
                    f.level.clone(),
                    f.media_type.clone(),
                    f.size,
                )
            })
            .collect::<Vec<_>>()
    };
    let bundle = ask(&pieces, &Above::default(), &[("brand", "acme/press")]);
    let got = files(&bundle, &bundle.entries["brand"]);
    let row = |name: &str, path: &str, level: &str, media: &str, size| {
        (
            name.to_owned(),
            path.to_owned(),
            level.to_owned(),
            media.to_owned(),
            size,
        )
    };
    assert_eq!(
        got,
        [
            row(
                "horizontal-dark.png",
                "entries/acme/files/horizontal-dark.png",
                "acme",
                "image/png",
                11
            ),
            row(
                "icon-light.svg",
                "entries/acme/press/files/icon-light.svg",
                "acme/press",
                "image/svg+xml",
                16
            ),
        ]
    );

    // Reached only through another entry's reference, and put into a folder.
    let out = scratch("files-levels-out").join("here");
    let bundle = ask_with_files(
        &pieces,
        graphic(),
        &Above::default(),
        &chosen(&[("look", "quiet")]),
        Some(&out),
    )
    .unwrap();
    let referred = &bundle.entries["look"].references["brand/acme/press"];
    assert_eq!(referred.files.len(), 2);
    let read = |path: &str| std::fs::read_to_string(out.join(path)).unwrap();
    assert_eq!(read("files/brand/icon-light.svg"), "<svg>press</svg>");
    assert_eq!(read("files/brand/horizontal-dark.png"), "top picture");
}

#[test]
fn check_names_the_files_that_are_not_allowed() {
    let (_, brand, _) = with_categories("files-names");
    entry(
        &brand,
        "entries/acme",
        "[fields]\nmark-variants = [\"icon\"]\nmark-colour-modes = [\"light\"]\n",
    );
    write(&brand, "entries/acme/files/icon-light.svg", "<svg/>");
    // An allowed form without a file is no fault; a level below may allow more.
    entry(
        &brand,
        "entries/acme/press",
        "[fields]\nmark-variants = [\"icon\", \"stamp\"]\n",
    );
    write(&brand, "entries/acme/press/files/stamp-light.svg", "<svg/>");
    cds::layout::check(&brand).unwrap();

    write(&brand, "entries/acme/files/horizontal-light.svg", "<svg/>");
    write(&brand, "entries/acme/files/icon-light.gif", "gif");
    write(&brand, "entries/acme/files/old/icon-light.svg", "<svg/>");
    let message = cds::layout::check(&brand).unwrap_err().to_string();
    assert!(
        message.contains(
            "entries/acme/files/horizontal-light.svg: not named <mark-variants>-<mark-colour-modes> \
             as this entry allows: icon-light"
        ),
        "{message}"
    );
    assert!(
        message.contains("entries/acme/files/icon-light.gif: a file here is one of"),
        "{message}"
    );
    assert!(
        message.contains("files/ holds files, no folders"),
        "{message}"
    );
}

#[test]
fn a_category_without_files_in_its_form_holds_none() {
    let (_, _, look) = with_categories("files-none");
    entry(&look, "entries/quiet", "");
    write(&look, "entries/quiet/files/icon-light.svg", "<svg/>");
    let message = cds::layout::check(&look).unwrap_err().to_string();
    assert!(message.contains("form.toml has no [files]"), "{message}");
}

#[test]
fn a_font_comes_from_the_clients_shelf_before_ours() {
    let (pieces, brand, look) = with_categories("fonts-order");
    family(&look, "plain-sans", "Plain Sans", "our sans");
    family(&look, "house", "House Sans", "our house face");
    entry(
        &look,
        "entries/house",
        "[fields]\nbody-face = [\"Missing Sans\", \"House Sans\", \"sans-serif\"]\n",
    );
    commit(&brand);
    commit(&look);
    cds::layout::check(&look).unwrap();

    // Nothing chosen: the usual faces. No shelf holds a mono face.
    let bundle = ask(&pieces, &Above::default(), &[]);
    let [sans] = &bundle.fonts[..] else {
        panic!("{:?}", bundle.fonts)
    };
    assert_eq!(
        (sans.family.as_str(), sans.level.as_str()),
        ("Plain Sans", "own/cdsl")
    );
    assert_eq!(sans.fields, ["look.body-face"]);
    assert_eq!(sans.faces[0].path, "fonts/plain-sans/plain-sans.ttf");
    assert_eq!(sans.faces[0].media_type, "font/ttf");
    let without: Vec<_> = bundle
        .fonts_without_file
        .iter()
        .map(|w| (w.field.as_str(), w.family.as_str()))
        .collect();
    assert_eq!(
        without,
        [
            ("look.mono-face", "Plain Mono"),
            ("look.mono-face", "monospace")
        ]
    );

    // A chosen family without a file is named, and the next of its list serves.
    let bundle = ask(&pieces, &Above::default(), &[("look", "house")]);
    assert_eq!(bundle.fonts[0].family, "House Sans");
    assert_eq!(bundle.fonts_without_file[0].family, "Missing Sans");

    // The client's shelf counts before ours.
    let client = scratch("fonts-order-client");
    empty_piece(&client);
    family(&client, "their-sans", "Plain Sans", "their sans");
    commit(&client);
    let above = Above {
        client: Some(client.clone()),
        ..Above::default()
    };
    let out = scratch("fonts-order-out");
    let bundle = ask_with_files(&pieces, graphic(), &above, &BTreeMap::new(), Some(&out)).unwrap();
    let name = client.file_name().unwrap().to_str().unwrap();
    assert_eq!(bundle.fonts[0].level, format!("client/{name}"));
    let read = |path: &str| std::fs::read_to_string(out.join(path)).unwrap();
    assert_eq!(read("fonts/their-sans/their-sans.ttf"), "their sans");
    assert_eq!(read("fonts/their-sans/OFL.txt"), "the licence\n");
    assert!(!out.join("fonts/plain-sans").exists());

    // A folder that holds something is refused, before anything is written.
    let again = ask_with_files(&pieces, graphic(), &above, &BTreeMap::new(), Some(&out));
    assert!(again.unwrap_err().to_string().contains("not empty"));
}

#[test]
fn a_clients_folder_may_hold_only_its_entries_and_fonts() {
    let (pieces, brand, look) = with_categories("fonts-bare-client");
    family(&look, "plain-sans", "Plain Sans", "our sans");
    commit(&brand);
    commit(&look);
    let client = scratch("fonts-bare-client-folder");
    entry(&client, "entries/brand", "");
    write(
        &client,
        "entries/brand/files/icon-light.svg",
        "<svg>theirs</svg>",
    );
    family(&client, "their-sans", "Plain Sans", "their sans");
    commit(&client);

    let answer = cds(args![
        "check",
        client.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    assert!(answer.status.success(), "{answer:?}");
    let above = Above {
        client: Some(client.clone()),
        ..Above::default()
    };
    let bundle = ask(&pieces, &above, &[]);
    assert!(bundle.fonts[0].level.starts_with("client/"));

    // With one of the folders of a piece it is held to the whole shape, as before.
    write(
        &client,
        "rules/brand.toml",
        "[card]
margin = 1
",
    );
    commit(&client);
    let refused = ask_with_entries(&pieces, graphic(), &above, &BTreeMap::new());
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("missing context/"), "{message}");
}

/// A family that answers for other names, as `sans-serif`.
fn stand_in(dir: &Path, folder: &str, name: &str, names: &str) {
    family(dir, folder, name, name);
    let at = dir.join(format!("fonts/{folder}/font.toml"));
    let toml = std::fs::read_to_string(&at).unwrap();
    let toml = toml.replace("[[face]]", &format!("stands-for = [{names}]\n\n[[face]]"));
    std::fs::write(at, toml).unwrap();
}

/// The families handed over, each with the names it stands for, and the names without a file.
fn taken(bundle: &Bundle) -> (Vec<String>, Vec<String>) {
    let families = bundle.fonts.iter().map(|f| {
        let stood: Vec<String> = f
            .stands_for
            .iter()
            .map(|s| format!("{}={}", s.field, s.name))
            .collect();
        format!(
            "{} for {} [{}]",
            f.family,
            f.fields.join(","),
            stood.join(",")
        )
    });
    let without = bundle
        .fonts_without_file
        .iter()
        .map(|w| format!("{}: {}", w.field, w.family));
    (families.collect(), without.collect())
}

#[test]
fn a_family_stands_for_names_and_the_usual_face_is_the_last_resort() {
    let (pieces, brand, look) = with_categories("fonts-stands-for");
    let names = "\"sans-serif\", \"system-ui\"";
    stand_in(&look, "plain-sans", "Plain Sans", names);
    stand_in(&look, "plain-serif", "Plain Serif", "\"serif\"");
    stand_in(
        &look,
        "plain-mono",
        "Plain Mono",
        "\"monospace\", \"ui-monospace\"",
    );
    for (name, faces) in [
        ("generic", "[\"system-ui\", \"sans-serif\"]"),
        ("theirs", "[\"Inter\", \"sans-serif\"]"),
        ("serif", "[\"X\", \"serif\"]"),
        ("nowhere", "[\"Nowhere\"]"),
    ] {
        entry(
            &look,
            &format!("entries/{name}"),
            &format!("[fields]\nbody-face = {faces}\nmono-face = [\"ui-monospace\"]\n"),
        );
    }
    commit(&brand);
    commit(&look);
    cds::layout::check(&look).unwrap();

    let mono = "Plain Mono for look.mono-face [look.mono-face=ui-monospace]";
    let got = |name: &str| taken(&ask(&pieces, &Above::default(), &[("look", name)]));
    // A generic name that is answered is not one without a file.
    let (fonts, without) = got("generic");
    assert_eq!(
        fonts,
        [
            "Plain Sans for look.body-face [look.body-face=system-ui]",
            mono
        ]
    );
    assert!(without.is_empty(), "{without:?}");
    let (fonts, without) = got("theirs");
    assert_eq!(
        fonts,
        [
            "Plain Sans for look.body-face [look.body-face=sans-serif]",
            mono
        ]
    );
    assert_eq!(without, ["look.body-face: Inter"]);
    let (fonts, without) = got("serif");
    assert_eq!(
        fonts[0],
        "Plain Serif for look.body-face [look.body-face=serif]"
    );
    assert_eq!(without, ["look.body-face: X"]);
    // Nothing of the list: the usual face, which came by its own name.
    let (fonts, without) = got("nowhere");
    assert_eq!(fonts[0], "Plain Sans for look.body-face []");
    assert_eq!(without, ["look.body-face: Nowhere"]);

    // The usual face of the category itself, not what a kind of work wants of it.
    write(
        &pieces.join("cdsa"),
        "usual.toml",
        "contract = 1\n\n[graphic.look]\nbody-face = [\"Poster Face\"]\n",
    );
    commit(&pieces.join("cdsa"));
    let (fonts, without) = taken(&ask(&pieces, &Above::default(), &[]));
    assert!(
        fonts[0].starts_with("Plain Sans for look.body-face"),
        "{fonts:?}"
    );
    assert_eq!(without, ["look.body-face: Poster Face"]);

    // A client's stand-in comes before ours; a family of the name itself before any stand-in.
    let client = scratch("fonts-stands-for-client");
    stand_in(
        &client,
        "theirs",
        "Theirs",
        "\"sans-serif\", \"Plain Sans\"",
    );
    commit(&client);
    let above = Above {
        client: Some(client),
        ..Above::default()
    };
    let (fonts, _) = taken(&ask(&pieces, &above, &[("look", "theirs")]));
    assert_eq!(
        fonts[0],
        "Theirs for look.body-face [look.body-face=sans-serif]"
    );
    let (fonts, _) = taken(&ask(&pieces, &above, &[("look", "nowhere")]));
    assert_eq!(fonts[0], "Plain Sans for look.body-face []");
}

#[test]
fn one_family_of_a_shelf_stands_for_a_name() {
    let (pieces, brand, look) = with_categories("fonts-stands-twice");
    stand_in(&look, "one", "One", "\"serif\"");
    stand_in(&look, "two", "Two", "\"serif\"");
    commit(&brand);
    commit(&look);
    let said = "fonts/two: fonts/one already stands for \"serif\"";
    let message = cds::layout::check(&look).unwrap_err().to_string();
    assert!(message.contains(said), "{message}");
    let refused = ask_with_entries(&pieces, graphic(), &Above::default(), &BTreeMap::new());
    let message = refused.unwrap_err().to_string();
    assert!(message.contains(said), "{message}");
}

#[test]
fn two_folders_with_one_family_are_refused() {
    let (pieces, brand, look) = with_categories("fonts-twice");
    family(&look, "plain-sans", "Plain Sans", "one");
    family(&look, "plain-sans-2", "Plain Sans", "two");
    commit(&brand);
    commit(&look);
    let said = "fonts/plain-sans-2: the family \"Plain Sans\" is already held by fonts/plain-sans";
    let message = cds::layout::check(&look).unwrap_err().to_string();
    assert!(message.contains(said), "{message}");
    let refused = ask_with_entries(&pieces, graphic(), &Above::default(), &BTreeMap::new());
    let message = refused.unwrap_err().to_string();
    assert!(message.contains(said), "{message}");
}

#[test]
fn check_wants_every_file_of_a_font_named() {
    let (_, _, look) = with_categories("fonts-faults");
    family(&look, "plain-sans", "Plain Sans", "bytes");
    write(&look, "fonts/plain-sans/stray.ttf", "bytes");
    write(&look, "fonts/loose.ttf", "bytes");
    write(
        &look,
        "fonts/bare/font.toml",
        font_toml("Bare", "bare.exe").replace("weight = 400", "weight = [700, 100]"),
    );
    let message = cds::layout::check(&look).unwrap_err().to_string();
    for said in [
        "fonts/plain-sans/stray.ttf: not named in font.toml",
        "fonts/loose.ttf: a loose file",
        "fonts/bare/bare.exe: named in font.toml and not there",
        "fonts/bare/bare.exe: a face is a ttf, otf, woff or woff2 file",
        "face bare.exe: weight: from 1 to 1000",
    ] {
        assert!(message.contains(said), "{said}: {message}");
    }
}

fn sha256(text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A Git LFS pointer for `real`, and where the repository's own store keeps the file.
fn pointer(real: &str) -> (String, String) {
    let hex = sha256(real);
    let pointer = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{hex}\nsize {}\n",
        real.len()
    );
    let kept = format!(".git/lfs/objects/{}/{}/{hex}", &hex[..2], &hex[2..4]);
    (pointer, kept)
}

#[test]
fn a_git_lfs_pointer_is_never_handed_over() {
    let (pieces, brand, look) = with_categories("files-lfs");
    let real = "the real logo, which Git LFS keeps";
    let (text, kept) = pointer(real);
    entry(&brand, "entries/acme", "");
    write(&brand, "entries/acme/files/icon-light.svg", &text);
    commit(&brand);
    commit(&look);

    // The answer describes the file itself, whether it is here or not.
    let bundle = ask(&pieces, &Above::default(), &[("brand", "acme")]);
    let file = &bundle.entries["brand"].files[0];
    assert_eq!(file.size, real.len() as u64);
    assert_eq!(file.digest, format!("sha256:{}", sha256(real)));

    let out = scratch("files-lfs-out").join("here");
    let get = || {
        ask_with_files(
            &pieces,
            graphic(),
            &Above::default(),
            &chosen(&[("brand", "acme")]),
            Some(&out),
        )
    };
    let message = get().unwrap_err().to_string();
    assert!(message.contains("lfs pull"), "{message}");
    assert!(!out.exists(), "nothing is written when a file is missing");

    // Wrong bytes in the store are as good as none.
    write(&brand, &kept, "something else");
    assert!(get().is_err());

    write(&brand, &kept, real);
    get().unwrap();
    let got = std::fs::read_to_string(out.join("files/brand/icon-light.svg")).unwrap();
    assert_eq!(got, real);
}

#[test]
fn a_design_without_files_is_answered_as_before() {
    let pieces = world("files-absent");
    let bundle = ask(&pieces, &Above::default(), &[]);
    let answer = serde_json::to_value(bundle).unwrap();
    for key in ["fonts", "fontsWithoutFile"] {
        assert_eq!(answer.get(key), None, "{key}");
    }
}

#[test]
fn a_lookup_passes_over_what_a_later_version_added_and_check_refuses_it() {
    let (pieces, brand, look) = with_categories("files-newer");
    let form = format!("{BRAND_FORM}colour-of-tomorrow = true\n");
    write(&brand, "form.toml", form);
    entry(&brand, "entries/acme", "since = \"2027\"\n");
    write(&brand, "entries/acme/sounds/jingle.wav", "bytes");
    commit(&brand);
    commit(&look);
    git(&brand, &["status", "--porcelain"]);

    let message = cds::layout::check(&brand).unwrap_err().to_string();
    for said in [
        "unknown key colour-of-tomorrow",
        "unknown key since",
        "entries/acme/sounds/entry.toml: missing; a sublevel has one, else this is a folder that",
    ] {
        assert!(message.contains(said), "{said}: {message}");
    }

    let at = pieces.to_str().unwrap();
    let out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--pieces",
        at,
        "--entry",
        "brand=acme"
    ]);
    assert!(out.status.success(), "{:?}", out);
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["entries"]["brand"]["resolved"], "acme");
    let said = String::from_utf8(out.stderr).unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.contains("unknown key since"), "{said}");

    // Every other command that reads for use does the same.
    let quality = pieces.join("cdsq");
    write(&quality, "README.md", "# cdsq\n");
    write(
        &quality,
        "checks/brand.toml",
        "contract = 1\ncategory = \"brand\"\nweight = 1\n\n[[check]]\nfield = \"character\"\n\
         who = \"person\"\nhow = \"Read.\"\nask = \"So?\"\nkept = \"So.\"\n",
    );
    commit(&quality);
    for command in [
        &["show", "brand", "acme"][..],
        &["list", "brand"],
        &["list", "brand", "--json"],
        &["checks", "--kind", "graphic.card", "--entry", "brand=acme"],
    ] {
        let mut words: Vec<&std::ffi::OsStr> = command.iter().map(std::ffi::OsStr::new).collect();
        words.extend(["--pieces", at].map(std::ffi::OsStr::new));
        let out = cds(&words);
        assert!(out.status.success(), "{command:?}: {out:?}");
        let said = String::from_utf8(out.stderr).unwrap();
        assert_eq!(said.lines().count(), 1, "{command:?}: {said}");
        assert!(said.contains("unknown key since"), "{command:?}: {said}");
    }
    // Checking refuses what reading passes over; the form and entries are held above.
    let out = cds(args!["check", quality.to_str().unwrap()]);
    assert!(refusal(&out).reason.contains("unknown key weight"));

    // A fault that every version knows still refuses, and alone.
    entry(&brand, "entries/acme", "state = \"finished\"\n");
    commit(&brand);
    let out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--pieces",
        at,
        "--entry",
        "brand=acme"
    ]);
    assert!(refusal(&out).to_string().contains("state: must be"));
}

#[test]
fn the_program_takes_a_folder_for_the_files() {
    let (pieces, brand, look) = with_categories("files-program");
    family(&look, "plain-sans", "Plain Sans", "our sans");
    commit(&brand);
    commit(&look);
    let out = scratch("files-program-out").join("here");
    let answer = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--pieces",
        pieces.to_str().unwrap(),
        "--files",
        out.to_str().unwrap()
    ]);
    assert!(answer.status.success(), "{answer:?}");
    assert!(out.join("fonts/plain-sans/plain-sans.ttf").is_file());
    let answer: Value = serde_json::from_slice(&answer.stdout).unwrap();
    assert_eq!(answer["fonts"][0]["fields"][0], "look.body-face");
    assert_eq!(answer["fontsWithoutFile"][0]["family"], "Plain Mono");
}
