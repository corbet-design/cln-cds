//! The improvement loop (`docs/LOOP.md`): quality (`cdsq` checks and
//! findings) and gate reviews (`cdsr`).

use crate::files;
use crate::git;
use crate::layout::{
    self, Category, CheckWho, EntryNode, FieldDef, check_allowed, need_contract, need_plain_name,
    need_str, opt_str, opt_str_list, opt_table_list,
};
use crate::shape::{self, IGNORED};
use crate::styles::Catalogue;
use crate::tree::{self, Node, Scan};
use crate::{CONTRACT, Refusal, Result, is_plain_name};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MissingCheck {
    pub category: String,
    pub field: String,
    pub who: CheckWho,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MissingTool {
    pub category: String,
    pub field: String,
    pub who: CheckWho,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenFinding {
    pub file: String,
    pub category: String,
    pub entry: String,
    pub field: String,
    pub link: String,
    pub sure: String,
    pub seen: String,
}

/// What `cds check` reports for `cdsq`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChecksReport {
    pub contract: u32,
    pub categories: Vec<String>,
    pub checks: usize,
    pub findings: usize,
    pub missing_checks: Vec<MissingCheck>,
    pub without_tool: Vec<MissingTool>,
    pub open_findings: Vec<OpenFinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreviewedEntry {
    pub category: String,
    pub entry: String,
}

/// What `cds check` reports for `cdsr`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewsReport {
    pub contract: u32,
    pub reviews: usize,
    pub unreviewed_entries: Vec<UnreviewedEntry>,
}

/// What `cds check --pieces <dir>` reports for the whole design family.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FamilyCheckReport {
    pub contract: u32,
    pub categories: usize,
    pub checks: usize,
    pub reviews: usize,
    pub trials: usize,
    pub missing_checks: Vec<MissingCheck>,
    pub without_tool: Vec<MissingTool>,
    pub open_findings: Vec<OpenFinding>,
    pub unreviewed_entries: Vec<UnreviewedEntry>,
}

/// What `cds check` reports for `cdse`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrialsReport {
    pub contract: u32,
    pub trials: usize,
    pub candidates: usize,
}

/// One `[[check]]` of a check file, as written; `cds checks` hands it on.
pub(crate) struct ParsedCheck {
    pub field: String,
    pub who: CheckWho,
    pub how: String,
    pub measure: Option<String>,
    pub ask: Option<String>,
    pub tool: Option<String>,
    pub kept: String,
    pub reason: Option<String>,
}

/// Why a check failed, in the words of `cgs` (`crates/cgs/src/reason.rs`, list version 1): the
/// generator reads a check's `reason` with it. A word is never renamed there; a new one is added
/// here. Only `cds check` holds a file to the list, so a lookup passes a newer word on.
const REASONS: [&str; 29] = [
    "alt_text",
    "captions",
    "clipping",
    "contrast",
    "defect",
    "dimensions",
    "duplicate",
    "duration",
    "format",
    "language",
    "likeness",
    "loudness",
    "mark",
    "noise",
    "off_brief",
    "off_style",
    "pace",
    "palette",
    "pronunciation",
    "prosody",
    "safe_area",
    "silence",
    "size",
    "text_unreadable",
    "text_wrong",
    "type",
    "unsafe",
    "voice",
    "watermark",
];

/// Checks `cdsq` (`checks/<category>.toml` and `findings/`), and against `--pieces` if given:
/// there every form has its check file, with a check for each field in the form's order.
pub fn check_cdsq(dir: &Path, pieces: Option<&Path>) -> Result<ChecksReport> {
    checks_report(dir, pieces, true)
}

/// Like [`check_cdsq`]. With `whole` false, what the forms have and the checks lack is only
/// reported (`missing_checks`), as the report on the whole family does.
fn checks_report(dir: &Path, pieces: Option<&Path>, whole: bool) -> Result<ChecksReport> {
    let scan = tree::from_folder_parts(
        dir,
        &["README.md", "guide.md", "tracing.md", "checks", "findings"],
    )?;
    let mut faults = Vec::new();
    check_root_file(&scan, "README.md", true, &mut faults);
    check_root_file(&scan, "guide.md", true, &mut faults);
    check_root_file(&scan, "tracing.md", true, &mut faults);
    check_scan_nodes(&scan, &mut faults);
    for name in ["checks/README.md", "findings/README.md"] {
        if !scan.tree.contains_key(name) {
            faults.push(format!("{name}: missing"));
        }
    }

    let has_checks = check_optional_dir(&scan, "checks", &mut faults);
    let has_findings = check_optional_dir(&scan, "findings", &mut faults);

    let mut categories = Vec::new();
    let mut by_category: BTreeMap<String, Vec<ParsedCheck>> = BTreeMap::new();
    let mut total_checks = 0;
    let mut without_tool = Vec::new();

    if has_checks {
        for path in scan.dirs.range("checks/".to_owned()..) {
            if !path.starts_with("checks/") {
                break;
            }
            faults.push(format!("{path}: subdirectories are not allowed in checks/"));
        }
        for (path, node) in scan.tree.range("checks/".to_owned()..) {
            let Some(name) = path.strip_prefix("checks/") else {
                break;
            };
            if name.contains('/') || name == "README.md" || IGNORED.contains(&name) {
                continue;
            }
            let Node::File(bytes) = node else {
                continue;
            };
            let Some(cat_stem) = name.strip_suffix(".toml") else {
                faults.push(format!("{path}: check files must end in .toml"));
                continue;
            };
            if !is_plain_name(cat_stem) {
                faults.push(format!(
                    "{path}: category name {cat_stem:?} is not lowercase/digits/hyphens"
                ));
                continue;
            }
            let Some(source) = shape::utf8(path, bytes, &mut faults) else {
                continue;
            };
            let before = faults.len();
            let checks = parse_checks_file(path, cat_stem, source, &mut faults);
            // What more a check file must keep is held only here, not in `parse_checks_file`,
            // which `cds checks` reads with; and only for a file that reads cleanly, so that one
            // mistake is not told twice.
            let clean = faults.len() == before;
            if clean && checks.is_empty() {
                faults.push(format!("{path}: must hold at least one [[check]]"));
            }
            for c in &checks {
                total_checks += 1;
                if clean {
                    check_question_and_reason(path, c, &mut faults);
                }
                let empty_tool = c.tool.as_deref() == Some("")
                    || (c.who == CheckWho::Code && c.tool.as_deref().unwrap_or("").is_empty());
                if empty_tool {
                    without_tool.push(MissingTool {
                        category: cat_stem.to_owned(),
                        field: c.field.clone(),
                        who: c.who,
                    });
                }
            }
            categories.push(cat_stem.to_owned());
            by_category.insert(cat_stem.to_owned(), checks);
        }
    }

    let pieces_ctx = pieces.map(PiecesContext::load).transpose()?;
    let loaded = pieces_ctx.as_ref().map(|c| &c.categories);

    let mut missing_checks = Vec::new();
    if let Some(loaded) = loaded {
        for (cat_name, checks) in &by_category {
            // `checks/description.toml` checks trial candidates before review and has no form.toml.
            if cat_name == "description" {
                continue;
            }
            let Some(cat) = loaded.get(cat_name) else {
                faults.push(format!(
                    "checks/{cat_name}.toml: unknown category {cat_name:?}"
                ));
                continue;
            };
            for c in checks {
                if c.field == "whole" {
                    continue;
                }
                let form_field = cat
                    .form
                    .field
                    .iter()
                    .chain(&cat.form.part_field)
                    .find(|f| f.id == c.field);
                match form_field {
                    Some(def) if def.check != c.who => faults.push(format!(
                        "checks/{cat_name}.toml: check {}: who is {:?}, form says {:?}",
                        c.field, c.who, def.check
                    )),
                    None => faults.push(format!(
                        "checks/{cat_name}.toml: check {}: not a field in {cat_name}/form.toml",
                        c.field
                    )),
                    _ => {}
                }
            }
        }
        for (cat_name, cat) in loaded {
            let wanted: Vec<&str> = cat
                .form
                .field
                .iter()
                .chain(&cat.form.part_field)
                .map(|def| def.id.as_str())
                .collect();
            if whole && !wanted.is_empty() {
                match by_category.get(cat_name) {
                    None => faults.push(format!(
                        "checks/{cat_name}.toml: missing for {cat_name}/form.toml"
                    )),
                    Some(list) => {
                        check_order(cat_name, &wanted, list, &mut faults);
                    }
                }
            }
            let checked: BTreeSet<&str> = by_category
                .get(cat_name)
                .map(|list| list.iter().map(|c| c.field.as_str()).collect())
                .unwrap_or_default();
            for def in cat.form.field.iter().chain(&cat.form.part_field) {
                if !checked.contains(def.id.as_str()) {
                    missing_checks.push(MissingCheck {
                        category: cat_name.clone(),
                        field: def.id.clone(),
                        who: def.check,
                    });
                }
            }
        }
    }

    let mut total_findings = 0;
    let mut open_findings = Vec::new();
    if has_findings {
        for (path, node) in scan.tree.range("findings/".to_owned()..) {
            let Some(rest) = path.strip_prefix("findings/") else {
                break;
            };
            let Some((cat_dir, entry_path, file_name, source)) =
                check_dated_path(path, rest, node, "findings", &mut faults)
            else {
                continue;
            };
            let _ = file_name;
            total_findings += 1;
            parse_finding_file(
                path,
                cat_dir,
                &entry_path,
                source,
                pieces_ctx.as_ref(),
                &mut open_findings,
                &mut faults,
            );
        }
    }

    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )));
    }

    Ok(ChecksReport {
        contract: CONTRACT,
        categories,
        checks: total_checks,
        findings: total_findings,
        missing_checks,
        without_tool,
        open_findings,
    })
}

