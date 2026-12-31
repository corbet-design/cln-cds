use crate::args;
use crate::fixtures::*;
use cal::convention::agent::Code;
use cds::loading::{Loading, check, write as render};

#[test]
fn the_committed_loading_md_matches_and_a_changed_declaration_does_not() {
    let cdsa = scratch("loading-check");
    write(&cdsa, "loading.toml", declaration());
    assert_eq!(check(&cdsa, None).unwrap_err().code, Code::NotFound);
    render(&cdsa).unwrap();
    commit(&cdsa);
    let run = || {
        cds(args![
            "loading",
            "--cdsa",
            cdsa.to_str().unwrap(),
            "--check"
        ])
    };
    check(&cdsa, None).unwrap();
    assert_eq!(run().status.code(), Some(0));

    write(
        &cdsa,
        "loading.toml",
        declaration().replace("\"cdsl\", ", ""),
    );
    assert_eq!(check(&cdsa, None).unwrap_err().code, Code::Conflict);
    assert_eq!(refusal(&run()).code, Code::Conflict);

    let out = cds(args!["loading", "--cdsa", cdsa.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(run().status.code(), Some(0));
}

#[test]
fn the_example_renders_as_committed() {
    let example = include_str!("../../conventions/examples/loading.toml");
    assert_eq!(
        Loading::parse(example).unwrap().render(),
        include_str!("../../conventions/examples/LOADING.md")
    );
}

#[test]
fn a_faulty_declaration_is_refused() {
    let good = declaration();
    Loading::parse(&good).unwrap();
    for (from, to, expected) in [
        ("contract = 1", "contract = 2", "contract 2"),
        ("always = [\"cdsb\"]", "always = []", "cdsb is missing"),
        ("letter = \"z\"", "letter = \"y\"", "letter y has two rows"),
        (
            "letter = \"z\"",
            "letter = \"y\"",
            "no row for the letters z",
        ),
        ("\"cdsl\", ", "\"cdse\", ", "cdse) are never loaded"),
        ("\"cdsl\", ", "\"cdsg\", ", "cdsg is named twice"),
        ("\"cdsl\", ", "\"brand\", ", "is not a design piece"),
        (
            "[\"image\"]",
            "[\"graphic\"]",
            "kind graphic is taken twice",
        ),
        ("[\"image\"]", "[]", "takes no kind but loads pieces"),
        (
            "source = \"proposal\"",
            "source = \"owner\"",
            "an owner's row gives the words",
        ),
        (
            "source = \"proposal\"",
            "source = \"proposal\"\nwords = \"x\"",
            "a proposal quotes no words",
        ),
    ] {
        let refused = Loading::parse(&good.replacen(from, to, 1)).unwrap_err();
        assert_eq!(refused.code, Code::Invalid);
        assert!(
            refused.reason.contains(expected),
            "{expected:?} is not in {:?}",
            refused.reason
        );
    }
}

#[test]
fn the_longest_kind_wins() {
    let text = declaration().replace("[\"image\"]", "[\"graphic.card\"]");
    let loading = Loading::parse(&text).unwrap();
    assert_eq!(loading.row("graphic.card.folded").unwrap().letter, "i");
    assert_eq!(loading.row("graphic.chart").unwrap().letter, "g");
    assert!(loading.row("graphics").is_none());
}
