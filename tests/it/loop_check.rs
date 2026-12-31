use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::loop_check::{ChecksReport, TrialsReport};
use std::path::Path;

fn voice_pieces(name: &str) -> std::path::PathBuf {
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

[[field]]
id = "breath"
group = "delivery"
about = "Breathiness."
type = "choice"
check = "person"
values = [{ id = "none", about = "clean" }]

[[field]]
id = "warmth"
group = "delivery"
about = "Warmth."
type = "text"
check = "model"
"#,
    );
    write(
        &voice,
        "entries/ada/entry.toml",
        "contract = 1\nabout = \"Narrator.\"\n\n[fields]\npace = 140\n",
    );
    write(
        &voice,
        "entries/ada/at-work/entry.toml",
        "contract = 1\nabout = \"Work.\"\n",
    );
    write(
        &voice,
        "shared/tired/entry.toml",
        "contract = 1\nabout = \"Tired.\"\n",
    );
    // Also include a trial in cdse.
    write(
        &pieces.join("cdse"),
        "trials/voice/ada/brief.md",
        "Warm narrator.\n",
    );
    write(
        &pieces.join("cdse"),
        "trials/voice/ada/candidates/a/entry.toml",
        "contract = 1\nabout = \"Candidate a.\"\n",
    );
    write(
        &pieces.join("cdse"),
        "trials/voice/ada/candidates/b/entry.toml",
        "contract = 1\nabout = \"Candidate b.\"\n",
    );
    write(
        &pieces.join("cdse"),
        "trials/voice/new-voice/brief.md",
        "Another voice.\n",
    );
    pieces
}