/// The checks of a form's fields follow the form: one for each field, in its order. What is
/// checked of the whole work (`whole`) stands anywhere.
fn check_order(category: &str, wanted: &[&str], list: &[ParsedCheck], faults: &mut Vec<String>) {
    let got: Vec<&str> = list
        .iter()
        .map(|c| c.field.as_str())
        .filter(|field| *field != "whole")
        .collect();
    if got == wanted {
        return;
    }
    let lacking: Vec<&str> = wanted
        .iter()
        .filter(|field| !got.contains(field))
        .copied()
        .collect();
    faults.push(if lacking.is_empty() {
        format!("checks/{category}.toml: the checks are not in the order of the form's fields")
    } else {
        format!(
            "checks/{category}.toml: no check for {}",
            lacking.join(", ")
        )
    });
}

fn check_question_and_reason(path: &str, check: &ParsedCheck, faults: &mut Vec<String>) {
    let at = format!("{path}: check {}", check.field);
    let asks = check.ask.as_deref().is_some_and(|a| !a.trim().is_empty());
    if check.who == CheckWho::Code && check.ask.is_some() {
        faults.push(format!("{at}: ask: only for a person or model check"));
    } else if check.who != CheckWho::Code && !asks {
        faults.push(format!("{at}: ask: a person or model check needs one"));
    }
    if let Some(reason) = check.reason.as_deref()
        && !reason.is_empty()
        && !REASONS.contains(&reason)
    {
        faults.push(format!("{at}: reason: unknown reason {reason:?}"));
    }
}

pub(crate) fn parse_checks_file(
    where_str: &str,
    expected_category: &str,
    source: &str,
    faults: &mut Vec<String>,
) -> Vec<ParsedCheck> {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return Vec::new();
        }
    };
    check_allowed(
        where_str,
        &table,
        &["contract", "category", "check"],
        faults,
    );
    need_contract(where_str, &table, faults);
    let category = need_plain_name(where_str, &table, "category", faults);
    if !category.is_empty() && category != expected_category {
        faults.push(format!(
            "{where_str}: category: {category:?} does not match file name {expected_category:?}"
        ));
    }

    let mut out = Vec::new();
    let mut seen_fields = BTreeSet::new();
    for (idx, c) in opt_table_list(where_str, &table, "check", faults)
        .into_iter()
        .enumerate()
    {
        let label = c
            .get("field")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("check[{idx}]"));
        let ctx = format!("{where_str}: check {label}");
        check_allowed(
            &ctx,
            c,
            &[
                "field", "who", "how", "measure", "tool", "ask", "kept", "reason",
            ],
            faults,
        );
        let field = need_str(&ctx, c, "field", faults);
        if !field.is_empty() && field != "whole" && !is_plain_name(&field) {
            faults.push(format!(
                "{ctx}: field: {field:?} must be \"whole\" or a plain name"
            ));
        }
        if !field.is_empty() && field != "whole" && !seen_fields.insert(field.clone()) {
            faults.push(format!("{ctx}: duplicate check for field {field:?}"));
        }
        let who = match c.get("who").and_then(toml::Value::as_str) {
            Some("code") => CheckWho::Code,
            Some("model") => CheckWho::Model,
            Some("person") => CheckWho::Person,
            _ => {
                faults.push(format!("{ctx}: who: must be code, model or person"));
                CheckWho::Person
            }
        };
        let how = need_str(&ctx, c, "how", faults);
        let kept = need_str(&ctx, c, "kept", faults);
        let measure = opt_str(&ctx, c, "measure", faults);
        if who == CheckWho::Code && measure.is_none() {
            faults.push(format!("{ctx}: measure: required when who = \"code\""));
        } else if who != CheckWho::Code && measure.is_some() {
            faults.push(format!("{ctx}: measure: only allowed with who = \"code\""));
        }
        let ask = opt_str(&ctx, c, "ask", faults);
        let tool = opt_allow_empty_str(&ctx, c, "tool", faults);
        let reason = opt_allow_empty_str(&ctx, c, "reason", faults);
        out.push(ParsedCheck {
            field,
            who,
            how,
            measure,
            ask,
            tool,
            kept,
            reason,
        });
    }
    out
}

const STYLE_FIELDS: [&str; 6] = ["intent", "kinds", "pieces", "state", "include", "entries"];

struct PiecesContext {
    categories: BTreeMap<String, Category>,
    dirs: BTreeMap<String, PathBuf>,
    cdse: Option<PathBuf>,
    styles: Option<Catalogue>,
    cds_dir: Option<PathBuf>,
}

impl PiecesContext {
    fn load(p: &Path) -> Result<PiecesContext> {
        let categories = load_categories(p)?;
        let dirs = layout::scan_category_dirs(p, true)?;
        let cdse_path = crate::piece_dir(p, "cdse");
        let cdse = cdse_path.is_dir().then_some(cdse_path);
        let cds_path = crate::piece_dir(p, "cds");
        let cds_dir = cds_path.is_dir().then_some(cds_path.clone());
        let styles = if cds_path.join("styles").is_dir() {
            Some(Catalogue::read(&cds_path.join("styles"))?)
        } else {
            None
        };
        Ok(PiecesContext {
            categories,
            dirs,
            cdse,
            styles,
            cds_dir,
        })
    }
}

