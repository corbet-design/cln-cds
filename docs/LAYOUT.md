# The layout of a design repository

The same layout in every category, so that a person who knows one repository can browse all of them.

```
cdsv/
  README.md            what the category is, and the list of its entries
  form.toml            what can be decided: every field, its meaning, its values
  usual.toml           what counts when nobody says anything (optional)
  guide.md             how to describe one well, and where the form comes from
  entries/
    ada/
      entry.toml       the fields that are filled in
      words.md         what fields cannot say
      files/           what the entry holds as files, where the form allows it: a logo
        horizontal-light.svg
      examples/
        calm-explainer/
          example.toml   what this example shows
          sample.wav     one or more files
      at-work/         a sublevel: the same shape again, to any depth
        entry.toml
        tired/
          entry.toml
  shared/
    tired/             the same shape; combined with any entry
      entry.toml
  fonts/               a shelf of fonts (only where a repository holds one)
    archivo/
      font.toml
      Archivo-Regular.ttf
      OFL.txt
```

## Rules

| Matter | Rule |
|---|---|
| Names | lowercase letters, digits and hyphens. A name is its folder's name |
| `examples`, `files` | the two reserved names inside an entry; every other folder is a sublevel |
| Required | `entry.toml` with `contract` and `about`. No field, no words and no example are required |
| Sublevel | records only what changes. The nearest level that sets a field wins; words, examples and files add up from the top down, and a deeper file or example takes the place of one of the same name |
| Combining | `ada/at-work + tired`: first the path, then the shared entries from left to right; the later one wins |
| A missing level | answers with the nearest level above it and says so. A missing entry is refused |
| Clearing | a sublevel lists in `clear` the fields it takes away |
| Example over field | an example that shows a field wins over the value of that field at its own level and above. A deeper level that sets the field again wins over the example |
| Other files | belong to the repository and are not read as design |
| What a later version adds | a key or a folder this version does not know is passed over by the lookups (`cds door` says so in one line) and refused by `cds check`: the repositories reach a machine before the next program does |

## form.toml

```toml
contract = 1
category = "voice"
shape = "fields"            # or "parts": an ordered list, for outlines, stories, journeys, keynotes
about = "How a voice sounds. Which words it says is tone (cdst)."

[[group]]
id = "delivery"
about = "How it speaks."

[[field]]
id = "pace"
group = "delivery"
about = "How fast it speaks, pauses not counted."
type = "number"             # number, range, choice, choices, text, list, colour, ref
unit = "words per minute"
min = 60                    # only where a value beyond it has no meaning
max = 300
identity = false            # true: this is what makes the entry recognisable; a sublevel seldom changes it
check = "code"              # code, model or person: who can tell whether a result keeps it
source = ["ssml"]

[[field]]
id = "breath"
group = "delivery"
about = "How much breath is heard."
type = "choice"
open = true                 # a value of one's own is allowed besides the listed ones
check = "person"
values = [
  { id = "none", about = "clean, no breath heard" },
  { id = "audible", about = "breath heard between sentences" },
]

[[source]]
id = "ssml"
title = "Speech Synthesis Markup Language 1.1"
url = "https://www.w3.org/TR/speech-synthesis11/"
about = "the prosody element: rate, pitch, range, volume"
```

Every form begins with the same group, `essence`, with the same three fields. A person who fills in only these has a usable entry, and entries of all categories can be compared, combined and mixed by them.

| Field | Type | Asks |
|---|---|---|
| `character` | list | the few adjectives that fit, the strongest first |
| `signature` | text | the one thing by which one would recognise it among a hundred |
| `never` | list | what it must never be or do |

The other groups say the same thing more exactly. `ref` points to an entry of another category; `category = "voice"` in the field says which. The lookup follows it and answers with that entry and its commit; a circle or a missing entry is refused. A field left empty is filled from the entry referred to when both forms have a field of the same name, type and unit (a look takes its colours from its brand), and the answer says where the value came from. With `shape = "parts"` the form has `[[part_field]]` besides `[[field]]`: `[[field]]` describes the whole, `[[part_field]]` one part of the order.

## Files of an entry

A form that says `[files]` lets its entries hold files, in `files/`:

