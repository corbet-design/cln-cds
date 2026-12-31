# What cds is

The reasons for it stand in the family's yard, `cdsy`.

## The idea

A person can remember "Ada". Nobody can remember a list of a hundred settings, or type it out each time. `cds` is the shared vocabulary between the two: a person says one name, and an agent looks up everything the name stands for.

- `cds` describes every HOW: how a voice sounds, how a picture looks, how something moves.
- `cds` is complete when every HOW *can be described* in it. It does not need any content for that.
- It exists for people, so it stays folders with readable names, which a person can browse, rather than a database.
- Forms grow, entries change, and styles can always be added or modified.

## The words

| Word | Meaning | Example |
|---|---|---|
| category | one kind of HOW; one repository | voices, `cdsv` |
| form | what can be decided in a category | pace, pitch, pauses |
| entry | one named description, following the form | Ada |
| sublevel | an entry inside an entry; it records only what changes | `ada/at-work/tired` |
| shared entry | described once, combined with any entry of the category | `ada + tired` |
| style | a named collection of entries from several categories; styles can include styles | seasonal card; an actor with face, voice and tone |
| mix | a new entry made from several of the same category | "like Ada and Berta, a bit like Claudia" |

## Three ways to describe

Fields, words and examples, in any mix. Sometimes the best way to describe something is by example, not by words or other data. An entry may be three samples and one sentence. Every example says what it stands for; on exactly that point it wins over a field that says otherwise.

## Who uses it

| Part | Says | Lives in |
|---|---|---|
| style, entry | how it should be | `cds*` |
| model profile | how a model wants to be prompted | `cai` |
| generator | how the work is done: a skill and as much code as possible | `cgs*` |
| order | what is wanted this once | the order |

An LLM runs the generator. It gets the entry, the model profile and the skill, and works from them. The three are described separately, so their number adds up and does not multiply. Which engine or recording makes a voice is the generator's answer and is not part of the description of the voice.

Generators are pushed towards code, so that work costs little, a small model can do it, and it can be repeated and changed.

## What belongs here

Ask: would this be wanted again in the next project? If so, and it is a HOW, it is an entry here, not a line in an order and not a constant in a generator. Entry names and selections are made by the project owner.

Nobody writes an entry by hand. A person says a sentence, models write candidates, the person chooses. Every entry starts as a trial in `cdse`, passes the review in `cdsr`, and is measured from then on (`cdsq`). An entry can never be observed directly, only through the works made from it; so every work keeps the whole chain it came from. See `LOOP.md`.

## Real people

An entry may emulate a real person if, and only if, there is no problem with that person's rights. Its `about` line names the person. Whether there is a problem is decided by the editor at the review; no model and no check decides it. When it is not clear, the candidate rests.
