use std::path::PathBuf;
use std::process::ExitCode;

use aetherctl::{
    AetherSockets, MemorySearchReport, ask, audit, format_ask_human, format_audit_human,
    format_search_human, format_status_human, search, status,
};

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Status {
        json: bool,
    },
    Ask {
        utterance: String,
        silent: bool,
        json: bool,
    },
    Search {
        query: String,
        limit: usize,
        json: bool,
    },
    Audit {
        limit: usize,
        json: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
    run_dir: Option<PathBuf>,
    command: Command,
}

enum ParseOutcome {
    Run(CliArgs),
    Help,
    Version,
}

fn usage() -> &'static str {
    "Usage:
  aetherctl [--run-dir <dir>] status [--json]
  aetherctl [--run-dir <dir>] ask <utterance> [--silent] [--json]
  aetherctl [--run-dir <dir>] search <query> [--limit <N>] [--json]
  aetherctl [--run-dir <dir>] audit [--limit <N>] [--json]

Global Options:
  --run-dir <dir>   Override runtime socket/audit directory
  -h, --help        Show this help message
  -V, --version     Show version"
}

fn take_value<'a>(args: &'a [String], idx: &mut usize, flag: &str) -> Result<&'a str, String> {
    if let Some(val) = args.get(*idx + 1) {
        *idx += 1;
        Ok(val.as_str())
    } else {
        Err(format!("missing value for {flag}"))
    }
}

fn parse_limit(raw: &str) -> Result<usize, String> {
    raw.parse::<usize>()
        .map_err(|_| format!("invalid --limit value '{raw}' (expected non-negative integer)"))
}

fn parse_args(args: &[String]) -> Result<ParseOutcome, String> {
    let mut run_dir: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut json = false;
    let mut silent = false;
    let mut limit: Option<usize> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(ParseOutcome::Help),
            "-V" | "--version" => return Ok(ParseOutcome::Version),
            "--json" => json = true,
            "--silent" => silent = true,
            "--run-dir" => {
                let val = take_value(args, &mut i, "--run-dir")?;
                run_dir = Some(PathBuf::from(val));
            }
            "--limit" => {
                let val = take_value(args, &mut i, "--limit")?;
                limit = Some(parse_limit(val)?);
            }
            other if other.starts_with("--run-dir=") => {
                let val = &other["--run-dir=".len()..];
                if val.is_empty() {
                    return Err("missing value for --run-dir=".to_string());
                }
                run_dir = Some(PathBuf::from(val));
            }
            other if other.starts_with("--limit=") => {
                limit = Some(parse_limit(&other["--limit=".len()..])?);
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag: {other}"));
            }
            _ => positional.push(arg.clone()),
        }
        i += 1;
    }

    let Some(subcmd) = positional.first().map(String::as_str) else {
        return Err("missing subcommand".to_string());
    };
    let rest = &positional[1..];

    let command = match subcmd {
        "status" => {
            if !rest.is_empty() {
                return Err(format!("unexpected arguments for status: {}", rest.join(" ")));
            }
            if silent {
                return Err("--silent is only valid with `ask`".to_string());
            }
            if limit.is_some() {
                return Err("--limit is only valid with `search` or `audit`".to_string());
            }
            Command::Status { json }
        }
        "ask" => {
            if rest.is_empty() {
                return Err("`ask` requires an <utterance> argument".to_string());
            }
            if limit.is_some() {
                return Err("--limit is only valid with `search` or `audit`".to_string());
            }
            Command::Ask {
                utterance: rest.join(" "),
                silent,
                json,
            }
        }
        "search" => {
            if rest.is_empty() {
                return Err("`search` requires a <query> argument".to_string());
            }
            if silent {
                return Err("--silent is only valid with `ask`".to_string());
            }
            Command::Search {
                query: rest.join(" "),
                limit: limit.unwrap_or(5),
                json,
            }
        }
        "audit" => {
            if !rest.is_empty() {
                return Err(format!("unexpected arguments for audit: {}", rest.join(" ")));
            }
            if silent {
                return Err("--silent is only valid with `ask`".to_string());
            }
            Command::Audit {
                limit: limit.unwrap_or(20),
                json,
            }
        }
        other => return Err(format!("unknown subcommand: {other}")),
    };

    Ok(ParseOutcome::Run(CliArgs { run_dir, command }))
}

async fn run(cli: CliArgs) -> Result<(), Box<dyn std::error::Error>> {
    let sockets = AetherSockets::resolve(cli.run_dir.as_deref());

    match cli.command {
        Command::Status { json } => {
            let report = status(&sockets).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("{}", format_status_human(&sockets, &report));
            }
        }
        Command::Ask {
            utterance,
            silent,
            json,
        } => {
            let resp = ask(&sockets, &utterance, silent).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&resp)?);
            } else {
                println!("{}", format_ask_human(&resp));
            }
        }
        Command::Search { query, limit, json } => {
            let hits = search(&sockets, &query, limit).await?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&MemorySearchReport { hits })?
                );
            } else {
                println!("{}", format_search_human(&query, &hits));
            }
        }
        Command::Audit { limit, json } => {
            let entries = audit(&sockets, limit).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&entries)?);
            } else {
                println!("{}", format_audit_human(&sockets.audit_log_path, &entries));
            }
        }
    }

    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&raw_args) {
        Ok(ParseOutcome::Help) => {
            println!("{}", usage());
            return ExitCode::SUCCESS;
        }
        Ok(ParseOutcome::Version) => {
            println!("aetherctl {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(ParseOutcome::Run(cli)) => cli,
        Err(err) => {
            eprintln!("error: {err}\n\n{}", usage());
            return ExitCode::from(2);
        }
    };

    if let Err(err) = run(cli).await {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_subcommands_and_global_run_dir_flag() {
        let parsed = parse_args(&vec_args(&["--run-dir", "/tmp/aios-run", "status", "--json"]))
            .expect("parse status");
        assert!(matches!(
            parsed,
            ParseOutcome::Run(CliArgs {
                run_dir: Some(ref p),
                command: Command::Status { json: true },
            }) if p == Path::new("/tmp/aios-run")
        ));

        let parsed_ask = parse_args(&vec_args(&[
            "ask",
            "tam ekran yap",
            "--silent",
            "--json",
            "--run-dir=/run/user/1000/aios",
        ]))
        .expect("parse ask");
        assert!(matches!(
            parsed_ask,
            ParseOutcome::Run(CliArgs {
                run_dir: Some(ref p),
                command: Command::Ask {
                    ref utterance,
                    silent: true,
                    json: true,
                },
            }) if p == Path::new("/run/user/1000/aios") && utterance == "tam ekran yap"
        ));

        let parsed_search = parse_args(&vec_args(&["search", "sözleşme", "--limit", "3"]))
            .expect("parse search");
        assert!(matches!(
            parsed_search,
            ParseOutcome::Run(CliArgs {
                run_dir: None,
                command: Command::Search {
                    ref query,
                    limit: 3,
                    json: false,
                },
            }) if query == "sözleşme"
        ));

        let parsed_audit = parse_args(&vec_args(&["audit", "--limit=15"])).expect("parse audit");
        assert!(matches!(
            parsed_audit,
            ParseOutcome::Run(CliArgs {
                run_dir: None,
                command: Command::Audit {
                    limit: 15,
                    json: false,
                },
            })
        ));
    }

    use std::path::Path;
}
