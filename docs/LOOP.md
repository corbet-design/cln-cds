# How a description comes about and gets better

The editor answers for the line of the house and does not write or approve every piece.

| | Decides |
|---|---|
| The editor | the line: what the house stands for, what never appears under the name; any single work or entry, whenever needed |
| Success | everything inside the line, also against the editor's taste: that the editor would have done it differently is no fault |
| Both | when success lies outside the line it changes nothing by itself. It becomes a question to the editor: widen the line, make it a separate thing, or leave it |

The line of the house belongs in the brand (`cdsb`); the `character`, `signature` and `never` of an entry are its line in small.

Two kinds of signal show where things stand:

| | The person | Success |
|---|---|---|
| Says | "That's what I had in mind", or what is wrong with it | what came back from outside |
| Kind | qualitative; never turned into a mark for the person | quantitative |
| How much of it | very little: scarce human attention | as much as there are works |
| Strong at | where to go; spotting at once what is off | what holds outside, over many works |

Only success can be measured well, and what is measured slowly pushes out what is not. So the two are never added up into one number; they are kept and shown side by side.

Because the person's word is scarce, it is handled with care:

- Every word is kept as it was said and used again; nobody asks twice for the same thing.
- The person is asked where their answer changes most, and never for what a check or success can tell.
- What is put before them is ready to be judged in seconds: few candidates, already checked, heard or seen instead of described.
- No model answers in their place. One may guess what they would say in order to sort candidates; a guess is marked as one and is never recorded as their word.

Checks are neither of the two: they say whether a result keeps what the description says, not whether the description is good.

```
a sentence of a person, or an idea of a machine
      |
      v
  EXPERIMENT  cdse     candidates; most of them rest here and are kept
      |
      v
  REVIEW      cdsr     the gate: the person chooses
      |
      v
  PRODUCTION  cds*     the entry; generators make works from it
      |
      v
  QUALITY     cdsq     measured all the time, down to the end of the chain
      |
      +----> traced back to the link that failed ----> a new experiment, or a change there
```

Nothing enters production except through review. Nothing in production is ever finished.

## 1. Experiment: `cdse/trials/<category>/<name>/`

Every creation starts as an experiment and then graduates out. Nobody writes an entry by hand.

```
cdse/trials/voice/ada/
  brief.md             what the person said, word for word, and what it is for
  candidates/
    a/                 the shape of an entry
    b/
  made.toml            who wrote which candidate
  learned.md           what is in it, and why it graduated or rests
```

1. Resting trials of the category are searched first; the right one may be there already.
2. One or several models write a candidate each. Which model describes a category best is only found out by measuring.
3. Before a person sees a candidate it is checked as a description (`cdsq/checks/description.toml`).
4. A candidate has a name before it is agreed: `trial:<name>/<letter>`, with sublevels and shared parts like any entry. `cds show voice trial:ada/b` reads it, and a generator takes it in the place of an entry, so a first work can be made for the review. The answer names `cdse` and its commit and is always a draft. Entries and styles cannot name an experiment.

```toml
# made.toml: not shown to the person before the choice
contract = 1
[[candidate]]
id = "a"
request = "<request id of cai>"   # cai knows the model; empty when the work did not go through cai
by = ""                           # then: exact model id, program and version, session, date, hash of the prompt
from = [{ entry = "voice/ada", takes = "the calm" }]   # entries or older trials it grew out of; empty for something new
```

`cds check` wants `guide.md`, `trials/README.md` and `studies/README.md` there, and refuses a `brief.md` that names who wrote a candidate. Without `--pieces` it cannot know the categories and their forms, so it holds field names only to their shape.

Most trials never graduate, and none is deleted. So that somebody finds them again, `learned.md` begins with one line that says what is in it and one that says why it rests ("too theatrical for a narrator, good for a villain").

## 2. Review: `cdsr/reviews/<category>/<entry path>/<date>-<name>.toml`

The gate between experiment and production. The person sees the candidates as `a`, `b`, `c`, without knowing who wrote which, and chooses, mixes or sends them back. What cannot be judged by reading is judged on a first work made from it.

