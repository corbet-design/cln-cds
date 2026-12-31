use crate::args;
use crate::fixtures::*;
use serde_json::Value;
use std::path::Path;

const VOICE_FORM: &str = include_str!("fixtures/forms/voice.toml");
const FACE_FORM: &str = include_str!("fixtures/forms/face.toml");
const TONE_FORM: &str = include_str!("fixtures/forms/tone.toml");
const IMAGE_FORM: &str = include_str!("fixtures/forms/image.toml");

fn setup_category(pieces: &Path, folder: &str, readme: &str, form_toml: &str) {
    let dir = pieces.join(folder);
    write(&dir, "README.md", readme);
    write(&dir, "guide.md", format!("# {folder} guide\n"));
    write(&dir, "form.toml", form_toml);
    write(&dir, "entries/README.md", "# entries\n");
    write(&dir, "shared/README.md", "# shared\n");
}

fn graduate_review(
    cdsr: &Path,
    category: &str,
    entry: &str,
    date_name: &str,
    trial: &str,
    cdse_or_cat_commit: &str,
    chosen: &str,
) {
    write(
        cdsr,
        &format!("reviews/{category}/{entry}/{date_name}.toml"),
        format!(
            "contract = 1\n\
             category = \"{category}\"\n\
             entry = \"{entry}\"\n\
             trial = \"{trial}\"\n\
             commit = \"{cdse_or_cat_commit}\"\n\
             chosen = \"{chosen}\"\n\
             decision = \"graduate\"\n\
             by = \"person\"\n\
             about = \"Agreed.\"\n"
        ),
    );
}

