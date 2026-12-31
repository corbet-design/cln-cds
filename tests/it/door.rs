use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::door::{Bundle, Query};
use cds::layers::Above;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// The door with nothing on top of the own pieces.
fn ask(pieces: &Path, query: Query) -> cds::Result<Bundle> {
    cds::door::ask(pieces, query, &Above::default())
}

fn query(kind: &str, style: Option<&str>) -> Query {
    Query {
        kind: kind.to_owned(),
        style: style.map(str::to_owned),
        preset: None,
    }
}

fn sha256(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}

#[test]
fn a_graphic_card_gets_the_brand_and_the_declared_pieces() {
    let pieces = world("door-card");
    let bundle = ask(&pieces, query("graphic.card", None)).unwrap();

    let names: Vec<&str> = bundle.pieces.iter().map(|p| p.piece.as_str()).collect();
    assert_eq!(names, ["cdsb", "cdsg", "cdsl", "cdst"]);
    for loaded in &bundle.pieces {
        let head = git(&pieces.join(&loaded.piece), &["rev-parse", "HEAD"]);
        assert_eq!(loaded.commit, head, "{}", loaded.piece);
    }
    assert_eq!(bundle.loading.piece, "cdsa");
    assert_eq!(
        bundle.loading.commit,
        git(&pieces.join("cdsa"), &["rev-parse", "HEAD"])
    );
    assert!(bundle.style.is_none());

    assert_eq!(
        serde_json::Value::Object(bundle.rules.clone()),
        serde_json::json!({
            "card": {"margin": 48},
            "palette": {"accent": "#15803D", "inks": 2},
        })
    );
    let graphics = &bundle.pieces[1];
    assert_eq!(graphics.context.len(), 1, "a README is not content");
    assert_eq!(graphics.context[0].path, "context/layout.md");
    assert_eq!(graphics.context[0].text, "One thing per card.\n");
    let exemplar = &graphics.exemplars[0];
    assert_eq!(exemplar.id, "plain");
    assert_eq!(exemplar.note, "Plain and clear.\n");
    assert_eq!(exemplar.files[0].path, "exemplars/plain/card.svg");
    assert_eq!(exemplar.files[0].descriptor.media_type, "image/svg+xml");
    assert_eq!(
        exemplar.files[0].descriptor.digest,
        sha256(b"<svg><rect/></svg>\n")
    );
    assert_eq!(exemplar.files[0].descriptor.size, 19);
    // The empty piece is loaded and says nothing.
    assert!(bundle.pieces[2].context.is_empty() && bundle.pieces[2].rules.is_empty());

    let out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--preset",
        "quote-card",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let printed: Bundle = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed.query.preset.as_deref(), Some("quote-card"));
    assert_eq!(printed.pieces, bundle.pieces);
}

/// Each style alone: nothing of the other one anywhere in the answer.
#[test]
fn a_style_never_sees_the_other_styles_part_or_exemplar() {
    let pieces = world("door-styles");
    for (style, other) in [("quiet-card", "warm-card"), ("warm-card", "quiet-card")] {
        let bundle = ask(&pieces, query("graphic.card", Some(style))).unwrap();
        let chosen = bundle.style.as_ref().unwrap();
        assert_eq!(chosen.id, style);
        assert_eq!(
            chosen.commit,
            git(&pieces.join("cds"), &["rev-parse", "HEAD"])
        );
        assert_eq!(bundle.rules["card"]["mood"], style.to_uppercase());
        let graphics = &bundle.pieces[1];
        let ids: Vec<&str> = graphics.exemplars.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["plain".to_owned(), format!("{style}-card")]);
        assert_eq!(graphics.context.len(), 2);

        let whole = serde_json::to_string(&bundle).unwrap().to_lowercase();
        assert!(whole.contains(style));
        assert!(!whole.contains(other), "{style} shows {other}: {whole}");
    }
    let plain = ask(&pieces, query("graphic.card", None)).unwrap();
    let whole = serde_json::to_string(&plain).unwrap().to_lowercase();
    assert!(!whole.contains("quiet-card") && !whole.contains("warm-card"));
}

