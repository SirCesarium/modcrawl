//! The `dep` command.

use std::io::Cursor;
use std::path::PathBuf;

use clap::Args as ClapArgs;
use serde_json::to_string_pretty;

use crate::cmd::{PageArgs, ScanArgs, Source, collect_sources, map_parallel};
use crate::core::dep;
use crate::error::{Error, Result};
use crate::ui;

/// JAR reports per page before the listing is split.
const PER_PAGE: usize = 8;

/// Arguments for the `dep` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Include embedded dependencies (JAR-in-JAR) in the report.
    #[arg(
        long = "include-jar-in-jar",
        alias = "jij",
        help = "Include embedded dependencies (JAR-in-JAR) in dependency report"
    )]
    pub include_jar_in_jar: bool,

    /// Output dependencies as JSON instead of human-readable text.
    #[arg(
        short = 'j',
        long,
        help = "Output dependencies as JSON instead of human-readable text"
    )]
    pub json: bool,

    /// Paging options for long text output.
    #[command(flatten)]
    pub page: PageArgs,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// Run the `dep` command.
///
/// # Errors
///
/// Returns an error if an archive cannot be read.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let multi = sources.len() > 1;
    let mut entries = Vec::new();
    let mut reports = Vec::new();
    let mut failed = false;

    let analyses = map_parallel(&sources, |source| match source {
        Source::Path(path) => dep::analyze(path, args.include_jar_in_jar),
        Source::Archive(data) => {
            dep::analyze_reader(&mut Cursor::new(data.as_slice()), args.include_jar_in_jar)
        }
    });

    for (source, report) in sources.iter().zip(analyses) {
        let report = match report {
            Ok(r) => r,
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
                continue;
            }
        };

        if args.json {
            entries.push(report);
            continue;
        }

        reports.push((source.label(), report));
    }

    if args.json {
        if multi {
            println!("{}", to_string_pretty(&entries)?);
        } else if let Some(report) = entries.first() {
            println!("{}", to_string_pretty(report)?);
        }
    } else {
        let page = args.page.resolve(reports.len(), PER_PAGE);

        for (index, (label, report)) in reports[page.start()..page.end()].iter().enumerate() {
            if multi {
                if index > 0 {
                    ui::file_separator();
                }

                ui::file_header(label);
            }

            ui::render_deps(report, args.include_jar_in_jar);
        }

        page.footer("JAR", "JARs");
    }

    if failed {
        return Err(Error::Failed);
    }

    Ok(())
}
