//! The `grep` command.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{PageArgs, ScanArgs, Source, collect_sources, map_parallel, matches_any};
use crate::core::classfile::{self, GrepMatch};
use crate::error::{Error, Result};
use crate::ui;

/// Rows per page before the match table is split.
const PER_PAGE: usize = 40;

/// Arguments for the `grep` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Text to search for in class-file constant pools.
    pub pattern: String,

    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Only search class paths that contain TEXT (repeatable, case-sensitive)
    #[arg(long = "class", alias = "match", value_name = "TEXT")]
    pub matches: Vec<String>,

    /// Only print class file names that contain matches.
    #[arg(
        short = 'q',
        long,
        help = "Only print class file names that contain matches"
    )]
    pub quiet: bool,

    /// Output as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output as JSON instead of human-readable text"
    )]
    pub json: bool,

    /// Show at most N matches per JAR; --json still returns every match.
    #[arg(
        long,
        value_name = "N",
        help = "Show at most N matches per JAR; --json still returns every match"
    )]
    pub limit: Option<usize>,

    /// Fail if any class file cannot be parsed instead of skipping it.
    #[arg(
        long,
        help = "Fail if any class file cannot be parsed instead of skipping it"
    )]
    pub strict: bool,

    /// Paging options for long text output.
    #[command(flatten)]
    pub page: PageArgs,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `grep` command.
///
/// # Errors
///
/// Returns an error if a JAR cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let multi = sources.len() > 1;
    let mut total_found = 0usize;
    let mut total_shown = 0usize;
    let mut all_matches = Vec::new();
    let mut jars = Vec::new();
    let mut skipped = 0usize;
    let mut failed = false;
    let mut printed_jar = false;

    // `--strict` must see every class file, so it gives up the byte-level
    // pre-filter that makes the default scan fast.
    let scans = map_parallel(&sources, |source| match source {
        Source::Path(path) if args.strict => classfile::scan_grep_complete(path, &args.pattern),
        Source::Path(path) => classfile::scan_grep(path, &args.pattern),
        Source::Archive(data) if args.strict => {
            classfile::scan_grep_complete_reader(&mut Cursor::new(data.as_slice()), &args.pattern)
        }
        Source::Archive(data) => {
            classfile::scan_grep_reader(&mut Cursor::new(data.as_slice()), &args.pattern)
        }
    });

    for (source, scan) in sources.iter().zip(scans) {
        let scan = match scan {
            Ok(scan) => scan,
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
                continue;
            }
        };

        if !scan.skipped.is_empty() {
            ui::skipped_classes(&source.label(), &scan.skipped);
            skipped += scan.skipped.len();
        }
        let matches: Vec<_> = scan
            .items
            .into_iter()
            .filter(|m| matches_any(&args.matches, &m.class_file))
            .collect();

        if args.json {
            all_matches.extend(matches);
            continue;
        }

        if matches.is_empty() {
            continue;
        }

        total_found += matches.len();
        let shown = args
            .limit
            .map_or(matches.len(), |limit| limit.min(matches.len()));
        let hidden = matches.len() - shown;

        if args.quiet {
            print_quiet_matches(
                &source.label(),
                &matches,
                shown,
                hidden,
                multi,
                &mut printed_jar,
            );
        } else {
            let mut matches = matches;
            matches.truncate(shown);
            total_shown += matches.len();

            if !matches.is_empty() || hidden > 0 {
                jars.push(ui::JarMatches {
                    label: source.label(),
                    matches,
                    hidden,
                });
            }
        }
    }

    if args.json {
        println!("{}", to_string_pretty(&all_matches)?);
    } else if total_found == 0 && !sources.is_empty() && !failed {
        let message = if args.matches.is_empty() {
            format!("No matches found for pattern \"{}\".", args.pattern)
        } else {
            format!(
                "No matches found for pattern \"{}\" in the selected class paths.",
                args.pattern
            )
        };

        ui::no_results(&message);
    } else if !args.quiet {
        let page = args.page.resolve(total_shown, PER_PAGE);

        ui::render_grep(&jars, multi, &page);
    }

    if failed {
        return Err(Error::Failed);
    }

    if args.strict && skipped > 0 {
        return Err(Error::ClassFile(format!(
            "{skipped} class file(s) could not be parsed"
        )));
    }

    Ok(())
}

/// Print the class paths with matches for one JAR, capped by `--limit`.
fn print_quiet_matches(
    label: &str,
    matches: &[GrepMatch],
    shown: usize,
    hidden: usize,
    multi: bool,
    printed_jar: &mut bool,
) {
    if multi {
        if *printed_jar {
            ui::file_separator();
        }

        ui::file_header(label);
        *printed_jar = true;
    }

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for m in &matches[..shown] {
        seen.insert(m.class_file.as_str());
    }

    for class_file in seen {
        println!("{class_file}");
    }

    if hidden > 0 {
        ui::more_matches(hidden);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::{Cursor, Write};
    use std::process;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    /// A JAR whose only class is unparsable but contains the search pattern,
    /// so the byte-level pre-filter keeps it as a candidate.
    fn jar_with_unparsable_class() -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("com/example/Broken.class", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"not a class file").unwrap();

        zip.finish().unwrap().into_inner()
    }

    fn args(path: PathBuf, strict: bool) -> Args {
        Args {
            pattern: String::from("not a class"),
            path: vec![path],
            matches: Vec::new(),
            quiet: true,
            json: true,
            limit: None,
            strict,
            page: PageArgs::default(),
            scan: ScanArgs::default(),
        }
    }

    #[test]
    fn strict_mode_fails_when_a_matching_class_cannot_be_parsed() {
        let path = env::temp_dir().join(format!("modcrawl-grep-strict-{}.jar", process::id()));
        fs::write(&path, jar_with_unparsable_class()).unwrap();

        let lenient = run(&args(path.clone(), false));
        let strict = run(&args(path.clone(), true));

        fs::remove_file(&path).unwrap();

        assert!(lenient.is_ok(), "skipping is not an error by default");
        assert!(matches!(strict, Err(Error::ClassFile(_))));
    }
}
