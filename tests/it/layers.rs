//! Own design at the bottom; the client, a campaign and the document on top.

use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::door::{Bundle, Query, ask};
use cds::layers::{Above, Kind, Origin};
use serde_json::json;
use std::path::{Path, PathBuf};

fn card(pieces: &Path, above: &Above) -> cds::Result<Bundle> {
    let query = Query {
        kind: "graphic.card".to_owned(),
        style: Some("quiet-card".to_owned()),
        preset: None,
    };
    ask(pieces, query, above)
}

fn origin(layer: Kind, source: &str) -> Origin {
    Origin {
        layer,
        source: source.to_owned(),
    }
}

/// A client's design repository that changes the accent and adds a face.
fn client(pieces: &Path) -> PathBuf {
    let dir = pieces.join("client-design");
    empty_piece(&dir);
    write(
        &dir,
        "rules/look.toml",
        "[palette]\naccent = \"#0B5FA5\"\n\n[type]\nface = \"Client Sans\"\n",
    );
    write(&dir, "context/us.md", "Who the client is.\n");
    write(&dir, "exemplars/theirs/card.svg", "<svg/>\n");
    write(&dir, "exemplars/theirs/note.md", "Their own card.\n");
    style_part(&dir, "warm-card");
    commit(&dir);
    dir
}

#[test]
fn our_layer_alone() {
    let pieces = world("layers-own");
    let bundle = card(&pieces, &Above::default()).unwrap();
    let layers: Vec<(Kind, &str)> = bundle
        .layers
        .iter()
        .map(|l| (l.kind, l.source.as_str()))
        .collect();
    assert_eq!(
        layers,
        [
            (Kind::Own, "cdsb"),
            (Kind::Own, "cdsg"),
            (Kind::Own, "cdsl"),
            (Kind::Own, "cdst")
        ]
    );
    assert!(bundle.layers.iter().all(|l| l.name.is_none()));
    let whole = serde_json::to_value(&bundle.layers).unwrap();
    assert!(
        whole
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l.get("name").is_none())
    );
    for (layer, piece) in bundle.layers.iter().zip(&bundle.pieces) {
        assert_eq!(layer.commit.as_ref(), Some(&piece.commit));
        assert!(layer.digest.is_none());
    }
    assert_eq!(
        bundle.provenance["palette.accent"],
        origin(Kind::Own, "cdsb")
    );
    assert_eq!(bundle.provenance["card.margin"], origin(Kind::Own, "cdsg"));
    assert_eq!(bundle.provenance["card.mood"], origin(Kind::Own, "cdsg"));
    assert_eq!(bundle.provenance.len(), 4);
}

#[test]
fn a_clients_colour_overrides_ours() {
    let pieces = world("layers-client");
    let above = Above {
        client: Some(client(&pieces)),
        ..Above::default()
    };
    let bundle = card(&pieces, &above).unwrap();
    assert_eq!(bundle.rules["palette"]["accent"], "#0B5FA5");
    // What the client omits is inherited.
    assert_eq!(bundle.rules["palette"]["inks"], 2);
    assert_eq!(bundle.rules["card"]["margin"], 48);
    assert_eq!(
        bundle.provenance["palette.accent"],
        origin(Kind::Client, "client-design")
    );
    assert_eq!(bundle.provenance["palette.inks"], origin(Kind::Own, "cdsg"));
    let top = bundle.layers.last().unwrap();
    assert_eq!(top.kind, Kind::Client);
    assert_eq!(
        top.commit.as_deref(),
        Some(git(&pieces.join("client-design"), &["rev-parse", "HEAD"]).as_str())
    );
    assert_eq!(top.path.as_deref(), Some(""));
    assert_eq!(top.context[0].text, "Who the client is.\n");
    assert_eq!(top.exemplars[0].id, "theirs");
    // The client's warm-card part stays out of a quiet-card answer.
    let whole = serde_json::to_string(&bundle).unwrap().to_lowercase();
    assert!(!whole.contains("warm-card"), "{whole}");
    // Nothing is written back.
    for dir in ["cdsb", "cdsg", "client-design"] {
        assert_eq!(git(&pieces.join(dir), &["status", "--porcelain"]), "");
    }
}