```toml
[files]
about = "The logo, one file for each form it is allowed in."
media-types = ["image/svg+xml", "image/png"]
name = ["mark-variants", "mark-colour-modes"]   # fields of type choice or choices
```

| Matter | Rule |
|---|---|
| Names | one value of each field in `name`, joined by `-`, then the ending: `horizontal-light.svg`. The values are those the entry allows: as set at its level or above, else any the form lists. A file named otherwise, or of another media type, is a fault; an allowed form without a file is none |
| Levels | as with examples: they add up from the top down, and a deeper file takes the place of one of the same name. A client's `entries/<category>/files/` lies on top |
| What a generator gets | in the answer, for each file its `name`, `path`, `mediaType`, `digest`, `size` and `level`; with `cds door --files <dir>` the files themselves, as `<dir>/files/<category>/<name>` |

## Fonts

A field that names fonts says so: `shelf = "fonts"` on a field of type `list`. Its families are served from shelves: the folder `fonts/` of a category repository, and of a client's or campaign's folder.

```toml
# fonts/archivo/font.toml
contract = 1
family = "Archivo"          # exactly as a look names it
licence = "OFL-1.1"         # SPDX
source = "https://..."      # where the files come from
licence-file = "OFL.txt"
stands-for = ["sans-serif", "system-ui"]   # optional: names it answers for where no shelf holds them

[[face]]
file = "Archivo-Regular.ttf"
weight = 400                # or a range for a variable font: [100, 900]
style = "normal"            # or "italic"
```

| Matter | Rule |
|---|---|
| Whose value counts | the field of the entry that describes the category, chosen or referred to, else the usual value |
| Which font | for each such field the list is gone through in its order. A name is answered by the family of that name, else by a family that stands for it (`stands-for`); in both the client's shelf comes first (the highest layer's), then ours. A name that a shelf holds as a family is never answered by a stand-in |
| When the list finds nothing | the usual value of the same field in the category's own `usual.toml` (not what a medium or a kind of work wants of it) is gone through in the same way |
| What is told | every name that was passed over is in `fontsWithoutFile`; a name answered by a stand-in is not. A font that came as a stand-in says so in `standsFor` (`field`, `name`) |
| One family | one folder of a shelf. Two folders with one family are refused, on one shelf or on two shelves of ours; so are two families that stand for one name |
| A folder | holds `font.toml`, the licence file and the faces (`ttf`, `otf`, `woff`, `woff2`), and nothing that `font.toml` does not name. `cds check` says what is missing |
| What a generator gets | `fonts`, each with `family`, `fields` it serves, `standsFor` where it came as a stand-in, `licence`, `level` and `faces`; with `--files` the folders, licence included, as `<dir>/fonts/<folder>/` |

Files kept in Git LFS are handed over as the files themselves, from the repository's own store; a pointer is never handed over, and nothing is fetched by a lookup.

## usual.toml

What a generator takes for a field that no entry, no style and no word sets. A generator holds no such values of its own: whoever wants other margins on every slide changes them here, and whoever wants them on some slides writes an entry.

```toml
contract = 1

[deck]                      # the category's own fields
margin-x = 6

[look]                      # what its works want of another category
line-height = 1.38

[dark.look]                 # only what differs on a dark ground
border = "#64748b"
```

| Matter | Rule |
|---|---|
| Whose value counts | the closest word: the kind of work (`cdsa/usual.toml`), else the category of the generator's own medium (the first piece in its row of `cdsa/loading.toml`), else the field's own category |
| What it is not | a wish. The record says of every value of an entry whether it was followed; a usual one is never named, and one that a generator cannot use is passed over |
| When it does not fit | an entry's value gives way to the usual one, and the record says so. Content that does not fit the usual values either is refused |
| The essence | `character`, `signature` and `never` are never usual: only an entry has them |
| Checking | `cds check` holds a category's own values against its form, and with `--pieces` those for other categories against theirs |

`cdsa/usual.toml` says what one kind of work wants where its medium holds others too. A printed page and a blog are both pages, and paper is read closer than a screen:

```toml
contract = 1

[print.look]
type-base = 14
```

## entry.toml