```toml
contract = 1
category = "voice"
entry = "ada"                     # the name it gets, or already has
trial = "voice/ada"
commit = "<commit of cdse that was looked at>"
chosen = "b"                      # empty: none
decision = "graduate"             # graduate, again or rest
by = "person"
said = "b is warm without being sweet; a sounds hurried."   # the person's exact words, may be absent
about = "Warm without being sweet."

[[offer]]                         # what was put before the person, one for each candidate; may be absent
label = "a"
media = "a.wav"                   # empty: only text
line = "Calm, a little fast."

[[remark]]
candidate = "a"
said = "a sounds hurried"         # may be absent
field = "pace"                    # a field of the form, or "whole"
note = "Hurried."
```

`graduate`: the candidate moves into its category as an entry with `state = "agreed"`, in one commit that names the review. `again`: the remarks go into the next candidates. `rest`: it stays where it is.

`cds check` wants `guide.md` and `template.toml` there. Each offer is one line, a remark is about a letter that was offered, and `examples` is no sublevel of an entry.

A change of an entry takes the same way. When the person names a correction exactly ("a little slower"), that sentence is the review: it is written down as one, with `trial` and `chosen` empty and `commit` naming the entry as it was before the change, and the change follows at once.

## 3. Quality: `cdsq`

In production quality is measured all the time. `checks/<category>.toml` says how one can tell whether a result keeps a field; the generator runs the checks on its own work.

```toml
contract = 1
category = "voice"

[[check]]
field = "pace"              # a field of the form, or "whole"
who = "code"                # as the form says: code, model or person
how = "Count the spoken words and divide by the time of speech without pauses."
measure = "speech.pace"     # what a program must be able to measure; only with who = "code"
tool = ""                   # where that exists today, for example "cgsq measure"; empty: nowhere yet
kept = "Close enough that a listener would not call it faster or slower than described."
reason = "pace"             # the word cgs uses for this failure (crates/cgs/src/reason.rs); empty: it has none

[[check]]
field = "breath"
who = "person"
how = "Listen once without looking at the entry."
ask = "Do you hear breath between the sentences?"   # one question, answered yes or no
kept = "The answer fits the value."
reason = "voice"
```

`cds check` wants `guide.md`, `tracing.md`, `checks/README.md` and `findings/README.md` there; at least one check in a file; an `ask` for a person or model check and none for a code check; a `reason` from the list of `cgs` or empty; and `leads_to` in every finding. With `--pieces` every form has its check file, with one check for each field in the form's order; the report on the whole family only lists what is missing (`missingChecks`).

A check never contains a value of an entry. An empty `tool` or `reason` is the list of what media still has to build. Whether a file is technically sound (format, size, clipping) is the generator's and `cgsq`'s business, not design's.

How a work did is said by two voices, never added up: the person, and what comes back from outside (outlets, comparisons of two versions). The checks help to find the place of a fault. By which sign outside success is seen for a work (a sale, a reply, a film watched to the end) belongs to its order. The single signals stay where they arise. `cdsq/findings/<category>/<entry path>/<date>-<name>.toml` holds what was concluded from them:

```toml
contract = 1
category = "voice"
entry = "ada/at-work + tired"
commit = "<commit of the entry the works were made from>"
works = ["<creation and version in the generator's records>"]   # references, never copies
field = "pace"              # or "whole"
seen = "Hurried at the end, in four of five."
link = "entry"              # where it went wrong: order, entry, form, check, generator, prompt, model, outlet or unknown
sure = "likely"             # guess, likely or shown
why = "Another model hurries in the same places."
leads_to = "voice/ada-2"    # the trial or change that follows; empty: still open
```

### The checks of one work

The check files hold no values and the entries hold no checks. `cds checks` hands over both together, for one work. Whoever builds something by a description, a web page for example, goes: design, build, `cds checks`, check, deploy.