/// A client's repository with other things and its design in `design/`.
fn site(pieces: &Path) -> (PathBuf, String) {
    let repository = pieces.join("client-site");
    write(&repository, "README.md", "# their website\n");
    write(&repository, "rules/not-design.yaml", "a: 1\n");
    let design = repository.join("design");
    empty_piece(&design);
    // The file's name is not part of a key.
    write(
        &design,
        "rules/anything.toml",
        "[palette]\naccent = \"#0B5FA5\"\n",
    );
    write(&design, "context/us.md", "Who the client is.\n");
    write(&design, "exemplars/theirs/card.svg", "<svg/>\n");
    write(&design, "exemplars/theirs/note.md", "Their own card.\n");
    style_part(&design, "quiet-card");
    let head = commit(&repository);
    (design, head)
}

fn with_client(dir: &Path) -> Above {
    Above {
        client: Some(dir.to_owned()),
        ..Above::default()
    }
}

#[test]
fn a_clients_design_in_a_folder_of_their_repository() {
    let pieces = world("layers-folder");
    let (design, head) = site(&pieces);
    // Not committed, so not read.
    write(&design, "rules/draft.toml", "[palette]\ninks = 9\n");

    let bundle = card(&pieces, &with_client(&design)).unwrap();
    let top = bundle.layers.last().unwrap();
    assert_eq!(
        (
            top.source.as_str(),
            top.path.as_deref(),
            top.commit.as_deref()
        ),
        ("client-site", Some("design"), Some(head.as_str()))
    );
    assert_eq!(bundle.rules["palette"]["accent"], "#0B5FA5");
    assert_eq!(bundle.rules["palette"]["inks"], 2);
    let paths: Vec<&str> = top.context.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(
        paths,
        ["context/us.md", "styles/quiet-card/context/quiet-card.md"]
    );
    let ids: Vec<&str> = top.exemplars.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["theirs", "quiet-card-card"]);
}

#[test]
fn a_client_checks_their_design_with_one_command() {
    let pieces = world("layers-check");
    let (design, _) = site(&pieces);
    let styles = test_styles("layers-check-styles");
    let check = || {
        cds(args![
            "check",
            design.to_str().unwrap(),
            "--styles",
            styles.to_str().unwrap(),
        ])
    };
    let out = check();
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    // A style that is not of the catalogue.
    style_part(&design, "their-own");
    let refused = refusal(&check());
    assert!(
        refused
            .reason
            .contains("styles/their-own: not in the style catalogue"),
        "{}",
        refused.reason
    );
}

#[test]
fn of_a_clients_styles_only_the_asked_part_is_read() {
    let pieces = world("layers-one-style");
    let (design, _) = site(&pieces);
    // A warm-card part that does not follow the shape.
    write(&design, "styles/warm-card/rules/broken.toml", "a =\n");
    commit(&pieces.join("client-site"));

    let bundle = card(&pieces, &with_client(&design)).unwrap();
    let whole = serde_json::to_string(&bundle).unwrap().to_lowercase();
    assert!(!whole.contains("warm-card"), "{whole}");

    let query = Query {
        kind: "graphic.card".to_owned(),
        style: Some("warm-card".to_owned()),
        preset: None,
    };
    let refused = ask(&pieces, query, &with_client(&design)).unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert!(
        refused.reason.contains("styles/warm-card/"),
        "{}",
        refused.reason
    );
}

