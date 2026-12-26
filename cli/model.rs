use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    pub asset: String,
    pub markets: Vec<Market>,
    pub vaults: [Vault; 2],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Market {
    pub id: String,
    pub name: String,
    pub liquidity: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Vault {
    pub name: String,
    pub position: u64,
    pub queue: Vec<Allocation>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Allocation {
    pub market: String,
    pub capacity: u64,
}

#[derive(Debug, Serialize)]
pub struct Draw<'a> {
    pub market: &'a str,
    pub amount: u64,
    pub free_before: u64,
    pub free_after: u64,
}

#[derive(Debug, Serialize)]
pub struct Step<'a> {
    pub vault: usize,
    pub requested: u64,
    pub received: u64,
    pub draws: Vec<Draw<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Run<'a> {
    pub order: [usize; 2],
    pub total: u64,
    pub remaining: u64,
    pub steps: Vec<Step<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Report<'a> {
    pub schema_version: u8,
    pub mode: &'static str,
    pub case: &'a Case,
    pub position: u64,
    pub isolated: [u64; 2],
    pub runs: [Run<'a>; 2],
}

const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

fn validate(case: &Case) -> Result<u64, String> {
    if case.name.trim().is_empty() || case.asset.trim().is_empty() || case.markets.is_empty() {
        return Err("Set a case name, an asset and at least one market.".into());
    }
    let mut markets = HashSet::new();
    for market in &case.markets {
        if market.id.trim().is_empty()
            || market.name.trim().is_empty()
            || !markets.insert(&market.id)
        {
            return Err("Each market needs a distinct ID and a name.".into());
        }
        if market.liquidity > MAX_SAFE_INTEGER {
            return Err("Market liquidity exceeds the supported whole-token range.".into());
        }
    }
    if case.vaults[0].name == case.vaults[1].name {
        return Err("Give each vault a distinct name.".into());
    }
    let mut position = 0u64;
    for vault in &case.vaults {
        if vault.name.trim().is_empty() || vault.queue.is_empty() {
            return Err("Each vault needs a name and a withdrawal queue.".into());
        }
        let mut seen = HashSet::new();
        for allocation in &vault.queue {
            if !markets.contains(&allocation.market) || !seen.insert(&allocation.market) {
                return Err(format!(
                    "Unknown or repeated market in the queue for {}.",
                    vault.name
                ));
            }
            if allocation.capacity > MAX_SAFE_INTEGER {
                return Err("Vault capacity exceeds the supported whole-token range.".into());
            }
        }
        position = position
            .checked_add(vault.position)
            .filter(|value| *value <= MAX_SAFE_INTEGER)
            .ok_or("Total position exceeds the supported whole-token range.")?;
    }
    Ok(position)
}

fn run(case: &Case, position: u64, order: [usize; 2]) -> Run<'_> {
    let mut liquidity: HashMap<&str, u64> = case
        .markets
        .iter()
        .map(|market| (market.id.as_str(), market.liquidity))
        .collect();
    let mut steps = Vec::new();
    let mut total = 0;
    for index in order {
        let vault = &case.vaults[index];
        let mut remaining = vault.position;
        let mut draws = Vec::new();
        for allocation in &vault.queue {
            if remaining == 0 {
                break;
            }
            let free = liquidity
                .get_mut(allocation.market.as_str())
                .expect("validated market ID");
            let amount = remaining.min(allocation.capacity).min(*free);
            draws.push(Draw {
                market: &allocation.market,
                amount,
                free_before: *free,
                free_after: *free - amount,
            });
            *free -= amount;
            remaining -= amount;
        }
        let received = vault.position - remaining;
        total += received;
        steps.push(Step {
            vault: index,
            requested: vault.position,
            received,
            draws,
        });
    }
    Run {
        order,
        total,
        remaining: position - total,
        steps,
    }
}

#[derive(Debug, Serialize)]
pub struct StressPoint {
    pub scale_bps: u16,
    pub best: u64,
    pub worst: u64,
    pub spread: u64,
}

pub fn stress(case: &Case, steps: u16) -> Result<Vec<StressPoint>, String> {
    if !(1..=20).contains(&steps) {
        return Err("Stress steps must be between 1 and 20.".into());
    }
    let mut points = Vec::new();
    for step in 0..=steps {
        let mut scaled = Case {
            name: case.name.clone(),
            asset: case.asset.clone(),
            markets: case.markets.clone(),
            vaults: case.vaults.clone(),
        };
        let scale = u64::from(step);
        let width = u64::from(steps);
        for market in &mut scaled.markets {
            market.liquidity = market
                .liquidity
                .saturating_mul(scale)
                .checked_div(width)
                .unwrap_or(0);
        }
        let report = analyze(&scaled)?;
        let best = report.runs.iter().map(|run| run.total).max().unwrap_or(0);
        let worst = report.runs.iter().map(|run| run.total).min().unwrap_or(0);
        points.push(StressPoint {
            scale_bps: (scale * 10_000 / width) as u16,
            best,
            worst,
            spread: best - worst,
        });
    }
    Ok(points)
}

pub fn analyze(case: &Case) -> Result<Report<'_>, String> {
    let position = validate(case)?;
    let runs = [run(case, position, [0, 1]), run(case, position, [1, 0])];
    let isolated = [runs[0].steps[0].received, runs[1].steps[0].received];
    Ok(Report {
        schema_version: 1,
        mode: "synthetic",
        case,
        position,
        isolated,
        runs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Case {
        toml::from_str(include_str!("../pair.toml")).unwrap()
    }

    #[test]
    fn sequential_runs_start_from_identical_liquidity() {
        let case = fixture();
        let report = analyze(&case).unwrap();
        assert_eq!(report.isolated, [8000, 8000]);
        assert_eq!([report.runs[0].total, report.runs[1].total], [9000, 16000]);
        assert_eq!(report.runs[0].steps[1].draws[0].free_before, 0);
    }

    #[test]
    fn shared_bottleneck_can_have_zero_order_spread() {
        let mut case = fixture();
        case.markets[1].liquidity = 0;
        let report = analyze(&case).unwrap();
        assert_eq!(report.runs[0].total, 8000);
        assert_eq!(report.runs[1].total, 8000);
    }

    #[test]
    fn unknown_market_is_rejected() {
        let mut case = fixture();
        case.vaults[0].queue[0].market = "missing".into();
        assert!(analyze(&case).is_err());
    }

    #[test]
    fn duplicate_vault_names_are_rejected() {
        let mut case = fixture();
        case.vaults[1].name = case.vaults[0].name.clone();
        assert!(analyze(&case).is_err());
    }

    #[test]
    fn repeated_queue_markets_are_rejected() {
        let mut case = fixture();
        case.vaults[0].queue[1].market = case.vaults[0].queue[0].market.clone();
        assert!(analyze(&case).is_err());
    }

    #[test]
    fn stress_finds_the_order_spread() {
        let case = fixture();
        let points = stress(&case, 2).unwrap();
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].spread, 0);
        assert_eq!(points[2].best, 16000);
        assert_eq!(points[2].worst, 9000);
        assert!(stress(&case, 0).is_err());
    }

    #[test]
    fn empty_case_fields_are_rejected() {
        let mut case = fixture();
        case.name.clear();
        assert!(analyze(&case).is_err());
        let mut case = fixture();
        case.markets.clear();
        assert!(analyze(&case).is_err());
        let mut case = fixture();
        case.vaults[0].queue.clear();
        assert!(analyze(&case).is_err());
    }
}
