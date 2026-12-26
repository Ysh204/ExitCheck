use alloy_primitives::Address;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use ureq::Agent;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub vault: Address,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct Allocation {
    pub market: String,
    pub supply_assets: String,
    pub withdraw_queue_index: Option<u64>,
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(25)))
        .max_redirects(0)
        .build()
        .into()
}

fn get(path: &str) -> Result<Value, String> {
    let url = format!("{}{path}", crate::config::morpho_api());
    let mut response = agent()
        .get(&url)
        .call()
        .map_err(|_| format!("Morpho API request failed for {path}."))?;
    response
        .body_mut()
        .read_json()
        .map_err(|_| format!("Invalid Morpho API JSON for {path}."))
}

fn address_of(value: &Value) -> Option<Address> {
    value.as_str()?.parse().ok()
}

fn list_positions(wallet: Address, version: &str, kind: &'static str) -> Result<Vec<Candidate>, String> {
    let mut cursor = None::<String>;
    let mut found = Vec::new();
    for _ in 0..10 {
        let mut path = format!(
            "/v0/vaults-{version}/users/{wallet}/positions?chain_ids=1&limit=100"
        );
        if let Some(value) = &cursor {
            path.push_str("&cursor=");
            path.push_str(value);
        }
        let body = get(&path)?;
        let rows = body["data"].as_array().cloned().unwrap_or_default();
        for row in rows {
            if row["chain_id"].as_u64() != Some(1) {
                continue;
            }
            if let Some(vault) = address_of(&row["vault_address"]) {
                found.push(Candidate { vault, kind });
            }
        }
        cursor = body["cursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    Ok(found)
}

pub fn wallet_vaults(wallet: Address) -> Result<Vec<Candidate>, String> {
    let mut found = list_positions(wallet, "v1", "morpho_v1")?;
    found.extend(list_positions(wallet, "v2", "morpho_v2")?);
    found.sort_by_key(|item| (item.vault, item.kind));
    found.dedup_by_key(|item| item.vault);
    Ok(found)
}

pub fn v1_allocations(vault: Address) -> Result<Vec<Allocation>, String> {
    let body = get(&format!("/v0/vaults-v1/1:{vault}/allocations"))?;
    let rows = body["data"]["allocations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            Some(Allocation {
                market: row["market_id"].as_str()?.to_owned(),
                supply_assets: row["supply_assets"].as_str().unwrap_or("0").to_owned(),
                withdraw_queue_index: row["withdraw_queue_index"].as_u64(),
            })
        })
        .collect())
}

pub fn v2_markets(vault: Address) -> Result<Vec<Allocation>, String> {
    let body = get(&format!("/v0/vaults-v2/1:{vault}/allocations"))?;
    let mut markets = Vec::new();
    for adapter in body["data"]["allocations"].as_array().cloned().unwrap_or_default() {
        for cap in adapter["caps"].as_array().cloned().unwrap_or_default() {
            if let Some(market) = cap["market_id"].as_str() {
                markets.push(Allocation {
                    market: market.to_owned(),
                    supply_assets: cap["allocated_assets"]
                        .as_str()
                        .or_else(|| cap["real_assets"].as_str())
                        .unwrap_or("0")
                        .to_owned(),
                    withdraw_queue_index: None,
                });
            }
        }
        if adapter["target"]["type"] == "vault_v1" {
            if let Some(inner) = address_of(&adapter["target"]["vault_address"]) {
                markets.extend(v1_allocations(inner)?);
            }
        }
    }
    Ok(markets)
}

#[derive(Deserialize)]
struct MarketState {
    total_supply_assets: String,
    total_borrow_assets: String,
}

pub fn market_liquidity(market: &str) -> Result<(String, String, String), String> {
    let body = get(&format!("/v0/blue/markets/1:{market}/state"))?;
    let state: MarketState = serde_json::from_value(body["data"].clone())
        .map_err(|_| format!("Unexpected Morpho market state for {market}."))?;
    let supply = state.total_supply_assets.parse::<u128>().unwrap_or(0);
    let borrow = state.total_borrow_assets.parse::<u128>().unwrap_or(0);
    let available = supply.saturating_sub(borrow);
    Ok((
        state.total_supply_assets,
        state.total_borrow_assets,
        available.to_string(),
    ))
}

pub fn allocations(vault: Address, kind: &str) -> Result<Vec<Allocation>, String> {
    match kind {
        "morpho_v2" => v2_markets(vault),
        _ => v1_allocations(vault).or_else(|_| v2_markets(vault)),
    }
}
