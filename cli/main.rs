mod config;
mod html;
mod model;
mod replay;
mod rpc;

use std::{env, fs, path::PathBuf, process::ExitCode};

const HELP: &str = "ExitCheck · Ethereum liquidity simulator
Usage:
  exitcheck replay --wallet <address> --vault <address> [--vault <address>] [--block <number>] [--out <directory>] [--json]
  exitcheck demo
  exitcheck analyze --case <case.toml> [--out <directory>]
  exitcheck --version

Replay uses the finalized Ethereum block by default. Set EXITCHECK_RPC_URL to choose an eth_simulateV1 provider.
The output directory receives report.json and a standalone exitcheck.html.";

fn run_replay(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let mut wallet = None;
    let mut vaults = Vec::new();
    let mut block = None;
    let mut out = None;
    let mut json = false;
    while let Some(flag) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| format!("Missing value for {}.", flag.to_string_lossy()))
        };
        match flag.to_str() {
            Some("--wallet") if wallet.is_none() => wallet = Some(address(&next()?)?),
            Some("--vault") if vaults.len() < 2 => vaults.push(address(&next()?)?),
            Some("--block") if block.is_none() => {
                let n = next()?
                    .to_string_lossy()
                    .parse::<u64>()
                    .map_err(|_| "Provide a decimal block number.")?;
                block = Some(n);
            }
            Some("--out") if out.is_none() => out = Some(PathBuf::from(next()?)),
            Some("--json") if !json => json = true,
            _ => return Err(format!("Unknown or repeated option.\n{HELP}")),
        }
    }
    let report = replay::analyze(wallet.ok_or("Supply --wallet <address>.")?, &vaults, block)?;
    let html = html::render_replay(&report);
    if let Some(folder) = out {
        let data = serde_json::to_vec_pretty(&report).map_err(|err| err.to_string())?;
        fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
        fs::write(folder.join("report.json"), data).map_err(|err| err.to_string())?;
        fs::write(folder.join("exitcheck.html"), &html).map_err(|err| err.to_string())?;
    }
    if json {
        println!("{}", serde_json::json!({"report":report,"html":html}));
    } else {
        println!(
            "Ethereum block {} · {}\nWallet {} · {} {}\nDirect withdraw · simulation timestamp {}",
            report.block_number,
            report.block_hash,
            report.wallet,
            report.position,
            report.symbol,
            report.simulation_timestamp
        );
        for run in &report.runs {
            let names = run
                .steps
                .iter()
                .map(|s| report.vaults[s.vault].name.as_str())
                .collect::<Vec<_>>();
            println!(
                "{} · {} {} received · {} remaining",
                names.join(" → "),
                run.total,
                report.symbol,
                run.remaining
            );
            for step in &run.steps {
                println!(
                    "  {} · {} received · maxWithdraw {} · {} probes",
                    report.vaults[step.vault].name,
                    step.received,
                    step.max_withdraw_hint.as_deref().unwrap_or("unavailable"),
                    step.probes
                );
                if let Some(failed) = &step.next_reverted {
                    println!(
                        "    Smallest tested revert {failed} {}. Received is a tested lower bound.",
                        report.symbol
                    );
                }
            }
        }
    }
    Ok(())
}

fn address(value: &std::ffi::OsStr) -> Result<alloy_primitives::Address, String> {
    let raw = value.to_str().ok_or("Expected a hexadecimal address.")?;
    if !raw.starts_with("0x") || raw.len() != 42 {
        return Err("Expected a 0x-prefixed, 20-byte Ethereum address.".into());
    }
    raw.parse().map_err(|_| "Invalid Ethereum address.".into())
}

fn execute() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let command = args.next();
    let mut path = None;
    let mut out: Option<PathBuf> = None;
    let case_text = match command.as_deref().and_then(|c| c.to_str()) {
        None | Some("--help" | "-h") => {
            println!("{HELP}");
            return Ok(());
        }
        Some("--version" | "-V") => {
            println!("exitcheck {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("replay") => return run_replay(args),
        Some("demo") if args.len() == 0 => include_str!("../pair.toml").to_owned(),
        Some("analyze") => {
            while let Some(option) = args.next() {
                match option.to_str() {
                    Some("--case") if path.is_none() => {
                        path = Some(PathBuf::from(args.next().ok_or("--case needs a file.")?))
                    }
                    Some("--out") if out.is_none() => {
                        out = Some(PathBuf::from(
                            args.next().ok_or("--out needs a directory.")?,
                        ))
                    }
                    _ => return Err(format!("Unknown or repeated option.\n{HELP}")),
                }
            }
            let path = path.ok_or("Supply --case <case.toml>.")?;
            fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
        }
        _ => return Err(HELP.to_owned()),
    };
    let case: model::Case = toml::from_str(&case_text).map_err(|e| e.to_string())?;
    let report = model::analyze(&case)?;
    println!(
        "{} · synthetic · position {} {}",
        case.name, report.position, case.asset
    );
    for run in &report.runs {
        let names = run.order.map(|index| case.vaults[index].name.as_str());
        println!(
            "{} → {}   {} {} withdrawn   {} remaining",
            names[0], names[1], run.total, case.asset, run.remaining
        );
    }
    if let Some(out) = out {
        let json = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        fs::write(out.join("report.json"), json).map_err(|e| e.to_string())?;
        fs::write(out.join("exitcheck.html"), html::render(&report)).map_err(|e| e.to_string())?;
        println!("Wrote report.json and exitcheck.html to {}", out.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("exitcheck: {error}");
            ExitCode::from(2)
        }
    }
}