fn parse_finding_file(
    where_str: &str,
    expected_category: &str,
    expected_entry_path: &str,
    source: &str,
    pieces: Option<&PiecesContext>,
    open_findings: &mut Vec<OpenFinding>,
    faults: &mut Vec<String>,
) {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return;
        }
    };
    check_allowed(
        where_str,
        &table,
        &[
            "contract", "category", "entry", "commit", "works", "field", "seen", "link", "sure",
            "why", "leads_to",
        ],
        faults,
    );
    need_contract(where_str, &table, faults);
    let category = need_plain_name(where_str, &table, "category", faults);
    if !category.is_empty() && category != expected_category {
        faults.push(format!(
            "{where_str}: category: {category:?} does not match folder {expected_category:?}"
        ));
    }
    let entry_str = need_str(where_str, &table, "entry", faults);
    let parsed_expr = parse_entry_expr(where_str, &entry_str, expected_entry_path, faults);

    let commit = check_full_hash(where_str, &table, "commit", faults);

    let works = opt_str_list(where_str, &table, "works", faults);
    if works.is_empty() || works.iter().any(|w| w.trim().is_empty()) {
        faults.push(format!(
            "{where_str}: works: must be a non-empty array of strings"
        ));
    }

    let field = need_str(where_str, &table, "field", faults);
    if !field.is_empty() && field != "whole" && !is_plain_name(&field) {
        faults.push(format!(
            "{where_str}: field: {field:?} must be \"whole\" or a plain name"
        ));
    }
    let seen = need_str(where_str, &table, "seen", faults);
    let link = match table.get("link").and_then(toml::Value::as_str) {
        Some(
            v @ ("order" | "entry" | "form" | "check" | "generator" | "prompt" | "model" | "outlet"
            | "unknown"),
        ) => v.to_owned(),
        _ => {
            faults.push(format!(
                "{where_str}: link: must be order, entry, form, check, generator, prompt, model, outlet or unknown"
            ));
            String::new()
        }
    };
    let sure = match table.get("sure").and_then(toml::Value::as_str) {
        Some(v @ ("guess" | "likely" | "shown")) => v.to_owned(),
        _ => {
            faults.push(format!("{where_str}: sure: must be guess, likely or shown"));
            String::new()
        }
    };
    let _why = need_str(where_str, &table, "why", faults);
    // Empty while the finding is open; a finding without the key would look like a closed one.
    if !table.contains_key("leads_to") {
        faults.push(format!("{where_str}: leads_to: missing"));
    }
    let leads_to = opt_allow_empty_str(where_str, &table, "leads_to", faults).unwrap_or_default();

    if let Some(ctx) = pieces {
        if category == "style" {
            if let Some(expr) = &parsed_expr {
                check_style_entry_and_commit(
                    where_str,
                    expr,
                    ctx,
                    (!commit.is_empty()).then_some(commit.as_str()),
                    faults,
                );
            }
            check_style_field_name(where_str, "field", &field, faults);
        } else if let Some(cat) =
            lookup_loaded_category(where_str, &ctx.categories, &category, faults)
        {
            if let Some(expr) = &parsed_expr {
                check_entry_exists(where_str, cat, &category, expr, faults);
                if let Some(cat_dir) = ctx.dirs.get(&category)
                    && cat_dir.join(".git").exists()
                    && !commit.is_empty()
                {
                    check_category_entry_commit(
                        where_str, cat_dir, &category, &commit, expr, true, faults,
                    );
                }
            }
            check_field_exists(where_str, "field", cat, &category, &field, faults);
        }
    }

    if leads_to.trim().is_empty() {
        open_findings.push(OpenFinding {
            file: where_str.to_owned(),
            category,
            entry: entry_str,
            field,
            link,
            sure,
            seen,
        });
    }
}

/// Checks `cdsr` (`reviews/<category>/<entry path>/<date>-<name>.toml`), and against `--pieces` if given.
pub fn check_cdsr(dir: &Path, pieces: Option<&Path>) -> Result<ReviewsReport> {
    let scan =
        tree::from_folder_parts(dir, &["README.md", "guide.md", "template.toml", "reviews"])?;
    let mut faults = Vec::new();
    check_root_file(&scan, "README.md", true, &mut faults);
    check_root_file(&scan, "guide.md", true, &mut faults);
    check_root_file(&scan, "template.toml", true, &mut faults);
    check_scan_nodes(&scan, &mut faults);
    if let Some(Node::File(bytes)) = scan.tree.get("template.toml")
        && let Some(src) = shape::utf8("template.toml", bytes, &mut faults)
    {
        check_review_template(src, &mut faults);
    }

    if !scan.dirs.contains("reviews") {
        if matches!(scan.tree.get("reviews"), Some(Node::File(_))) {
            faults.push("reviews: not a folder".to_owned());
        } else if !matches!(scan.tree.get("reviews"), Some(Node::Symlink | Node::Other)) {
            faults.push("reviews/: missing".to_owned());
        }
    }

    let pieces_ctx = pieces.map(PiecesContext::load).transpose()?;

    let mut reviews = 0;
    let mut graduated = BTreeSet::new();
    for (path, node) in scan.tree.range("reviews/".to_owned()..) {
        let Some(rest) = path.strip_prefix("reviews/") else {
            break;
        };
        let Some((cat_dir, entry_path, _file_name, source)) =
            check_dated_path(path, rest, node, "reviews", &mut faults)
        else {
            continue;
        };
        reviews += 1;
        if let Some((cat_name, entry_base)) = parse_review_file(
            path,
            cat_dir,
            &entry_path,
            source,
            pieces_ctx.as_ref(),
            &mut faults,
        ) {
            graduated.insert((cat_name, entry_base));
        }
    }

    let mut unreviewed_entries = Vec::new();
    if let Some(ctx) = &pieces_ctx {
        for (cat_name, cat) in &ctx.categories {
            collect_unreviewed_entries(
                cat_name,
                "",
                &cat.entries,
                &graduated,
                &mut unreviewed_entries,
            );
            collect_unreviewed_entries(
                cat_name,
                "shared/",
                &cat.shared,
                &graduated,
                &mut unreviewed_entries,
            );
        }
        if !unreviewed_entries.is_empty() {
            let names: Vec<String> = unreviewed_entries
                .iter()
                .map(|u| format!("{}/{}", u.category, u.entry))
                .collect();
            faults.push(format!(
                "unreviewed production entries: {}",
                names.join(", ")
            ));
        }
    }

    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )));
    }

    Ok(ReviewsReport {
        contract: CONTRACT,
        reviews,
        unreviewed_entries,
    })
}

/// Returns `(category, entry_path)` pairs that have a valid `decision = "graduate"` review.
pub(crate) fn graduated_entries_in(
    cdsr_dir: &Path,
    pieces: Option<&Path>,
    category_filter: Option<&str>,
) -> Result<BTreeSet<(String, String)>> {
    let scan = tree::from_folder_parts(cdsr_dir, &["reviews"])?;
    let pieces_ctx = pieces.map(PiecesContext::load).transpose()?;
    let mut faults = Vec::new();
    let mut graduated = BTreeSet::new();
    for (path, node) in scan.tree.range("reviews/".to_owned()..) {
        let Some(rest) = path.strip_prefix("reviews/") else {
            break;
        };
        let Some((cat_dir, entry_path, _file_name, source)) =
            check_dated_path(path, rest, node, "reviews", &mut faults)
        else {
            continue;
        };
        if let Some(filter) = category_filter
            && cat_dir != filter
        {
            continue;
        }
        if let Some((cat_name, entry_base)) = parse_review_file(
            path,
            cat_dir,
            &entry_path,
            source,
            pieces_ctx.as_ref(),
            &mut faults,
        ) {
            graduated.insert((cat_name, entry_base));
        }
    }
    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            cdsr_dir.display(),
            faults.join("; ")
        )));
    }
    Ok(graduated)
}

fn collect_unreviewed_entries(
    category: &str,
    prefix: &str,
    nodes: &BTreeMap<String, EntryNode>,
    graduated: &BTreeSet<(String, String)>,
    out: &mut Vec<UnreviewedEntry>,
) {
    for node in nodes.values() {
        let entry = format!("{prefix}{}", node.path);
        if !graduated.contains(&(category.to_owned(), entry.clone())) {
            out.push(UnreviewedEntry {
                category: category.to_owned(),
                entry,
            });
        }
        collect_unreviewed_entries(category, prefix, &node.children, graduated, out);
    }
}

/// Checks every category in `pieces`, `cds/styles`, and `cdse`, `cdsr`, and `cdsq` when present,
/// refusing if any repo has faults or any production entry lacks a graduate review.
pub fn check_family(pieces: &Path) -> Result<FamilyCheckReport> {
    let ctx = PiecesContext::load(pieces)?;
    let cdse_path = crate::piece_dir(pieces, "cdse");
    let trials = if cdse_path.is_dir() {
        check_cdse(&cdse_path, Some(pieces))?.trials
    } else {
        0
    };
    let cdsq_path = crate::piece_dir(pieces, "cdsq");
    let (checks, missing_checks, without_tool, open_findings) = if cdsq_path.is_dir() {
        let r = checks_report(&cdsq_path, Some(pieces), false)?;
        (r.checks, r.missing_checks, r.without_tool, r.open_findings)
    } else {
        (0, Vec::new(), Vec::new(), Vec::new())
    };
    let cdsr_path = crate::piece_dir(pieces, "cdsr");
    let (reviews, unreviewed_entries) = if cdsr_path.is_dir() {
        let r = check_cdsr(&cdsr_path, Some(pieces))?;
        (r.reviews, r.unreviewed_entries)
    } else {
        let empty = BTreeSet::new();
        let mut unrev = Vec::new();
        for (cat_name, cat) in &ctx.categories {
            collect_unreviewed_entries(cat_name, "", &cat.entries, &empty, &mut unrev);
            collect_unreviewed_entries(cat_name, "shared/", &cat.shared, &empty, &mut unrev);
        }
        if !unrev.is_empty() {
            let names: Vec<String> = unrev
                .iter()
                .map(|u| format!("{}/{}", u.category, u.entry))
                .collect();
            return Err(Refusal::invalid(format!(
                "{}: unreviewed production entries: {}",
                pieces.display(),
                names.join(", ")
            )));
        }
        (0, unrev)
    };
    Ok(FamilyCheckReport {
        contract: CONTRACT,
        categories: ctx.categories.len(),
        checks,
        reviews,
        trials,
        missing_checks,
        without_tool,
        open_findings,
        unreviewed_entries,
    })
}