```toml
contract = 1
about = "Patient narrator who explains software."
state = "draft"             # draft or agreed
clear = []                  # fields of the level above that no longer hold
from = [{ entry = "berta", takes = "the dark timbre" }]   # only for a mixed entry: where it comes from

[fields]
pace = 140
breath = "none"

# only with shape = "parts", in order
[[part]]
id = "opening"
about = "What it is for."
[part.fields]
length = 10
```

## example.toml

```toml
contract = 1
shows = ["pace", "breath"]  # the fields it stands for; empty: the whole impression
like = true                 # false: not like this
note = "Listen to the pauses. Ignore the text."
```

## A style

A style lives in the root, because it reaches across categories. It holds names only. A virtual actor is a style, too: a face, a voice, a tone and a way of moving that belong together.

```toml
# styles/ada.toml
[entries]
face = "ada"
voice = "ada"
tone = "warm-short"
```

```toml
# styles/evening-film.toml
include = ["ada"]           # other styles, so that styles of different categories can be put together
[entries]
image = "soft-paper"
voice = "ada + festive"     # what a style says itself wins over what it includes; of two included ones the later wins
```

| Matter | Rule |
|---|---|
| Order | an entry named in an order wins over the one of the style |
| Sublevel of a style | `ada/tired` asks every category for that sublevel; where a category has none, the nearest level above answers and says so |
| Circles | a style that includes itself, by whatever way, is refused |
| Two that do not fit | each category's guide names what must agree with its neighbours (a face of seventy and a voice of twenty); the lookup points it out and does not decide |

## Mixing

There are two ways to put things together, and they are not the same.

| | Combining | Mixing |
|---|---|---|
| What | entries of different categories, or an entry and a shared one | several entries of ONE category become a new one: "like Ada and Berta together, a bit like Claudia" |
| How | a rule: the lookup does it, the same every time | a judgment: numbers can lie in between, but half of a scar or half an accent is nothing. A model writes candidates in a trial, a person chooses |
| Afterwards | stays linked: when Ada changes, the combination changes | an entry of its own. `from` says what was taken from whom; a later change of Ada does not change it |

## The repositories

| Repositories | Layout |
|---|---|
| `cdsb` brand, `cdsc` cad, `cdsd` decks, `cdsf` faces, `cdsg` graphics, `cdsh` humour, `cdsi` images, `cdsl` looks, `cdsm` motion, `cdsp` pages, `cdst` tone, `cdsu` ui, `cdsv` voices, `cdsz` sounds | as above, `shape = "fields"` |
| `cdso` outlines, `cdss` stories, `cdsj` journeys, `cdsk` keynotes | as above, `shape = "parts"` |
| `cdsq` quality | `checks/<category>.toml`: how one can tell whether a result keeps a field; `findings/<category>/<entry path>/<date>-<name>.toml`: what was concluded from production; see `LOOP.md` |
| `cdsr` reviews | `reviews/<category>/<entry path>/<date>-<name>.toml`: the gate from experiment to production, one decision each; see `LOOP.md` |
| `cdse` experiments | `trials/<category>/<name>/`: `brief.md`, `candidates/<letter>/` in the shape of an entry, `made.toml`, `learned.md`; every entry starts here, see `LOOP.md` |
| `cdsx` exchange | `contract.md`: what a generator may rely on when it looks something up |
| `cdsa` agents | `skills/`: how an agent looks up a name |
| `cdsn` names, `cdsw` web, `cdsy` yard | register, web design layout, and reasoning yard |

## The list for programs

`cds list --json` answers which entries, shared entries and styles there are now, as a list of nodes and not as a tree, because one node can have several parents:

```json
{"id": "voice/ada/at-work", "type": "entry", "state": "agreed", "commit": "...", "digest": "...",
 "edges": [{"to": "voice/ada", "as": "sublevel"}, {"to": "voice/berta", "as": "from", "takes": "the dark timbre"}],
 "was": []}
```

`type` is `entry`, `shared` or `style`; `as` is `sublevel`, `includes` (a style in a style), `uses` (an entry in a style, or an entry that a field refers to) or `from`. A shared entry has the id `voice/shared/tired`, a style `style/ada`; reviews and findings spell them the same way. `digest` is the hash of the node as it resolves; `was` holds earlier names. A node that is gone is not in the list; `cai` keeps its record.