#[test]
fn a_rule_key_set_by_two_pieces_is_a_conflict() {
    for (number, second) in [
        "[card]\nmargin = 48\n",
        "card = \"wide\"\n",
        "[card.margin]\ntop = 1\n",
    ]
    .iter()
    .enumerate()
    {
        let pieces = world(&format!("door-conflict-{number}"));
        write(&pieces.join("cdsl"), "rules/looks.toml", second);
        commit(&pieces.join("cdsl"));
        let refused = ask(&pieces, query("graphic.card", None)).unwrap_err();
        assert_eq!(refused.code, Code::Conflict);
        assert!(refused.reason.contains("`card"), "{}", refused.reason);
        assert!(refused.reason.contains("cdsg rules/layout.toml"));
        assert!(refused.reason.contains("cdsl rules/looks.toml"));

        let out = cds(args![
            "door",
            "--kind",
            "graphic.card",
            "--pieces",
            pieces.to_str().unwrap(),
        ]);
        assert_eq!(refusal(&out).code, Code::Conflict);
    }
}

#[test]
fn the_answer_is_the_commit_not_the_folder() {
    let pieces = world("door-commit");
    let before = ask(&pieces, query("graphic.card", None)).unwrap();
    write(
        &pieces.join("cdsg"),
        "context/layout.md",
        "Changed, not committed.\n",
    );
    write(&pieces.join("cdsg"), "rules/new.toml", "x = 1\n");
    let after = ask(&pieces, query("graphic.card", None)).unwrap();
    assert_eq!(before, after);
}

#[test]
fn a_git_lfs_exemplar_is_described_by_its_pointer() {
    let pieces = world("door-lfs");
    let oid = "ab".repeat(32);
    write(
        &pieces.join("cdsg"),
        "exemplars/plain/card.png",
        format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 123456\n"),
    );
    commit(&pieces.join("cdsg"));
    let bundle = ask(&pieces, query("graphic.card", None)).unwrap();
    let file = &bundle.pieces[1].exemplars[0].files[0];
    assert_eq!(file.path, "exemplars/plain/card.png");
    assert_eq!(file.descriptor.digest, format!("sha256:{oid}"));
    assert_eq!(file.descriptor.size, 123456);
    assert_eq!(file.descriptor.media_type, "image/png");
}

/// `always` names pieces below `--pieces`, never a way out of it.
#[test]
fn the_declaration_cannot_lead_the_door_out_of_the_pieces() {
    let pieces = world("door-outside");
    let outside = scratch("door-outside-piece");
    empty_piece(&outside);
    write(
        &outside,
        "rules/secret.toml",
        "secret_key = \"from-outside\"\n",
    );
    commit(&outside);
    let up = format!("../{}", outside.file_name().unwrap().to_str().unwrap());
    for (always, expected) in [
        (
            format!("[\"cdsb\", \"{}\"]", outside.display()),
            "is not a design piece",
        ),
        (format!("[\"cdsb\", \"{up}\"]"), "is not a design piece"),
        ("[\"cdsb\", \"cdsb\"]".to_owned(), "cdsb is named twice"),
        ("[\"cdsb\", \"cdse\"]".to_owned(), "are never loaded"),
    ] {
        write(
            &pieces.join("cdsa"),
            "loading.toml",
            declaration().replace("[\"cdsb\"]", &always),
        );
        commit(&pieces.join("cdsa"));
        let refused = ask(&pieces, query("graphic.card", None)).unwrap_err();
        assert_eq!(refused.code, Code::Invalid, "{always}: {}", refused.reason);
        assert!(refused.reason.contains("always: "), "{}", refused.reason);
        assert!(refused.reason.contains(expected), "{}", refused.reason);
        assert!(!refused.reason.contains("from-outside"));
    }
}

#[test]
fn a_style_part_of_our_piece_setting_a_key_again_is_a_conflict() {
    let pieces = world("door-again");
    write(
        &pieces.join("cdsg"),
        "styles/quiet-card/rules/again.toml",
        "[card]\nmargin = 12\n",
    );
    commit(&pieces.join("cdsg"));
    for style in [None, Some("quiet-card"), Some("warm-card")] {
        let refused = ask(&pieces, query("graphic.card", style)).unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{style:?}");
        assert!(refused.reason.contains("piece cdsg"), "{}", refused.reason);
    }
}