#[test]
fn a_client_layer_is_named_by_its_repository_on_the_forge() {
    let pieces = world("layers-source");
    let (design, _) = site(&pieces);
    let repository = pieces.join("client-site");
    git(
        &repository,
        &["remote", "add", "origin", "https://example.org/x/y.git"],
    );
    for (origin, source) in [
        ("https://git.example.org/acme/site.git", "acme/site"),
        (
            "https://someone:hidden@forge.example.org/acme/site",
            "acme/site",
        ),
        ("git@git.example.org:acme/site.git", "acme/site"),
        ("ssh://git@git.example.org:22/acme/site.git", "acme/site"),
        // Elsewhere, or not a repository of an organisation: the folder.
        ("https://example.org/acme/site.git", "client-site"),
        ("https://git.example.org.invalid/acme/site", "client-site"),
        ("https://git.example.org/acme", "client-site"),
        ("/srv/mirrors/acme/site.git", "client-site"),
    ] {
        git(&repository, &["remote", "set-url", "origin", origin]);
        let out = cds_with_env(
            args![
                "door",
                "--kind",
                "graphic.card",
                "--style",
                "quiet-card",
                "--pieces",
                pieces.to_str().unwrap(),
                "--client",
                design.to_str().unwrap(),
            ],
            &[("CDS_FORGE_HOSTS", "git.example.org,forge.example.org")],
        );
        assert_eq!(out.status.code(), Some(0), "{origin}: {out:?}");
        let bundle: Bundle = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(bundle.layers.last().unwrap().source, source, "{origin}");
        assert!(!serde_json::to_string(&bundle).unwrap().contains("hidden"));
    }
    // Without CDS_FORGE_HOSTS configured, forge remotes fall back to the folder name.
    git(
        &repository,
        &[
            "remote",
            "set-url",
            "origin",
            "https://git.example.org/acme/site.git",
        ],
    );
    let bundle = card(&pieces, &with_client(&design)).unwrap();
    assert_eq!(bundle.layers.last().unwrap().source, "client-site");
}

#[test]
fn client_and_campaign_layers_carry_the_name_they_were_asked_by() {
    let pieces = world("layers-names");
    let (design, _) = site(&pieces);
    let acme = pieces.join("acme");
    std::os::unix::fs::symlink(&design, &acme).unwrap();
    write(&pieces, "spring.toml", "[card]\nmargin = 8\n");
    write(&pieces, "overrides.toml", "[card]\nmargin = 9\n");

    let above = Above {
        client: Some(acme),
        campaign: Some(pieces.join("spring.toml")),
        document: Some(pieces.join("overrides.toml")),
    };
    let bundle = card(&pieces, &above).unwrap();
    let named: Vec<(Kind, Option<&str>)> = bundle
        .layers
        .iter()
        .map(|l| (l.kind, l.name.as_deref()))
        .filter(|(kind, _)| *kind != Kind::Own)
        .collect();
    assert_eq!(
        named,
        [
            (Kind::Client, Some("acme")),
            (Kind::Campaign, Some("spring.toml")),
            (Kind::Document, None)
        ]
    );
    let value = serde_json::to_value(&bundle).unwrap();
    assert_eq!(value["layers"][4]["name"], "acme");
}

#[test]
fn a_document_clears_a_key() {
    let pieces = world("layers-clear");
    let toml = pieces.join("overrides.toml");
    write(&pieces, "overrides.toml", "[card]\nmargin = \"\"\n");
    let above = Above {
        client: Some(client(&pieces)),
        document: Some(toml),
        ..Above::default()
    };
    let bundle = card(&pieces, &above).unwrap();
    assert!(bundle.rules["card"].get("margin").is_none());
    assert!(!bundle.provenance.contains_key("card.margin"));
    assert_eq!(bundle.rules["card"]["mood"], "QUIET-CARD");

    // An empty array clears too, and a table goes with everything below it.
    write(
        &pieces,
        "overrides.json",
        r#"{"card": [], "type": {"face": []}}"#,
    );
    let above = Above {
        client: above.client,
        document: Some(pieces.join("overrides.json")),
        ..Above::default()
    };
    let bundle = card(&pieces, &above).unwrap();
    assert!(!bundle.rules.contains_key("card"));
    assert!(!bundle.rules.contains_key("type"));
    assert!(!bundle.provenance.keys().any(|k| k.starts_with("card")));
}

