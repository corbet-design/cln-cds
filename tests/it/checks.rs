//! `cds checks`: every check of a design with what was wanted, over invented pieces.

use crate::fixtures::{cds, commit, refusal, world, write};
use crate::{args, fixtures};
use cds::checks::{Check, Checklist, ask};
use cds::door::{Query, ask_with_entries};
use cds::layers::Above;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A field of a form: id, type, group and what else its table says.
fn field(table: &str, id: &str, kind: &str, group: &str, more: &str) -> String {
    format!(
        "\n[[{table}]]\nid = \"{id}\"\ngroup = \"{group}\"\nabout = \"{id}.\"\ntype = \"{kind}\"\n\
         check = \"code\"\n{more}"
    )
}

fn category(pieces: &Path, folder: &str, name: &str, shape: &str, fields: &str) -> PathBuf {
    let dir = pieces.join(folder);
    write(&dir, "README.md", format!("# {folder}\n"));
    write(&dir, "guide.md", "# guide\n");
    write(&dir, "shared/README.md", "shared\n");
    let mut form = format!(
        "contract = 1\ncategory = \"{name}\"\nshape = \"{shape}\"\nabout = \"{name}.\"\n\
         \n[[group]]\nid = \"essence\"\nabout = \"Essence.\"\n\
         \n[[group]]\nid = \"rest\"\nabout = \"Rest.\"\n"
    );
    form.push_str(&field("field", "character", "list", "essence", ""));
    form.push_str(&field("field", "signature", "text", "essence", ""));
    form.push_str(&field("field", "never", "list", "essence", ""));
    form.push_str(fields);
    write(&dir, "form.toml", form);
    dir
}

fn entry(dir: &Path, path: &str, rest: &str) {
    write(
        dir,
        &format!("{path}/entry.toml"),
        format!("contract = 1\nabout = \"{path}.\"\n{rest}"),
    );
}

fn example(dir: &Path, entry_path: &str, id: &str, shows: &str) {
    let at = format!("{entry_path}/examples/{id}");
    write(
        dir,
        &format!("{at}/example.toml"),
        format!("contract = 1\nshows = [\"{shows}\"]\nlike = true\nnote = \"Look.\"\n"),
    );
    write(dir, &format!("{at}/sample.txt"), "a sample\n");
}

fn check(field: &str, who: &str, more: &str) -> String {
    let measure = if who == "code" && !more.contains("measure") {
        format!("measure = \"m.{field}\"\n")
    } else {
        String::new()
    };
    let ask = if who != "code" && !more.contains("ask") {
        "ask = \"Is it so?\"\n"
    } else {
        ""
    };
    format!(
        "\n[[check]]\nfield = \"{field}\"\nwho = \"{who}\"\nhow = \"Do {field}.\"\n\
         kept = \"Kept {field}.\"\n{measure}{ask}{more}"
    )
}

fn check_file(pieces: &Path, category: &str, checks: &[String]) {
    write(
        &pieces.join("cdsq"),
        &format!("checks/{category}.toml"),
        format!(
            "contract = 1\ncategory = \"{category}\"\n{}",
            checks.concat()
        ),
    );
}