const REVIEW_KEYS: [&str; 10] = [
    "contract", "category", "entry", "trial", "commit", "chosen", "decision", "by", "about",
    "remark",
];
const REMARK_KEYS: [&str; 3] = ["candidate", "field", "note"];
/// What a review may carry besides: the person's exact words, and what was put before them blind
/// (`cdsr/guide.md`). A review written before these existed stays valid, so they are never required;
/// the template shows them all.
const REVIEW_EXTRA: [&str; 2] = ["said", "offer"];
const REMARK_EXTRA: [&str; 1] = ["said"];
const OFFER_KEYS: [&str; 3] = ["label", "media", "line"];

fn check_opt_str(where_str: &str, table: &toml::Table, key: &str, faults: &mut Vec<String>) {
    if table.get(key).is_some_and(|v| !v.is_str()) {
        faults.push(format!("{where_str}: {key}: must be a string"));
    }
}

/// Checks `[[offer]]` and returns the letters that were put before the person.
fn check_offers(
    where_str: &str,
    table: &toml::Table,
    has_trial: bool,
    faults: &mut Vec<String>,
) -> Vec<String> {
    let offers = opt_table_list(where_str, table, "offer", faults);
    if !offers.is_empty() && !has_trial {
        faults.push(format!(
            "{where_str}: offer: a direct correction (trial empty) offers nothing; leave it out"
        ));
    }
    let mut labels: Vec<String> = Vec::new();
    for (idx, offer) in offers.into_iter().enumerate() {
        let ctx = format!("{where_str}: offer[{idx}]");
        check_allowed(&ctx, offer, &OFFER_KEYS, faults);
        let label = need_str(&ctx, offer, "label", faults);
        if !label.is_empty() {
            if !is_candidate_letter(&label) {
                faults.push(format!(
                    "{ctx}: label: {label:?} must be a single lowercase letter"
                ));
            } else if labels.contains(&label) {
                faults.push(format!("{ctx}: label: {label:?} is offered twice"));
            }
        }
        labels.push(label);
        need_str(&ctx, offer, "line", faults);
        check_opt_str(&ctx, offer, "media", faults);
        for key in ["line", "media"] {
            if offer
                .get(key)
                .and_then(toml::Value::as_str)
                .is_some_and(|text| text.contains('\n'))
            {
                faults.push(format!("{ctx}: {key}: must be one line"));
            }
        }
    }
    labels
}

fn check_review_template(source: &str, faults: &mut Vec<String>) {
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("template.toml: not valid TOML: {why}"));
            return;
        }
    };
    need_contract("template.toml", &table, faults);
    let known: Vec<&str> = REVIEW_KEYS.into_iter().chain(REVIEW_EXTRA).collect();
    check_allowed("template.toml", &table, &known, faults);
    for key in known {
        if !table.contains_key(key) {
            faults.push(format!("template.toml: {key}: missing"));
        } else if !matches!(key, "contract" | "remark" | "offer") && !table[key].is_str() {
            faults.push(format!("template.toml: {key}: must be a string"));
        }
    }
    let remark_keys: Vec<&str> = REMARK_KEYS.into_iter().chain(REMARK_EXTRA).collect();
    for (part, keys) in [("remark", &remark_keys[..]), ("offer", &OFFER_KEYS[..])] {
        let list = opt_table_list("template.toml", &table, part, faults);
        let [shown] = list[..] else {
            faults.push(format!(
                "template.toml: {part}: must contain one [[{part}]] table"
            ));
            continue;
        };
        let ctx = format!("template.toml: {part}[0]");
        check_allowed(&ctx, shown, keys, faults);
        for key in keys {
            match shown.get(*key) {
                None => faults.push(format!("{ctx}: {key}: missing")),
                Some(v) if !v.is_str() => faults.push(format!("{ctx}: {key}: must be a string")),
                _ => {}
            }
        }
    }
}

