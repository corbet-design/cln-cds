# Changelog

## 0.4.1

- A font family can answer for other names (`stands-for` in `font.toml`), so that `sans-serif`, `system-ui` or `Arial` get a file; the door says so in `fonts[].standsFor`.
- A face field whose list finds no file at all gets the category's own usual face.

## 0.4.0

- The two draft styles are gone; the catalogue starts empty. A style comes into being only when it is named.
- Descriptions can hold files: an entry's `files/` where its form says `[files]`, and fonts on shelves (`fonts/<family>/`) for fields marked `shelf = "fonts"`. The door answers `files`, `fonts` and `fontsWithoutFile`, and `cds door --files <dir>` puts the files there (`docs/LAYOUT.md`).
- A client's or campaign's folder with only `entries/`, `fonts/` or both is accepted, without `rules/`, `context/` and `exemplars/`.
- `cds check` now refuses what only the check scripts of the design repositories did: missing pages of `cdsq`, `cdsr` and `cdse`; in `cdsq` a file without a check, a question where none belongs or none where one does, an unknown reason, a finding without `leads_to`, and with `--pieces` a field without its check or checks out of the form's order; in `cdsr` `examples` as a sublevel, an offer over two lines and a remark on a letter not offered; in `cdse` a writer named in `brief.md`; and older `rules/` of a category that are no TOML.
- A lookup passes over keys and folders that only a later version knows, and says so in one line; `cds check` still refuses them.

## 0.3.0

- `cds checks`: for a named design, every check of `cdsq` with the value that was wanted. With `cds door` before the work and this after it, whoever builds something can have it held against its description before it goes out (`docs/LOOP.md`, "The checks of one work").

## 0.2.1

- `cdsa/usual.toml` says what one kind of work wants where its medium holds others too: a printed page has smaller text than a blog, and a spreadsheet has no category of its own. `cds door` lays it over what the medium wants.
- `cds loading --check --pieces <dir>` holds those values against the forms.

## 0.2.0

- A category can say what counts when nobody says anything (`usual.toml`, `docs/LAYOUT.md`); the door hands it over as `usual` and `usualDark`, and `check` holds the values against the forms.
- `cds --version`.

## 0.1.0

First release: `check`, `show`, `list`, `door`, `loading`, `schema`, and `pull` for a machine's own copy of the family.
