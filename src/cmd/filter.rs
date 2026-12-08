//! The `filter` command.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args as ClapArgs;
use serde::Serialize;
use serde_json::to_string_pretty;

use crate::cmd::{ScanArgs, Source, collect_sources};
use crate::core::detect_mod_type::ModType;
use crate::core::side::{Side, SideReport, side_report};
use crate::error::{Error, Result};
use crate::ui;

const LOADER_IDS: [&str; 10] = [
    "fabric",
    "quilt",
    "forge",
    "forge_legacy",
    "neoforge",
    "bukkit",
    "paper",
    "bungee",
    "velocity",
    "unknown",
];

const SIDE_IDS: [&str; 4] = ["client", "server", "both", "unknown"];

/// Arguments for the `filter` command.
#[derive(ClapArgs)]
pub struct Args {
    /// Path of JAR file or directory containing JAR files
    pub path: Vec<PathBuf>,

    /// Keep only JARs whose detected loader is one of these (repeatable)
    #[arg(long, value_name = "LOADER", value_parser = LOADER_IDS)]
    pub loader: Vec<String>,

    /// Keep only JARs classified as one of these sides (repeatable)
    #[arg(long, value_name = "SIDE", value_parser = SIDE_IDS)]
    pub side: Vec<String>,

    /// Output matches as JSON
    #[arg(short, long, conflicts_with_all = ["paths", "print0", "exec"])]
    pub json: bool,

    /// Print only the matched paths, one per line
    #[arg(long, conflicts_with_all = ["json", "exec"])]
    pub paths: bool,

    /// Separate printed paths with NUL instead of newline
    #[arg(short = '0', long, conflicts_with_all = ["json", "exec"])]
    pub print0: bool,

    /// Run a command once per matched JAR; `{}` is replaced by the path.
    ///
    /// Everything after `--exec` is the command, so put paths and filters
    /// before it.
    #[arg(
        long,
        value_name = "COMMAND",
        num_args = 1..,
        allow_hyphen_values = true,
        conflicts_with_all = ["json", "paths", "print0"]
    )]
    pub exec: Vec<String>,

    /// Shared file-selection and filtering options.
    #[command(flatten)]
    pub scan: ScanArgs,
}

/// One matched JAR in the JSON output.
#[derive(Serialize)]
struct Entry {
    file: String,
    #[serde(rename = "type")]
    mod_type: ModType,
    side: Side,
}

/// A matched JAR: its report, plus the path the other output modes act on.
struct Match {
    entry: Entry,
    path: PathBuf,
}

/// Run the `filter` command.
///
/// # Errors
///
/// Returns an error if a directory or the piped path list cannot be read, a
/// JSON document cannot be serialized, or writing to standard output fails.
pub fn run(args: &Args) -> Result<()> {
    let sources = collect_sources(&args.path, &args.scan.options())?;
    let sides: Vec<Side> = args.side.iter().map(|value| parse_side(value)).collect();
    let mut matches = Vec::new();
    let mut failed = false;

    for source in &sources {
        let Source::Path(path) = source else {
            return Err(Error::Usage(String::from(
                "filter needs JAR paths; it cannot select from a piped archive",
            )));
        };

        match side_report(path) {
            Ok(report) => {
                let entry = entry(source, report);
                if matches_filters(&entry, &args.loader, &sides) {
                    matches.push(Match {
                        entry,
                        path: path.clone(),
                    });
                }
            }
            Err(e) => {
                ui::file_error(&source.label(), &e);
                failed = true;
            }
        }
    }

    if args.json {
        let entries: Vec<&Entry> = matches.iter().map(|matched| &matched.entry).collect();
        println!("{}", to_string_pretty(&entries)?);
    } else if args.print0 || args.paths {
        write_paths(&matches, args.print0)?;
    } else if !args.exec.is_empty() {
        failed |= run_commands(&matches, &args.exec);
    } else if matches.is_empty() {
        ui::no_results("no JAR matched");
    } else {
        let rows: Vec<_> = matches
            .iter()
            .map(|matched| {
                (
                    matched.entry.file.clone(),
                    matched.entry.mod_type.clone(),
                    matched.entry.side,
                )
            })
            .collect();
        ui::render_filter(&rows);
    }

    if failed {
        return Err(Error::Failed);
    }

    Ok(())
}