fn parse_review_file(
    where_str: &str,
    expected_category: &str,
    expected_entry_path: &str,
    source: &str,
    pieces: Option<&PiecesContext>,
    faults: &mut Vec<String>,
) -> Option<(String, String)> {
    let before_faults = faults.len();
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return None;
        }
    };
    let known: Vec<&str> = REVIEW_KEYS.into_iter().chain(REVIEW_EXTRA).collect();
    check_allowed(where_str, &table, &known, faults);
    check_opt_str(where_str, &table, "said", faults);
    need_contract(where_str, &table, faults);
    let category = need_plain_name(where_str, &table, "category", faults);
    if !category.is_empty() && category != expected_category {
        faults.push(format!(
            "{where_str}: category: {category:?} does not match folder {expected_category:?}"
        ));
    }

    let entry_str = need_str(where_str, &table, "entry", faults);
    let parsed_expr = parse_entry_expr(where_str, &entry_str, expected_entry_path, faults);
    if let Some(expr) = &parsed_expr
        && std::iter::once(&expr.path)
            .chain(&expr.shared)
            .any(|path| path.iter().skip(1).any(|segment| segment == "examples"))
    {
        faults.push(format!(
            "{where_str}: entry: {entry_str:?}: examples is no sublevel"
        ));
    }

    let trial = match table.get("trial") {
        None => {
            faults.push(format!("{where_str}: trial: missing"));
            String::new()
        }
        Some(toml::Value::String(s)) => s.clone(),
        Some(_) => {
            faults.push(format!("{where_str}: trial: must be a string"));
            String::new()
        }
    };
    let chosen = match table.get("chosen") {
        Some(toml::Value::String(s)) => s.clone(),
        Some(_) => {
            faults.push(format!("{where_str}: chosen: must be a string"));
            String::new()
        }
        None => {
            faults.push(format!("{where_str}: chosen: missing"));
            String::new()
        }
    };

    let decision = match table.get("decision").and_then(toml::Value::as_str) {
        Some(v @ ("graduate" | "again" | "rest")) => v,
        _ => {
            faults.push(format!(
                "{where_str}: decision: must be graduate, again or rest"
            ));
            ""
        }
    };
    let has_trial = !trial.is_empty();
    if !has_trial {
        if !decision.is_empty() && decision != "graduate" {
            faults.push(format!(
                "{where_str}: decision: must be \"graduate\" when trial is empty"
            ));
        }
        if !chosen.is_empty() {
            faults.push(format!(
                "{where_str}: chosen: must be empty when trial is empty"
            ));
        }
    } else if decision == "graduate" {
        if !is_candidate_letter(&chosen) {
            faults.push(format!(
                "{where_str}: chosen: {chosen:?} must be a single lowercase letter for decision \"graduate\""
            ));
        }
    } else if matches!(decision, "again" | "rest") && !chosen.is_empty() {
        faults.push(format!(
            "{where_str}: chosen: must be empty when decision is {decision:?}"
        ));
    }

    let commit = check_full_hash(where_str, &table, "commit", faults);
    let cdse_dir = pieces.and_then(|p| p.cdse.as_deref());
    let trials_dir = cdse_dir.map(|p| p.join("trials")).filter(|p| p.is_dir());
    if has_trial {
        let segs: Vec<&str> = trial.split('/').collect();
        if segs.len() != 2 || segs.iter().any(|s| !is_plain_name(s)) {
            faults.push(format!(
                "{where_str}: trial: {trial:?} must be <category>/<name>"
            ));
        } else if !category.is_empty() && segs[0] != category {
            faults.push(format!(
                "{where_str}: trial: category {:?} does not match {category:?}",
                segs[0]
            ));
        } else {
            if let Some(trials) = trials_dir.as_deref() {
                let candidate_dir = segs.iter().fold(trials.to_path_buf(), |acc, s| acc.join(s));
                if !candidate_dir.is_dir() {
                    faults.push(format!(
                        "{where_str}: trial: {trial:?} does not exist in cdse/trials"
                    ));
                } else if decision == "graduate"
                    && is_candidate_letter(&chosen)
                    && !candidate_dir
                        .join("candidates")
                        .join(&chosen)
                        .join("entry.toml")
                        .is_file()
                {
                    faults.push(format!(
                        "{where_str}: chosen: candidate {chosen:?} does not exist in cdse/trials/{trial}"
                    ));
                }
            }
            if let Some(cdse) = cdse_dir
                && cdse.join(".git").exists()
                && !commit.is_empty()
            {
                let made_path = format!("trials/{trial}/made.toml");
                match git::commit_has_path(cdse, &commit, &made_path) {
                    Ok(true) => {}
                    Ok(false) => faults.push(format!(
                        "{where_str}: commit: {commit:?} does not hold trial {trial:?} in cdse"
                    )),
                    Err(err) => faults.push(format!("{where_str}: commit: {}", err.reason)),
                }
                if decision == "graduate" && is_candidate_letter(&chosen) {
                    let cand_entry = format!("trials/{trial}/candidates/{chosen}/entry.toml");
                    match git::commit_has_path(cdse, &commit, &cand_entry) {
                        Ok(true) => {}
                        Ok(false) => faults.push(format!(
                            "{where_str}: commit: {commit:?} does not hold candidate {chosen:?} of {trial:?} in cdse"
                        )),
                        Err(err) => faults.push(format!("{where_str}: commit: {}", err.reason)),
                    }
                }
            }
        }
    } else if let (Some(ctx), Some(expr)) = (pieces, &parsed_expr) {
        if category == "style" {
            if !commit.is_empty() {
                check_style_entry_and_commit(where_str, expr, ctx, Some(&commit), faults);
            }
        } else if let Some(cat_dir) = ctx.dirs.get(&category)
            && cat_dir.join(".git").exists()
            && !commit.is_empty()
        {
            check_category_entry_commit(
                where_str, cat_dir, &category, &commit, expr, false, faults,
            );
        }
    }

    match table.get("by").and_then(toml::Value::as_str) {
        Some("person") => {}
        _ => faults.push(format!("{where_str}: by: must be \"person\"")),
    }
    let _about = need_str(where_str, &table, "about", faults);

    let cat = if let Some(ctx) = pieces {
        if category == "style" {
            if let Some(expr) = &parsed_expr {
                check_style_entry_and_commit(where_str, expr, ctx, None, faults);
            }
            None
        } else {
            let cat = lookup_loaded_category(where_str, &ctx.categories, &category, faults);
            if decision == "graduate"
                && let (Some(cat), Some(expr)) = (cat, &parsed_expr)
            {
                check_entry_exists(where_str, cat, &category, expr, faults);
            }
            cat
        }
    } else {
        None
    };

    let offered = check_offers(where_str, &table, has_trial, faults);
    if !offered.is_empty() && !chosen.is_empty() && !offered.contains(&chosen) {
        faults.push(format!(
            "{where_str}: chosen: {chosen:?} was not among the offered candidates"
        ));
    }

    let remarks = opt_table_list(where_str, &table, "remark", faults);
    if decision == "again" && remarks.is_empty() {
        faults.push(format!(
            "{where_str}: remark: decision \"again\" needs at least one [[remark]]"
        ));
    }
    for (idx, r) in remarks.into_iter().enumerate() {
        let label = r
            .get("field")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("remark[{idx}]"));
        let ctx = format!("{where_str}: remark {label}");
        let known: Vec<&str> = REMARK_KEYS.into_iter().chain(REMARK_EXTRA).collect();
        check_allowed(&ctx, r, &known, faults);
        check_opt_str(&ctx, r, "said", faults);
        match r.get("candidate") {
            None => faults.push(format!("{ctx}: candidate: missing")),
            Some(toml::Value::String(s)) => {
                if s.is_empty() {
                    if has_trial {
                        faults.push(format!("{ctx}: candidate: empty"));
                    }
                } else if s != "all" && !is_candidate_letter(s) {
                    faults.push(format!(
                        "{ctx}: candidate: {s:?} must be a lowercase letter or \"all\""
                    ));
                } else if s != "all" && !offered.is_empty() && !offered.contains(s) {
                    faults.push(format!(
                        "{ctx}: candidate: {s:?} was not among the offered candidates"
                    ));
                }
            }
            Some(_) => faults.push(format!("{ctx}: candidate: must be a string")),
        }
        let field = need_str(&ctx, r, "field", faults);
        if !field.is_empty() && field != "whole" && !is_plain_name(&field) {
            faults.push(format!(
                "{ctx}: field: {field:?} must be \"whole\" or a plain name"
            ));
        }
        if category == "style" {
            if pieces.is_some() {
                check_style_field_name(&ctx, "field", &field, faults);
            }
        } else if let Some(cat) = cat {
            check_field_exists(&ctx, "field", cat, &category, &field, faults);
        }
        let _note = need_str(&ctx, r, "note", faults);
    }
    if faults.len() == before_faults && decision == "graduate" && !category.is_empty() {
        parsed_expr.map(|expr| (category, expr.path.join("/")))
    } else {
        None
    }
}