#[test]
fn whole_chain_trial_to_production_and_back_with_refusals() {
    let pieces = scratch("chain-family");

    // 1. Seed the piece repositories using the real binary only.
    setup_category(&pieces, "cdsv", "# cdsv\n", VOICE_FORM);
    setup_category(&pieces, "cdsf", "# cdsf\n", FACE_FORM);
    setup_category(&pieces, "cdst", "# cdst\n", TONE_FORM);
    setup_category(&pieces, "cdsi", "# cdsi\n", IMAGE_FORM);

    // Base brand piece (older piece layout) and agent loading declaration in cdsa.
    let cdsb = pieces.join("cdsb");
    empty_piece(&cdsb);
    write(&cdsb, "rules/brand.toml", "[brand]\nname = \"house\"\n");
    commit(&cdsb);

    let cdsa = pieces.join("cdsa");
    let mut loading = String::from(
        "contract = 1\nalways = [\"cdsb\"]\nintro = \"The way in.\"\noutro = \"The end.\"\n",
    );
    for letter in 'a'..='z' {
        let (kinds, req) = if letter == 'g' {
            (r#"["graphic"]"#, r#"["cdsf", "cdsv", "cdst", "cdsi"]"#)
        } else {
            ("[]", "[]")
        };
        loading.push_str(&format!(
            "\n[[rows]]\nletter = \"{letter}\"\nmeaning = \"letter {letter}\"\nkinds = {kinds}\npieces = {req}\nsource = \"proposal\"\n"
        ));
    }
    write(&cdsa, "loading.toml", loading);
    commit(&cdsa);

    // Style catalogue root repo (`cds`).
    let cds_repo = pieces.join("cds");
    write(&cds_repo, "README.md", "# cds\n");
    write(&cds_repo, "styles/README.md", "# styles\n");
    commit(&cds_repo);

    // Initial cdse commit BEFORE trials/voice/ada exists (used to verify bad review commits fail).
    let cdse = pieces.join("cdse");
    experiments_root(&cdse);
    write(&cdse, "guide.md", "# Trials\n");
    write(&cdse, "trials/README.md", "# Trials\n");
    let cdse_empty_commit = commit(&cdse);

    // Empty cdsq and cdsr repos initially.
    let cdsq = pieces.join("cdsq");
    quality_root(&cdsq);
    write(
        &cdsq,
        "checks/description.toml",
        r#"
contract = 1
category = "description"

[[check]]
field = "whole"
who = "code"
how = "Run cds check."
measure = "layout.valid"
tool = "cds check"
kept = "Valid entry layout."
reason = "format"
"#,
    );
    write(
        &cdsq,
        "checks/voice.toml",
        r#"
contract = 1
category = "voice"

[[check]]
field = "pace"
who = "code"
how = "Measure articulation rate."
measure = "speech.pace"
tool = ""
kept = "Within range."
reason = "pace"
"#,
    );
    commit(&cdsq);

    let cdsr = pieces.join("cdsr");
    reviews_root(&cdsr);
    write(&cdsr, "reviews/README.md", "# reviews\n");
    commit(&cdsr);

    // 2. Open trial `voice/ada` with three candidates (a, b, c) and made.toml.
    write(&cdse, "trials/voice/ada/brief.md", "Calm narrator.\n");
    write(
        &cdse,
        "trials/voice/ada/learned.md",
        "Calm software narrator.\nOpen: ready for person review.\n",
    );
    write(
        &cdse,
        "trials/voice/ada/made.toml",
        r#"
contract = 1
[[candidate]]
id = "a"
request = "req-1001"
by = ""
from = []

[[candidate]]
id = "b"
request = ""
by = "model"
from = []

[[candidate]]
id = "c"
request = ""
by = "person-editor"
from = []
"#,
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/a/entry.toml",
        r#"
contract = 1
about = "Brisk narrator."

[fields]
character = ["brisk", "clear"]
signature = "even cadence"
never = ["hype"]
pace = 175
breath = "none"
"#,
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/b/entry.toml",
        r#"
contract = 1
about = "Warm narrator."

[fields]
character = ["warm", "patient"]
signature = "warm chest timbre with downward endings"
never = ["uptalk"]
pace = 140
breath = "subtle"
"#,
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/b/words.md",
        "Steady, unhurried phrases.\n",
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/b/examples/calm/example.toml",
        "contract = 1\nshows = [\"breath\"]\nlike = true\nnote = \"Soft pause breath.\"\n",
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/b/examples/calm/sample.wav",
        "RIFF",
    );
    // Start with candidate `c` breaking the voice form (pace = 999 exceeds max 300).
    write(
        &cdse,
        "trials/voice/ada/candidates/c/entry.toml",
        r#"
contract = 1
about = "Broken candidate."

[fields]
character = ["harsh"]
signature = "clipping"
never = ["whisper"]
pace = 999
"#,
    );
    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1), "bad candidate must fail");

    // Repair candidate `c`, verify `cds check` accepts `cdse`, and check `cds list --trials`.
    write(
        &cdse,
        "trials/voice/ada/candidates/c/entry.toml",
        r#"
contract = 1
about = "Dry narrator."

[fields]
character = ["dry", "crisp"]
signature = "clipped consonants"
never = ["sweetness"]
pace = 155
"#,
    );
    let cdse_ada_commit = commit(&cdse);
    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let trials_list = cds(args![
        "list",
        "--trials",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(trials_list.status.code(), Some(0), "{trials_list:?}");
    let trials_text = String::from_utf8(trials_list.stdout).unwrap();
    assert!(trials_text.contains("voice/ada\n"), "{trials_text}");

    // 3. Graduate candidate b into cdsv, add at-work sublevel, shared/tired, and berta.
    // First confirm reviewing an earlier commit that does NOT hold trials/voice/ada is refused.
    let cdsv = pieces.join("cdsv");
    write(
        &cdsv,
        "entries/ada/entry.toml",
        r#"
contract = 1
about = "Warm narrator."
state = "agreed"

[fields]
character = ["warm", "patient"]
signature = "warm chest timbre with downward endings"
never = ["uptalk"]
pace = 140
breath = "subtle"
"#,
    );
    write(
        &cdsv,
        "entries/ada/words.md",
        "Steady, unhurried phrases.\n",
    );
    write(
        &cdsv,
        "entries/ada/examples/calm/example.toml",
        "contract = 1\nshows = [\"breath\"]\nlike = true\nnote = \"Soft pause breath.\"\n",
    );
    write(&cdsv, "entries/ada/examples/calm/sample.wav", "RIFF");
    write(
        &cdsv,
        "entries/ada/at-work/entry.toml",
        "contract = 1\nabout = \"Focused meeting pace.\"\nstate = \"agreed\"\n\n[fields]\npace = 155\n",
    );
    write(
        &cdsv,
        "shared/tired/entry.toml",
        "contract = 1\nabout = \"Tired end of day.\"\nstate = \"agreed\"\n\n[fields]\npace = 115\n",
    );
    write(
        &cdsv,
        "entries/berta/entry.toml",
        "contract = 1\nabout = \"Deep resonant voice.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"deep\", \"measured\"]\nsignature = \"dark chestnut resonance\"\nnever = [\"shrill\"]\npace = 120\n",
    );
    commit(&cdsv);

    // Counterpart (Row 2): review pointing at `cdse_empty_commit` (which lacked the trial) is refused.
    graduate_review(
        &cdsr,
        "voice",
        "ada",
        "2025-01-15-bad-commit",
        "voice/ada",
        &cdse_empty_commit,
        "b",
    );
    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1), "wrong cdse commit must refuse");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("does not hold trial"), "{stderr}");
    std::fs::remove_file(cdsr.join("reviews/voice/ada/2025-01-15-bad-commit.toml")).unwrap();

    // Also refuse a graduate review whose `chosen` candidate was not in `cdse` at `commit`.
    graduate_review(
        &cdsr,
        "voice",
        "ada",
        "2025-01-15-bad-cand",
        "voice/ada",
        &cdse_ada_commit,
        "d",
    );
    let bad_cand_out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(bad_cand_out.status.code(), Some(1));
    std::fs::remove_file(cdsr.join("reviews/voice/ada/2025-01-15-bad-cand.toml")).unwrap();

    // Valid graduate review for ada only -> unreviewed entries in production are refused.
    graduate_review(
        &cdsr,
        "voice",
        "ada",
        "2025-01-15-init",
        "voice/ada",
        &cdse_ada_commit,
        "b",
    );
    let unrev_out = cds(args!["check", "--pieces", pieces.to_str().unwrap()]);
    assert_eq!(
        unrev_out.status.code(),
        Some(1),
        "unreviewed entries must refuse"
    );
    let unrev_err = String::from_utf8(unrev_out.stderr).unwrap();
    assert!(unrev_err.contains("berta"), "{unrev_err}");
    assert!(unrev_err.contains("shared/tired"), "{unrev_err}");

    let unrev_cat = cds(args![
        "check",
        cdsv.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(
        unrev_cat.status.code(),
        Some(1),
        "category with unreviewed entry must refuse"
    );
    let unrev_cat_err = String::from_utf8(unrev_cat.stderr).unwrap();
    assert!(unrev_cat_err.contains("berta"), "{unrev_cat_err}");
    assert!(unrev_cat_err.contains("shared/tired"), "{unrev_cat_err}");

    // Graduate ada/at-work, shared/tired, and berta too.
    graduate_review(
        &cdsr,
        "voice",
        "ada/at-work",
        "2025-01-15-init",
        "voice/ada",
        &cdse_ada_commit,
        "b",
    );
    graduate_review(
        &cdsr,
        "voice",
        "shared/tired",
        "2025-01-15-init",
        "voice/ada",
        &cdse_ada_commit,
        "b",
    );
    graduate_review(
        &cdsr,
        "voice",
        "berta",
        "2025-01-15-init",
        "voice/ada",
        &cdse_ada_commit,
        "a",
    );
    commit(&cdsr);

    // 4. `cds show` on voice ada, sublevel + shared, fallback, and missing refusal.
    let show_ada = cds(args![
        "show",
        "voice",
        "ada",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(show_ada.status.code(), Some(0), "{show_ada:?}");
    let show_ada_text = String::from_utf8(show_ada.stdout).unwrap();
    assert!(show_ada_text.contains("pace = 140"), "{show_ada_text}");
    assert!(
        show_ada_text.contains("Soft pause breath."),
        "{show_ada_text}"
    );

    let show_combo = cds(args![
        "show",
        "voice",
        "ada/at-work + tired",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(show_combo.status.code(), Some(0), "{show_combo:?}");
    let combo: Value = serde_json::from_slice(&show_combo.stdout).unwrap();
    assert_eq!(combo["resolved"], "ada/at-work + tired");
    let combo_pace = combo["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pace")
        .unwrap();
    assert_eq!(combo_pace["value"], 115);
    assert_eq!(combo_pace["level"], "shared/tired");

    let missing = cds(args![
        "show",
        "voice",
        "unknown-voice",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(missing.status.code(), Some(1), "missing entry must fail");
    let missing_err = String::from_utf8(missing.stderr).unwrap();
    assert!(missing_err.contains("ada"), "{missing_err}");
    assert!(missing_err.contains("berta"), "{missing_err}");

    // 5. Mix `clara` from ada and berta with `from`.
    write(
        &cdsv,
        "entries/clara/entry.toml",
        r#"
contract = 1
about = "Warm depth mixed from ada and berta."
state = "agreed"
from = [
  { entry = "ada", takes = "warmth" },
  { entry = "berta", takes = "deep resonance" },
]

[fields]
character = ["warm", "deep"]
signature = "chest warmth with low anchor"
never = ["hype"]
pace = 132
"#,
    );
    graduate_review(
        &cdsr,
        "voice",
        "clara",
        "2025-01-15-init",
        "voice/ada",
        &cdse_ada_commit,
        "b",
    );
    // Counterpart (Row 2): wrong field value in production refuses `cds check cdsv`.
    write(
        &cdsv,
        "entries/bad-val/entry.toml",
        "contract = 1\nabout = \"Bad.\"\n\n[fields]\npace = 1000\n",
    );
    let bad_check = cds(args!["check", cdsv.to_str().unwrap()]);
    assert_eq!(bad_check.status.code(), Some(1));
    std::fs::remove_dir_all(cdsv.join("entries/bad-val")).unwrap();
    let voice_c2 = commit(&cdsv);

    // 6. Add face, tone, image entries + reviews, and style `ada` + included style `film`.
    write(
        &pieces.join("cdsf"),
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Warm face.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"calm\", \"attentive\"]\nsignature = \"steady gaze\"\nnever = [\"stare\"]\nage = 38\n",
    );
    let face_c = commit(&pieces.join("cdsf"));
    graduate_review(&cdsr, "face", "ada", "2025-01-15-init", "", &face_c, "");

    write(
        &pieces.join("cdst"),
        "entries/crisp/entry.toml",
        "contract = 1\nabout = \"Crisp prose.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"direct\", \"dry\"]\nsignature = \"short declarative lines\"\nnever = [\"fluff\"]\nformality = \"neutral\"\n",
    );
    let tone_c = commit(&pieces.join("cdst"));
    graduate_review(&cdsr, "tone", "crisp", "2025-01-15-init", "", &tone_c, "");

    write(
        &pieces.join("cdsi"),
        "entries/soft/entry.toml",
        "contract = 1\nabout = \"Soft paper.\"\nstate = \"agreed\"\n\n[fields]\ncharacter = [\"quiet\", \"matte\"]\nsignature = \"soft paper grain\"\nnever = [\"gloss\"]\nmedium = \"print\"\n",
    );
    let img_c = commit(&pieces.join("cdsi"));
    graduate_review(&cdsr, "image", "soft", "2025-01-15-init", "", &img_c, "");
    commit(&cdsr);

    write(
        &cds_repo,
        "styles/ada.toml",
        r#"
contract = 1
id = "ada"
intent = "Ada persona."
kinds = ["graphic"]
pieces = []
state = "agreed"

[entries]
face = "ada"
voice = "ada"
tone = "crisp"
"#,
    );
    write(
        &cds_repo,
        "styles/film.toml",
        r#"
contract = 1
id = "film"
intent = "Film using Ada."
kinds = ["graphic"]
pieces = []
state = "agreed"
include = ["ada"]

[entries]
voice = "ada/at-work + tired"
image = "soft"
"#,
    );
    write(
        &cds_repo,
        "styles/loop-a.toml",
        "contract = 1\nid = \"loop-a\"\nintent = \"Loop A.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"loop-b\"]\n",
    );
    write(
        &cds_repo,
        "styles/loop-b.toml",
        "contract = 1\nid = \"loop-b\"\nintent = \"Loop B.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"loop-a\"]\n",
    );

    // Counterpart (Row 2): circle of styles refused before clean commit (clean styles checked too).
    let bad_styles = cds(args![
        "check",
        cdsv.to_str().unwrap(),
        "--styles",
        cds_repo.join("styles").to_str().unwrap(),
    ]);
    assert_eq!(bad_styles.status.code(), Some(1), "circle must refuse");

    // Test door refusing circular style, then remove loop styles so `cds` stays clean for `list --json`.
    commit(&cds_repo);
    let door_loop = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "loop-a",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_loop.status.code(), Some(1));
    std::fs::remove_file(cds_repo.join("styles/loop-a.toml")).unwrap();
    std::fs::remove_file(cds_repo.join("styles/loop-b.toml")).unwrap();
    commit(&cds_repo);

    // 7. `cds door` with style `film` and `--entry voice=clara` override.
    let door_film = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "film",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_film.status.code(), Some(0), "{door_film:?}");
    let bundle: Value = serde_json::from_slice(&door_film.stdout).unwrap();
    assert_eq!(bundle["entries"]["face"]["resolved"], "ada");
    assert_eq!(
        bundle["entries"]["voice"]["resolved"],
        "ada/at-work + tired"
    );
    assert_eq!(bundle["entries"]["tone"]["resolved"], "crisp");
    assert_eq!(bundle["entries"]["image"]["resolved"], "soft");

    let door_override = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "film",
        "--entry",
        "voice=clara",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_override.status.code(), Some(0), "{door_override:?}");
    let over: Value = serde_json::from_slice(&door_override.stdout).unwrap();
    assert_eq!(over["entries"]["voice"]["resolved"], "clara");
    assert_eq!(over["entries"]["voice"]["commit"], voice_c2);

    // Style review and finding (`reviews/style/ada/...`, `findings/style/ada/...`) are accepted,
    // and full-family `cds check --pieces` checks styles as well.
    let cds_c = commit(&cds_repo);
    graduate_review(&cdsr, "style", "ada", "2025-01-15-init", "", &cds_c, "");
    write(
        &cdsq,
        "findings/style/ada/2025-01-15-pair.toml",
        format!(
            "contract = 1\n\
             category = \"style\"\n\
             entry = \"ada\"\n\
             commit = \"{cds_c}\"\n\
             works = [\"clip-01\"]\n\
             field = \"entries\"\n\
             seen = \"Pace and texture align.\"\n\
             link = \"entry\"\n\
             sure = \"shown\"\n\
             why = \"Verified.\"\n\
             leads_to = \"voice/ada-2\"\n"
        ),
    );
    commit(&cdsq);
    commit(&cdsr);

    // Counterpart (Row 2): unknown --entry refuses.
    let door_unknown = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--entry",
        "voice=no-such-voice",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_unknown.status.code(), Some(1));

    // 8. `cds list --json` with every edge kind and `voice/shared/tired` id (Row 5).
    let list_json = cds(args![
        "list",
        "--pieces",
        pieces.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(list_json.status.code(), Some(0), "{list_json:?}");
    let nodes: Vec<Value> = serde_json::from_slice(&list_json.stdout).unwrap();
    assert!(
        nodes
            .iter()
            .any(|n| n["id"] == "voice/shared/tired" && n["type"] == "shared"),
        "{nodes:?}"
    );
    let sub = nodes
        .iter()
        .find(|n| n["id"] == "voice/ada/at-work")
        .unwrap();
    assert!(
        sub["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["to"] == "voice/ada" && e["as"] == "sublevel")
    );
    let clara = nodes.iter().find(|n| n["id"] == "voice/clara").unwrap();
    assert!(
        clara["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["to"] == "voice/ada" && e["as"] == "from")
    );
    let film = nodes.iter().find(|n| n["id"] == "style/film").unwrap();
    let film_edges = film["edges"].as_array().unwrap();
    assert!(
        film_edges
            .iter()
            .any(|e| e["to"] == "style/ada" && e["as"] == "includes")
    );
    assert!(
        film_edges
            .iter()
            .any(|e| e["to"] == "voice/ada/at-work" && e["as"] == "uses")
    );
    assert!(
        film_edges
            .iter()
            .any(|e| e["to"] == "voice/shared/tired" && e["as"] == "uses")
    );

    // Digest from `cds door` matches digest from `cds list --json` (content-addressed, independent of commits).
    let list_ada = nodes.iter().find(|n| n["id"] == "voice/ada").unwrap();
    let list_clara = nodes.iter().find(|n| n["id"] == "voice/clara").unwrap();
    assert_eq!(over["entries"]["voice"]["digest"], list_clara["digest"]);
    let door_ada = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "ada",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_ada.status.code(), Some(0), "{door_ada:?}");
    let door_ada_val: Value = serde_json::from_slice(&door_ada.stdout).unwrap();
    assert_eq!(
        door_ada_val["entries"]["voice"]["digest"],
        list_ada["digest"]
    );

    // 9. Finding in cdsq linking to `entry` and leading to a new trial `voice/ada-2`.
    write(
        &cdsq,
        "findings/voice/ada/at-work/2025-01-15-fast.toml",
        format!(
            "contract = 1\n\
             category = \"voice\"\n\
             entry = \"ada/at-work + tired\"\n\
             commit = \"{voice_c2}\"\n\
             works = [\"clip-01\"]\n\
             field = \"pace\"\n\
             seen = \"Too fast near the end.\"\n\
             link = \"entry\"\n\
             sure = \"likely\"\n\
             why = \"Slow down target pace.\"\n\
             leads_to = \"voice/ada-2\"\n"
        ),
    );
    write(
        &cdse,
        "trials/voice/ada-2/brief.md",
        "Slightly slower Ada.\n",
    );
    write(
        &cdse,
        "trials/voice/ada-2/learned.md",
        "Slower Ada.\nOpen: follow-up to finding.\n",
    );
    write(
        &cdse,
        "trials/voice/ada-2/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"req-1002\"\nby = \"\"\nfrom = [{ entry = \"voice/ada/b\", takes = \"warm base\" }]\n",
    );
    write(
        &cdse,
        "trials/voice/ada-2/candidates/a/entry.toml",
        "contract = 1\nabout = \"Slower Ada.\"\n\n[fields]\ncharacter = [\"warm\", \"patient\"]\nsignature = \"warm chest timbre with downward endings\"\nnever = [\"uptalk\"]\npace = 125\n",
    );
    let cdse_c2 = commit(&cdse);

    // Counterpart (Row 2): finding on nonexistent entry refuses.
    write(
        &cdsq,
        "findings/voice/ghost/2025-01-15-bad.toml",
        format!(
            "contract = 1\n\
             category = \"voice\"\n\
             entry = \"ghost\"\n\
             commit = \"{voice_c2}\"\n\
             works = [\"clip-01\"]\n\
             field = \"pace\"\n\
             seen = \"No entry.\"\n\
             link = \"entry\"\n\
             sure = \"guess\"\n\
             why = \"Missing.\"\n\
             leads_to = \"\"\n"
        ),
    );
    let bad_finding = cds(args![
        "check",
        cdsq.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(bad_finding.status.code(), Some(1));
    std::fs::remove_dir_all(cdsq.join("findings/voice/ghost")).unwrap();
    commit(&cdsq);

    // The finding is gone; what is left is that nobody has written every check yet.
    let rest = refusal(&cds(args![
        "check",
        cdsq.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]))
    .reason;
    assert!(!rest.contains("ghost"), "{rest}");
    assert!(
        rest.contains("checks/face.toml: missing for face/form.toml"),
        "{rest}"
    );

    // 10. Second review changes `voice/ada` pace from 140 -> 125; old commit still answers 140.
    let door_before_c2 = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "ada",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_before_c2.status.code(), Some(0), "{door_before_c2:?}");
    let before_val: Value = serde_json::from_slice(&door_before_c2.stdout).unwrap();
    let old_pace = before_val["entries"]["voice"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pace")
        .unwrap();
    assert_eq!(old_pace["value"], 140);
    assert_eq!(before_val["entries"]["voice"]["commit"], voice_c2);

    graduate_review(
        &cdsr,
        "voice",
        "ada",
        "2025-01-16-slower",
        "voice/ada-2",
        &cdse_c2,
        "a",
    );
    write(
        &cdsv,
        "entries/ada/entry.toml",
        r#"
contract = 1
about = "Slower warm narrator."
state = "agreed"

[fields]
character = ["warm", "patient"]
signature = "warm chest timbre with downward endings"
never = ["uptalk"]
pace = 125
breath = "subtle"
"#,
    );
    let voice_c3 = commit(&cdsv);
    commit(&cdsr);

    // HEAD answers with 125 at commit voice_c3.
    let door_new = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "ada",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_new.status.code(), Some(0), "{door_new:?}");
    let new_val: Value = serde_json::from_slice(&door_new.stdout).unwrap();
    let new_pace = new_val["entries"]["voice"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pace")
        .unwrap();
    assert_eq!(new_pace["value"], 125);
    assert_eq!(new_val["entries"]["voice"]["commit"], voice_c3);

    // Checking out the old commit `voice_c2` in `cdsv` still answers `pace = 140` at `voice_c2`.
    git(&cdsv, &["checkout", "-q", &voice_c2]);
    let door_old = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--style",
        "ada",
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(door_old.status.code(), Some(0), "{door_old:?}");
    let old_val: Value = serde_json::from_slice(&door_old.stdout).unwrap();
    let restored_pace = old_val["entries"]["voice"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pace")
        .unwrap();
    assert_eq!(restored_pace["value"], 140);
    assert_eq!(old_val["entries"]["voice"]["commit"], voice_c2);
}