#[test]
fn the_whole_stack_and_what_removing_the_top_gives_back() {
    let pieces = world("layers-stack");
    let campaign = pieces.join("runs-the-campaign/campaigns/spring");
    empty_piece(&campaign);
    write(
        &campaign,
        "rules/launch.toml",
        "[palette]\naccent = \"#C2410C\"\n\n[motif]\nname = \"spring\"\n\"a.b\" = 1\n",
    );
    commit(&pieces.join("runs-the-campaign"));
    write(
        &pieces,
        "letter.toml",
        "[type]\nface = \"Document Serif\"\n\n[palette]\naccent = \"#111111\"\n",
    );
    let with_document = Above {
        client: Some(client(&pieces)),
        campaign: Some(campaign.clone()),
        document: Some(pieces.join("letter.toml")),
    };
    let bundle = card(&pieces, &with_document).unwrap();
    let kinds: Vec<Kind> = bundle.layers.iter().map(|l| l.kind).collect();
    assert_eq!(
        kinds[4..],
        [Kind::Client, Kind::Campaign, Kind::Document],
        "bottom first"
    );
    assert_eq!(bundle.rules["palette"]["accent"], "#111111");
    assert_eq!(bundle.rules["type"]["face"], "Document Serif");
    assert_eq!(bundle.rules["motif"]["name"], "spring");
    for (key, expected) in [
        ("palette.accent", origin(Kind::Document, "letter.toml")),
        ("type.face", origin(Kind::Document, "letter.toml")),
        ("motif.name", origin(Kind::Campaign, "runs-the-campaign")),
        ("motif.\"a.b\"", origin(Kind::Campaign, "runs-the-campaign")),
        ("palette.inks", origin(Kind::Own, "cdsg")),
        ("card.margin", origin(Kind::Own, "cdsg")),
    ] {
        assert_eq!(bundle.provenance[key], expected, "{key}");
    }
    let document = bundle.layers.last().unwrap();
    assert!(document.commit.is_none());
    assert!(document.digest.as_ref().unwrap().starts_with("sha256:"));
    assert_eq!(
        bundle.layers[5].commit.as_deref(),
        Some(git(&pieces.join("runs-the-campaign"), &["rev-parse", "HEAD"]).as_str())
    );

    assert_eq!(bundle.layers[5].path.as_deref(), Some("campaigns/spring"));

    // Without the document the campaign shows; without that, the client.
    let without_document = Above {
        document: None,
        ..with_document.clone()
    };
    let bundle = card(&pieces, &without_document).unwrap();
    assert_eq!(bundle.rules["palette"]["accent"], "#C2410C");
    assert_eq!(bundle.rules["type"]["face"], "Client Sans");
    assert_eq!(
        bundle.provenance["type.face"],
        origin(Kind::Client, "client-design")
    );
    let client_only = Above {
        campaign: None,
        ..without_document
    };
    let bundle = card(&pieces, &client_only).unwrap();
    assert_eq!(bundle.rules["palette"]["accent"], "#0B5FA5");

    // The program takes the same layers, a campaign file among them.
    write(
        &pieces,
        "autumn.json",
        r##"{"palette": {"accent": "#7C2D12"}}"##,
    );
    let out = cds(args![
        "door",
        "--kind",
        "graphic.card",
        "--pieces",
        pieces.to_str().unwrap(),
        "--client",
        pieces.join("client-design").to_str().unwrap(),
        "--campaign",
        pieces.join("autumn.json").to_str().unwrap(),
        "--document",
        pieces.join("letter.toml").to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let printed: Bundle = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(printed.rules["palette"]["accent"], "#111111");
    assert!(printed.layers[5].digest.is_some());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains(pieces.to_str().unwrap()), "no local paths");
}

/// A table of an upper layer replaces a value below it, and the reverse.
#[test]
fn a_table_replaces_a_value_and_a_value_a_table_across_layers() {
    let pieces = world("layers-replace");
    write(
        &pieces.join("cdsl"),
        "rules/type.toml",
        "type = \"serif\"\n",
    );
    commit(&pieces.join("cdsl"));
    write(
        &pieces,
        "replace.toml",
        "card = \"wide\"\n\n[type]\nface = \"Document Serif\"\n",
    );
    let above = Above {
        document: Some(pieces.join("replace.toml")),
        ..Above::default()
    };
    let bundle = card(&pieces, &above).unwrap();
    let document = origin(Kind::Document, "replace.toml");

    assert_eq!(bundle.rules["type"], json!({"face": "Document Serif"}));
    assert_eq!(bundle.provenance["type.face"], document);
    assert!(!bundle.provenance.contains_key("type"));

    assert_eq!(bundle.rules["card"], "wide");
    assert_eq!(bundle.provenance["card"], document);
    assert!(!bundle.provenance.keys().any(|k| k.starts_with("card.")));
}

/// The rule for a style part holds for the client's and a campaign's folder.
#[test]
fn a_style_part_of_a_folder_layer_setting_a_key_again_is_a_conflict() {
    let pieces = world("layers-again");
    let (design, _) = site(&pieces);
    write(
        &design,
        "styles/quiet-card/rules/again.toml",
        "[palette]\naccent = \"#888888\"\n",
    );
    commit(&pieces.join("client-site"));
    for above in [
        with_client(&design),
        Above {
            campaign: Some(design.clone()),
            ..Above::default()
        },
    ] {
        let refused = card(&pieces, &above).unwrap_err();
        assert_eq!(refused.code, Code::Conflict, "{}", refused.reason);
        assert!(refused.reason.contains("`palette.accent`"));
    }
    let styles = test_styles("layers-again-styles");
    let out = cds(args![
        "check",
        design.to_str().unwrap(),
        "--styles",
        styles.to_str().unwrap(),
    ]);
    assert_eq!(refusal(&out).code, Code::Conflict);
}

#[test]
fn a_rewritten_address_keeps_the_repository_name() {
    let pieces = world("layers-insteadof");
    let (design, _) = site(&pieces);
    let repository = pieces.join("client-site");
    git(
        &repository,
        &[
            "remote",
            "add",
            "origin",
            "https://git.example.org/acme/site.git",
        ],
    );
    git(
        &repository,
        &[
            "config",
            "url./srv/mirrors/.insteadOf",
            "https://git.example.org/",
        ],
    );
    assert_eq!(
        git(&repository, &["remote", "get-url", "origin"]),
        "/srv/mirrors/acme/site.git",
        "git rewrites the address"
    );
    let out = cds_with_env(
        args![
            "door",
            "--kind",
            "graphic.card",
            "--style",
            "quiet-card",
            "--pieces",
            pieces.to_str().unwrap(),
            "--client",
            design.to_str().unwrap(),
        ],
        &[("CDS_FORGE_HOSTS", "git.example.org,forge.example.org")],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let bundle: Bundle = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(bundle.layers.last().unwrap().source, "acme/site");
}

#[test]
fn a_faulty_layer_is_refused() {
    let pieces = world("layers-faults");
    let refused = |above: Above| card(&pieces, &above).unwrap_err();
    let client = |dir: PathBuf| Above {
        client: Some(dir),
        ..Above::default()
    };
    let document = |file: &str, text: &str| {
        write(&pieces, file, text);
        Above {
            document: Some(pieces.join(file)),
            ..Above::default()
        }
    };
    assert_eq!(refused(client(pieces.join("nobody"))).code, Code::NotFound);
    empty_piece(&pieces.join("loose"));
    assert_eq!(refused(client(pieces.join("loose"))).code, Code::Invalid);
    let campaign = Above {
        campaign: Some(pieces.join("loose")),
        ..Above::default()
    };
    assert_eq!(refused(campaign).code, Code::Invalid, "not committed");
    // The wrong kind of path.
    empty_piece(&pieces.join("a-folder"));
    let folder_as_file = Above {
        document: Some(pieces.join("a-folder")),
        ..Above::default()
    };
    assert_eq!(refused(folder_as_file).code, Code::Invalid);
    write(&pieces, "a-file.toml", "a = 1\n");
    assert_eq!(
        refused(client(pieces.join("a-file.toml"))).code,
        Code::Invalid
    );

    for (file, text, expected) in [
        ("a.yaml", "a: 1", "a .toml or a .json file"),
        ("a.toml", "a =", "not valid TOML"),
        ("a.json", "[1]", "not a JSON object"),
        ("b.json", r#"{"a": null}"#, "null; an empty string"),
        (
            "c.json",
            r##"{"palette": {"accent": "#111111"}, "palette": {"inks": 3}}"##,
            "the key \"palette\" twice",
        ),
        (
            "d.json",
            r#"{"a": [{"b": 1, "b": 2}]}"#,
            "the key \"b\" twice",
        ),
    ] {
        let refusal = refused(document(file, text));
        assert_eq!(refusal.code, Code::Invalid);
        assert!(refusal.reason.contains(expected), "{}", refusal.reason);
    }
}
