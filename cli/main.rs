mod config;
mod discover;
mod html;
mod local;
mod model;
mod morpho;
mod replay;
mod rpc;

use std::{env, fs, path::PathBuf, process::ExitCode};

const HELP: &str = "ExitCheck · Ethereum liquidity simulator
Usage:
  exitcheck replay --wallet <address> --vault <address> [--vault <address>] [--block <number>] [--out <directory>] [--json]
  exitcheck discover --wallet <address> [--block <number>] [--out <directory>] [--json]
  exitcheck scan --wallet <address> [--block <number>] [--json]
  exitcheck stress --case <case.toml> [--steps <n>] [--json]
  exitcheck local [--block <number>]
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
            Some("--vault") if vaults.len() < 3 => vaults.push(address(&next()?)?),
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

fn run_discover(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let mut wallet = None;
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
    let report = discover::discover(wallet.ok_or("Supply --wallet <address>.")?, block)?;
    if let Some(folder) = out {
        let data = serde_json::to_vec_pretty(&report).map_err(|err| err.to_string())?;
        fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
        fs::write(folder.join("discovery.json"), data).map_err(|err| err.to_string())?;
    }
    if json {
        println!("{}", serde_json::to_string(&report).map_err(|err| err.to_string())?);
    } else {
        println!(
            "Ethereum block {} · wallet {}\n{} position(s) from {}",
            report.block_number,
            report.wallet,
            report.positions.len(),
            report.source
        );
        for position in &report.positions {
            println!(
                "{} · {} {} · {} shares",
                position.name, position.assets, position.symbol, position.shares_raw
            );
        }
        for group in &report.groups {
            if group.shared_markets.is_empty() {
                continue;
            }
            println!(
                "{} shared market(s) across {} {} vaults",
                group.shared_markets.len(),
                group.vaults.len(),
                group.symbol
            );
            for market in &group.shared_markets {
                println!(
                    "  {} · available {} · supplied {}{}",
                    market.market,
                    market.available_assets,
                    market.supplied_assets,
                    if market.constrained {
                        " · constrained"
                    } else {
                        ""
                    }
                );
            }
        }
    }
    Ok(())
}

fn run_scan(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let mut wallet = None;
    let mut block = None;
    let mut json = false;
    while let Some(flag) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| format!("Missing value for {}.", flag.to_string_lossy()))
        };
        match flag.to_str() {
            Some("--wallet") if wallet.is_none() => wallet = Some(address(&next()?)?),
            Some("--block") if block.is_none() => {
                let n = next()?
                    .to_string_lossy()
                    .parse::<u64>()
                    .map_err(|_| "Provide a decimal block number.")?;
                block = Some(n);
            }
            Some("--json") if !json => json = true,
            _ => return Err(format!("Unknown or repeated option.\n{HELP}")),
        }
    }
    let wallet = wallet.ok_or("Supply --wallet <address>.")?;
    let discovery = discover::discover(wallet, block)?;
    let mut scans = Vec::new();
    for group in &discovery.groups {
        if group.vaults.len() < 2 || group.shared_markets.is_empty() {
            continue;
        }
        let selected = discover::scan_vaults(&group.vaults);
        let report = replay::analyze(wallet, selected, Some(discovery.block_number))?;
        let totals: Vec<_> = report.runs.iter().map(|run| run.total.clone()).collect();
        let best = totals.iter().max_by(|a, b| cmp_amount(a, b)).cloned();
        let worst = totals.iter().min_by(|a, b| cmp_amount(a, b)).cloned();
        scans.push(serde_json::json!({
            "asset": group.symbol,
            "vaults": selected,
            "shared_markets": group.shared_markets.len(),
            "constrained_markets": group.shared_markets.iter().filter(|m| m.constrained).count(),
            "totals": totals,
            "best": best,
            "worst": worst,
            "order_spread": best != worst,
            "report": report,
        }));
    }
    let payload = serde_json::json!({
        "mode": "wallet_scan",
        "wallet": wallet,
        "block_number": discovery.block_number,
        "discovery": discovery,
        "scans": scans,
    });
    if json {
        println!("{payload}");
    } else if scans.is_empty() {
        println!("No overlapping same-asset vaults with shared markets were found.");
    } else {
        for scan in &scans {
            println!(
                "{} · {} shared markets · {} constrained · totals {}",
                scan["asset"].as_str().unwrap_or("asset"),
                scan["shared_markets"],
                scan["constrained_markets"],
                scan["totals"]
            );
        }
    }
    Ok(())
}

fn run_stress(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let mut path = None;
    let mut steps = 5u16;
    let mut json = false;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--case") if path.is_none() => {
                path = Some(PathBuf::from(args.next().ok_or("--case needs a file.")?))
            }
            Some("--steps") => {
                steps = args
                    .next()
                    .ok_or("--steps needs a number.")?
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "Stress steps must be a number from 1 to 20.")?;
            }
            Some("--json") if !json => json = true,
            _ => return Err(format!("Unknown or repeated option.\n{HELP}")),
        }
    }
    let path = path.ok_or("Supply --case <case.toml>.")?;
    let case: model::Case = toml::from_str(
        &fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| e.to_string())?;
    let points = model::stress(&case, steps)?;
    if json {
        println!("{}", serde_json::to_string(&points).map_err(|e| e.to_string())?);
    } else {
        println!("{} · liquidity stress · {} steps", case.name, steps);
        for point in points {
            println!(
                "{:>5} bps · best {} · worst {} · spread {} {}",
                point.scale_bps, point.best, point.worst, point.spread, case.asset
            );
        }
    }
    Ok(())
}

fn run_local(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<(), String> {
    let mut block = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--block") if block.is_none() => {
                let n = args
                    .next()
                    .ok_or("--block needs a number.")?
                    .to_string_lossy()
                    .parse::<u64>()
                    .map_err(|_| "Provide a decimal block number.")?;
                block = Some(n);
            }
            _ => return Err(format!("Unknown or repeated option.\n{HELP}")),
        }
    }
    println!("{}", local::instructions(block));
    Ok(())
}

fn cmp_amount(left: &str, right: &str) -> std::cmp::Ordering {
    fn parts(value: &str) -> (&str, &str) {
        let mut split = value.splitn(2, '.');
        let whole = split.next().unwrap_or("0").trim_start_matches('0');
        (if whole.is_empty() { "0" } else { whole }, split.next().unwrap_or(""))
    }
    let (left_whole, left_frac) = parts(left);
    let (right_whole, right_frac) = parts(right);
    left_whole
        .len()
        .cmp(&right_whole.len())
        .then(left_whole.cmp(right_whole))
        .then_with(|| {
            let width = left_frac.len().max(right_frac.len());
            format!("{left_frac:0<width$}").cmp(&format!("{right_frac:0<width$}"))
        })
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
        Some("discover") => return run_discover(args),
        Some("scan") => return run_scan(args),
        Some("stress") => return run_stress(args),
        Some("local") => return run_local(args),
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

#[cfg(test)]
mod tests {
    use super::cmp_amount;
    use std::cmp::Ordering;

    #[test]
    fn amount_order_uses_numeric_value() {
        assert_eq!(cmp_amount("1000", "999"), Ordering::Greater);
        assert_eq!(cmp_amount("0.9", "0.10"), Ordering::Greater);
        assert_eq!(cmp_amount("2902.581573298761436257", "2615.643163197469212102"), Ordering::Greater);
        assert_eq!(cmp_amount("6252423.313667", "6252423.313667"), Ordering::Equal);
    }
}
