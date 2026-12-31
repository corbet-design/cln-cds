use crate::fixtures::{commit, world, write};
use cds::checks::Checklist;
use cds::door::{Bundle, Query, ask, ask_with_entries};
use cds::layers::Above;
use cds::layout::{EntryToml, ExampleToml, Form};
use cds::loading::Loading;
use cds::styles::Style;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn validator(name: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(root().join("schema").join(name)).unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    jsonschema::validator_for(&schema).unwrap()
}

fn valid(validator: &jsonschema::Validator, instance: &Value) {
    if let Err(error) = validator.validate(instance) {
        panic!("{error} at {}: {instance}", error.instance_path());
    }
}

fn from_toml(text: &str) -> Value {
    toml::from_str(text).unwrap()
}

#[test]
fn the_committed_schemas_are_current() {
    cds::schema::sync(&root().join("schema"), true).unwrap();
}

#[test]
fn every_example_validates() {
    let examples = root().join("conventions/examples");
    let read = |name: &str| std::fs::read_to_string(examples.join(name)).unwrap();

    let bundles = validator("bundle.schema.json");
    let bundle: Value = serde_json::from_str(&read("bundle.json")).unwrap();
    valid(&bundles, &bundle);
    serde_json::from_value::<Bundle>(bundle.clone()).unwrap();
    let mut wrong = bundle.clone();
    wrong["contract"] = 2.into();
    assert!(!bundles.is_valid(&wrong));
    // A layer says which version was read: a commit or a digest.
    let mut wrong = bundle.clone();
    let layer = wrong["layers"][0].as_object_mut().unwrap();
    layer.remove("commit");
    assert!(!bundles.is_valid(&wrong));
    wrong["layers"][0]["commit"] = Value::Null;
    assert!(!bundles.is_valid(&wrong));

    let checks = validator("checks.schema.json");
    let list: Value = serde_json::from_str(&read("checks.json")).unwrap();
    valid(&checks, &list);
    serde_json::from_value::<Checklist>(list.clone()).unwrap();
    let mut wrong = list;
    wrong["checks"][0]["id"] = "web.content-width".into();
    assert!(!checks.is_valid(&wrong));

    let loading = read("loading.toml");
    valid(&validator("loading.schema.json"), &from_toml(&loading));
    Loading::parse(&loading).unwrap();

    let styles = validator("style.schema.json");
    for entry in std::fs::read_dir(root().join("styles")).unwrap() {
        let path = entry.unwrap().path();
        // The folder's README stands beside the styles.
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let id = path.file_stem().unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        valid(&styles, &from_toml(&text));
        Style::parse(id, &text).unwrap();
    }
    let every = read("style.toml");
    valid(&styles, &from_toml(&every));
    Style::parse("sample-note", &every).unwrap();

    // The refusals are RFC 9457 problem details.
    let refusals: Value = serde_json::from_str(&read("refusals.json")).unwrap();
    let refusals = refusals.as_array().unwrap();
    assert!(!refusals.is_empty());
    for problem in refusals {
        let refusal: cds::Refusal = serde_json::from_value(problem.clone()).unwrap();
        assert_eq!(&serde_json::to_value(&refusal).unwrap(), problem);
    }
}

#[test]
fn what_the_door_answers_validates() {
    let pieces = world("schema-door");
    let query = Query {
        kind: "graphic.card".to_owned(),
        style: Some("quiet-card".to_owned()),
        preset: None,
    };
    let document = pieces.join("overrides.json");
    std::fs::write(&document, r#"{"card": {"margin": 8}}"#).unwrap();
    let above = Above {
        document: Some(document),
        ..Above::default()
    };
    let bundle = ask(&pieces, query, &above).unwrap();
    valid(
        &validator("bundle.schema.json"),
        &serde_json::to_value(bundle).unwrap(),
    );
}

#[test]
fn form_entry_example_and_bundle_entries_validate() {
    let forms = validator("form.schema.json");
    let form_toml = r#"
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
unit = "words per minute"
min = 60
max = 300
check = "code"
source = ["ssml"]

[[source]]
id = "ssml"
title = "SSML 1.1"
url = "https://www.w3.org/TR/speech-synthesis11/"
about = "prosody"
"#;
    let form_val = from_toml(form_toml);
    valid(&forms, &form_val);
    serde_json::from_value::<Form>(form_val).unwrap();

    let entries = validator("entry.schema.json");
    let entry_toml = r#"
contract = 1
about = "Patient narrator."
state = "draft"
clear = []

[fields]
pace = 140
"#;
    let entry_val = from_toml(entry_toml);
    valid(&entries, &entry_val);
    serde_json::from_value::<EntryToml>(entry_val).unwrap();

    let examples = validator("example.schema.json");
    let example_toml = r#"
contract = 1
shows = ["pace"]
like = true
note = "Listen to the pauses."
"#;
    let example_val = from_toml(example_toml);
    valid(&examples, &example_val);
    serde_json::from_value::<ExampleToml>(example_val).unwrap();

    let styles = validator("style.schema.json");
    let style_toml = r#"
contract = 1
id = "calm"
intent = "Calm."
kinds = ["graphic"]
pieces = []
state = "draft"

[entries]
voice = "ada"
"#;
    valid(&styles, &from_toml(style_toml));
    Style::parse("calm", style_toml).unwrap();

    let pieces = world("schema-door-entries");
    let voice = pieces.join("cdsv");
    write(&voice, "README.md", "# cdsv\n");
    write(&voice, "guide.md", "# Voices\n");
    write(&voice, "form.toml", form_toml);
    write(&voice, "entries/ada/entry.toml", entry_toml);
    write(&voice, "shared/README.md", "shared\n");
    commit(&voice);

    let mut cli_entries = BTreeMap::new();
    cli_entries.insert("voice".to_owned(), "ada".to_owned());
    let bundle = ask_with_entries(
        &pieces,
        Query {
            kind: "graphic.card".to_owned(),
            style: None,
            preset: None,
        },
        &Above::default(),
        &cli_entries,
    )
    .unwrap();
    assert!(bundle.entries.contains_key("voice"));
    valid(
        &validator("bundle.schema.json"),
        &serde_json::to_value(bundle).unwrap(),
    );
}