fn check_dated_path<'a>(
    path: &'a str,
    rest: &'a str,
    node: &'a Node,
    top: &str,
    faults: &mut Vec<String>,
) -> Option<(&'a str, String, &'a str, &'a str)> {
    let file_name = rest.rsplit('/').next().unwrap_or_default();
    if file_name == "README.md" || IGNORED.contains(&file_name) {
        return None;
    }
    let Node::File(bytes) = node else {
        return None;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    if segments.len() < 3 {
        faults.push(format!(
            "{path}: expected {top}/<category>/<entry path>/<date>-<name>.toml"
        ));
        return None;
    }
    let cat_dir = segments[0];
    let entry_path_parts = &segments[1..segments.len() - 1];
    if !is_plain_name(cat_dir) {
        faults.push(format!(
            "{path}: category {cat_dir:?} is not lowercase/digits/hyphens"
        ));
    }
    for seg in entry_path_parts {
        if !is_plain_name(seg) {
            faults.push(format!(
                "{path}: entry segment {seg:?} is not lowercase/digits/hyphens"
            ));
        }
    }
    let Some(stem) = file_name.strip_suffix(".toml") else {
        faults.push(format!("{path}: files must end in .toml"));
        return None;
    };
    if !is_review_stem(stem) {
        faults.push(format!(
            "{path}: file name must be <YYYY>-<MM>-<DD>-<name>.toml"
        ));
    }
    let source = shape::utf8(path, bytes, faults)?;
    Some((cat_dir, entry_path_parts.join("/"), file_name, source))
}

fn parse_entry_expr(
    where_str: &str,
    entry_str: &str,
    expected_entry_path: &str,
    faults: &mut Vec<String>,
) -> Option<layout::Expr> {
    if entry_str.is_empty() {
        return None;
    }
    match layout::parse_expr(entry_str) {
        Ok(expr) => {
            if expr.path.join("/") != expected_entry_path {
                faults.push(format!(
                    "{where_str}: entry: path {:?} does not match folder {expected_entry_path:?}",
                    expr.path.join("/")
                ));
            }
            Some(expr)
        }
        Err(err) => {
            faults.push(format!("{where_str}: entry: {}", err.reason));
            None
        }
    }
}

fn check_full_hash(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> String {
    let commit = need_str(where_str, table, key, faults);
    let valid_hex = (commit.len() == 40 || commit.len() == 64)
        && commit
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !commit.is_empty() && !valid_hex {
        faults.push(format!(
            "{where_str}: {key}: must be a full lowercase hex commit hash"
        ));
    }
    commit
}

fn entry_git_path(segs: &[String]) -> String {
    if segs.len() >= 2 && segs[0] == "shared" {
        format!("shared/{}", segs[1..].join("/"))
    } else {
        format!("entries/{}", segs.join("/"))
    }
}

fn check_category_entry_commit(
    where_str: &str,
    cat_dir: &Path,
    category: &str,
    commit: &str,
    expr: &layout::Expr,
    check_shared: bool,
    faults: &mut Vec<String>,
) {
    let entry_toml = format!("{}/entry.toml", entry_git_path(&expr.path));
    match git::commit_has_path(cat_dir, commit, &entry_toml) {
        Ok(true) => {}
        Ok(false) => faults.push(format!(
            "{where_str}: commit: {commit:?} does not hold {:?} in {category}",
            expr.path.join("/")
        )),
        Err(err) => faults.push(format!("{where_str}: commit: {}", err.reason)),
    }
    if check_shared {
        for s in &expr.shared {
            let shared_toml = format!("shared/{}/entry.toml", s.join("/"));
            match git::commit_has_path(cat_dir, commit, &shared_toml) {
                Ok(true) => {}
                Ok(false) => faults.push(format!(
                    "{where_str}: commit: {commit:?} does not hold shared {:?} in {category}",
                    s.join("/")
                )),
                Err(err) => faults.push(format!("{where_str}: commit: {}", err.reason)),
            }
        }
    }
}

fn check_style_entry_and_commit(
    where_str: &str,
    expr: &layout::Expr,
    ctx: &PiecesContext,
    commit: Option<&str>,
    faults: &mut Vec<String>,
) {
    if expr.path.len() != 1 || !expr.shared.is_empty() {
        faults.push(format!(
            "{where_str}: entry: style entry {:?} must be a single style name",
            expr.path.join("/")
        ));
        return;
    }
    let id = &expr.path[0];
    if let Some(catalogue) = &ctx.styles {
        if !catalogue.contains(id) {
            faults.push(format!("{where_str}: entry: unknown style {id:?}"));
        }
    } else if commit.is_none() {
        faults.push(format!(
            "{where_str}: entry: cannot verify style {id:?} without cds/styles"
        ));
    }
    if let Some(c) = commit
        && let Some(cds_dir) = &ctx.cds_dir
        && cds_dir.join(".git").exists()
    {
        let style_path = format!("styles/{id}.toml");
        match git::commit_has_path(cds_dir, c, &style_path) {
            Ok(true) => {}
            Ok(false) => faults.push(format!(
                "{where_str}: commit: {c:?} does not hold style {id:?} in cds"
            )),
            Err(err) => faults.push(format!("{where_str}: commit: {}", err.reason)),
        }
    }
}

fn check_style_field_name(where_str: &str, key: &str, field: &str, faults: &mut Vec<String>) {
    if field.is_empty() || field == "whole" || STYLE_FIELDS.contains(&field) {
        return;
    }
    faults.push(format!(
        "{where_str}: {key}: {field:?} is not a field of a style"
    ));
}

fn lookup_loaded_category<'a>(
    where_str: &str,
    map: &'a BTreeMap<String, Category>,
    category: &str,
    faults: &mut Vec<String>,
) -> Option<&'a Category> {
    if category.is_empty() {
        return None;
    }
    let found = map.get(category);
    if found.is_none() {
        faults.push(format!(
            "{where_str}: category: unknown category {category:?}"
        ));
    }
    found
}

fn check_entry_exists(
    where_str: &str,
    cat: &Category,
    category: &str,
    expr: &layout::Expr,
    faults: &mut Vec<String>,
) {
    let is_shared = expr.path.len() >= 2
        && expr.path[0] == "shared"
        && exact_entry_exists(&cat.shared, &expr.path[1..]);
    if !exact_entry_exists(&cat.entries, &expr.path) && !is_shared {
        faults.push(format!(
            "{where_str}: entry: {:?} does not exist in {category}",
            expr.path.join("/")
        ));
    }
    for s in &expr.shared {
        if !exact_entry_exists(&cat.shared, s) {
            faults.push(format!(
                "{where_str}: entry: shared {:?} does not exist in {category}",
                s.join("/")
            ));
        }
    }
}

fn check_field_exists(
    where_str: &str,
    key: &str,
    cat: &Category,
    category: &str,
    field: &str,
    faults: &mut Vec<String>,
) {
    if field.is_empty() || field == "whole" {
        return;
    }
    let exists = cat
        .form
        .field
        .iter()
        .chain(&cat.form.part_field)
        .any(|d: &FieldDef| d.id == field);
    if !exists {
        faults.push(format!(
            "{where_str}: {key}: {field:?} is not in {category}/form.toml"
        ));
    }
}

fn exact_entry_exists(roots: &BTreeMap<String, EntryNode>, path: &[String]) -> bool {
    let Some(first) = path.first() else {
        return false;
    };
    let Some(mut cur) = roots.get(first) else {
        return false;
    };
    for seg in &path[1..] {
        let Some(next) = cur.children.get(seg) else {
            return false;
        };
        cur = next;
    }
    true
}

fn check_root_file(scan: &Scan, name: &str, required: bool, faults: &mut Vec<String>) {
    match scan.tree.get(name) {
        Some(Node::File(bytes)) => {
            shape::utf8(name, bytes, faults);
        }
        Some(Node::Symlink) => faults.push(format!("{name}: a symbolic link")),
        Some(Node::Other) => faults.push(format!("{name}: not a plain file")),
        None if required => faults.push(format!("{name}: missing")),
        None => {}
    }
}

fn check_optional_dir(scan: &Scan, folder: &str, faults: &mut Vec<String>) -> bool {
    if scan.dirs.contains(folder) {
        return true;
    }
    if matches!(scan.tree.get(folder), Some(Node::File(_))) {
        faults.push(format!("{folder}: not a folder"));
    }
    false
}

fn check_scan_nodes(scan: &Scan, faults: &mut Vec<String>) {
    for (path, node) in &scan.tree {
        match node {
            Node::File(_) => {}
            Node::Symlink => faults.push(format!("{path}: a symbolic link")),
            Node::Other => faults.push(format!("{path}: not a plain file")),
        }
    }
}

fn opt_allow_empty_str(
    where_str: &str,
    table: &toml::Table,
    key: &str,
    faults: &mut Vec<String>,
) -> Option<String> {
    match table.get(key) {
        None => None,
        Some(toml::Value::String(s)) => Some(s.clone()),
        Some(_) => {
            faults.push(format!("{where_str}: {key}: must be a string"));
            None
        }
    }
}

fn is_review_stem(stem: &str) -> bool {
    let bytes = stem.as_bytes();
    if bytes.len() < 12 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(|b| b.is_ascii_digit());
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let year: u32 = stem[0..4].parse().unwrap_or(0);
    let month: u8 = stem[5..7].parse().unwrap_or(0);
    let day: u8 = stem[8..10].parse().unwrap_or(0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if leap { 29 } else { 28 }
        }
        _ => return false,
    };
    (1..=max_day).contains(&day) && is_plain_name(&stem[11..])
}

fn load_categories(pieces: &Path) -> Result<BTreeMap<String, Category>> {
    let dirs = layout::scan_category_dirs(pieces, true)?;
    let mut out = BTreeMap::new();
    for (name, dir) in dirs {
        out.insert(name, layout::read_folder(&dir)?);
    }
    Ok(out)
}

const GENERIC_BY: [&str; 13] = [
    "person", "owner", "model", "writer", "editor", "designer", "session", "date", "prompt",
    "hash", "sha256", "program", "version",
];
const TRIAL_ITEMS: [&str; 4] = ["brief.md", "learned.md", "made.toml", "candidates"];

