# Conventions of cds

JSON is camelCase. Every shape carries `"contract": 1`. Schemas are JSON Schema 2020-12, generated from the Rust types into `schema/`; a test fails when one is stale.

## Shapes

| Shape | Schema | Example |
|---|---|---|
| the bundle the door answers | `schema/bundle.schema.json` | `conventions/examples/bundle.json` |
| what a work is checked against (`cds checks --json`) | `schema/checks.schema.json` | `conventions/examples/checks.json` |
| a category's form (TOML) | `schema/form.schema.json` | `docs/LAYOUT.md` |
| a font of a shelf (TOML) | `schema/font.schema.json` | `docs/LAYOUT.md` |
| an entry or sublevel (TOML) | `schema/entry.schema.json` | `docs/LAYOUT.md` |
| an entry's example (TOML) | `schema/example.schema.json` | `docs/LAYOUT.md` |
| a style of the catalogue (TOML) | `schema/style.schema.json` | `styles/*.toml`, `conventions/examples/style.toml` |
| the loading declaration (TOML) | `schema/loading.schema.json` | `conventions/examples/loading.toml`, rendered as `LOADING.md` beside it |
| refusals | `cal`'s | `conventions/examples/refusals.json` |

## The bundle

| Member | Holds |
|---|---|
| `contract` | 1 |
| `query` | `kind`, and `style` and `preset` when asked |
| `loading` | `piece` (`cdsa`) and `commit` of the declaration that chose the pieces |
| `layers` | the stack, bottom first: `kind` (`own`, `client`, `campaign`, `document`), `source` (the piece; for a folder `<org>/<repo>` when the checkout's `origin` is on the family's forge (`git.corbet.ch`, `forge.corbet.ch`) or on a host listed in `CDS_FORGE_HOSTS` (comma-separated hostnames), else the checkout's folder name; for a file its name; never an address, a user or a local path. The address is the configured one, whatever `url.*.insteadOf` makes of it. Without a forge `origin` the name is the clone's, so two clones of one commit can give bundles that differ in it), `commit` or `digest`; a client or campaign layer also `name`, the last component of the path it was asked by, as given (a link is not followed, a file keeps its extension); a client or campaign folder also `path` in its repository (empty at the top), `context` and `exemplars` |
| `pieces` | `cdsb` first, then the row's pieces in its order; each with `piece`, `commit`, `rules`, `context` (`path`, `text`), `exemplars` (`id`, `files` (`path`, `descriptor`), `note`) |
| `style` | `id`, `commit` (of the `cds` checkout), `intent`; only when a style is asked |
| `rules` | the rules of all layers merged |
| `provenance` | for every merged key, written as TOML writes it (`a.b`, `a."b.c"`), the `layer` and `source` that set it |
| `entries` | when the style names `[entries]` or `--entry` is given: resolved category entries keyed by category, each with `piece`, `commit`, `digest`, `asked`, `resolved`, `about`, `state`, `fallbacks`, `fields` (including `category` on `ref` fields), `parts`, `words`, `examples`, `files` (only where the entry holds some: `name`, `path`, `mediaType`, `digest`, `size`, `level`), `references` |
| `fonts` | only where a shelf answers a name that the design or the category's usual value gives: `family`, `fields` (as `<category>.<field>`), `standsFor` (`field`, `name`; only where it came as a stand-in), `licence`, `level` (`own/<piece>`, `client/<folder>` or `campaign/<folder>`), `faces` (`path`, `weight`, `style`, `mediaType`, `digest`, `size`) |
| `fontsWithoutFile` | only where a name was passed over, no shelf holding it or standing for it: `field`, `family` |

A `descriptor` is the core of the OCI content descriptor: `mediaType`, `digest` (`sha256:<hex>`), `size`. Paths are relative to the piece, so a part of a style is seen by its path (`styles/<style>/...`). The bundle names files; their bytes are read from the checkout at `commit`.

## The stack

| Rule | As built |
|---|---|
| own pieces | one layer of several sources: a key set by two of them is refused (`conflict`) |
| above them | client, then campaign, then document; the upper layer wins |
| fixed rules | none: upper layers override lower ones uniformly |
| what a layer omits | inherited |
| clearing | an empty string `""` or an empty array `[]` clears the key and everything below it. The merged `rules` never holds an empty string or array, whichever layer wrote it. An empty table sets nothing. A JSON `null` is refused |
| replacing | a value replaces a table at its key, and a table replaces a value on its path. An array is one value: it is replaced whole |
| the client | one flat piece shape in any folder of the client's repository; it overrides a key by writing the same TOML table path |
| style parts | of a client or campaign folder only the asked style's part is read (`cds check` on the folder checks them all, against the catalogue). Of own pieces every part is checked, and only the asked one is passed on |
| overrides files | the whole file is rule keys, without `contract`; a key given twice is refused, in JSON as in TOML; a dot inside a key's name is part of the name, tables and objects nest |
| saving | nothing is written: the merged result exists only in the answer |