/// Git that cannot answer is no fault of the request.
#[test]
fn a_checkout_git_cannot_read_is_unavailable() {
    let pieces = world("door-unavailable");
    let config = pieces.join("cdsg/.git/config");
    let mut broken = std::fs::read(&config).unwrap();
    broken.extend_from_slice(b"[\n");
    std::fs::write(&config, broken).unwrap();
    let refused = ask(&pieces, query("graphic.card", None)).unwrap_err();
    assert_eq!(refused.code, Code::Unavailable, "{}", refused.reason);
    assert!(refused.reason.contains("bad config"), "{}", refused.reason);
    assert!(!refused.reason.contains('\n'), "only git's first line");

    // A repository without a commit is a wrong input.
    let pieces = world("door-unborn");
    std::fs::remove_dir_all(pieces.join("cdsg/.git")).unwrap();
    git(&pieces.join("cdsg"), &["init", "-q"]);
    let refused = ask(&pieces, query("graphic.card", None)).unwrap_err();
    assert_eq!(refused.code, Code::Invalid, "{}", refused.reason);
    assert!(refused.reason.contains("no commit"), "{}", refused.reason);
}

#[test]
fn what_cannot_be_answered_is_refused() {
    let pieces = world("door-refusals");
    let code = |pieces: &Path, query: Query| ask(pieces, query).unwrap_err().code;

    assert_eq!(code(&pieces, query("report.page", None)), Code::NotFound);
    assert_eq!(code(&pieces, query("graphics", None)), Code::NotFound);
    assert_eq!(code(&pieces, query("../cds", None)), Code::Invalid);
    assert_eq!(
        code(&pieces, query("graphic.card", Some("../x"))),
        Code::Invalid
    );
    assert_eq!(
        code(&pieces, query("graphic.card", Some("farewell"))),
        Code::NotFound
    );
    // The two drafts are for cards and pictures, not for every graphic.
    assert_eq!(
        code(&pieces, query("graphic.chart", Some("warm-card"))),
        Code::Invalid
    );
    // A declared piece without a checkout.
    assert_eq!(code(&pieces, query("image.photo", None)), Code::NotFound);

    // A declared piece that is not a git checkout, though `target/` lies
    // inside one.
    empty_piece(&pieces.join("cdsi"));
    let refused = ask(&pieces, query("image.photo", None)).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(refused.reason.contains("not a git checkout"));

    // A piece that does not follow the shape.
    write(&pieces.join("cdsi"), "rules/looks.css", "a{}");
    commit(&pieces.join("cdsi"));
    let refused = ask(&pieces, query("image.photo", None)).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(refused.reason.contains("piece cdsi"), "{}", refused.reason);
}

fn add_voice_category(pieces: &Path) -> String {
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
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast it speaks."
type = "number"
check = "code"
"#,
    );
    write(
        &voice,
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Narrator.\"\n\n[fields]\npace = 140\n",
    );
    write(
        &voice,
        "entries/bruno/entry.toml",
        "contract = 1\nabout = \"Deep narrator.\"\n\n[fields]\npace = 120\n",
    );
    write(
        &voice,
        "shared/tired/entry.toml",
        "contract = 1\nabout = \"Lower energy.\"\n\n[fields]\npace = 110\n",
    );
    commit(&voice)
}