/// The world of the door's tests with a web page that names a look, an outline of parts, a page
/// nobody describes, and `cdsq`. `web` lies in a piece the asked kind loads, `look` in one it
/// does not.
fn checked_world(name: &str) -> PathBuf {
    let pieces = world(name);

    let web = category(
        &pieces,
        "cdsl",
        "web",
        "fields",
        &[
            field("field", "size", "number", "rest", "unit = \"px\"\n"),
            field("field", "mood", "text", "rest", ""),
            field("field", "weight", "number", "rest", ""),
            field("field", "bare", "text", "rest", ""),
            field("field", "ground", "colour", "rest", ""),
            field("field", "look", "ref", "rest", "category = \"look\"\n"),
        ]
        .concat(),
    );
    write(&web, "usual.toml", "contract = 1\n\n[web]\nweight = 3\n");
    entry(
        &web,
        "entries/ada",
        "\n[fields]\nsize = 10\nmood = \"calm\"\ncharacter = [\"quiet\"]\nbare = \"x\"\n\
         look = \"house\"\n",
    );
    entry(
        &web,
        "entries/ada/at-work",
        "clear = [\"mood\"]\n\n[fields]\nsize = 12\n",
    );
    entry(&web, "shared/loud", "\n[fields]\ncharacter = [\"loud\"]\n");
    entry(&web, "entries/shown", "\n[fields]\nmood = \"calm\"\n");
    example(&web, "entries/shown", "sketch", "mood");
    entry(
        &web,
        "entries/pictured",
        "\n[fields]\nlook = \"pictured\"\n",
    );
    commit(&web);

    let look = category(
        &pieces,
        "cdsm",
        "look",
        "fields",
        &[
            field("field", "ground", "colour", "rest", ""),
            field("field", "font", "text", "rest", ""),
        ]
        .concat(),
    );
    entry(
        &look,
        "entries/house",
        "\n[fields]\nground = \"#ffffff\"\nfont = \"Inter\"\n",
    );
    entry(&look, "entries/night", "\n[fields]\nground = \"#000000\"\n");
    entry(
        &look,
        "entries/pictured",
        "\n[fields]\nground = \"#eeeeee\"\n",
    );
    example(&look, "entries/pictured", "wall", "ground");
    entry(&look, "entries/moonlit", "");
    example(&look, "entries/moonlit", "moon", "font");
    commit(&look);

    let outline = category(
        &pieces,
        "cdso",
        "outline",
        "parts",
        &field(
            "part_field",
            "length",
            "number",
            "rest",
            "unit = \"seconds\"\n",
        ),
    );
    entry(
        &outline,
        "entries/short",
        "\n[[part]]\nid = \"opening\"\nabout = \"In.\"\n[part.fields]\nlength = 5\n\
         \n[[part]]\nid = \"end\"\nabout = \"Out.\"\n[part.fields]\nlength = 8\n",
    );
    commit(&outline);

    for name in [
        "README.md",
        "guide.md",
        "tracing.md",
        "checks/README.md",
        "findings/README.md",
    ] {
        write(&pieces.join("cdsq"), name, "# cdsq\n");
    }
    check_file(
        &pieces,
        "web",
        &[
            check(
                "size",
                "code",
                "tool = \"ruler\"\nreason = \"dimensions\"\n",
            ),
            check(
                "mood",
                "model",
                "ask = \"Is it so?\"\ntool = \"\"\nreason = \"\"\n",
            ),
            check("character", "person", ""),
            check("weight", "code", ""),
            check("ground", "code", ""),
            check("look", "model", ""),
            check("whole", "code", "measure = \"web.vitals\"\n"),
            check("whole", "person", ""),
        ],
    );
    check_file(
        &pieces,
        "look",
        &[check("ground", "code", ""), check("whole", "person", "")],
    );
    check_file(&pieces, "outline", &[check("length", "code", "")]);
    check_file(&pieces, "page", &[check("whole", "person", "")]);
    commit(&pieces.join("cdsq"));
    pieces
}

fn query() -> Query {
    Query {
        kind: "graphic.card".to_owned(),
        style: None,
        preset: None,
    }
}

fn entries(named: &[(&str, &str)]) -> BTreeMap<String, String> {
    named
        .iter()
        .map(|(c, e)| ((*c).to_owned(), (*e).to_owned()))
        .collect()
}

fn list(pieces: &Path, named: &[(&str, &str)]) -> Checklist {
    ask(pieces, query(), &Above::default(), &entries(named)).unwrap()
}

fn ids(list: &Checklist) -> Vec<&str> {
    list.checks.iter().map(|c| c.id.as_str()).collect()
}

fn one<'a>(list: &'a Checklist, id: &str) -> &'a Check {
    let mut found = list.checks.iter().filter(|c| c.id == id);
    let check = found.next().unwrap_or_else(|| panic!("no {id}"));
    assert!(found.next().is_none(), "{id} twice");
    check
}

fn unchecked(list: &Checklist) -> Vec<String> {
    list.unchecked
        .iter()
        .map(|u| format!("{}.{}", u.category, u.field))
        .collect()
}

#[test]
fn only_what_the_description_sets_is_checked_with_what_it_wants() {
    let pieces = checked_world("checks-set");
    let got = list(&pieces, &[("web", "ada/at-work + loud")]);
    // Categories by name, within one as the check file. `mood` is cleared by the sublevel and
    // `weight` is only usual; `ground` is set through the look the page refers to.
    assert_eq!(
        ids(&got),
        [
            "cdsq.look.ground",
            "cdsq.look.whole",
            "cdsq.web.size",
            "cdsq.web.character",
            "cdsq.web.ground",
            "cdsq.web.look",
            "cdsq.web.whole.web.vitals",
            "cdsq.web.whole",
        ]
    );
    assert!(
        !unchecked(&got)
            .iter()
            .any(|f| f.ends_with("weight") || f.ends_with("mood"))
    );

    assert_eq!(
        serde_json::to_value(one(&got, "cdsq.web.size")).unwrap(),
        json!({
            "id": "cdsq.web.size", "category": "web", "entry": "ada/at-work + loud",
            "field": "size", "value": 12, "unit": "px", "who": "code", "how": "Do size.",
            "measure": "m.size", "tool": "ruler", "kept": "Kept size.", "reason": "dimensions",
        })
    );
    // From the shared part.
    assert_eq!(one(&got, "cdsq.web.character").value, Some(json!(["loud"])));
    assert_eq!(one(&got, "cdsq.web.ground").value, Some(json!("#ffffff")));
    // The referred look: its own path, its own values.
    let ground = one(&got, "cdsq.look.ground");
    assert_eq!(ground.entry.as_deref(), Some("house"));
    assert_eq!(ground.value, Some(json!("#ffffff")));
    // A check of the whole work wants nothing from a field.
    let whole = serde_json::to_value(one(&got, "cdsq.web.whole.web.vitals")).unwrap();
    assert!(whole.get("value").is_none() && whole.get("unit").is_none());

    // What is empty in the file is left out.
    let got = list(&pieces, &[("web", "ada")]);
    let mood = serde_json::to_value(one(&got, "cdsq.web.mood")).unwrap();
    assert_eq!(mood["ask"], "Is it so?");
    for absent in ["tool", "reason", "measure", "unit", "examples", "parts"] {
        assert!(mood.get(absent).is_none(), "{absent}");
    }
}

