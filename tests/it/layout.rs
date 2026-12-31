use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::layout::{self, FormShape, has_form};
use std::path::Path;

#[test]
fn reads_form_entries_sublevels_shared_and_examples() {
    let dir = scratch("layout-read");
    write(&dir, "README.md", "# cdsv\n");
    write(&dir, "guide.md", "# How to describe voices\n");
    write(
        &dir,
        "form.toml",
        r#"
contract = 1
category = "voice"
shape = "fields"
about = "How a voice sounds."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character traits."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never do."
type = "list"
check = "person"

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast it speaks."
type = "number"
unit = "words per minute"
min = 60
max = 300
identity = false
check = "code"
source = ["ssml"]

[[field]]
id = "breath"
group = "delivery"
about = "How much breath is heard."
type = "choice"
open = true
check = "person"
values = [
  { id = "none", about = "clean" },
  { id = "audible", about = "heard" },
]

[[source]]
id = "ssml"
title = "SSML 1.1"
url = "https://www.w3.org/TR/speech-synthesis11/"
about = "prosody"
"#,
    );
    write(
        &dir,
        "entries/ada/entry.toml",
        r#"
contract = 1
about = "Patient narrator."
state = "agreed"
clear = []

[fields]
pace = 140
breath = "none"
"#,
    );
    write(&dir, "entries/ada/words.md", "Warm and clear.\n");
    write(
        &dir,
        "entries/ada/examples/calm-explainer/example.toml",
        r#"
contract = 1
shows = ["pace", "breath"]
like = true
note = "Listen to the pauses."
"#,
    );
    write(
        &dir,
        "entries/ada/examples/calm-explainer/sample.wav",
        b"RIFFdata",
    );
    write(
        &dir,
        "entries/ada/at-work/entry.toml",
        r#"
contract = 1
about = "Faster for meetings."

[fields]
pace = 165
"#,
    );
    write(
        &dir,
        "entries/ada/at-work/tired/entry.toml",
        r#"
contract = 1
about = "Tired at work."
"#,
    );
    write(
        &dir,
        "entries/ada/at-work/tired/late/entry.toml",
        r#"
contract = 1
about = "Late at night."
clear = ["breath"]

[fields]
pace = 120
"#,
    );
    write(
        &dir,
        "shared/tired/entry.toml",
        r#"
contract = 1
about = "Lower energy."

[fields]
pace = 115
"#,
    );
    // Non-design files in the root are left untouched.
    write(&dir, "notes.txt", "extra\n");

    assert!(has_form(&dir));

    let cat = layout::read_folder(&dir).unwrap();
    assert_eq!(cat.form.category, "voice");
    assert_eq!(cat.form.shape, FormShape::Fields);
    assert_eq!(cat.form.field.len(), 5);

    let ada = cat.entries.get("ada").unwrap();
    assert_eq!(ada.meta.about, "Patient narrator.");
    assert_eq!(ada.examples.len(), 1);
    assert_eq!(ada.examples[0].id, "calm-explainer");
    assert_eq!(
        ada.examples[0].files[0].path,
        "entries/ada/examples/calm-explainer/sample.wav"
    );

    let late = ada
        .children
        .get("at-work")
        .unwrap()
        .children
        .get("tired")
        .unwrap()
        .children
        .get("late")
        .unwrap();
    assert_eq!(late.path, "ada/at-work/tired/late");
    assert_eq!(late.meta.clear, ["breath"]);
    assert_eq!(late.meta.fields["pace"], serde_json::json!(120));

    let shared_tired = cat.shared.get("tired").unwrap();
    assert_eq!(shared_tired.meta.fields["pace"], serde_json::json!(115));

    // A folder without form.toml keeps the older shape.
    let old = scratch("layout-old-shape");
    empty_piece(&old);
    assert!(!has_form(&old));
}

#[test]
fn reads_parts_shape_form_and_entries() {
    let dir = scratch("layout-parts");
    write(&dir, "README.md", "# cdso\n");
    write(&dir, "guide.md", "# Outlines\n");
    write(
        &dir,
        "form.toml",
        r#"
contract = 1
category = "outline"
shape = "parts"
about = "A proven structure."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character traits."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never do."
type = "list"
check = "person"

[[group]]
id = "whole"
about = "Whole outline."

[[group]]
id = "part"
about = "Each part."

[[field]]
id = "arc"
group = "whole"
about = "Overall arc."
type = "text"
check = "person"

[[part_field]]
id = "length"
group = "part"
about = "Share of total length."
type = "number"
min = 1
max = 100
check = "code"
"#,
    );
    write(
        &dir,
        "entries/tutorial/entry.toml",
        r#"
contract = 1
about = "Step-by-step tutorial."

[fields]
arc = "problem to working result"

[[part]]
id = "opening"
about = "What it is for."
[part.fields]
length = 10
"#,
    );
    write(&dir, "shared/README.md", "shared\n");

    let cat = layout::read_folder(&dir).unwrap();
    assert_eq!(cat.form.shape, FormShape::Parts);
    assert_eq!(cat.form.part_field.len(), 1);
    let tut = cat.entries.get("tutorial").unwrap();
    assert_eq!(tut.meta.part.len(), 1);
    assert_eq!(tut.meta.part[0].id, "opening");
    assert_eq!(tut.meta.part[0].fields["length"], serde_json::json!(10));
}