/// Build the JSON entry for `source` from its side report.
fn entry(source: &Source, report: SideReport) -> Entry {
    Entry {
        file: source.label(),
        mod_type: report.mod_type,
        side: report.side,
    }
}

/// Whether `entry` passes every filter. Values within one flag combine with
/// OR; flags combine with AND.
fn matches_filters(entry: &Entry, loaders: &[String], sides: &[Side]) -> bool {
    let loader_matches =
        loaders.is_empty() || loaders.iter().any(|loader| loader == entry.mod_type.id());
    let side_matches = sides.is_empty() || sides.contains(&entry.side);

    loader_matches && side_matches
}

/// Map a validated side id to its enum value.
fn parse_side(value: &str) -> Side {
    match value {
        "client" => Side::Client,
        "server" => Side::Server,
        "both" => Side::Both,
        _ => Side::Unknown,
    }
}

/// Write one path per record, optionally NUL-terminated for `xargs -0`.
fn write_paths(matches: &[Match], nul: bool) -> Result<()> {
    let mut stdout = io::stdout().lock();

    for matched in matches {
        stdout.write_all(matched.path.to_string_lossy().as_bytes())?;
        stdout.write_all(if nul { b"\0" } else { b"\n" })?;
    }

    Ok(())
}

/// Run the command template once per match. Returns whether any run failed.
fn run_commands(matches: &[Match], template: &[String]) -> bool {
    let Some(program) = template.first() else {
        return false;
    };

    let mut failed = false;
    for matched in matches {
        if let Err(e) = run_command(program, &template[1..], &matched.path) {
            ui::file_error(&matched.path.display().to_string(), &e);
            failed = true;
        }
    }

    failed
}

/// Run one command, substituting `{}` in each argument with `path`.
///
/// Without a `{}` placeholder the path is appended as the last argument.
fn run_command(program: &str, template: &[String], path: &Path) -> io::Result<()> {
    let path_text = path.to_string_lossy();
    let args = command_args(template, &path_text);

    let status = Command::new(program).args(args).status()?;
    if status.success() {
        return Ok(());
    }

    Err(io::Error::other(format!("{program} exited with {status}")))
}

/// Expand a command template for `path`.
fn command_args(template: &[String], path: &str) -> Vec<String> {
    let has_placeholder = template.iter().any(|arg| arg.contains("{}"));
    let mut args: Vec<String> = template.iter().map(|arg| arg.replace("{}", path)).collect();

    if !has_placeholder {
        args.push(path.to_owned());
    }

    args
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn entry(mod_type: ModType, side: Side) -> Entry {
        Entry {
            file: String::from("mod.jar"),
            mod_type,
            side,
        }
    }

    #[test]
    fn filters_within_a_flag_are_ored_and_flags_are_anded() {
        let fabric_client = entry(ModType::Fabric, Side::Client);
        let loaders = vec![String::from("fabric"), String::from("quilt")];
        let sides = vec![Side::Client];

        assert!(matches_filters(&fabric_client, &loaders, &sides));
        assert!(matches_filters(&fabric_client, &[], &[]));
        assert!(!matches_filters(
            &fabric_client,
            &[String::from("forge")],
            &[]
        ));
        assert!(!matches_filters(&fabric_client, &[], &[Side::Server]));
    }

    #[test]
    fn parse_side_covers_every_valid_id() {
        assert_eq!(parse_side("client"), Side::Client);
        assert_eq!(parse_side("server"), Side::Server);
        assert_eq!(parse_side("both"), Side::Both);
        assert_eq!(parse_side("unknown"), Side::Unknown);
    }

    #[test]
    fn command_args_replace_every_placeholder() {
        let template = vec![
            String::from("-v"),
            String::from("--"),
            String::from("{}"),
            String::from("{}.disabled"),
        ];

        assert_eq!(
            command_args(&template, "mods/a.jar"),
            ["-v", "--", "mods/a.jar", "mods/a.jar.disabled"]
        );
    }

    #[test]
    fn command_args_append_the_path_without_a_placeholder() {
        let template = vec![String::from("-v"), String::from("mods/a.jar")];

        assert_eq!(
            command_args(&template, "mods/a.jar"),
            ["-v", "mods/a.jar", "mods/a.jar"]
        );
    }
}