#[test]
fn the_medium_says_what_is_usual_in_the_others_too() {
    let pieces = world("door-usual");
    add_voice_category(&pieces);
    let form = std::fs::read_to_string(pieces.join("cdsv/form.toml")).unwrap();
    let category = |piece: &str, name: &str, usual: &str| {
        let dir = pieces.join(piece);
        std::fs::remove_dir_all(&dir).unwrap();
        write(&dir, "README.md", "readme\n");
        write(&dir, "guide.md", "guide\n");
        let form = form.replace("category = \"voice\"", &format!("category = {name:?}"));
        write(&dir, "form.toml", form);
        write(&dir, "entries/README.md", "none yet\n");
        write(&dir, "shared/README.md", "none yet\n");
        write(&dir, "usual.toml", format!("contract = 1\n{usual}"));
        commit(&dir);
    };
    category("cdsg", "graphic", "[graphic]\npace = 1\n[look]\npace = 2\n");
    category(
        "cdsl",
        "look",
        "[look]\npace = 3\n[graphic]\npace = 4\n[dark.look]\npace = 5\n",
    );
    let bundle = ask(&pieces, query("graphic.card", None)).unwrap();
    assert_eq!(bundle.usual["graphic"]["pace"], 1);
    // The graphic asked for it; what a look wants of a graphic concerns only works of its own.
    assert_eq!(bundle.usual["look"]["pace"], 2);
    assert_eq!(bundle.usual_dark["look"]["pace"], 5);
    assert_eq!(bundle.usual_dark.len(), 1);

    // One kind of work wants something else than its medium, and one below it something else again.
    let cdsa = pieces.join("cdsa");
    let kinds = "[graphic.look]\npace = 6\n[\"graphic.card\".look]\npace = 7\n";
    write(&cdsa, "usual.toml", format!("contract = 1\n{kinds}"));
    commit(&cdsa);
    let pace = |kind: &str| ask(&pieces, query(kind, None)).unwrap().usual["look"]["pace"].clone();
    assert_eq!(pace("graphic.card"), 7);
    assert_eq!(pace("graphic.chart"), 6);
    write(
        &cdsa,
        "usual.toml",
        "contract = 1\n[grafic.look]\npace = 6\n",
    );
    commit(&cdsa);
    let refused = ask(&pieces, query("graphic.card", None)).unwrap_err();
    assert!(
        refused
            .reason
            .contains("no generator takes the kind grafic"),
        "{}",
        refused.reason
    );
}