```sh
cds checks --kind web.page --entry web=<entry> --pieces pieces
cds checks --kind web.page --entry web=<entry> --pieces pieces --json
```

It takes the options of `cds door` and resolves the design in the same way, so give it what the work was made with. Without `--json` it prints a table for a person; with it, the answer of `schema/checks.schema.json` for a program, which also names the commits that were read. It runs no check itself: `tool` names what can run one today, and where none is named a program, a model or a person (`who`) still has to follow `how`.

| Matter | Rule |
|---|---|
| What is checked | only what the description sets, after sublevels, shared parts, `clear` and references. A usual value is nobody's order and is never checked |
| An entry referred to | a page that names a look is checked against that look, too. Where the order or a style names an entry of that category, that one counts instead |
| The whole work | checks with `field = "whole"`, for every category that an entry describes |
| An example | where it wins over a value, the answer gives the example and not the value |
| Parts | a field of an outline or a story is one check that lists what each part wants |
| No check | a field that is set and has none is named in `unchecked`: nobody can say whether it was kept |
| Ids | `cdsq.<category>.<field>`; for the whole work `cdsq.<category>.whole.<measure>`, or `cdsq.<category>.whole` where nothing is measured. Generators spell them the same way |
| What is read | the last commit of each repository, as the door |

## 4. Back through the chain

When nonsense arrives at the end, it must be possible to walk back and see where it was made. So every work keeps the whole chain, one line for each step and not one for the whole work: the model that plans, the one that writes the prompt and the one that makes the picture are three causes.

| Link | What is kept | Where |
|---|---|---|
| order | the order itself, and where the work belongs, to any depth (channel, campaign, post) | generator |
| other works in it | which works it is made of (a film of pictures, a deck with a logo) | generator |
| entry, style | path and commit, the part it played, which fields were used, what else was offered; and a hash of the entry as it was resolved, with the examples that were sent | generator |
| generator | its commit: skill and code | generator |
| prompt | the text and references as sent | generator |
| request, model | request id; model and version. A run that did not go through `cai` names what `by` in `made.toml` names | `cai`, else the generator |
| checks and judges | what each said, who judged, and whether they really looked | generator |
| outlet and what came back | the work's id with every return | the outlet |

An entry and a model can never be observed directly. Only works are observed. Both are hidden causes, and a work is the result of all links together and of chance. What follows from that:

- One bad work shows that something is wrong, not where. Below `shown`, `link` is an estimate, and it says so.
- A link is found by comparing works that differ in that link only:

| Same | Different | Tells about |
|---|---|---|
| entry, generator | model | the model |
| model, generator | entry | the entry |
| entry, model | generator version | the generator |
| everything | nothing, made again | chance |

- One shared part is one test, however often it is used: forty works with the same flawed Ada are not forty proofs against forty prompts.
- If Ada was only ever made by one model, no mathematics can separate the two. Works made anyway give most of the variety; where it is missing, a deliberate comparison is the only way.
- Works that were dropped are kept in the record, too; otherwise only survivors count.
- Compare all works of a pair, not the striking ones: whoever picks them because one failed finds a cause that is not there.
- A pass nobody looked at is no pass. It is unknown.
- When every model fails at the same order, the order or the check is looked at first.
- One better result after a very bad one proves nothing; the next is usually better anyway. After a change the same signal must get better over several works. If it does not, the estimate was wrong: the finding is reopened.

An entry carries no score. Estimates with their uncertainty belong to `cai`: it writes down success and failure as reported and advises on models. `cai` holds no list of categories; it asks which there are now (`cds list --json`). It learns from two different things that must not be mixed: how well a model *describes* (`made.toml` with the reviews, few but telling, and the success of the works made from the entry; the two are kept apart) and how well it *makes* (findings and checks whose `link` is the model).

## 5. Where this leads

Machines can propose whole styles from what held, with a person choosing, and two versions can be compared outside (A/B). Both use the same way: a machine's idea is a trial like any other, and nothing reaches production without review. A comparison changes one link at a time. Publishing and paying keep their own explicit approval.