/// Checks `cdse` (`trials/<category>/<name>/`), and against `--pieces` if given.
pub fn check_cdse(dir: &Path, pieces: Option<&Path>) -> Result<TrialsReport> {
    let scan = tree::from_folder_parts(dir, &["README.md", "guide.md", "trials"])?;
    let mut faults = Vec::new();
    check_root_file(&scan, "README.md", true, &mut faults);
    check_root_file(&scan, "guide.md", true, &mut faults);
    check_scan_nodes(&scan, &mut faults);
    if !scan.tree.contains_key("trials/README.md") {
        faults.push("trials/README.md: missing".to_owned());
    }
    // Looked for and not read: studies/ holds whatever a study needs, and large files.
    if !dir.join("studies/README.md").is_file() {
        faults.push("studies/README.md: missing".to_owned());
    }

    if !scan.dirs.contains("trials") {
        if matches!(scan.tree.get("trials"), Some(Node::File(_))) {
            faults.push("trials: not a folder".to_owned());
        } else if !matches!(scan.tree.get("trials"), Some(Node::Symlink | Node::Other)) {
            faults.push("trials/: missing".to_owned());
        }
    }

    let loaded = match pieces {
        Some(p) => Some(load_categories(p)?),
        None => None,
    };

    for (path, node) in scan.tree.range("trials/".to_owned()..) {
        let Some(rest) = path.strip_prefix("trials/") else {
            break;
        };
        if !rest.contains('/')
            && matches!(node, Node::File(_))
            && rest != "README.md"
            && !IGNORED.contains(&rest)
        {
            faults.push(format!("{path}: unexpected file in trials/"));
        }
    }

    let mut trials = 0;
    let mut candidates = 0;
    for cat_name in layout::direct_child_dirs(&scan, "trials/") {
        let cat_prefix = format!("trials/{cat_name}/");
        if !is_plain_name(&cat_name) {
            faults.push(format!(
                "trials/{cat_name}: name is not lowercase/digits/hyphens"
            ));
        }
        let form = loaded.as_ref().and_then(|map| {
            let found = map.get(&cat_name);
            if found.is_none() {
                faults.push(format!("trials/{cat_name}: unknown category {cat_name:?}"));
            }
            found.map(|c| &c.form)
        });
        for (path, node) in scan.tree.range(cat_prefix.clone()..) {
            let Some(rest) = path.strip_prefix(&cat_prefix) else {
                break;
            };
            if !rest.contains('/')
                && matches!(node, Node::File(_))
                && rest != "README.md"
                && !IGNORED.contains(&rest)
            {
                faults.push(format!("{path}: unexpected file in trials/{cat_name}/"));
            }
        }
        for trial_name in layout::direct_child_dirs(&scan, &cat_prefix) {
            trials += 1;
            candidates += check_trial_dir(&scan, &cat_prefix, &trial_name, form, &mut faults);
        }
    }

    if !faults.is_empty() {
        return Err(Refusal::invalid(format!(
            "{}: {}",
            dir.display(),
            faults.join("; ")
        )));
    }

    Ok(TrialsReport {
        contract: CONTRACT,
        trials,
        candidates,
    })
}

fn check_trial_dir(
    scan: &Scan,
    cat_prefix: &str,
    trial_name: &str,
    form: Option<&crate::layout::Form>,
    faults: &mut Vec<String>,
) -> usize {
    let base = format!("{cat_prefix}{trial_name}");
    if !is_plain_name(trial_name) {
        faults.push(format!("{base}: name is not lowercase/digits/hyphens"));
    }
    let prefix = format!("{base}/");

    // Check unexpected direct items inside the trial directory.
    for (path, node) in scan.tree.range(prefix.clone()..) {
        let Some(rest) = path.strip_prefix(&prefix) else {
            break;
        };
        if !rest.contains('/')
            && matches!(node, Node::File(_))
            && !TRIAL_ITEMS.contains(&rest)
            && !IGNORED.contains(&rest)
        {
            faults.push(format!("{base}: unexpected item {rest}"));
        }
    }
    for sub in layout::direct_child_dirs(scan, &prefix) {
        if sub != "candidates" {
            faults.push(format!("{base}: unexpected item {sub}"));
        }
    }

    let brief_path = format!("{base}/brief.md");
    let brief_text = read_non_empty_trial_file(scan, &brief_path, faults);

    let learned_path = format!("{base}/learned.md");
    if let Some(learned) = read_non_empty_trial_file(scan, &learned_path, faults) {
        let mut lines = learned.lines();
        let l1 = lines.next().unwrap_or("").trim();
        let l2 = lines.next().unwrap_or("").trim();
        if l1.is_empty() || l2.is_empty() {
            faults.push(format!(
                "{learned_path}: first two lines must both be non-empty"
            ));
        }
    }

    let made_path = format!("{base}/made.toml");
    let (made_ids, requests, writers) = match scan.tree.get(&made_path) {
        Some(Node::File(bytes)) => match shape::utf8(&made_path, bytes, faults) {
            Some(src) => parse_made_toml(&made_path, src, faults),
            None => (BTreeSet::new(), Vec::new(), Vec::new()),
        },
        Some(Node::Symlink | Node::Other) => (BTreeSet::new(), Vec::new(), Vec::new()),
        None => {
            faults.push(format!("{made_path}: missing"));
            (BTreeSet::new(), Vec::new(), Vec::new())
        }
    };

    let cands_dir = format!("{base}/candidates");
    let cands_prefix = format!("{base}/candidates/");
    let mut cand_dirs = BTreeSet::new();
    if !scan.dirs.contains(&cands_dir) {
        if matches!(scan.tree.get(&cands_dir), Some(Node::File(_))) {
            faults.push(format!("{cands_dir}: not a folder"));
        } else if !matches!(scan.tree.get(&cands_dir), Some(Node::Symlink | Node::Other)) {
            faults.push(format!("{cands_dir}/: missing"));
        }
    } else {
        for (path, node) in scan.tree.range(cands_prefix.clone()..) {
            let Some(rest) = path.strip_prefix(&cands_prefix) else {
                break;
            };
            if !rest.contains('/') && matches!(node, Node::File(_)) && !IGNORED.contains(&rest) {
                faults.push(format!("{path}: unexpected file in candidates/"));
            }
        }
        for cid in layout::direct_child_dirs(scan, &cands_prefix) {
            if !is_candidate_letter(&cid) {
                faults.push(format!(
                    "{cands_prefix}{cid}: candidate folder must be one lowercase letter"
                ));
            }
            cand_dirs.insert(cid.clone());
            let candidate =
                layout::parse_entry_subtree(scan, &cands_prefix, &cid, "", form, false, faults);
            if let (Some(candidate), Some(form)) = (candidate, form) {
                files::check_names([&candidate], form, faults);
            }
        }
        for cid in made_ids.difference(&cand_dirs) {
            faults.push(format!(
                "{base}: made.toml lists candidate {cid:?} with no folder"
            ));
        }
        for cid in cand_dirs.difference(&made_ids) {
            faults.push(format!(
                "{base}: candidates/{cid} is missing from made.toml"
            ));
        }
    }

    // The person reads the brief before choosing: it must not tell who made what.
    if let Some(brief) = brief_text {
        check_blindness(&brief_path, &brief, &requests, &writers, false, faults);
    }
    for (path, node) in scan.tree.range(cands_prefix.clone()..) {
        let Some(cand_rel) = path.strip_prefix(&cands_prefix) else {
            break;
        };
        check_blindness(path, cand_rel, &requests, &writers, true, faults);
        if !(path.ends_with(".md") || path.ends_with(".toml")) {
            continue;
        }
        if let Node::File(bytes) = node
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            check_blindness(path, text, &requests, &writers, true, faults);
        }
    }
    cand_dirs.len()
}

fn read_non_empty_trial_file(scan: &Scan, path: &str, faults: &mut Vec<String>) -> Option<String> {
    match scan.tree.get(path) {
        Some(Node::File(bytes)) => {
            let text = shape::utf8(path, bytes, faults)?;
            if text.trim().is_empty() {
                faults.push(format!("{path}: empty"));
                None
            } else {
                Some(text.to_owned())
            }
        }
        Some(Node::Symlink | Node::Other) => None,
        None => {
            faults.push(format!("{path}: missing"));
            None
        }
    }
}