#[test]
fn style_entries_and_cli_entry_add_entries_to_bundle_with_commit() {
    let pieces = world("door-entries");
    let voice_commit = add_voice_category(&pieces);

    // Style names voice = "ada + tired".
    write(
        &pieces.join("cds"),
        "styles/calm.toml",
        "contract = 1\nid = \"calm\"\nintent = \"Calm.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"ada + tired\"\n",
    );
    commit(&pieces.join("cds"));

    // Uncommitted change in cdsv must NOT be read by the door.
    write(
        &pieces.join("cdsv"),
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Uncommitted.\"\n\n[fields]\npace = 200\n",
    );

    let bundle = ask(&pieces, query("graphic.card", Some("calm"))).unwrap();
    let voice = bundle.entries.get("voice").unwrap();
    assert_eq!(voice.piece, "cdsv");
    assert_eq!(voice.commit, voice_commit);
    assert_eq!(voice.resolved, "ada + tired");
    let pace = voice.fields.iter().find(|f| f.id == "pace").unwrap();
    assert_eq!(pace.value, Some(serde_json::json!(110)));
    // Existing bundle members stay intact.
    assert_eq!(bundle.rules["card"]["margin"], 48);

    // CLI --entry overrides the style's [entries] for that category.
    let mut cli_entries = BTreeMap::new();
    cli_entries.insert("voice".to_owned(), "bruno".to_owned());
    let overridden = cds::door::ask_with_entries(
        &pieces,
        query("graphic.card", Some("calm")),
        &Above::default(),
        &cli_entries,
    )
    .unwrap();
    let voice = overridden.entries.get("voice").unwrap();
    assert_eq!(voice.resolved, "bruno");
    let pace = voice.fields.iter().find(|f| f.id == "pace").unwrap();
    assert_eq!(pace.value, Some(serde_json::json!(120)));

    // CLI invocation with repeatable --entry.
    let tone = pieces.join("cdst-cat");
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
        "contract = 1\nabout = \"Plain.\"\n",
    );
    write(&tone, "shared/README.md", "shared\n");
    let tone_commit = commit(&tone);

    let out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "calm",
        "--entry",
        "voice=ada",
        "--entry",
        "tone=plain",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let printed: Bundle = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed.entries["voice"].resolved, "ada");
    let pace = printed.entries["voice"]
        .fields
        .iter()
        .find(|f| f.id == "pace")
        .unwrap();
    assert_eq!(pace.value, Some(serde_json::json!(140)));
    assert_eq!(printed.entries["tone"].commit, tone_commit);
    assert_eq!(printed.entries["tone"].resolved, "plain");

    // Bundle without entries omits `entries` in JSON.
    let plain = ask(&pieces, query("graphic.card", None)).unwrap();
    let raw = serde_json::to_value(&plain).unwrap();
    assert!(raw.get("entries").is_none());

    // Unrelated unborn git repo in `--pieces` does not abort `cds door --entry`.
    let unborn = pieces.join("unborn-other");
    write(&unborn, "form.toml", "contract = 1\n");
    git(&unborn, &["init", "-q"]);
    let with_unborn = cds::door::ask_with_entries(
        &pieces,
        query("graphic.card", None),
        &Above::default(),
        &cli_entries,
    )
    .unwrap();
    assert_eq!(with_unborn.entries["voice"].resolved, "bruno");

    // Style `include`: later included style wins over earlier, own `[entries]` wins over all,
    // and circular includes are refused.
    write(
        &pieces.join("cds"),
        "styles/base-a.toml",
        "contract = 1\nid = \"base-a\"\nintent = \"A.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"ada\"\ntone = \"plain\"\n",
    );
    write(
        &pieces.join("cds"),
        "styles/base-b.toml",
        "contract = 1\nid = \"base-b\"\nintent = \"B.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"bruno\"\n",
    );
    write(
        &pieces.join("cds"),
        "styles/child.toml",
        "contract = 1\nid = \"child\"\nintent = \"Child.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"base-a\", \"base-b\"]\n",
    );
    write(
        &pieces.join("cds"),
        "styles/loop-a.toml",
        "contract = 1\nid = \"loop-a\"\nintent = \"Loop A.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"loop-b\"]\n",
    );
    write(
        &pieces.join("cds"),
        "styles/loop-b.toml",
        "contract = 1\nid = \"loop-b\"\nintent = \"Loop B.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"loop-a\"]\n",
    );
    commit(&pieces.join("cds"));

    let inherited = ask(&pieces, query("graphic.card", Some("child"))).unwrap();
    // base-b wins over base-a for voice; tone comes from base-a.
    assert_eq!(inherited.entries["voice"].resolved, "bruno");
    assert_eq!(inherited.entries["tone"].resolved, "plain");

    let circular = ask(&pieces, query("graphic.card", Some("loop-a"))).unwrap_err();
    assert_eq!(circular.code, Code::Invalid);
    assert!(circular.reason.contains("circular"), "{}", circular.reason);

    // Style sublevel (`child/quiet-card`) asks each category for that sublevel with fallback,
    // and LoadedEntry includes the resolved entry digest.
    write(
        &pieces.join("cdsv"),
        "entries/bruno/quiet-card/entry.toml",
        "contract = 1\nabout = \"Soft quiet-card.\"\n\n[fields]\npace = 105\n",
    );
    let _ = commit(&pieces.join("cdsv"));
    let _ = commit(&tone);

    let sub = ask(&pieces, query("graphic.card", Some("child/quiet-card"))).unwrap();
    assert_eq!(sub.style.as_ref().unwrap().id, "child");
    assert_eq!(sub.entries["voice"].resolved, "bruno/quiet-card");
    assert!(sub.entries["voice"].digest.starts_with("sha256:"));
    assert_eq!(
        sub.entries["voice"]
            .fields
            .iter()
            .find(|f| f.id == "pace")
            .unwrap()
            .value,
        Some(serde_json::json!(105))
    );
    // `tone` has no `plain/quiet-card` sublevel so it falls back to `plain`.
    assert_eq!(sub.entries["tone"].asked, "plain/quiet-card");
    assert_eq!(sub.entries["tone"].resolved, "plain");
    assert!(!sub.entries["tone"].fallbacks.is_empty());
    assert!(sub.entries["tone"].digest.starts_with("sha256:"));

    // `cds check <dir> --styles <dir>` refuses indirect style include cycles.
    let out = cds(args![
        "check",
        tone.to_str().unwrap(),
        "--styles",
        pieces.join("cds/styles").to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("circular"), "{}", err.reason);
}