#[test]
fn the_whole_work_is_checked_only_where_the_category_is_described() {
    let pieces = checked_world("checks-whole");
    let got = list(&pieces, &[("look", "night")]);
    assert_eq!(ids(&got), ["cdsq.look.ground", "cdsq.look.whole"]);
    // `page` has a check of the whole work and no entry; a usual value describes nothing.
    let none = list(&pieces, &[]);
    assert!(none.checks.is_empty() && none.unchecked.is_empty());
}

#[test]
fn a_set_field_without_a_check_is_named() {
    let pieces = checked_world("checks-unchecked");
    let got = list(&pieces, &[("web", "ada")]);
    assert_eq!(unchecked(&got), ["look.font", "web.bare"]);
    // A category without any check file: every set field.
    std::fs::remove_file(pieces.join("cdsq/checks/outline.toml")).unwrap();
    commit(&pieces.join("cdsq"));
    let got = list(&pieces, &[("outline", "short")]);
    assert!(got.checks.is_empty());
    assert_eq!(unchecked(&got), ["outline.length"]);
}

#[test]
fn an_entry_of_the_order_takes_the_place_of_one_referred_to() {
    let pieces = checked_world("checks-shadow");
    let got = list(&pieces, &[("web", "ada"), ("look", "night")]);
    let ground = one(&got, "cdsq.look.ground");
    assert_eq!(ground.entry.as_deref(), Some("night"));
    assert_eq!(ground.value, Some(json!("#000000")));
    // The page still names `house`; asked for is the look that counts.
    assert_eq!(one(&got, "cdsq.web.look").value, Some(json!("night")));
    let alone = list(&pieces, &[("web", "ada")]);
    assert_eq!(one(&alone, "cdsq.web.look").value, Some(json!("house")));
    assert!(!unchecked(&got).contains(&"look.font".to_owned()));
}

#[test]
fn an_example_that_wins_is_wanted_instead_of_the_value() {
    let pieces = checked_world("checks-examples");
    let got = list(&pieces, &[("web", "shown")]);
    let mood = one(&got, "cdsq.web.mood");
    assert_eq!(mood.value, None);
    assert_eq!(mood.examples.len(), 1);
    assert_eq!(mood.examples[0].id, "sketch");
    assert_eq!(
        mood.examples[0].files[0].path,
        "entries/shown/examples/sketch/sample.txt"
    );

    // A field that only an example shows is set, and checked.
    let got = list(&pieces, &[("look", "moonlit")]);
    assert_eq!(unchecked(&got), ["look.font"]);

    // Through a reference the example lies with the referred entry.
    let got = list(&pieces, &[("web", "pictured")]);
    for id in ["cdsq.web.ground", "cdsq.look.ground"] {
        let ground = one(&got, id);
        assert_eq!(ground.value, None, "{id}");
        assert_eq!(ground.examples[0].id, "wall", "{id}");
    }
}

#[test]
fn a_field_of_parts_wants_something_of_each_part() {
    let pieces = checked_world("checks-parts");
    let got = list(&pieces, &[("outline", "short")]);
    let length = one(&got, "cdsq.outline.length");
    assert_eq!(length.value, None);
    assert_eq!(length.unit.as_deref(), Some("seconds"));
    assert_eq!(
        serde_json::to_value(&length.parts).unwrap(),
        json!([{"part": "opening", "value": 5}, {"part": "end", "value": 8}])
    );
}

