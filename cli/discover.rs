use crate::morpho::{self, Allocation};
use crate::replay::units;
use crate::rpc::Fork;
use alloy_primitives::{Address, U256};
use alloy_sol_types::sol;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

sol! {
    function asset() external view returns (address);
    function name() external view returns (string);
    function symbol() external view returns (string);
    function decimals() external view returns (uint8);
    function balanceOf(address owner) external view returns (uint256);
    function maxWithdraw(address owner) external view returns (uint256);
    function previewRedeem(uint256 shares) external view returns (uint256);
}

const CATALOG: &[(&str, &str)] = &[
    ("0xdd0f28e19c1780eb6396170735d45153d261490d", "morpho_v1"),
    ("0xbeef01735c132ada46aa9aa4c54623caa92a64cb", "morpho_v1"),
    ("0xbeef0c075da5d01112ae5cf34d257074fb5ddb2f", "morpho_v2"),
    ("0xbeef0046fcab1de47e41fb75bb3dc4dfc94108e3", "morpho_v2"),
    ("0xbeef050ecd6a16c4e7bffbb52ebba7846c4b8cd4", "morpho_v1"),
];

#[derive(Serialize)]
pub struct Position {
    pub vault: Address,
    pub name: String,
    pub kind: String,
    pub asset: Address,
    pub symbol: String,
    pub decimals: u8,
    pub shares_raw: String,
    pub assets_raw: String,
    pub assets: String,
    pub max_withdraw_hint: Option<String>,
    pub markets: Vec<MarketShare>,
}

#[derive(Serialize)]
pub struct MarketShare {
    pub market: String,
    pub supply_assets: String,
    pub withdraw_queue_index: Option<u64>,
}

#[derive(Serialize)]
pub struct SharedMarket {
    pub market: String,
    pub vaults: Vec<Address>,
    pub available_assets: String,
    pub supplied_assets: String,
    pub constrained: bool,
}

#[derive(Serialize)]
pub struct AssetGroup {
    pub asset: Address,
    pub symbol: String,
    pub decimals: u8,
    pub vaults: Vec<Address>,
    pub overlapping: bool,
    pub shared_markets: Vec<SharedMarket>,
}

#[derive(Serialize)]
pub struct Discovery {
    pub schema_version: u8,
    pub mode: &'static str,
    pub chain_id: u64,
    pub block_number: u64,
    pub block_hash: alloy_primitives::B256,
    pub wallet: Address,
    pub source: &'static str,
    pub positions: Vec<Position>,
    pub groups: Vec<AssetGroup>,
}

fn catalog() -> Vec<morpho::Candidate> {
    CATALOG
        .iter()
        .filter_map(|(vault, kind)| {
            Some(morpho::Candidate {
                vault: vault.parse().ok()?,
                kind,
            })
        })
        .collect()
}

fn parse_u256(value: &str) -> U256 {
    value.parse().unwrap_or(U256::ZERO)
}