/// "Every creation starts as an experiment": a first work is made from a candidate before anybody
/// reviews it, so a candidate must be askable by name, and the work must be traceable to `cdse`.
#[test]
fn a_candidate_of_an_experiment_is_asked_for_by_name() {
    let pieces = world("door-trial");
    let voice_commit = add_voice_category(&pieces);
    let trials = pieces.join("cdse");
    let base = "trials/voice/eva/candidates/b";
    // The file claims to be agreed; nobody has reviewed it.
    write(
        &trials,
        &format!("{base}/entry.toml"),
        "contract = 1\nabout = \"Eva.\"\nstate = \"agreed\"\n\n[fields]\npace = 100\n",
    );
    write(
        &trials,
        &format!("{base}/at-work/entry.toml"),
        "contract = 1\nabout = \"Eva at work.\"\n\n[fields]\npace = 105\n",
    );
    let trial_commit = commit(&trials);

    let ask_voice = |expr: &str| {
        cds::door::ask_with_entries(
            &pieces,
            query("graphic.card", None),
            &Above::default(),
            &BTreeMap::from([("voice".to_owned(), expr.to_owned())]),
        )
        .map(|bundle| bundle.entries["voice"].clone())
    };
    for (expr, pace) in [
        ("trial:eva/b", 100),
        ("trial:eva/b/at-work", 105),
        ("trial:eva/b/at-work + tired", 110),
    ] {
        let voice = ask_voice(expr).unwrap();
        assert_eq!(voice.piece, "cdse");
        assert_eq!(voice.commit, trial_commit);
        assert_eq!(voice.resolved, expr);
        assert_eq!(voice.state, cds::layout::EntryState::Draft);
        let found = voice.fields.iter().find(|f| f.id == "pace").unwrap();
        assert_eq!(found.value, Some(serde_json::json!(pace)), "{expr}");
        let shown = cds::layout::show(&pieces, "voice", expr).unwrap();
        assert_eq!(shown.commit.as_deref(), Some(trial_commit.as_str()));
        assert_eq!(shown.fields, voice.fields);
    }
    // Production is read as before.
    assert_eq!(ask_voice("ada").unwrap().commit, voice_commit);

    for (expr, code) in [
        ("trial:eva/z", Code::NotFound),
        ("trial:nobody/a", Code::NotFound),
        ("trial:eva", Code::Invalid),
        ("trial:eva/bb", Code::Invalid),
        ("trial:../b", Code::Invalid),
        ("ada + trial:eva/b", Code::Invalid),
    ] {
        assert_eq!(ask_voice(expr).unwrap_err().code, code, "{expr}");
    }

    // A style is production and cannot lean on an experiment.
    write(
        &pieces.join("cds"),
        "styles/leaning.toml",
        "contract = 1\nid = \"leaning\"\nintent = \"x\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\n\n[entries]\nvoice = \"trial:eva/b\"\n",
    );
    commit(&pieces.join("cds"));
    assert_eq!(
        ask(&pieces, query("graphic.card", Some("leaning")))
            .unwrap_err()
            .code,
        Code::Invalid
    );
}

#[test]
fn a_mixed_entry_says_what_it_was_mixed_from() {
    let pieces = world("door-mixed");
    add_voice_category(&pieces);
    let voice = pieces.join("cdsv");
    let entry = |from: &str| {
        format!("contract = 1\nabout = \"Like both.\"\n{from}\n[fields]\npace = 115\n")
    };
    write(
        &voice,
        "entries/dora/entry.toml",
        entry(
            "from = [{ entry = \"ada\", takes = \"the patience\" }, { entry = \"bruno\", takes = \"the pace\" }]",
        ),
    );
    write(&voice, "entries/plain/entry.toml", entry(""));
    commit(&voice);
    let text = |name| {
        let shown = cds::layout::show(&pieces, "voice", name).unwrap();
        cds::layout::render_show(&shown)
    };
    assert!(
        text("dora").contains("mixed from:\n  ada: the patience (from dora)\n  bruno: the pace")
    );
    assert!(!text("ada").contains("mixed from"));
}