fn parse_made_toml(
    where_str: &str,
    source: &str,
    faults: &mut Vec<String>,
) -> (BTreeSet<String>, Vec<String>, Vec<String>) {
    let mut ids = BTreeSet::new();
    let mut requests = Vec::new();
    let mut writers = Vec::new();
    let table: toml::Table = match source.parse() {
        Ok(t) => t,
        Err(e) => {
            let why = e.message().lines().next().unwrap_or_default();
            faults.push(format!("{where_str}: not valid TOML: {why}"));
            return (ids, requests, writers);
        }
    };
    check_allowed(where_str, &table, &["contract", "candidate"], faults);
    need_contract(where_str, &table, faults);
    let cands = opt_table_list(where_str, &table, "candidate", faults);
    if cands.is_empty() {
        faults.push(format!(
            "{where_str}: candidate: must be a non-empty array of tables"
        ));
        return (ids, requests, writers);
    }
    for (idx, c) in cands.into_iter().enumerate() {
        let label = c
            .get("id")
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("candidate[{idx}]"));
        let ctx = format!("{where_str}: candidate {label}");
        check_allowed(&ctx, c, &["id", "request", "by", "from"], faults);
        let id = need_str(&ctx, c, "id", faults);
        if !id.is_empty() {
            if !is_candidate_letter(&id) {
                faults.push(format!("{ctx}: id: {id:?} must be one lowercase letter"));
            } else if !ids.insert(id.clone()) {
                faults.push(format!("{ctx}: duplicate candidate id {id:?}"));
            }
        }
        let req = opt_allow_empty_str(&ctx, c, "request", faults).unwrap_or_default();
        let by = opt_allow_empty_str(&ctx, c, "by", faults).unwrap_or_default();
        if req.trim().is_empty() && by.trim().is_empty() {
            faults.push(format!("{ctx}: set request or by"));
        }
        if !req.trim().is_empty() {
            requests.push(req.trim().to_owned());
        }
        if !by.trim().is_empty() {
            writers.push(by.trim().to_owned());
        }
        check_made_from(&ctx, c, faults);
    }
    (ids, requests, writers)
}

fn check_made_from(ctx: &str, table: &toml::Table, faults: &mut Vec<String>) {
    let Some(val) = table.get("from") else {
        return;
    };
    match val {
        toml::Value::String(s) => {
            let trimmed = s.trim();
            if !trimmed.is_empty() && !is_trial_from_path(trimmed) {
                faults.push(format!("{ctx}: from: invalid reference {s:?}"));
            }
        }
        toml::Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let Some(t) = item.as_table() else {
                    faults.push(format!("{ctx}: from[{idx}]: must be a table"));
                    continue;
                };
                let fctx = format!("{ctx}: from[{idx}]");
                check_allowed(&fctx, t, &["entry", "takes"], faults);
                let entry = need_str(&fctx, t, "entry", faults);
                if !entry.is_empty() && !is_trial_from_path(&entry) {
                    faults.push(format!("{fctx}: entry: invalid reference {entry:?}"));
                }
                let _takes = need_str(&fctx, t, "takes", faults);
            }
        }
        _ => faults.push(format!("{ctx}: from: must be a string or list of tables")),
    }
}

fn is_trial_from_path(path: &str) -> bool {
    let segs: Vec<&str> = path.split('/').collect();
    segs.len() >= 2 && segs.iter().all(|s| is_plain_name(s))
}

fn is_candidate_letter(s: &str) -> bool {
    s.len() == 1 && s.bytes().all(|b| b.is_ascii_lowercase())
}

fn check_blindness(
    path: &str,
    text: &str,
    requests: &[String],
    writers: &[String],
    in_candidates: bool,
    faults: &mut Vec<String>,
) {
    for req in requests {
        if req.len() >= 4 && contains_token(text, req) {
            faults.push(format!(
                "{path}: request id {req:?} must not appear outside made.toml"
            ));
        }
    }
    for tok in writer_tokens(writers) {
        if contains_token(text, &tok) {
            faults.push(if in_candidates {
                format!("{path}: writer {tok:?} must not appear inside candidates/")
            } else {
                format!("{path}: writer {tok:?} of a candidate is named: the choice is not blind")
            });
        }
    }
    // A brief may name a model it is about; a candidate may not.
    if in_candidates && let Some(model) = find_model_name(text) {
        faults.push(format!(
            "{path}: model name {model:?} must not appear inside candidates/"
        ));
    }
}

fn writer_tokens(writers: &[String]) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    for raw in writers {
        let whole = raw.trim();
        let whole_lower = whole.to_ascii_lowercase();
        if whole.len() >= 3 && !GENERIC_BY.contains(&whole_lower.as_str()) {
            tokens.insert(whole.to_owned());
        }
        for part in
            whole.split(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | ';' | '/' | ':'))
        {
            let tok = part.trim_matches(|c| matches!(c, '`' | '\'' | '"'));
            let lower = tok.to_ascii_lowercase();
            if tok.len() >= 4
                && !GENERIC_BY.contains(&lower.as_str())
                && !is_iso_date(tok)
                && !is_version_num(&lower)
            {
                tokens.insert(tok.to_owned());
            }
        }
    }
    tokens
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

fn is_version_num(s: &str) -> bool {
    let rest = s.strip_prefix('v').unwrap_or(s);
    !rest.is_empty()
        && rest
            .split('.')
            .all(|seg| !seg.is_empty() && seg.bytes().all(|c| c.is_ascii_digit()))
}

fn find_model_name(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let is_ident_ext = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    for (i, ch) in lower.char_indices() {
        if !ch.is_ascii_alphanumeric() || (i > 0 && is_word(bytes[i - 1])) {
            continue;
        }
        let rest = &lower[i..];
        for bare in ["anthropic", "openai", "chatgpt"] {
            if let Some(after) = rest.strip_prefix(bare)
                && after.as_bytes().first().is_none_or(|&b| !is_word(b))
            {
                return Some(text[i..i + bare.len()].to_owned());
            }
        }
        let prefix_len = if let Some(after_claude) = rest.strip_prefix("claude-") {
            if after_claude
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_digit)
            {
                Some(8)
            } else if let Some(family) = ["opus-", "sonnet-", "haiku-"]
                .into_iter()
                .find(|fam| after_claude.starts_with(fam))
                && after_claude
                    .as_bytes()
                    .get(family.len())
                    .is_some_and(|b| is_ident_ext(*b))
            {
                Some(7 + family.len() + 1)
            } else {
                None
            }
        } else if rest.starts_with("gemini-")
            && rest.as_bytes().get(7).is_some_and(u8::is_ascii_digit)
        {
            Some(8)
        } else if (rest.starts_with("gpt-")
            && matches!(rest.as_bytes().get(4), Some(b'3' | b'4' | b'5' | b'o')))
            || (rest.starts_with("qwen") && rest.as_bytes().get(4).is_some_and(u8::is_ascii_digit))
        {
            Some(5)
        } else if rest.starts_with("llama-")
            && rest.as_bytes().get(6).is_some_and(u8::is_ascii_digit)
        {
            Some(7)
        } else if rest.starts_with("llama")
            && rest.as_bytes().get(5).is_some_and(u8::is_ascii_digit)
        {
            Some(6)
        } else if rest.starts_with("deepseek-")
            && rest.as_bytes().get(9).is_some_and(|b| is_ident_ext(*b))
        {
            Some(10)
        } else if (rest.starts_with("mistral-")
            && rest.as_bytes().get(8).is_some_and(u8::is_ascii_digit))
            || (rest.starts_with("mixtral-")
                && rest.as_bytes().get(8).is_some_and(|b| is_ident_ext(*b)))
        {
            Some(9)
        } else {
            None
        };
        if let Some(start_end) = prefix_len {
            let mut end = start_end;
            while end < rest.len() && is_ident_ext(rest.as_bytes()[end]) {
                end += 1;
            }
            while end > start_end && matches!(rest.as_bytes()[end - 1], b'.' | b'-') {
                end -= 1;
            }
            if rest.as_bytes().get(end).is_none_or(|&b| !is_word(b)) {
                return Some(text[i..i + end].to_owned());
            }
        }
        for o_prefix in ["o1-", "o3-", "o4-"] {
            if let Some(after) = rest.strip_prefix(o_prefix) {
                for tier in ["mini", "preview", "pro"] {
                    if let Some(tail) = after.strip_prefix(tier)
                        && tail.as_bytes().first().is_none_or(|&b| !is_word(b))
                    {
                        let len = o_prefix.len() + tier.len();
                        return Some(text[i..i + len].to_owned());
                    }
                }
            }
        }
    }
    None
}

fn contains_token(haystack: &str, needle: &str) -> bool {
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    let mut start = 0;
    while let Some(pos) = h[start..].find(&n) {
        let abs = start + pos;
        let before_ok = abs == 0 || !is_word(h.as_bytes()[abs - 1]);
        let after_idx = abs + n.len();
        let after_ok = after_idx == h.len() || !is_word(h.as_bytes()[after_idx]);
        if before_ok && after_ok {
            return true;
        }
        start = abs + h[abs..].chars().next().map_or(1, char::len_utf8);
    }
    false
}