pub fn scan_vaults(vaults: &[Address]) -> &[Address] {
    let count = vaults.len().min(3);
    &vaults[..count]
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn overlapping_markets(left: &[Allocation], right: &[Allocation]) -> Vec<String> {
    let right_ids: BTreeSet<_> = right.iter().map(|item| item.market.as_str()).collect();
    let mut shared: Vec<_> = left
        .iter()
        .map(|item| item.market.as_str())
        .filter(|market| right_ids.contains(market))
        .map(str::to_owned)
        .collect();
    shared.sort();
    shared.dedup();
    shared
}

fn shares_for(kind: &str, vault: Address) -> Vec<MarketShare> {
    morpho::allocations(vault, kind)
        .unwrap_or_default()
        .into_iter()
        .map(|item| MarketShare {
            market: item.market,
            supply_assets: item.supply_assets,
            withdraw_queue_index: item.withdraw_queue_index,
        })
        .collect()
}

pub fn discover(wallet: Address, block: Option<u64>) -> Result<Discovery, String> {
    if wallet.is_zero() {
        return Err("Provide a nonzero wallet address.".into());
    }
    let fork = Fork::open(block)?;
    let mut candidates = morpho::wallet_vaults(wallet).unwrap_or_default();
    let source = if candidates.is_empty() {
        candidates = catalog();
        "catalog+ethereum"
    } else {
        candidates.extend(catalog());
        candidates.sort_by_key(|item| item.vault);
        candidates.dedup_by_key(|item| item.vault);
        "morpho_read_api+ethereum"
    };

    let mut positions = Vec::new();
    for candidate in candidates {
        let shares = match fork.read(candidate.vault, balanceOfCall { owner: wallet }) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if shares.is_zero() {
            continue;
        }
        let token = match fork.read(candidate.vault, assetCall {}) {
            Ok(value) if !value.is_zero() => value,
            _ => continue,
        };
        let preview = fork
            .read(candidate.vault, previewRedeemCall { shares })
            .unwrap_or(U256::ZERO);
        let hint = fork
            .read(candidate.vault, maxWithdrawCall { owner: wallet })
            .ok()
            .map(|value| value);
        let decimals = fork.read(token, decimalsCall {}).unwrap_or(18);
        let symbol = fork
            .read(token, symbolCall {})
            .unwrap_or_else(|_| token.to_string());
        let name = fork
            .read(candidate.vault, nameCall {})
            .unwrap_or_else(|_| candidate.vault.to_string());
        positions.push(Position {
            vault: candidate.vault,
            name,
            kind: candidate.kind.to_owned(),
            asset: token,
            symbol,
            decimals,
            shares_raw: shares.to_string(),
            assets_raw: preview.to_string(),
            assets: units(preview, decimals),
            max_withdraw_hint: hint.map(|value| units(value, decimals)),
            markets: shares_for(candidate.kind, candidate.vault),
        });
    }
    positions.sort_by(|a, b| {
        parse_u256(&b.assets_raw)
            .cmp(&parse_u256(&a.assets_raw))
            .then(a.vault.cmp(&b.vault))
    });

    let mut by_asset: BTreeMap<Address, Vec<usize>> = BTreeMap::new();
    for (index, position) in positions.iter().enumerate() {
        by_asset.entry(position.asset).or_default().push(index);
    }

    let mut liquidity_cache: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut groups = Vec::new();
    for (asset, indexes) in by_asset {
        let sample = &positions[indexes[0]];
        let mut market_vaults: BTreeMap<String, Vec<Address>> = BTreeMap::new();
        let mut supplied: BTreeMap<String, U256> = BTreeMap::new();
        for &index in &indexes {
            for market in &positions[index].markets {
                market_vaults
                    .entry(market.market.clone())
                    .or_default()
                    .push(positions[index].vault);
                *supplied.entry(market.market.clone()).or_default() += parse_u256(&market.supply_assets);
            }
        }
        let mut shared_markets = Vec::new();
        for (market, vaults) in market_vaults {
            if vaults.len() < 2 {
                continue;
            }
            let available = liquidity_cache
                .entry(market.clone())
                .or_insert_with(|| {
                    morpho::market_liquidity(&market)
                        .map(|(_, _, available)| (available.clone(), available))
                        .unwrap_or_else(|_| ("0".into(), "0".into()))
                })
                .0
                .clone();
            let supplied_assets = supplied.get(&market).copied().unwrap_or(U256::ZERO);
            let constrained = parse_u256(&available) < supplied_assets;
            shared_markets.push(SharedMarket {
                market,
                vaults,
                available_assets: available,
                supplied_assets: supplied_assets.to_string(),
                constrained,
            });
        }
        groups.push(AssetGroup {
            asset,
            symbol: sample.symbol.clone(),
            decimals: sample.decimals,
            overlapping: indexes.len() > 1,
            vaults: indexes.iter().map(|&index| positions[index].vault).collect(),
            shared_markets,
        });
    }

    Ok(Discovery {
        schema_version: 1,
        mode: "wallet_discovery",
        chain_id: 1,
        block_number: fork.number,
        block_hash: fork.hash,
        wallet,
        source,
        positions,
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::morpho::Allocation;

    fn alloc(market: &str) -> Allocation {
        Allocation {
            market: market.into(),
            supply_assets: "1".into(),
            withdraw_queue_index: Some(0),
        }
    }

    #[test]
    fn overlapping_markets_are_sorted_and_unique() {
        let shared = overlapping_markets(
            &[alloc("0xbb"), alloc("0xaa"), alloc("0xaa")],
            &[alloc("0xaa"), alloc("0xcc"), alloc("0xbb")],
        );
        assert_eq!(shared, vec!["0xaa".to_string(), "0xbb".to_string()]);
        assert!(overlapping_markets(&[alloc("0xaa")], &[alloc("0xbb")]).is_empty());
    }

    #[test]
    fn scan_keeps_up_to_three_vaults() {
        let vaults = [
            Address::repeat_byte(1),
            Address::repeat_byte(2),
            Address::repeat_byte(3),
            Address::repeat_byte(4),
        ];
        assert_eq!(scan_vaults(&vaults).len(), 3);
        assert_eq!(scan_vaults(&vaults[..2]).len(), 2);
        assert!(scan_vaults(&[]).is_empty());
    }
}
