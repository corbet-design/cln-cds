# cds: design, content design system

**The root of the design family.** Holds the layout and rules of the family, the style catalogue, the CLI for checking and looking up designs, the door for generators, and the JSON Schemas.

**Border:** `cds` holds no category forms, entries, checks, or reviews of its own (those live in `cdsb`..`cdsz`), and makes no content (generators live in media, `cgs`).

**Start here:** [what cds is](docs/CONCEPT.md), [how a category repository is laid out](docs/LAYOUT.md), [how descriptions improve](docs/LOOP.md), and [the data conventions](docs/CONVENTIONS.md).

## Where things lie

| Path | Holds |
|---|---|
| `docs/` | concept, layout, improvement loop, conventions |
| `styles/` | the style catalogue (`styles/<style>.toml`) |
| `schema/` | JSON Schemas (2020-12) generated from the Rust types |
| `conventions/examples/` | reference examples of the bundle, checks, loading, refusals and style shapes |
| `src/` | the `cds` program and library |

## Commands

| Command | Does |
|---|---|
| `cds check [<dir>] [--styles <dir>] [--pieces <dir>]` | checks a category repository (`form.toml`, and that any older `rules/` is TOML), `cdse` trials, `cdsr` gate reviews, `cdsq` checks and findings, an older-shape piece (`rules/`, `context/`, `exemplars/`), or with `--pieces` alone checks the whole family (`missingChecks`, `withoutTool`, `openFindings`, `unreviewedEntries`) |
| `cds pull [--pieces <dir>] [--from <address>]` | makes or brings forward this machine's copy of the family (`cds/pieces` in the user's data folder), all repositories at once; what somebody changed there is named and left alone. `show`, `list` and `door` read this copy when `--pieces` is missing; nothing updates it by itself |
| `cds pieces` | prints the folder of that copy |
| `cds show <category> <entry> [--pieces <dir>] [--json]` | resolves `<path> + <shared>` for a person and an agent, and says what a mixed entry was mixed from; `trial:<name>/<letter>` in place of the path reads a candidate of an experiment (here and in `cds door --entry`); `--json` outputs the same data |
| `cds list [<category>] [--pieces <dir>] [--trials] [--json]` | prints the tree of entry and shared names with each `about`; `--trials` prints the first two lines of each `learned.md`; `--json` outputs the flat node-and-edge graph |
| `cds door --kind <kind> [--style <style>] [--preset <preset>] [--entry <category>=<path>]... [--pieces <dir>] [--client <dir>] [--campaign <dir or file>] [--document <file>] [--files <empty dir>]` | prints the bundle for a request, reading `HEAD` commits only; `--files` also puts the logos and fonts of the design there |
| `cds checks --kind <kind> [the options of door] [--json]` | what a finished work is checked against: every check of its design with the value wanted ([the checks of one work](docs/LOOP.md#the-checks-of-one-work)). The way of a work is: design (`cds door`), build, `cds checks` with the same options, check, deploy |
| `cds loading --cdsa <dir> [--check [--pieces <dir>]]` | writes `LOADING.md` from `loading.toml`; `--check` refuses drift, and with `--pieces` holds the values of `cdsa/usual.toml` against the forms |
| `cds schema <dir> [--check]` | writes the JSON Schemas; `--check` refuses stale ones |

Refusals print on stderr as RFC 9457 problem details (`cal`'s `Refusal`) with exit code 1.

## From a sentence to a work

From a directory `pieces` holding the family repositories (`cds`, `cdsa`, `cdsb`..`cdsz`, `cdse`, `cdsr`, `cdsq`):

1. Check candidates in a trial (`cdse/trials/<category>/<name>/`), list open/resting trials, then commit `cdse`:
   ```sh
   cds check pieces/cdse --pieces pieces
   cds list --trials --pieces pieces
   ```
2. Write the person's gate review in `cdsr/reviews/<category>/<entry>/<date>-<name>.toml` against that `cdse` commit, copy the chosen candidate into the category repo with `state = "agreed"` (keeping the trial intact and updating `learned.md`), commit both the category repo and `cdsr`, then check:
   ```sh
   cds check pieces/cdsr --pieces pieces
   cds check pieces/cdsv --pieces pieces
   ```
3. Commit styles (`cds/styles/<style>.toml`) and `cdsa/loading.toml`, then inspect entries, sublevel + shared combinations, cross-category `ref` targets, bundles, and the node-and-edge graph (`HEAD` commits):
   ```sh
   cds show voice ada --pieces pieces
   cds show voice "ada/at-work + tired" --pieces pieces
   cds door --kind graphic.card --style sample-warm --pieces pieces
   cds door --kind graphic.card --style sample-warm --entry voice=clara --pieces pieces
   cds list --pieces pieces --json
   ```
4. Check production quality checks and findings (`cdsq`), or validate the whole family at once:
   ```sh
   cds check pieces/cdsq --pieces pieces
   cds check --pieces pieces
   ```
5. Follow up on a finding (`leads_to`) with a new trial (`<category>/<name>-2`), a second gate review, and an updated category commit; checking out an earlier `<category>` commit still answers `cds door` with the earlier commit's values.

## Layouts and layers

- **Category repositories** carry `form.toml` and follow [the category layout](docs/LAYOUT.md): `README.md`, `form.toml`, `guide.md`, `entries/<name>/`, and `shared/<name>/`.
- **Files** of a design lie with what describes them: an entry's `files/` (a brand's logo), and `fonts/<family>/`, the shelf the faces of a look are served from ([layout](docs/LAYOUT.md#fonts)).
- **Older-shape pieces** (`cdsw`, client designs, and campaign folders) have no `form.toml` and keep `README.md`, `rules/`, `context/`, `exemplars/`, and optional `styles/<style>/`. A client or campaign folder adds `entries/<category>/entry.toml` for what it decides over the own entries, and may hold nothing but `entries/` and `fonts/` (`docs/CONVENTIONS.md`).
- **Layers in `cds door`:** own pieces at the bottom, then `--client`, `--campaign`, and `--document`. A style may name `[entries]`; `--entry <category>=<path>` overrides the style per category and adds resolved entries to `bundle.entries`.

## Styles

A style in `styles/<style>.toml` carries `contract`, `id`, `intent`, `kinds`, `pieces`, `state`, optional `include` (inherited styles; circles refused), and optional `[entries]`. None yet.

## Build and test

```sh
cargo build --locked
cargo test --locked
```

The program and its tests need `git`.

## Licence

Tools (program, schemas, documents): LGPL-3.0-only with a linking exception. Content (styles, entries, examples): all rights reserved. In full: [LICENSE.md](LICENSE.md).