fn valid_voice(name: &str) -> std::path::PathBuf {
    let dir = scratch(name);
    write(&dir, "README.md", "# cdsv\n");
    write(&dir, "guide.md", "# Voices\n");
    write(
        &dir,
        "form.toml",
        r#"
contract = 1
category = "voice"
shape = "fields"
about = "How a voice sounds."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character traits."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never do."
type = "list"
check = "person"

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast."
type = "number"
min = 60
max = 300
check = "code"
source = ["ssml"]

[[field]]
id = "breath"
group = "delivery"
about = "Breathiness."
type = "choice"
check = "person"
values = [{ id = "none", about = "clean" }]

[[source]]
id = "ssml"
title = "SSML"
url = "https://www.w3.org/TR/speech-synthesis11/"
"#,
    );
    write(
        &dir,
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Narrator.\"\n\n[fields]\npace = 140\nbreath = \"none\"\n",
    );
    write(&dir, "shared/README.md", "shared\n");
    dir
}

#[test]
fn cds_check_passes_for_valid_new_layout_and_refuses_all_faults_at_once() {
    let dir = valid_voice("layout-check-ok");
    let out = cds(args!["check", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: layout::Report = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report.category, "voice");
    assert_eq!(report.fields, 5);
    assert_eq!(report.entries, 1);

    // Multiple faults across form.toml, entry.toml, example.toml and missing guide.md
    // are all reported in a single refusal with file and field.
    let bad = valid_voice("layout-check-bad");
    std::fs::remove_file(bad.join("guide.md")).unwrap();
    write(
        &bad,
        "form.toml",
        r#"
contract = 2
category = "Voice!"
shape = "fields"
about = ""

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "missing-group"
about = "How fast."
type = "number"
min = 60
max = 300
check = "nobody"
source = ["missing-source"]

[[part_field]]
id = "len"
group = "delivery"
about = "Len."
type = "number"
check = "code"
"#,
    );
    write(
        &bad,
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Narrator.\"\nclear = [\"unknown-clear\"]\n\n[fields]\npace = 999\nunknown-field = 1\n",
    );
    write(
        &bad,
        "entries/ada/examples/bad-ex/example.toml",
        "contract = 1\nshows = [\"nope\"]\nnote = \"\"\n",
    );
    std::fs::create_dir_all(bad.join("entries/empty-entry")).unwrap();

    let out = cds(args!["check", bad.to_str().unwrap()]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    for expected in [
        "guide.md: missing",
        "form.toml: contract",
        "form.toml: category",
        "form.toml: about",
        "form.toml: field pace: group",
        "form.toml: field pace: check",
        "form.toml: field pace: source",
        "form.toml: part_field",
        "entries/ada/entry.toml: clear",
        "entries/ada/entry.toml: pace",
        "entries/ada/entry.toml: unknown-field",
        "entries/ada/examples/bad-ex/example.toml: shows",
        "entries/ada/examples/bad-ex/example.toml: note",
        "entries/ada/examples/bad-ex: no file besides example.toml",
        "entries/empty-entry/entry.toml: missing",
    ] {
        assert!(
            err.reason.contains(expected),
            "{expected:?} missing from {:?}",
            err.reason
        );
    }
}

#[test]
fn usual_values_fit_the_forms_they_speak_about() {
    let pieces = scratch("layout-usual");
    let in_pieces = |piece: &str| {
        let dir = pieces.join(piece);
        std::fs::rename(valid_voice(&format!("layout-usual-{piece}")), &dir).unwrap();
        dir
    };
    let voice = in_pieces("cdsv");
    write(
        &voice,
        "usual.toml",
        "contract = 1\n\n[voice]\npace = 140\n\n[dark.voice]\npace = 120\n",
    );
    let read = layout::read_folder(&voice).unwrap().usual;
    assert_eq!(read.values["voice"]["pace"], 140);
    assert_eq!(read.dark["voice"]["pace"], 120);

    write(
        &voice,
        "usual.toml",
        "[voice]\npace = 900\nloud = 1\nsignature = \"x\"\n\n[dark]\nvoice = 3\n",
    );
    let out = cds(args!["check", voice.to_str().unwrap()]);
    let reason = refusal(&out).reason;
    for expected in [
        "usual.toml: contract",
        "usual.toml: voice: pace",
        "usual.toml: voice: loud: not in form.toml",
        "usual.toml: voice: signature: only an entry has it",
        "usual.toml: dark: voice",
    ] {
        assert!(reason.contains(expected), "{expected:?} not in {reason:?}");
    }

    // What it says about another category needs that category's form.
    let other = in_pieces("cdsz");
    let form = std::fs::read_to_string(other.join("form.toml")).unwrap();
    write(
        &other,
        "form.toml",
        form.replace("category = \"voice\"", "category = \"sound\""),
    );
    write(
        &voice,
        "usual.toml",
        "contract = 1\n\n[sound]\npace = 900\n",
    );
    let voice_dir = voice.to_str().unwrap();
    assert!(cds(args!["check", voice_dir]).status.success());
    let out = cds(args![
        "check",
        voice_dir,
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    let reason = refusal(&out).reason;
    assert!(reason.contains("usual.toml: sound: pace"), "{reason}");
}

#[test]
fn cds_check_matches_sibling_repositories() {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let cdsv = ["cdsv", "cln-cdsv"]
        .into_iter()
        .map(|n| parent.join(n))
        .find(|d| d.join("form.toml").is_file());
    if let Some(dir) = cdsv {
        let out = cds(args!["check", dir.to_str().unwrap()]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }
}

fn show_world(name: &str) -> std::path::PathBuf {
    let pieces = scratch(name);
    let voice = pieces.join("cdsv");
    write(&voice, "README.md", "# cdsv\n");
    write(&voice, "guide.md", "# Voices\n");
    write(
        &voice,
        "form.toml",
        r#"
contract = 1
category = "voice"
shape = "fields"
about = "How a voice sounds."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character traits."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never do."
type = "list"
check = "person"

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast it speaks."
type = "number"
unit = "words per minute"
min = 60
max = 300
check = "code"

[[field]]
id = "breath"
group = "delivery"
about = "How much breath is heard."
type = "choice"
check = "person"
values = [
  { id = "none", about = "clean, no breath heard" },
  { id = "audible", about = "breath heard between sentences" },
]

[[field]]
id = "tone-note"
group = "delivery"
about = "Extra note."
type = "text"
check = "person"
"#,
    );
    write(
        &voice,
        "entries/ada/entry.toml",
        r#"
contract = 1
about = "Patient narrator."
state = "agreed"

[fields]
pace = 140
breath = "none"
tone-note = "gentle"
"#,
    );
    write(&voice, "entries/ada/words.md", "Top words.\n");
    write(
        &voice,
        "entries/ada/examples/calm/example.toml",
        "contract = 1\nshows = [\"breath\"]\nlike = true\nnote = \"Steady breath.\"\n",
    );
    write(&voice, "entries/ada/examples/calm/sample.wav", b"RIFF");

    write(
        &voice,
        "entries/ada/at-work/entry.toml",
        r#"
contract = 1
about = "Faster for meetings."
clear = ["tone-note"]

[fields]
pace = 165
"#,
    );
    write(&voice, "entries/ada/at-work/words.md", "Sublevel words.\n");

    write(
        &voice,
        "entries/ada/at-work/tired/entry.toml",
        r#"
contract = 1
about = "Late meeting."

[fields]
breath = "audible"
"#,
    );
    write(
        &voice,
        "shared/tired/entry.toml",
        r#"
contract = 1
about = "Lower energy."

[fields]
pace = 115
"#,
    );
    write(&voice, "shared/tired/words.md", "Shared words.\n");

    write(
        &voice,
        "entries/bruno/entry.toml",
        "contract = 1\nabout = \"Deep narrator.\"\n",
    );
    write(
        &voice,
        "shared/warm/entry.toml",
        "contract = 1\nabout = \"Warm.\"\n",
    );
    pieces
}

#[test]
fn cds_show_resolves_sublevels_shared_examples_words_and_fallbacks() {
    let pieces = show_world("layout-show");

    // Combining sublevel + shared, clear, example-over-field, and deeper level winning back.
    let out = cds(args![
        "show",
        "voice",
        "ada/at-work + tired",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    // pace comes from shared/tired (115), breath is overridden by example calm from ada,
    // tone-note was cleared at ada/at-work.
    assert!(text.contains("pace = 115"), "{text}");
    assert!(text.contains("shared/tired"), "{text}");
    assert!(text.contains("How fast it speaks."), "{text}");
    assert!(text.contains("calm"), "{text}");
    assert!(text.contains("clean, no breath heard"), "{text}");
    assert!(!text.contains("tone-note"), "{text}");
    // Words appear top down: ada -> ada/at-work -> shared/tired.
    let top_at = text.find("Top words.").unwrap();
    let sub_at = text.find("Sublevel words.").unwrap();
    let shared_at = text.find("Shared words.").unwrap();
    assert!(top_at < sub_at && sub_at < shared_at, "{text}");
    assert!(
        text.contains("entries/ada/examples/calm/sample.wav"),
        "{text}"
    );
    assert!(text.contains("Steady breath."), "{text}");

    // Deeper level sets breath again, winning over the example on ada.
    let out = cds(args![
        "show",
        "voice",
        "ada/at-work/tired",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let data: layout::ShowReport = serde_json::from_slice(&out.stdout).unwrap();
    let breath = data.fields.iter().find(|f| f.id == "breath").unwrap();
    assert_eq!(breath.value, Some(serde_json::json!("audible")));
    assert_eq!(breath.level, "ada/at-work/tired");
    assert!(breath.example.is_none());

    // Missing sublevel answers with nearest level above and says so FIRST.
    let out = cds(args![
        "show",
        "voice",
        "ada/at-work/missing + tired",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    let first_line = text.lines().next().unwrap();
    assert!(
        first_line.contains("ada/at-work/missing") && first_line.contains("ada/at-work"),
        "{text}"
    );

    // Missing root entry is refused and names the entries there are.
    let out = cds(args![
        "show",
        "voice",
        "nobody",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::NotFound);
    assert!(
        err.reason.contains("ada") && err.reason.contains("bruno"),
        "{}",
        err.reason
    );

    // Missing shared entry is refused and names the shared entries there are.
    let out = cds(args![
        "show",
        "voice",
        "ada + missing",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::NotFound);
    assert!(
        err.reason.contains("tired") && err.reason.contains("warm"),
        "{}",
        err.reason
    );
}

#[test]
fn cds_list_prints_tree_of_names_with_about() {
    let pieces = show_world("layout-list");
    let tone = pieces.join("cdst");
    write(&tone, "README.md", "# cdst\n");
    write(&tone, "guide.md", "# Tone\n");
    write(
        &tone,
        "form.toml",
        r#"
contract = 1
category = "tone"
shape = "fields"
about = "How prose is written."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"
"#,
    );
    write(
        &tone,
        "entries/plain/entry.toml",
        "contract = 1\nabout = \"Short sentences.\"\n",
    );
    write(&tone, "shared/README.md", "shared\n");

    // One category.
    let out = cds(args!["list", "voice", "--pieces", pieces.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "voice — How a voice sounds.",
            "  ada — Patient narrator.",
            "    ada/at-work — Faster for meetings.",
            "      ada/at-work/tired — Late meeting.",
            "  bruno — Deep narrator.",
            "  + tired — Lower energy.",
            "  + warm — Warm.",
        ]
    );

    // All categories.
    let out = cds(args!["list", "--pieces", pieces.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("tone — How prose is written.\n  plain — Short sentences.\n"),
        "{text}"
    );
    assert!(text.contains("voice — How a voice sounds.\n"), "{text}");
}

#[test]
fn parts_shape_examples_override_part_fields_refs_keep_category_and_dup_parts_fail() {
    let pieces = scratch("layout-parts-repair");
    let voice = pieces.join("cdsv");
    write(&voice, "README.md", "# cdsv\n");
    write(&voice, "guide.md", "# Voices\n");
    write(
        &voice,
        "form.toml",
        r#"
contract = 1
category = "voice"
shape = "fields"
about = "Voice."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"
"#,
    );
    write(
        &voice,
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Ada.\"\nstate = \"agreed\"\n",
    );
    write(&voice, "shared/README.md", "shared\n");

    let keynote = pieces.join("cdsk");
    write(&keynote, "README.md", "# cdsk\n");
    write(&keynote, "guide.md", "# Keynotes\n");
    write(
        &keynote,
        "form.toml",
        r#"
contract = 1
category = "keynote"
shape = "parts"
about = "Performance on a timeline."

[[group]]
id = "essence"
about = "What holds it together."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"

[[group]]
id = "refs"
about = "References."

[[group]]
id = "part"
about = "Each part."

[[field]]
id = "voice"
group = "refs"
about = "Default voice."
type = "ref"
category = "voice"
check = "person"

[[part_field]]
id = "length"
group = "part"
about = "Part length."
type = "number"
check = "code"

[[part_field]]
id = "alpha"
group = "part"
about = "After length in form.toml."
type = "text"
check = "person"
"#,
    );
    write(
        &keynote,
        "entries/launch/entry.toml",
        r#"
contract = 1
about = "Launch keynote."

[fields]
voice = "ada"

[[part]]
id = "opening"
about = "Hook."
[part.fields]
alpha = "first"
length = 10
"#,
    );
    write(
        &keynote,
        "entries/launch/examples/pacing/example.toml",
        "contract = 1\nshows = [\"length\"]\nlike = true\nnote = \"Hold opening.\"\n",
    );
    write(
        &keynote,
        "entries/launch/examples/pacing/clip.mp4",
        b"mp4data",
    );
    write(
        &keynote,
        "entries/launch/short/entry.toml",
        r#"
contract = 1
about = "Short version."

[[part]]
id = "opening"
about = "Hook."
[part.fields]
length = 5
"#,
    );
    write(&keynote, "shared/README.md", "shared\n");

    // Unrelated broken/unborn sibling repo must not abort `cds show keynote ...`.
    write(&pieces.join("broken-other"), "form.toml", "not = [toml\n");

    let out = cds(args![
        "show",
        "keynote",
        "launch",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: cds::layout::ShowReport = serde_json::from_slice(&out.stdout).unwrap();
    let voice_ref = report.fields.iter().find(|f| f.id == "voice").unwrap();
    assert_eq!(voice_ref.category.as_deref(), Some("voice"));
    let opening = &report.parts[0];
    // Part fields follow form.toml part_field declaration order (`length` before `alpha`).
    let field_ids: Vec<&str> = opening.fields.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(field_ids, ["length", "alpha"]);
    // Example override applies to part_field `length`.
    assert_eq!(
        opening.fields[0].example.as_ref().map(|e| e.id.as_str()),
        Some("pacing")
    );

    // Plain text mentions the ref target category.
    let out = cds(args![
        "show",
        "keynote",
        "launch",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("ref voice"), "{text}");

    // Deeper level setting `length` again clears the example override.
    let out = cds(args![
        "show",
        "keynote",
        "launch/short",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json",
    ]);
    let report: cds::layout::ShowReport = serde_json::from_slice(&out.stdout).unwrap();
    assert!(report.parts[0].fields[0].example.is_none());
    assert_eq!(report.parts[0].fields[0].value, Some(serde_json::json!(5)));

    // Duplicate [[part]] id in one entry.toml is refused by cds check.
    write(
        &keynote,
        "entries/dup/entry.toml",
        r#"
contract = 1
about = "Dup parts."

[[part]]
id = "opening"
about = "First."

[[part]]
id = "opening"
about = "Second."
"#,
    );
    let out = cds(args!["check", keynote.to_str().unwrap()]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("duplicate part id"), "{}", err.reason);

    // Mixed entry with `from` validates and parses.
    std::fs::remove_dir_all(keynote.join("entries/dup")).unwrap();
    write(
        &keynote,
        "entries/mixed/entry.toml",
        r#"
contract = 1
about = "Mixed keynote."
from = [{ entry = "launch", takes = "the opening" }]
"#,
    );
    let out = cds(args!["check", keynote.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

#[test]
fn cds_list_trials_prints_first_two_lines_of_learned_md() {
    let pieces = show_world("layout-list-trials");
    let cdse = pieces.join("cdse");
    write(&cdse, "trials/README.md", "# Trials\n");
    write(&cdse, "trials/voice/ada/brief.md", "Warm narrator.\n");
    write(
        &cdse,
        "trials/voice/ada/learned.md",
        "Warm software narrator.\nGraduated: candidate b to voice/ada.\n\nExtra notes.\n",
    );
    write(&cdse, "trials/voice/villain/brief.md", "Deep villain.\n");
    write(
        &cdse,
        "trials/voice/villain/learned.md",
        "Theatrical deep voice.\nRests: too theatrical for a narrator, good for a villain.\n",
    );
    write(&cdse, "trials/tone/crisp/brief.md", "Crisp.\n");
    write(
        &cdse,
        "trials/tone/crisp/learned.md",
        "Crisp direct tone.\nOpen: ready for review.\n",
    );

    let out = cds(args![
        "list",
        "--trials",
        "voice",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains(
            "voice/ada\n  Warm software narrator.\n  Graduated: candidate b to voice/ada.\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("voice/villain\n  Theatrical deep voice.\n  Rests: too theatrical"),
        "{text}"
    );
    assert!(!text.contains("tone/crisp"), "{text}");
    assert!(!text.contains("Extra notes"), "{text}");

    let all = cds(args![
        "list",
        "--trials",
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    assert_eq!(all.status.code(), Some(0), "{all:?}");
    let all_text = String::from_utf8(all.stdout).unwrap();
    assert!(all_text.contains("tone/crisp"), "{all_text}");
    assert!(all_text.contains("voice/ada"), "{all_text}");
}

#[test]
fn cds_list_json_outputs_program_graph_nodes_with_edges_and_digests() {
    let pieces = show_world("layout-list-json");
    write(
        &pieces.join("cdsv"),
        "entries/mixed/entry.toml",
        r#"
contract = 1
about = "Mixed voice."
state = "agreed"
from = [{ entry = "ada", takes = "the calm" }]

[fields]
pace = 130
"#,
    );
    let voice_commit = commit(&pieces.join("cdsv"));

    write(
        &pieces.join("cds"),
        "styles/base.toml",
        "contract = 1\nid = \"base\"\nintent = \"Base.\"\nkinds = \"*\"\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"ada\"\n",
    );
    write(
        &pieces.join("cds"),
        "styles/film.toml",
        "contract = 1\nid = \"film\"\nintent = \"Film.\"\nkinds = \"*\"\npieces = []\nstate = \"agreed\"\ninclude = [\"base\"]\n\n[entries]\nvoice = \"ada/at-work + tired\"\n",
    );
    let cds_commit = commit(&pieces.join("cds"));

    let out = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let nodes: Vec<cds::layout::ListNode> = serde_json::from_slice(&out.stdout).unwrap();

    let sub = nodes.iter().find(|n| n.id == "voice/ada/at-work").unwrap();
    assert_eq!(sub.kind, cds::layout::NodeKind::Entry);
    assert_eq!(sub.commit.as_deref(), Some(voice_commit.as_str()));
    assert!(sub.digest.starts_with("sha256:"));
    assert_eq!(sub.was, Vec::<String>::new());
    assert!(sub.edges.iter().any(|e| {
        e.to == "voice/ada" && e.kind == cds::layout::EdgeKind::Sublevel && e.takes.is_none()
    }));

    let mixed = nodes.iter().find(|n| n.id == "voice/mixed").unwrap();
    assert_eq!(mixed.state, "agreed");
    assert!(mixed.edges.iter().any(|e| {
        e.to == "voice/ada"
            && e.kind == cds::layout::EdgeKind::From
            && e.takes.as_deref() == Some("the calm")
    }));

    let shared = nodes.iter().find(|n| n.id == "voice/shared/tired").unwrap();
    assert_eq!(shared.kind, cds::layout::NodeKind::Shared);

    let film = nodes.iter().find(|n| n.id == "style/film").unwrap();
    assert_eq!(film.kind, cds::layout::NodeKind::Style);
    assert_eq!(film.commit.as_deref(), Some(cds_commit.as_str()));
    assert_eq!(film.state, "agreed");
    assert!(
        film.edges
            .iter()
            .any(|e| { e.to == "style/base" && e.kind == cds::layout::EdgeKind::Includes })
    );
    assert!(
        film.edges
            .iter()
            .any(|e| { e.to == "voice/ada/at-work" && e.kind == cds::layout::EdgeKind::Uses })
    );
    assert!(
        film.edges
            .iter()
            .any(|e| { e.to == "voice/shared/tired" && e.kind == cds::layout::EdgeKind::Uses })
    );
}

#[test]
fn cds_check_requires_essence_group_and_fields() {
    let dir = scratch("layout-missing-essence");
    write(&dir, "README.md", "# cdsv\n");
    write(&dir, "guide.md", "# Voices\n");
    write(
        &dir,
        "form.toml",
        r#"
contract = 1
category = "voice"
shape = "fields"
about = "How a voice sounds."

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast."
type = "number"
check = "code"
"#,
    );
    write(&dir, "entries/README.md", "entries\n");
    write(&dir, "shared/README.md", "shared\n");

    let out = cds(args!["check", dir.to_str().unwrap()]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("essence"), "{}", err.reason);
    assert!(err.reason.contains("character"), "{}", err.reason);
    assert!(err.reason.contains("signature"), "{}", err.reason);
    assert!(err.reason.contains("never"), "{}", err.reason);
}

#[test]
fn cds_list_json_uses_head_commit_style_resolved_digests_and_sublevel_from() {
    let pieces = show_world("layout-list-json-repairs");
    write(
        &pieces.join("cdsv"),
        "entries/mixed/entry.toml",
        r#"
contract = 1
about = "Draft mixed parent."
state = "draft"
"#,
    );
    write(
        &pieces.join("cdsv"),
        "entries/mixed/sub/entry.toml",
        r#"
contract = 1
about = "Agreed child under draft parent."
state = "agreed"
from = [{ entry = "ada/at-work", takes = "the calm" }]

[fields]
pace = 130
"#,
    );
    let voice_commit = commit(&pieces.join("cdsv"));

    write(
        &pieces.join("cds"),
        "styles/base.toml",
        "contract = 1\nid = \"base\"\nintent = \"Base.\"\nkinds = \"*\"\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"ada\"\n",
    );
    commit(&pieces.join("cds"));

    let out = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let nodes: Vec<cds::layout::ListNode> = serde_json::from_slice(&out.stdout).unwrap();
    let ada_before = nodes.iter().find(|n| n.id == "voice/ada").unwrap().clone();
    let base_before = nodes.iter().find(|n| n.id == "style/base").unwrap().clone();

    // Same-category sublevel `from` emits `voice/ada/at-work`, and agreed sublevel under draft
    // parent emits resolved state `"draft"`.
    let mixed_sub = nodes.iter().find(|n| n.id == "voice/mixed/sub").unwrap();
    assert_eq!(mixed_sub.state, "draft");
    assert!(mixed_sub.edges.iter().any(|e| {
        e.to == "voice/ada/at-work"
            && e.kind == cds::layout::EdgeKind::From
            && e.takes.as_deref() == Some("the calm")
    }));

    // Uncommitted working-tree edit in cdsv must not change HEAD digest emitted with HEAD commit.
    write(
        &pieces.join("cdsv"),
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Uncommitted change.\"\nstate = \"agreed\"\n\n[fields]\npace = 199\n",
    );
    let out_uncommitted = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(
        out_uncommitted.status.code(),
        Some(0),
        "{out_uncommitted:?}"
    );
    let nodes_uncommitted: Vec<cds::layout::ListNode> =
        serde_json::from_slice(&out_uncommitted.stdout).unwrap();
    let ada_uncommitted = nodes_uncommitted
        .iter()
        .find(|n| n.id == "voice/ada")
        .unwrap();
    assert_eq!(
        ada_uncommitted.commit.as_deref(),
        Some(voice_commit.as_str())
    );
    assert_eq!(ada_uncommitted.digest, ada_before.digest);

    // Once committed, both voice/ada digest and style/base digest change.
    let new_voice_commit = commit(&pieces.join("cdsv"));
    assert_ne!(new_voice_commit, voice_commit);
    let out_after = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(out_after.status.code(), Some(0), "{out_after:?}");
    let nodes_after: Vec<cds::layout::ListNode> =
        serde_json::from_slice(&out_after.stdout).unwrap();
    let ada_after = nodes_after.iter().find(|n| n.id == "voice/ada").unwrap();
    let base_after = nodes_after.iter().find(|n| n.id == "style/base").unwrap();
    assert_ne!(ada_after.digest, ada_before.digest);
    assert_ne!(base_after.digest, base_before.digest);
}

#[test]
fn cds_show_and_door_follow_refs_inherit_brand_fields_and_refuse_cycles_or_missing() {
    let pieces = scratch("layout-ref-inheritance");

    let cdsb = pieces.join("cdsb");
    empty_piece(&cdsb);
    commit(&cdsb);

    // Build real brand (`cdsb-cat`), look (`cdsl`), story (`cdss`), and keynote (`cdsk`).
    let brand = pieces.join("cdsb-cat");
    write(&brand, "README.md", "# brand\n");
    write(&brand, "guide.md", "# brand guide\n");
    write(
        &brand,
        "form.toml",
        r#"
contract = 1
category = "brand"
shape = "fields"
about = "House brand."

[[group]]
id = "essence"
about = "Core."

[[group]]
id = "colour"
about = "Palette."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"

[[field]]
id = "accent"
group = "colour"
about = "Accent."
type = "colour"
check = "code"

[[field]]
id = "ground"
group = "colour"
about = "Ground."
type = "colour"
check = "code"

[[field]]
id = "delay"
group = "colour"
about = "Delay in ms."
type = "number"
unit = "ms"
check = "code"

[[field]]
id = "look"
group = "colour"
about = "Optional cyclic test ref."
type = "ref"
category = "look"
check = "model"
"#,
    );
    write(
        &brand,
        "entries/house/entry.toml",
        r##"
contract = 1
about = "House brand."
state = "agreed"

[fields]
character = ["crisp"]
signature = "emerald rule"
never = ["neon"]
accent = "#10b981"
ground = "#0f172a"
delay = 50
"##,
    );
    write(
        &brand,
        "entries/house/examples/palette/example.toml",
        "contract = 1\nshows = [\"accent\"]\nlike = true\nnote = \"Emerald accent sample.\"\n",
    );
    write(
        &brand,
        "entries/house/examples/palette/swatch.txt",
        "#10b981\n",
    );
    write(
        &brand,
        "entries/loop-brand/entry.toml",
        r#"
contract = 1
about = "Cyclic brand."
state = "agreed"

[fields]
character = ["loop"]
signature = "circle"
never = ["none"]
look = "loop-look"
"#,
    );
    write(&brand, "shared/README.md", "shared\n");
    let brand_commit = commit(&brand);

    let look = pieces.join("cdsl");
    write(&look, "README.md", "# look\n");
    write(&look, "guide.md", "# look guide\n");
    write(
        &look,
        "form.toml",
        r#"
contract = 1
category = "look"
shape = "fields"
about = "Visual look."

[[group]]
id = "essence"
about = "Core."

[[group]]
id = "colour"
about = "Colours."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"

[[field]]
id = "brand"
group = "colour"
about = "Brand ref."
type = "ref"
category = "brand"
check = "model"

[[field]]
id = "accent"
group = "colour"
about = "Accent."
type = "colour"
check = "code"

[[field]]
id = "ground"
group = "colour"
about = "Ground."
type = "colour"
check = "code"

[[field]]
id = "delay"
group = "colour"
about = "Delay in s."
type = "number"
unit = "s"
check = "code"
"#,
    );
    // `slate` sets `ground` itself, leaves `accent` empty so it inherits from `brand/house`.
    write(
        &look,
        "entries/slate/entry.toml",
        r##"
contract = 1
about = "Slate look."
state = "agreed"

[fields]
character = ["austere"]
signature = "slate surfaces"
never = ["shadows"]
brand = "house"
ground = "#111827"
"##,
    );
    write(
        &look,
        "entries/loop-look/entry.toml",
        r#"
contract = 1
about = "Cyclic look."
state = "agreed"

[fields]
character = ["loop"]
signature = "circle"
never = ["none"]
brand = "loop-brand"
"#,
    );
    write(
        &look,
        "entries/broken-ref/entry.toml",
        r#"
contract = 1
about = "Broken ref."
state = "agreed"

[fields]
character = ["missing"]
signature = "missing"
never = ["none"]
brand = "no-such-brand"
"#,
    );
    write(&look, "shared/README.md", "shared\n");
    commit(&look);

    let story = pieces.join("cdss");
    write(&story, "README.md", "# story\n");
    write(&story, "guide.md", "# story guide\n");
    write(
        &story,
        "form.toml",
        r#"
contract = 1
category = "story"
shape = "fields"
about = "Story."

[[group]]
id = "essence"
about = "Core."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"
"#,
    );
    write(
        &story,
        "entries/origin/entry.toml",
        "contract = 1\nabout = \"Founder origin.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"taut\"]\nsignature = \"one turn\"\nnever = [\"fluff\"]\n",
    );
    write(&story, "shared/README.md", "shared\n");
    let story_commit = commit(&story);

    let keynote = pieces.join("cdsk");
    write(&keynote, "README.md", "# keynote\n");
    write(&keynote, "guide.md", "# keynote guide\n");
    write(
        &keynote,
        "form.toml",
        r#"
contract = 1
category = "keynote"
shape = "parts"
about = "Keynote."

[[group]]
id = "essence"
about = "Core."

[[group]]
id = "refs"
about = "References."

[[group]]
id = "part"
about = "Part."

[[field]]
id = "character"
group = "essence"
about = "Character."
type = "list"
check = "person"

[[field]]
id = "signature"
group = "essence"
about = "Signature."
type = "text"
check = "person"

[[field]]
id = "never"
group = "essence"
about = "Never."
type = "list"
check = "person"

[[field]]
id = "story"
group = "refs"
about = "Story ref."
type = "ref"
category = "story"
check = "model"

[[part_field]]
id = "length"
group = "part"
about = "Length."
type = "number"
check = "code"
"#,
    );
    write(
        &keynote,
        "entries/launch/entry.toml",
        r#"
contract = 1
about = "Product launch keynote."
state = "agreed"

[fields]
character = ["direct"]
signature = "live demo first"
never = ["slides-only"]
story = "origin"

[[part]]
id = "open"
about = "Opening."
[part.fields]
length = 5
"#,
    );
    write(&keynote, "shared/README.md", "shared\n");
    commit(&keynote);

    let cdsa = pieces.join("cdsa");
    let mut loading =
        String::from("contract = 1\nalways = [\"cdsb\"]\nintro = \"In.\"\noutro = \"Out.\"\n");
    for letter in 'a'..='z' {
        let (kinds, req) = if letter == 'g' {
            (r#"["graphic"]"#, r#"["cdsl", "cdsk"]"#)
        } else {
            ("[]", "[]")
        };
        loading.push_str(&format!(
            "\n[[rows]]\nletter = \"{letter}\"\nmeaning = \"letter {letter}\"\nkinds = {kinds}\npieces = {req}\nsource = \"proposal\"\n"
        ));
    }
    write(&cdsa, "loading.toml", loading);
    commit(&cdsa);

    let cds_repo = pieces.join("cds");
    write(&cds_repo, "README.md", "# cds\n");
    write(
        &cds_repo,
        "styles/house.toml",
        "contract = 1\nid = \"house\"\nintent = \"House.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"agreed\"\n\n[entries]\nlook = \"slate\"\nkeynote = \"launch\"\n",
    );
    commit(&cds_repo);

    // 1. `cds show look slate` follows `brand = "house"`, pins brand commit, inherits empty `accent`
    // (`from brand/house`), keeps `look`'s own `ground = "#111827"`.
    let out = cds(args![
        "show",
        "look",
        "slate",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let show_val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let accent = show_val["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "accent")
        .unwrap();
    assert_eq!(accent["value"], "#10b981");
    assert_eq!(accent["level"], "brand/house");
    assert_eq!(accent["example"]["level"], "brand/house");
    assert!(
        !show_val["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == "delay"),
        "different unit (s vs ms) must not inherit"
    );
    let ground = show_val["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "ground")
        .unwrap();
    assert_eq!(ground["value"], "#111827");
    assert_eq!(ground["level"], "slate");
    assert_eq!(
        show_val["references"]["brand/house"]["commit"],
        brand_commit
    );

    let plain = cds(args![
        "show",
        "look",
        "slate",
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    let plain_text = String::from_utf8(plain.stdout).unwrap();
    assert!(plain_text.contains("from brand/house"), "{plain_text}");
    assert!(plain_text.contains(&brand_commit), "{plain_text}");

    // 2. `cds show keynote launch` follows `story = "origin"` with story's commit.
    let keynote_out = cds(args![
        "show",
        "keynote",
        "launch",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(keynote_out.status.code(), Some(0), "{keynote_out:?}");
    let keynote_val: serde_json::Value = serde_json::from_slice(&keynote_out.stdout).unwrap();
    assert_eq!(
        keynote_val["references"]["story/origin"]["commit"],
        story_commit
    );

    // 3. `cds door --style house` resolves both `look -> brand` and `keynote -> story` with commits.
    let door_out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "house",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_out.status.code(), Some(0), "{door_out:?}");
    let bundle_val: serde_json::Value = serde_json::from_slice(&door_out.stdout).unwrap();
    assert_eq!(
        bundle_val["entries"]["look"]["references"]["brand/house"]["commit"],
        brand_commit
    );
    assert_eq!(
        bundle_val["entries"]["keynote"]["references"]["story/origin"]["commit"],
        story_commit
    );
    let door_accent = bundle_val["entries"]["look"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "accent")
        .unwrap();
    assert_eq!(door_accent["value"], "#10b981");
    assert_eq!(door_accent["level"], "brand/house");

    // 4. Circular `ref` refused in both `cds show` and `cds door`.
    let show_cycle = cds(args![
        "show",
        "look",
        "loop-look",
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    let err = refusal(&show_cycle);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("circular"), "{}", err.reason);

    let door_cycle = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--entry",
        "look=loop-look",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&door_cycle);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("circular"), "{}", err.reason);

    // 5. Missing `ref` target refused naming the entries that exist in target category.
    let show_missing = cds(args![
        "show",
        "look",
        "broken-ref",
        "--pieces",
        pieces.to_str().unwrap()
    ]);
    let err = refusal(&show_missing);
    assert_eq!(err.code, Code::NotFound);
    assert!(err.reason.contains("house"), "{}", err.reason);

    let door_missing = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--entry",
        "look=broken-ref",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&door_missing);
    assert_eq!(err.code, Code::NotFound);
    assert!(err.reason.contains("house"), "{}", err.reason);

    // 6. Remove broken/cyclic test entries cleanly, then verify `cds door` digest equals `cds list --json` digest.
    std::fs::remove_dir_all(look.join("entries/loop-look")).unwrap();
    std::fs::remove_dir_all(look.join("entries/broken-ref")).unwrap();
    std::fs::remove_dir_all(brand.join("entries/loop-brand")).unwrap();
    commit(&look);
    commit(&brand);
    let list_all = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(list_all.status.code(), Some(0), "{list_all:?}");
    let list_nodes: Vec<serde_json::Value> = serde_json::from_slice(&list_all.stdout).unwrap();
    let list_look = list_nodes.iter().find(|n| n["id"] == "look/slate").unwrap();
    assert_eq!(bundle_val["entries"]["look"]["digest"], list_look["digest"]);

    // A reference is a link in the list for programs too: whoever traces a fault back must find the
    // brand behind a look.
    for (id, to) in [
        ("look/slate", "brand/house"),
        ("keynote/launch", "story/origin"),
    ] {
        let node = list_nodes.iter().find(|n| n["id"] == id).unwrap();
        assert_eq!(
            node["edges"],
            serde_json::json!([{ "to": to, "as": "uses" }]),
            "{id}"
        );
    }

    // 7. Uncommitted edit in look leaves `cds show` working, with `commit` omitted (`None`).
    write(
        &look,
        "entries/slate/entry.toml",
        "contract = 1\nabout = \"Dirty working edit.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"austere\"]\nsignature = \"slate surfaces\"\nnever = [\"shadows\"]\nbrand = \"house\"\nground = \"#222222\"\n",
    );
    let show_dirty = cds(args![
        "show",
        "look",
        "slate",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json"
    ]);
    assert_eq!(show_dirty.status.code(), Some(0), "{show_dirty:?}");
    let dirty_val: serde_json::Value = serde_json::from_slice(&show_dirty.stdout).unwrap();
    assert!(dirty_val.get("commit").is_none());
}