## The style catalogue

A style's `pieces` is information only: neither the door nor `cds check` reads it. The door passes on the part of every loaded folder that has one for the asked style. A style may also hold `include` (inherited styles, circles refused) and `[entries]` (`category = "path + shared"`); `--style <style>/<sublevel>` asks every category in the style for `<sublevel>` (falling back when absent), and `--entry <category>=<path>` overrides the style per category.

## Category layout vs older piece shape

Repositories with `form.toml` follow `docs/LAYOUT.md` (`entries/`, `shared/`, `examples/`). Repositories without `form.toml` (`cdsw`, client folders, campaign folders) keep `rules/`, `context/`, `exemplars/`, and `styles/<style>/`. A client or campaign folder that has none of these four and holds `entries/`, `fonts/` or both is complete as it is; one that has any of them is held to the whole shape.

A client or campaign folder may also hold `entries/<category>/entry.toml` (with `words.md` if words are needed): what this client decides in that category. It is one more level and lies on top of whatever entry was chosen, also when another category refers to it, so a client's colours in `entries/brand/` reach the look. In a category nobody chose an entry for, it is the whole description. One level, no sublevels; examples go into `exemplars/`. In the answer the fields name `client/<folder>` or `campaign/<folder>` as their level, and `layers` names the commit. `cds check <folder> --pieces <dir>` checks it. `rules/` reaches only generators that read the merged `rules`; those that read entries need `entries/`.

## Rules of the door

| Matter | As built |
|---|---|
| kinds | dot-separated lowercase names. A row of the declaration or a style that names `image` also covers `image.photo`; the longest match wins |
| rule keys | every key that is not itself a table. A key set twice, or once as a value and once as a table, is refused even with equal values: by two own pieces (`conflict`), by two files of one folder (`invalid`, a break of the shape) |
| a style part and its own folder | a style part may not set again a key that its folder's `rules/` sets: in own pieces and in a client or campaign folder alike, refused with `conflict` by the door and by `cds check` (`invalid` when the folder also breaks the shape) |
| dates and times in rules | become their text |
| Git LFS | an exemplar file that is a pointer is described by the pointer's digest and size. A rules or context file that is a pointer is refused |
| symbolic links | refused anywhere in the shaped folders |
| a piece that does not follow the shape | refused (`invalid`), so a generator never gets half a piece |
| `preset` | repeated in `query`; no design preset format exists yet |
| `--files <dir>` | puts the files of the entries (`files/<category>/`) and the fonts with their licences (`fonts/<folder>/`) into `<dir>`, which must be empty or not yet there. Nothing is written unless every file is at hand |
| newer than the program | reading is tolerant, checking is strict. `cds door`, `show`, `list` and `checks` pass over a key they do not know (in `form.toml`, `entry.toml`, `example.toml`, `font.toml` or a check file) and a folder in an entry that they do not know, and name each in one line on standard error. `cds check` refuses the same: there it is a typo. Reason: the pieces reach a machine before the next program does. Every other fault refuses as before |

## Refusals

| Code | When |
|---|---|
| `invalid` | a piece, declaration, style, query or command line that breaks a rule; a style that is not for the kind; a file where a folder is asked or the reverse; a folder that is no committed part of a git checkout |
| `not_found` | no row takes the kind, no such style, a declared piece without a checkout; with `--files`, a file kept in Git LFS that is not on this machine |
| `conflict` | a rule key set by two own pieces, or by a style part and its folder; one font family, or two that stand for one name, on two shelves of ours; a folder for `--files` that is not empty; a stale `LOADING.md` or schema |
| `unavailable` | git or the file system cannot answer: git missing, a repository owned by another user or damaged. Only the first line of git's message is passed on |

## Design notes

| Topic | As built | Why |
|---|---|---|
| `loading` member in bundle | included beside `contract`, `query`, `layers`, `pieces`, `style`, `rules`, `provenance` | the declaration's commit decides which pieces were read, so a record needs it |
| client and campaign layers | carry `path`, `context`, and `exemplars` | the words and examples of those layers reach the generator |
| piece content source | read from the recorded `HEAD` commit | the recorded commit is then exactly what was used |
| built-in vs external style catalogue | `cds door` reads from `<pieces>/cds`; `cds check` uses the built-in catalogue or `--styles` | a released program can check a design piece that has no checkout of `cds` |
| loading table shape | one row per generator letter with a list of kinds | each thing is stated once |
| `cal`'s ids, events and grants | not used | the door is a read and makes nothing |
| folder shape requirements | requires `README.md`, non-empty `note.md`, at least one sample file per exemplar, and all three folders in a style part | enforces complete piece layouts |
