//! The command line. A refusal is printed on stderr as RFC 9457 problem
//! details and the exit code is 1.

#![forbid(unsafe_code)]

use cds::layers::Above;
use cds::styles::Catalogue;
use cds::{
    Refusal, Result, checks, door, layers, layout, loading, loop_check, pull, schema, shape,
};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  cds check [<dir>] [--styles <dir>] [--pieces <dir>]
  cds pull [--pieces <dir>] [--from <address>]
  cds pieces
  cds show <category> <entry> [--pieces <dir>] [--json]
  cds list [<category>] [--pieces <dir>] [--trials] [--json]
  cds door --kind <kind> [--style <style>] [--preset <preset>] [--entry <category>=<path>]...
           [--pieces <dir>] [--client <dir>] [--campaign <dir or file>] [--document <file>]
           [--files <empty dir>]
  cds checks --kind <kind> [the options of cds door] [--json]
  cds loading --cdsa <dir> [--check [--pieces <dir>]]
  cds schema <dir> [--check]
  cds --version";

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1).collect()) {
        Ok(out) => {
            // One line, and only on success: after a refusal stderr is the problem details alone.
            let passed = layout::passed_over();
            if !passed.is_empty() {
                let _ = writeln!(
                    std::io::stderr(),
                    "cds: passed over, newer than this version: {}",
                    passed.join("; ")
                );
            }
            match std::io::stdout().write_all(out.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        Err(refusal) => {
            let problem = serde_json::to_string(&refusal).unwrap_or_else(|_| refusal.to_string());
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}

/// The options and positional arguments of one command.
struct Args {
    options: Vec<(String, String)>,
    flags: Vec<String>,
    rest: Vec<String>,
}

impl Args {
    fn parse(
        words: impl Iterator<Item = String>,
        with_value: &[&str],
        repeatable: &[&str],
    ) -> Result<Args> {
        let mut args = Args {
            options: Vec::new(),
            flags: Vec::new(),
            rest: Vec::new(),
        };
        let mut words = words.peekable();
        while let Some(word) = words.next() {
            if with_value.contains(&word.as_str()) || repeatable.contains(&word.as_str()) {
                let value = words
                    .next()
                    .ok_or_else(|| usage(&format!("{word} needs a value")))?;
                if !repeatable.contains(&word.as_str())
                    && args.options.iter().any(|(name, _)| *name == word)
                {
                    return Err(usage(&format!("{word} twice")));
                }
                args.options.push((word, value));
            } else if matches!(word.as_str(), "--check" | "--json" | "--trials") {
                args.flags.push(word);
            } else if word.starts_with('-') {
                return Err(usage(&format!("unknown option {word}")));
            } else {
                args.rest.push(word);
            }
        }
        Ok(args)
    }

    fn take(&mut self, name: &str) -> Option<String> {
        let at = self.options.iter().position(|(n, _)| n == name)?;
        Some(self.options.remove(at).1)
    }

    fn take_all(&mut self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        while let Some(val) = self.take(name) {
            out.push(val);
        }
        out
    }

    fn need(&mut self, name: &str) -> Result<String> {
        self.take(name)
            .ok_or_else(|| usage(&format!("{name} is missing")))
    }

    /// The folder of the family: the one named, else this machine's copy.
    fn pieces(&mut self) -> Result<PathBuf> {
        self.take("--pieces")
            .map_or_else(pull::copy, |dir| Ok(PathBuf::from(dir)))
    }

    fn has_flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name)
    }

    /// Refuses what the command does not take.
    fn done(&self, positional: usize, allowed_flags: &[&str]) -> Result<()> {
        if self.rest.len() != positional
            || self
                .flags
                .iter()
                .any(|f| !allowed_flags.contains(&f.as_str()))
        {
            return Err(usage("wrong arguments"));
        }
        Ok(())
    }
}

/// The options that say which design is meant. `door` and `checks` take the same and read them
/// the same way, so that a work is checked against the design it was made from.
const DESIGN_OPTIONS: [&str; 7] = [
    "--kind",
    "--style",
    "--preset",
    "--pieces",
    "--client",
    "--campaign",
    "--document",
];

struct Request {
    query: door::Query,
    entries: BTreeMap<String, String>,
    pieces: PathBuf,
    above: Above,
}

impl Request {
    fn parse(args: &mut Args) -> Result<Request> {
        let query = door::Query {
            kind: args.need("--kind")?,
            style: args.take("--style"),
            preset: args.take("--preset"),
        };
        let mut entries = BTreeMap::new();
        for spec in args.take_all("--entry") {
            let (cat, expr) = spec
                .split_once('=')
                .ok_or_else(|| usage("--entry must be <category>=<path>"))?;
            if entries
                .insert(cat.trim().to_owned(), expr.trim().to_owned())
                .is_some()
            {
                return Err(usage(&format!("--entry {cat} twice")));
            }
        }
        let pieces = args.pieces()?;
        let above = Above {
            client: args.take("--client").map(PathBuf::from),
            campaign: args.take("--campaign").map(PathBuf::from),
            document: args.take("--document").map(PathBuf::from),
        };
        Ok(Request {
            query,
            entries,
            pieces,
            above,
        })
    }
}

fn usage(why: &str) -> Refusal {
    Refusal::invalid(format!("{why}\n{USAGE}"))
}

fn json(value: &impl serde::Serialize) -> Result<String> {
    serde_json::to_string_pretty(value)
        .map(|text| text + "\n")
        .map_err(|e| Refusal::unavailable(e.to_string()))
}

fn run(words: Vec<std::ffi::OsString>) -> Result<String> {
    let mut words = words
        .into_iter()
        .map(|w| {
            w.into_string()
                .map_err(|_| usage("an argument is not UTF-8"))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter();
    let command = words.next().unwrap_or_default();
    match command.as_str() {
        "--version" => Ok(format!("cds {}\n", env!("CARGO_PKG_VERSION"))),
        "check" => {
            let mut args = Args::parse(words, &["--styles", "--pieces"], &[])?;
            let styles = args.take("--styles");
            let pieces = args.take("--pieces").map(PathBuf::from);
            if args.rest.is_empty() && pieces.is_some() && styles.is_none() {
                args.done(0, &[])?;
                json(&loop_check::check_family(pieces.as_deref().unwrap())?)
            } else {
                args.done(1, &[])?;
                let target = PathBuf::from(&args.rest[0]);
                if layout::has_form(&target) {
                    if let Some(dir) = styles {
                        let _ = Catalogue::read(&PathBuf::from(dir))?;
                    }
                    json(&layout::check_with_pieces(&target, pieces.as_deref())?)
                } else if target.join("trials").symlink_metadata().is_ok() {
                    json(&loop_check::check_cdse(&target, pieces.as_deref())?)
                } else if target.join("checks").symlink_metadata().is_ok()
                    || target.join("findings").symlink_metadata().is_ok()
                {
                    json(&loop_check::check_cdsq(&target, pieces.as_deref())?)
                } else if target.join("reviews").symlink_metadata().is_ok() {
                    json(&loop_check::check_cdsr(&target, pieces.as_deref())?)
                } else {
                    let catalogue = match styles {
                        Some(dir) => Catalogue::read(&PathBuf::from(dir))?,
                        None => Catalogue::built_in()?,
                    };
                    let report = shape::check(&target, &catalogue)?;
                    layers::check_entries(&target, pieces.as_deref())?;
                    json(&report)
                }
            }
        }
        "pull" => {
            let mut args = Args::parse(words, &["--pieces", "--from"], &[])?;
            let pieces = match args.take("--pieces") {
                Some(dir) => PathBuf::from(dir),
                None => pull::folder()?,
            };
            let from = args.take("--from");
            args.done(0, &[])?;
            json(&pull::pull(
                &pieces,
                from.as_deref().unwrap_or(pull::FORGE),
            )?)
        }
        // For a program that starts this one and opens the files an answer names (`cgs`).
        "pieces" => {
            Args::parse(words, &[], &[])?.done(0, &[])?;
            Ok(format!("{}\n", pull::copy()?.display()))
        }
        "show" => {
            let mut args = Args::parse(words, &["--pieces"], &[])?;
            let pieces = args.pieces()?;
            args.done(2, &["--json"])?;
            let report = layout::show(&pieces, &args.rest[0], &args.rest[1])?;
            if args.has_flag("--json") {
                json(&report)
            } else {
                Ok(layout::render_show(&report))
            }
        }
        "list" => {
            let mut args = Args::parse(words, &["--pieces"], &[])?;
            let pieces = args.pieces()?;
            if args.rest.len() > 1 {
                return Err(usage("wrong arguments"));
            }
            args.done(args.rest.len(), &["--trials", "--json"])?;
            let category = args.rest.first().map(String::as_str);
            if args.has_flag("--trials") {
                let trials = layout::list_trials(&pieces, category)?;
                if args.has_flag("--json") {
                    json(&trials)
                } else {
                    Ok(layout::render_trials(&trials))
                }
            } else if args.has_flag("--json") {
                json(&layout::list_nodes(&pieces, category)?)
            } else {
                layout::list(&pieces, category)
            }
        }
        "door" => {
            let mut options = DESIGN_OPTIONS.to_vec();
            options.push("--files");
            let mut args = Args::parse(words, &options, &["--entry"])?;
            let asked = Request::parse(&mut args)?;
            let files = args.take("--files").map(PathBuf::from);
            args.done(0, &[])?;
            json(&door::ask_with_files(
                &asked.pieces,
                asked.query,
                &asked.above,
                &asked.entries,
                files.as_deref(),
            )?)
        }
        "checks" => {
            let mut args = Args::parse(words, &DESIGN_OPTIONS, &["--entry"])?;
            let asked = Request::parse(&mut args)?;
            args.done(0, &["--json"])?;
            let list = checks::ask(&asked.pieces, asked.query, &asked.above, &asked.entries)?;
            if args.has_flag("--json") {
                json(&list)
            } else {
                Ok(checks::render(&list))
            }
        }
        "loading" => {
            let mut args = Args::parse(words, &["--cdsa", "--pieces"], &[])?;
            let cdsa = PathBuf::from(args.need("--cdsa")?);
            let pieces = args.take("--pieces").map(PathBuf::from);
            args.done(0, &["--check"])?;
            if args.flags.is_empty() {
                loading::write(&cdsa)?;
            } else {
                loading::check(&cdsa, pieces.as_deref())?;
            }
            Ok(String::new())
        }
        "schema" => {
            let args = Args::parse(words, &[], &[])?;
            args.done(1, &["--check"])?;
            schema::sync(&PathBuf::from(&args.rest[0]), args.has_flag("--check"))?;
            Ok(String::new())
        }
        "help" | "--help" | "-h" => Ok(format!("{USAGE}\n")),
        _ => Err(usage("unknown command")),
    }
}