/// A client's description lies over whatever entry was chosen, a campaign's over the client's.
#[test]
fn a_client_and_a_campaign_lie_over_the_chosen_entry() {
    let pieces = world("door-above");
    add_voice_category(&pieces);
    let folder = |name: &str, entry: &str| {
        let dir = pieces.join(name);
        empty_piece(&dir);
        write(&dir, "entries/voice/entry.toml", entry);
        dir
    };
    let acme = folder(
        "acme",
        "contract = 1\nabout = \"Never hurried.\"\n\n[fields]\npace = 90\nsignature = \"their pause\"\n",
    );
    let client_commit = commit(&acme);
    let spring = folder(
        "spring",
        "contract = 1\nabout = \"Brisk.\"\n\n[fields]\npace = 170\n",
    );
    commit(&spring);

    let ask_voice = |chosen: Option<&str>, campaign: bool| {
        let chosen = chosen
            .map(|expr| ("voice".to_owned(), expr.to_owned()))
            .into_iter()
            .collect();
        let above = Above {
            client: Some(acme.clone()),
            campaign: campaign.then(|| spring.clone()),
            document: None,
        };
        cds::door::ask_with_entries(&pieces, query("graphic.card", None), &above, &chosen)
    };
    let field = |voice: &cds::door::LoadedEntry, id: &str| {
        let found = voice.fields.iter().find(|f| f.id == id).unwrap();
        (found.value.clone().unwrap(), found.level.clone())
    };

    let bundle = ask_voice(Some("ada"), false).unwrap();
    let voice = &bundle.entries["voice"];
    assert_eq!(voice.resolved, "ada");
    assert_eq!(
        field(voice, "pace"),
        (serde_json::json!(90), "client/acme".to_owned())
    );
    let client = bundle.layers.last().unwrap();
    assert_eq!(client.commit.as_deref(), Some(client_commit.as_str()));

    let voice = &ask_voice(Some("ada"), true).unwrap().entries["voice"];
    assert_eq!(field(voice, "pace").1, "campaign/spring");
    assert_eq!(field(voice, "signature").1, "client/acme");

    // Nobody chose a voice: the client's description is the whole one.
    let voice = &ask_voice(None, true).unwrap().entries["voice"];
    assert_eq!(voice.resolved, "client/acme + campaign/spring");
    assert_eq!(field(voice, "pace").0, serde_json::json!(170));

    // The client's folder is checked by our forms, and refused as a whole.
    let check = |with_pieces: bool| {
        let mut call = args!["check", acme.to_str().unwrap()].to_vec();
        if with_pieces {
            call.extend(args!["--pieces", pieces.to_str().unwrap()]);
        }
        cds(&call)
    };
    assert_eq!(check(true).status.code(), Some(0));
    assert!(refusal(&check(false)).reason.contains("--pieces"));
    for (path, text, why) in [
        (
            "entries/voice/entry.toml",
            "contract = 1\nabout = \"x\"\n\n[fields]\npace = \"slow\"\n",
            "must be a number",
        ),
        (
            "entries/voice/at-work/entry.toml",
            "contract = 1\nabout = \"x\"\n",
            "one level only",
        ),
        (
            "entries/smell/entry.toml",
            "contract = 1\nabout = \"x\"\n",
            "no category",
        ),
    ] {
        let before = std::fs::read_to_string(acme.join(path)).ok();
        write(&acme, path, text);
        commit(&acme);
        let door = ask_voice(Some("ada"), false).unwrap_err();
        assert!(door.reason.contains(why), "{path}: {}", door.reason);
        assert!(refusal(&check(true)).reason.contains(why), "{path}");
        match before {
            Some(text) => write(&acme, path, text),
            None => std::fs::remove_dir_all(acme.join(path).parent().unwrap()).unwrap(),
        }
    }
}