#[test]
fn the_design_is_the_doors_and_the_answer_says_where_it_was_read() {
    let pieces = checked_world("checks-door");
    let named = entries(&[("web", "ada")]);
    // A campaign that decides a field of the page: checked as decided there.
    let campaign = fixtures::scratch("checks-door-campaign");
    fixtures::empty_piece(&campaign);
    write(
        &campaign,
        "entries/web/entry.toml",
        "contract = 1\nabout = \"Now.\"\n\n[fields]\nsize = 99\n",
    );
    commit(&campaign);
    let above = Above {
        campaign: Some(campaign),
        ..Above::default()
    };
    let got = ask(&pieces, query(), &above, &named).unwrap();
    assert_eq!(one(&got, "cdsq.web.size").value, Some(json!(99)));

    let bundle = ask_with_entries(&pieces, query(), &above, &named).unwrap();
    assert_eq!(got.kind, "graphic.card");
    assert_eq!(got.provenance.loading, bundle.loading);
    assert_eq!(
        got.provenance.entries["web"].digest,
        bundle.entries["web"].digest
    );
    assert_eq!(
        got.provenance.entries["web"].commit,
        bundle.entries["web"].commit
    );
    assert_eq!(got.provenance.entries["look"].piece, "cdsm");
    assert_eq!(got.provenance.layers.len(), bundle.layers.len());
    assert!(got.provenance.layers.iter().all(|l| l.context.is_empty()));
    assert_eq!(got.provenance.cdsq.piece, "cdsq");
    assert_eq!(
        got.provenance.cdsq.commit,
        fixtures::git(&pieces.join("cdsq"), &["rev-parse", "HEAD"])
    );
}

#[test]
fn only_what_is_committed_is_read() {
    let pieces = checked_world("checks-committed");
    let before = list(&pieces, &[("web", "ada")]);
    check_file(&pieces, "web", &[check("size", "code", "")]);
    entry(
        &pieces.join("cdsl"),
        "entries/ada",
        "\n[fields]\nsize = 1\n",
    );
    assert_eq!(list(&pieces, &[("web", "ada")]), before);
}

fn run(pieces: &Path, more: &[&str]) -> std::process::Output {
    let mut words: Vec<&std::ffi::OsStr> = args![
        "checks",
        "--kind",
        "graphic.card",
        "--entry",
        "web=ada",
        "--pieces",
        pieces
    ]
    .to_vec();
    words.extend(more.iter().map(std::ffi::OsStr::new));
    cds(&words)
}

#[test]
fn the_program_prints_a_table_or_the_answer_of_the_schema() {
    let pieces = checked_world("checks-program");
    let out = run(&pieces, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let table = String::from_utf8(out.stdout).unwrap();
    let row = |id: &str| {
        let line = table
            .lines()
            .find(|l| l.split_whitespace().next() == Some(id));
        line.unwrap().split_whitespace().skip(1).collect::<Vec<_>>()
    };
    assert_eq!(row("cdsq.web.size"), ["10", "px", "code", "ruler"]);
    assert_eq!(row("cdsq.web.mood"), ["calm", "model", "nobody", "yet"]);
    assert!(table.ends_with("set, but without a check: look.font, web.bare\n"));

    // The options of the door are taken.
    let out = run(&pieces, &["--json", "--preset", "x"]);
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    let schema = include_str!("../../schema/checks.schema.json");
    let validator = jsonschema::validator_for(&serde_json::from_str(schema).unwrap()).unwrap();
    if let Err(error) = validator.validate(&answer) {
        panic!("{error} at {}", error.instance_path());
    }
    assert_eq!(answer["contract"], 1);
    serde_json::from_value::<Checklist>(answer).unwrap();

    assert!(
        refusal(&run(&pieces, &["--trials"]))
            .reason
            .contains("usage")
    );
}

#[test]
fn without_cdsq_it_is_refused_and_says_how_to_get_it() {
    let pieces = checked_world("checks-none");
    std::fs::remove_dir_all(pieces.join("cdsq")).unwrap();
    let why = refusal(&run(&pieces, &[])).reason;
    assert!(why.contains("no cdsq") && why.contains("cds pull"), "{why}");
}

#[test]
fn a_faulty_check_file_is_refused_in_the_words_of_check() {
    let pieces = checked_world("checks-faulty");
    let quality = pieces.join("cdsq");
    // A fault in a category that the design does not touch concerns nobody here.
    check_file(
        &pieces,
        "page",
        &["\n[[check]]\nfield = \"x\"\n".to_owned()],
    );
    commit(&quality);
    assert!(run(&pieces, &[]).status.success());

    check_file(&pieces, "page", &[check("whole", "person", "")]);
    check_file(
        &pieces,
        "web",
        &["\n[[check]]\nfield = \"size\"\nwho = \"nobody\"\nkept = \"k\"\n".to_owned()],
    );
    commit(&quality);
    let why = refusal(&run(&pieces, &[])).reason;
    assert!(why.contains("checks/web.toml: check size: who:"), "{why}");
    assert!(
        why.contains("checks/web.toml: check size: how: missing"),
        "{why}"
    );
    let checked = refusal(&cds(args!["check", &quality])).reason;
    assert_eq!(why, checked);
}