#[test]
fn cds_check_on_cdsq_validates_checks_description_and_findings() {
    let pieces = voice_pieces("loop-cdsq-pieces");
    let cdsq = scratch("loop-cdsq");
    write(&cdsq, "README.md", "# cdsq\n");
    write(
        &cdsq,
        "checks/voice.toml",
        r#"
contract = 1
category = "voice"

[[check]]
field = "character"
who = "person"
how = "Read traits."
ask = "Fit character?"
kept = "True."
reason = "essence"

[[check]]
field = "signature"
who = "person"
how = "Read signature."
ask = "Distinctive?"
kept = "True."
reason = "essence"

[[check]]
field = "never"
who = "person"
how = "Check exclusions."
ask = "None broken?"
kept = "Clean."
reason = "essence"

[[check]]
field = "pace"
who = "code"
how = "Count words per minute."
measure = "speech.pace"
tool = ""
kept = "Within target."
reason = "pace"

[[check]]
field = "breath"
who = "person"
how = "Listen once."
ask = "Do you hear breath?"
kept = "Fits value."
reason = "voice"
"#,
    );
    // checks/description.toml has no category repo under --pieces and must pass.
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
kept = "Exits 0."
reason = "layout"
"#,
    );
    write(
        &cdsq,
        "findings/voice/ada/at-work/2025-01-15-hurried.toml",
        r#"
contract = 1
category = "voice"
entry = "ada/at-work + tired"
commit = "1111111111111111111111111111111111111111"
works = ["film-1 v1"]
field = "pace"
seen = "Hurried at the end."
link = "entry"
sure = "likely"
why = "Another model hurries there too."
leads_to = ""
"#,
    );
    write(
        &cdsq,
        "findings/voice/ada/2025-01-15-closed.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
commit = "1111111111111111111111111111111111111111"
works = ["film-2 v1"]
field = "breath"
seen = "Clean."
link = "unknown"
sure = "guess"
why = "Matched."
leads_to = "voice/ada-2"
"#,
    );

    let out = cds(args![
        "check",
        cdsq.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: ChecksReport = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report.checks, 6);
    assert_eq!(report.findings, 2);
    // `warmth` has no check in checks/voice.toml.
    assert_eq!(report.missing_checks.len(), 1);
    assert_eq!(report.missing_checks[0].category, "voice");
    assert_eq!(report.missing_checks[0].field, "warmth");
    // `pace` has tool = "".
    assert_eq!(report.without_tool.len(), 1);
    assert_eq!(report.without_tool[0].category, "voice");
    assert_eq!(report.without_tool[0].field, "pace");
    // Open finding with leads_to = "".
    assert_eq!(report.open_findings.len(), 1);
    assert_eq!(report.open_findings[0].field, "pace");
    assert_eq!(report.open_findings[0].link, "entry");

    // Wrong `who`, unknown field, and invalid finding (missing entry + unknown link) are refused.
    write(
        &cdsq,
        "checks/voice.toml",
        r#"
contract = 1
category = "voice"

[[check]]
field = "character"
who = "person"
how = "Read traits."
ask = "Fit character?"
kept = "True."
reason = "essence"

[[check]]
field = "signature"
who = "person"
how = "Read signature."
ask = "Distinctive?"
kept = "True."
reason = "essence"

[[check]]
field = "never"
who = "person"
how = "Check exclusions."
ask = "None broken?"
kept = "Clean."
reason = "essence"

[[check]]
field = "pace"
who = "person"
how = "Listen."
kept = "Fits."

[[check]]
field = "unknown-field"
who = "code"
how = "Measure."
measure = "x"
kept = "Fits."
"#,
    );
    write(
        &cdsq,
        "findings/voice/missing/2025-01-15-bad.toml",
        r#"
contract = 1
category = "voice"
entry = "missing"
commit = "1111111111111111111111111111111111111111"
works = ["w1"]
field = "no-such-field"
seen = "Bad."
link = "bogus"
sure = "guess"
why = "Why."
leads_to = ""
"#,
    );
    let out = cds(args![
        "check",
        cdsq.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(
        err.reason.contains("pace") && err.reason.contains("who"),
        "{}",
        err.reason
    );
    assert!(err.reason.contains("unknown-field"), "{}", err.reason);
    assert!(err.reason.contains("missing"), "{}", err.reason);
    assert!(err.reason.contains("no-such-field"), "{}", err.reason);
    assert!(err.reason.contains("link"), "{}", err.reason);

    // A repository with only findings/ (no checks/) still dispatches to check_cdsq.
    let only_findings = scratch("loop-cdsq-findings-only");
    write(&only_findings, "README.md", "# cdsq\n");
    write(
        &only_findings,
        "findings/voice/ada/2025-01-15-open.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
commit = "1111111111111111111111111111111111111111"
works = ["w1"]
field = "whole"
seen = "Open."
link = "model"
sure = "shown"
why = "Tested."
leads_to = ""
"#,
    );
    let out = cds(args!["check", only_findings.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: ChecksReport = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report.findings, 1);
    assert_eq!(report.open_findings.len(), 1);
}

#[test]
fn cds_check_on_cdsr_validates_gate_reviews_and_trials() {
    let pieces = voice_pieces("loop-cdsr-pieces");
    let cdsr = scratch("loop-cdsr");
    write(&cdsr, "README.md", "# cdsr\n");
    write(
        &cdsr,
        "reviews/voice/ada/2025-01-15-film.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "b"
decision = "graduate"
by = "person"
about = "Warm without being sweet."

[[remark]]
candidate = "a"
field = "pace"
note = "Hurried."
"#,
    );
    // Decision "again" / "rest" for an entry that has not graduated into cdsv/entries yet is valid.
    write(
        &cdsr,
        "reviews/voice/new-voice/2025-01-15-round1.toml",
        r#"
contract = 1
category = "voice"
entry = "new-voice"
trial = "voice/new-voice"
commit = "2222222222222222222222222222222222222222"
chosen = ""
decision = "again"
by = "person"
about = "Needs slower pace."

[[remark]]
candidate = "all"
field = "whole"
note = "Slow down slightly."
"#,
    );

    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    // `ada` graduated, but `ada/at-work` and `shared/tired` lack a review -> must refuse!
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("ada/at-work"), "{}", err.reason);
    assert!(err.reason.contains("shared/tired"), "{}", err.reason);

    // `cds check <category_dir> --pieces <dir>` without cdsr succeeds; once cdsr exists with
    // unreviewed production entries, it refuses naming all of them.
    let out = cds(args![
        "check",
        pieces.join("cdsv").to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    std::fs::create_dir_all(pieces.join("cdsr/reviews/voice/ada")).unwrap();
    write(&pieces.join("cdsr"), "README.md", "# cdsr\n");
    write(
        &pieces.join("cdsr"),
        "reviews/voice/ada/2025-01-15-film.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "b"
decision = "graduate"
by = "person"
about = "Warm."
"#,
    );
    let out = cds(args![
        "check",
        pieces.join("cdsv").to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("ada/at-work"), "{}", err.reason);
    assert!(err.reason.contains("shared/tired"), "{}", err.reason);

    // Adding graduate reviews for `ada/at-work` and `shared/tired` makes both checks pass.
    write(
        &pieces.join("cdsr"),
        "reviews/voice/ada/at-work/2025-01-15-work.toml",
        r#"
contract = 1
category = "voice"
entry = "ada/at-work"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "b"
decision = "graduate"
by = "person"
about = "Work."
"#,
    );
    write(
        &pieces.join("cdsr"),
        "reviews/voice/shared/tired/2025-01-15-tired.toml",
        r#"
contract = 1
category = "voice"
entry = "shared/tired"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "b"
decision = "graduate"
by = "person"
about = "Tired."
"#,
    );
    let out = cds(args![
        "check",
        pieces.join("cdsv").to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let cat_report: cds::layout::Report = serde_json::from_slice(&out.stdout).unwrap();
    assert!(cat_report.unreviewed_entries.is_empty());

    // Graduate naming a missing entry, unknown remark field, or missing trial is refused.
    write(
        &cdsr,
        "reviews/voice/missing/2025-01-15-bad.toml",
        r#"
contract = 1
category = "voice"
entry = "missing"
trial = "voice/no-such-trial"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Bad entry."

[[remark]]
candidate = "a"
field = "bad-field"
note = "Bad."
"#,
    );
    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("missing"), "{}", err.reason);
    assert!(err.reason.contains("bad-field"), "{}", err.reason);
    assert!(err.reason.contains("no-such-trial"), "{}", err.reason);
}

#[test]
fn cds_check_passes_on_sibling_cdsq_and_cdsr() {
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for name in ["cdsq", "cdsr", "cdse"] {
        let clean = format!("cln-{name}");
        let dir = [name, clean.as_str()]
            .into_iter()
            .map(|n| parent.join(n))
            .find(|d| d.is_dir());
        if let Some(dir) = dir {
            let out = cds(args!["check", dir.to_str().unwrap()]);
            assert_eq!(out.status.code(), Some(0), "{name}: {out:?}");
        }
    }
}

#[test]
fn cds_check_on_cdse_validates_trials_made_learned_candidates_and_blindness() {
    let pieces = voice_pieces("loop-cdse-pieces");
    let cdse = pieces.join("cdse");
    write(&cdse, "README.md", "# cdse\n");
    write(&cdse, "guide.md", "# How trials work\n");
    write(&cdse, "trials/README.md", "# Trials\n");

    // Valid trial with made.toml (both table `from` and string `from`), two-line learned.md, and candidates.
    write(&cdse, "trials/voice/ada/brief.md", "Warm narrator.\n");
    write(
        &cdse,
        "trials/voice/ada/learned.md",
        "Warm software narrator.\nGraduated: b to voice/ada.\n",
    );
    write(
        &cdse,
        "trials/voice/ada/made.toml",
        r#"
contract = 1
[[candidate]]
id = "a"
request = "req-1234"
by = ""
from = [{ entry = "voice/ada", takes = "the calm" }]

[[candidate]]
id = "b"
request = ""
by = "person-alice"
from = ""
"#,
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/a/entry.toml",
        "contract = 1\nabout = \"Warm.\"\n\n[fields]\npace = 140\n",
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/b/entry.toml",
        "contract = 1\nabout = \"Crisp.\"\n\n[fields]\npace = 150\n",
    );

    // Replace the second incomplete trial from voice_pieces with a valid minimal one.
    write(&cdse, "trials/voice/new-voice/brief.md", "Another voice.\n");
    write(
        &cdse,
        "trials/voice/new-voice/learned.md",
        "Another voice.\nRests: too brisk.\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"\"\nby = \"model\"\nfrom = \"voice/ada/a\"\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/entry.toml",
        "contract = 1\nabout = \"Brisk.\"\n\n[fields]\npace = 180\n",
    );

    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let report: TrialsReport = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report.trials, 2);
    assert_eq!(report.candidates, 3);

    // Faults: one-line learned.md, candidate mismatch, bad form field, and leaked request id in candidate.
    write(&cdse, "trials/voice/ada/learned.md", "Only one line.\n");
    write(
        &cdse,
        "trials/voice/ada/candidates/a/entry.toml",
        "contract = 1\nabout = \"Leaked req-1234.\"\n\n[fields]\nunknown-f = 1\n",
    );
    std::fs::remove_dir_all(cdse.join("trials/voice/ada/candidates/b")).unwrap();

    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    for expected in ["learned.md", "req-1234", "unknown-f", "candidate \"b\""] {
        assert!(
            err.reason.contains(expected),
            "{expected:?} missing from {:?}",
            err.reason
        );
    }
}

#[test]
fn cds_check_on_cdsr_allows_direct_correction_and_rejects_non_person_by() {
    let pieces = voice_pieces("loop-cdsr-direct");
    let cdsr = scratch("loop-cdsr-direct-repo");
    write(&cdsr, "README.md", "# cdsr\n");

    // Valid direct live-entry correction review (trial = "", chosen = "", candidate = "").
    write(
        &cdsr,
        "reviews/voice/ada/2025-01-15-fix.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
trial = ""
commit = "1111111111111111111111111111111111111111"
chosen = ""
decision = "graduate"
by = "person"
about = "Reviewer fixed pace directly."

[[remark]]
candidate = ""
field = "pace"
note = "Adjusted pace."
"#,
    );
    // Review remaining entries so unreviewed check passes alongside direct-correction review.
    write(
        &cdsr,
        "reviews/voice/ada/at-work/2025-01-15-init.toml",
        r#"
contract = 1
category = "voice"
entry = "ada/at-work"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Ok."
"#,
    );
    write(
        &cdsr,
        "reviews/voice/shared/tired/2025-01-15-init.toml",
        r#"
contract = 1
category = "voice"
entry = "shared/tired"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Ok."
"#,
    );

    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    // Reject by = "model" and by = "code".
    write(
        &cdsr,
        "reviews/voice/ada/at-work/2025-01-15-model.toml",
        r#"
contract = 1
category = "voice"
entry = "ada/at-work"
trial = "voice/ada"
commit = "2222222222222222222222222222222222222222"
chosen = "a"
decision = "graduate"
by = "model"
about = "Invalid non-person decision."
"#,
    );
    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("person"), "{}", err.reason);
}

#[test]
fn cds_check_refuses_broken_review_and_broken_category_under_pieces() {
    let pieces = voice_pieces("loop-broken-pieces");
    let cdsv = pieces.join("cdsv");
    let cdsr = pieces.join("cdsr");
    write(&cdsr, "README.md", "# cdsr\n");
    write(
        &cdsr,
        "reviews/voice/ada/2025-01-15-broken.toml",
        r#"
contract = 2
category = "voice"
entry = "ada"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = ""
decision = "graduate"
by = "person"
about = "Broken contract and missing chosen."
"#,
    );

    // Must refuse the broken cdsr review instead of hiding unreviewed entries.
    let out = cds(args![
        "check",
        cdsv.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("contract"), "{}", err.reason);

    // Fix cdsr review, then add a broken sibling category repo and check cdsr against --pieces.
    std::fs::remove_file(cdsr.join("reviews/voice/ada/2025-01-15-broken.toml")).unwrap();
    write(
        &cdsr,
        "reviews/voice/ada/2025-01-15-ok.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Valid."
"#,
    );
    let broken_cat = pieces.join("cdsx_broken");
    write(&broken_cat, "README.md", "# broken\n");
    write(&broken_cat, "form.toml", "not valid toml =\n");

    let out = cds(args![
        "check",
        cdsr.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("cdsx_broken"), "{}", err.reason);
}

#[test]
fn cds_check_pieces_runs_family_report_with_shared_and_strict_blindness() {
    let pieces = voice_pieces("loop-family-report");
    let cdse = pieces.join("cdse");
    write(&cdse, "README.md", "# cdse\n");
    write(&cdse, "guide.md", "# Trials\n");
    write(&cdse, "trials/README.md", "# Trials\n");

    // Populate complete trials in cdse matching voice_pieces.
    write(
        &cdse,
        "trials/voice/ada/learned.md",
        "Warm software narrator.\nGraduated: a to voice/ada.\n",
    );
    write(
        &cdse,
        "trials/voice/ada/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"\"\nby = \"model\"\nfrom = \"\"\n[[candidate]]\nid = \"b\"\nrequest = \"\"\nby = \"model\"\nfrom = \"\"\n",
    );
    write(
        &cdse,
        "trials/voice/ada/candidates/a/entry.toml",
        "contract = 1\nabout = \"Warm.\"\n\n[fields]\npace = 140\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/learned.md",
        "Another voice.\nOpen: reviewing.\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"req-9999\"\nby = \"\"\nfrom = \"\"\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/entry.toml",
        "contract = 1\nabout = \"Clear.\"\n\n[fields]\npace = 150\n",
    );

    let cdsr = pieces.join("cdsr");
    write(&cdsr, "README.md", "# cdsr\n");
    write(
        &cdsr,
        "reviews/voice/ada/2025-01-15-ok.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Good."
"#,
    );

    let cdsq = pieces.join("cdsq");
    write(&cdsq, "README.md", "# cdsq\n");
    write(
        &cdsq,
        "checks/voice.toml",
        r#"
contract = 1
category = "voice"

[[check]]
field = "pace"
who = "code"
how = "WPM."
measure = "speech.pace"
tool = ""
kept = "Ok."
reason = "pace"
"#,
    );
    write(
        &cdsq,
        "findings/voice/ada/2025-01-15-open.toml",
        r#"
contract = 1
category = "voice"
entry = "ada"
commit = "1111111111111111111111111111111111111111"
works = ["w1"]
field = "pace"
seen = "Still fast."
link = "entry"
sure = "likely"
why = "Repeated."
leads_to = ""
"#,
    );

    // Whole-family `cds check --pieces <dir>` refuses while unreviewed entries exist;
    // once all entries are reviewed and styles are checked, it emits checks/findings lists cleanly.
    let out = cds(args!["check", "--pieces", pieces.to_str().unwrap()]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("shared/tired"), "{}", err.reason);

    write(
        &cdsr,
        "reviews/voice/ada/at-work/2025-01-15-ok.toml",
        r#"
contract = 1
category = "voice"
entry = "ada/at-work"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Good."
"#,
    );
    write(
        &cdsr,
        "reviews/voice/shared/tired/2025-01-15-ok.toml",
        r#"
contract = 1
category = "voice"
entry = "shared/tired"
trial = "voice/ada"
commit = "1111111111111111111111111111111111111111"
chosen = "a"
decision = "graduate"
by = "person"
about = "Good."
"#,
    );
    let out = cds(args!["check", "--pieces", pieces.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        val["missingChecks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["category"] == "voice" && m["field"] == "warmth")
    );
    assert!(
        val["withoutTool"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["category"] == "voice" && w["field"] == "pace")
    );
    assert_eq!(val["openFindings"].as_array().unwrap().len(), 1);
    assert!(val["unreviewedEntries"].as_array().unwrap().is_empty());

    // Broken/circular style in `pieces/cds/styles` makes `cds check --pieces` refuse.
    write(
        &pieces.join("cds"),
        "styles/cycle.toml",
        "contract = 1\nid = \"cycle\"\nintent = \"Bad.\"\nkinds = [\"graphic\"]\npieces = []\nstate = \"draft\"\ninclude = [\"missing-style\"]\n",
    );
    let bad_style_fam = cds(args!["check", "--pieces", pieces.to_str().unwrap()]);
    assert_eq!(bad_style_fam.status.code(), Some(1));
    std::fs::remove_dir_all(pieces.join("cds")).unwrap();

    // Blindness checks path names, composite `by` tokens, and model-name patterns even when by="".
    write(
        &cdse,
        "trials/voice/new-voice/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"req-9999\"\nby = \"acme-studio, session-42\"\nfrom = \"\"\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/examples/claude-3-sample.md",
        "Text generated by gpt-4o with acme-studio style.\n",
    );
    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    for expected in ["claude-3", "gpt-4o", "acme-studio"] {
        assert!(
            err.reason.contains(expected),
            "{expected:?} missing from {:?}",
            err.reason
        );
    }

    // Multi-byte UTF-8 text (`—`, `ü`, `’`) in candidate files must not panic, and
    // current Claude model ids (`claude-sonnet-4`, `claude-opus-4`, `claude-haiku-4`) are caught.
    std::fs::remove_file(
        cdse.join("trials/voice/new-voice/candidates/a/examples/claude-3-sample.md"),
    )
    .unwrap();
    write(
        &cdse,
        "trials/voice/new-voice/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"req-9999\"\nby = \"brüno\"\nfrom = \"\"\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/entry.toml",
        "contract = 1\nabout = \"Warm — calm, für Hörer’s ear (brünox).\"\n\n[fields]\npace = 140\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/words.md",
        "Ruhig — klar, über Pausen.\n",
    );
    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    write(
        &cdse,
        "trials/voice/new-voice/made.toml",
        "contract = 1\n[[candidate]]\nid = \"a\"\nrequest = \"req-9999\"\nby = \"\"\nfrom = \"\"\n",
    );
    write(
        &cdse,
        "trials/voice/new-voice/candidates/a/words.md",
        "Draft — written with claude-sonnet-4.\n",
    );
    let out = cds(args![
        "check",
        cdse.to_str().unwrap(),
        "--pieces",
        pieces.to_str().unwrap(),
    ]);
    let err = refusal(&out);
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("claude-sonnet-4"), "{}", err.reason);
}

/// The person's exact words and the blind offer (`cdsr/guide.md`) belong into a review. Until
/// 29 December the check refused them, and with them `cdsr`'s own template.
#[test]
fn cds_check_takes_the_persons_words_and_the_blind_offer() {
    let pieces = voice_pieces("loop-offer-pieces");
    let cdsr = scratch("loop-words");
    write(&cdsr, "README.md", "# cdsr\n");
    let template = r#"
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
    let review = |chosen: &str, second: &str, said: &str| {
        format!(
            r#"
contract = 1
category = "voice"
entry = "new-voice"
trial = "voice/new-voice"
commit = "2222222222222222222222222222222222222222"
chosen = "{chosen}"
decision = "{}"
by = "person"
said = {said}
about = "Slower."
[[offer]]
label = "a"
media = "a.wav"
line = "Calm."
[[offer]]
label = "{second}"
line = "Dry."
[[remark]]
candidate = "a"
said = "a sounds hurried"
field = "pace"
note = "Hurried."
"#,
            if chosen.is_empty() {
                "again"
            } else {
                "graduate"
            }
        )
    };
    let check = |template: &str, review: &str| {
        write(&cdsr, "template.toml", template);
        write(&cdsr, "reviews/voice/new-voice/2026-12-29-one.toml", review);
        cds(args![
            "check",
            cdsr.to_str().unwrap(),
            "--pieces",
            pieces.to_str().unwrap(),
        ])
    };
    // Entries in production without a review are a fault of their own here; only ours count.
    let ours = |out: &std::process::Output| {
        let text = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        ["offer", "said", "chosen", "template.toml"]
            .iter()
            .any(|word| text.contains(word))
            .then_some(text)
    };
    let good = review("", "b", "\"b is dry, a sounds hurried\"");
    assert_eq!(ours(&check(template, &good)), None);

    for (template, review, why) in [
        (template, review("", "a", "\"x\""), "offered twice"),
        (template, review("c", "b", "\"x\""), "not among the offered"),
        (template, review("", "b", "3"), "said: must be a string"),
        (
            template,
            review("", "all", "\"x\""),
            "single lowercase letter",
        ),
        (
            template,
            good.replace("trial = \"voice/new-voice\"", "trial = \"\""),
            "offers nothing",
        ),
        (
            &template.replace("[[offer]]\nlabel = \"\"\nmedia = \"\"\nline = \"\"\n", ""),
            good.clone(),
            "must contain one [[offer]] table",
        ),
    ] {
        let said = ours(&check(template, &review)).unwrap_or_default();
        assert!(said.contains(why), "{why}: {said}");
    }
}
