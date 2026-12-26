use crate::rpc::{call, Call, Fork, Outcome};
use alloy_primitives::{Address, B256, U256};
use alloy_sol_types::sol;
use serde::Serialize;

sol! {
    function asset() external view returns (address);
    function name() external view returns (string);
    function symbol() external view returns (string);
    function decimals() external view returns (uint8);
    function balanceOf(address owner) external view returns (uint256);
    function maxWithdraw(address owner) external view returns (uint256);
    function previewRedeem(uint256 shares) external view returns (uint256);
    function withdraw(uint256 assets, address receiver, address owner) external returns (uint256);
}

const ROUNDS: usize = 20;

#[derive(Serialize)]
pub struct Replay {
    pub schema_version: u8,
    pub mode: &'static str,
    pub chain_id: u64,
    pub block_number: u64,
    pub block_hash: B256,
    pub block_timestamp: u64,
    pub simulation_timestamp: u64,
    pub wallet: Address,
    pub asset: Address,
    pub symbol: String,
    pub decimals: u8,
    pub position: String,
    pub vaults: Vec<Vault>,
    pub runs: Vec<Run>,
}

#[derive(Serialize)]
pub struct Vault {
    pub address: Address,
    pub name: String,
    pub shares_raw: String,
    pub opening_assets: String,
}

#[derive(Serialize)]
pub struct Run {
    pub total: String,
    pub remaining: String,
    pub steps: Vec<Step>,
}

#[derive(Serialize)]
pub struct Step {
    pub vault: usize,
    pub max_withdraw_hint: Option<String>,
    pub preview_assets: String,
    pub received: String,
    pub shares_burned_raw: String,
    pub next_reverted: Option<String>,
    pub probes: usize,
}

pub(crate) fn units(amount: U256, decimals: u8) -> String {
    if decimals == 0 {
        return amount.to_string();
    }
    let width = decimals as usize + 1;
    let mut value = format!("{:0>width$}", amount.to_string());
    value.insert(value.len() - decimals as usize, '.');
    value.trim_end_matches('0').trim_end_matches('.').to_owned()
}

struct Bound {
    amount: U256,
    burned: U256,
    rejected: Option<U256>,
    probes: usize,
}

// Search only when necessary. A successful hint is a lower bound. A failed
// candidate is an upper bound under the explicit monotonicity assumption.
fn search(
    cap: U256,
    hint: Option<U256>,
    mut probe: impl FnMut(U256) -> Result<Option<U256>, String>,
) -> Result<Bound, String> {
    let mut result = Bound {
        amount: U256::ZERO,
        burned: U256::ZERO,
        rejected: None,
        probes: 0,
    };
    if cap.is_zero() {
        return Ok(result);
    }
    let mut candidate = cap;
    let mut high = cap;
    let mut tested_hint = false;
    for _ in 0..ROUNDS {
        result.probes += 1;
        match probe(candidate)? {
            Some(burned) => {
                result.amount = candidate;
                result.burned = burned;
                if candidate == cap {
                    break;
                }
            }
            None => {
                high = candidate;
                result.rejected = Some(candidate);
            }
        }
        if high - result.amount <= U256::ONE {
            break;
        }
        if !tested_hint {
            tested_hint = true;
            if let Some(value) = hint.filter(|v| !v.is_zero() && *v < high) {
                candidate = value;
                continue;
            }
        }
        candidate = if !result.amount.is_zero()
            && hint == Some(result.amount)
            && candidate == result.amount
        {
            result.amount + U256::ONE
        } else {
            result.amount + ((high - result.amount) >> 1)
        };
    }
    // Distinguish a fully blocked route from a small feasible withdrawal.
    if result.amount.is_zero() && high > U256::ONE {
        result.probes += 1;
        if let Some(burned) = probe(U256::ONE)? {
            result.amount = U256::ONE;
            result.burned = burned;
        } else {
            result.rejected = Some(U256::ONE);
        }
    }
    Ok(result)
}

fn withdrawal(owner: Address, vault: Address, assets: U256) -> Call {
    call(
        owner,
        vault,
        withdrawCall {
            assets,
            receiver: owner,
            owner,
        },
    )
}

fn balance(owner: Address, token: Address) -> Call {
    call(owner, token, balanceOfCall { owner })
}

fn check_prefix(outcomes: &[Outcome], steps: &[Step]) -> Result<(), String> {
    for (response, step) in outcomes
        .iter()
        .zip(steps.iter().filter(|s| s.received != "0"))
    {
        if response.decode::<withdrawCall>()?.to_string() != step.shares_burned_raw {
            return Err("A preceding withdrawal did not reproduce the same shares burned.".into());
        }
    }
    Ok(())
}

struct Portfolio<'a> {
    fork: &'a Fork,
    owner: Address,
    token: Address,
    decimals: u8,
    vaults: &'a [Address],
    shares: Vec<U256>,
    positions: Vec<U256>,
    hints: Vec<Option<U256>>,
    total: U256,
}

impl Portfolio<'_> {
    fn sequence(&self, order: &[usize]) -> Result<Run, String> {
        let mut prefix = Vec::new();
        let mut steps = Vec::new();
        let mut total = U256::ZERO;
        let owner = self.owner;
        for &index in order {
            let vault = self.vaults[index];
            let shares = self.shares[index];
            let (preview, hint) = if prefix.is_empty() {
                (self.positions[index], self.hints[index])
            } else {
                let mut reads = prefix.clone();
                reads.push(call(owner, vault, previewRedeemCall { shares }));
                reads.push(call(owner, vault, maxWithdrawCall { owner }));
                let replies = self.fork.run(&reads)?;
                check_prefix(&replies[..prefix.len()], &steps)?;
                let rest = &replies[prefix.len()..];
                (
                    rest[0].decode::<previewRedeemCall>()?,
                    rest[1].decode::<maxWithdrawCall>().ok(),
                )
            };
            let cap = preview.min(self.positions[index]);
            let result = search(cap, hint, |amount| {
                let mut calls = prefix.clone();
                calls.extend([
                    balance(owner, self.token),
                    balance(owner, vault),
                    withdrawal(owner, vault, amount),
                    balance(owner, self.token),
                    balance(owner, vault),
                ]);
                let replies = self.fork.run(&calls)?;
                check_prefix(&replies[..prefix.len()], &steps)?;
                let observed = &replies[prefix.len()..];
                let assets_before = observed[0].decode::<balanceOfCall>()?;
                let shares_before = observed[1].decode::<balanceOfCall>()?;
                if shares_before != shares {
                    return Err("A previous withdrawal changed this vault's shares. Coupled share balances are unsupported.".into());
                }
                if observed[2].reverted()? {
                    return Ok(None);
                }
                let burned = observed[2].decode::<withdrawCall>()?;
                let assets_after = observed[3].decode::<balanceOfCall>()?;
                let shares_after = observed[4].decode::<balanceOfCall>()?;
                if assets_after.checked_sub(assets_before) != Some(amount)
                    || shares_before.checked_sub(shares_after) != Some(burned)
                    || burned.is_zero()
                {
                    return Err("ERC-4626 balance checks failed. Received assets or shares burned differ from the withdrawal.".into());
                }
                Ok(Some(burned))
            })?;
            if !result.amount.is_zero() {
                prefix.push(withdrawal(owner, vault, result.amount));
            }
            total += result.amount;
            let display = |value| units(value, self.decimals);
            steps.push(Step {
                vault: index,
                max_withdraw_hint: hint.map(display),
                preview_assets: display(preview),
                received: display(result.amount),
                shares_burned_raw: result.burned.to_string(),
                next_reverted: result.rejected.map(display),
                probes: result.probes,
            });
        }
        Ok(Run {
            total: units(total, self.decimals),
            remaining: units(self.total - total, self.decimals),
            steps,
        })
    }
}

fn orders(len: usize) -> Vec<Vec<usize>> {
    match len {
        1 => vec![vec![0]],
        2 => vec![vec![0, 1], vec![1, 0]],
        3 => {
            let mut sequences = Vec::new();
            for first in 0..3 {
                for second in 0..3 {
                    if second == first {
                        continue;
                    }
                    for third in 0..3 {
                        if third == first || third == second {
                            continue;
                        }
                        sequences.push(vec![first, second, third]);
                    }
                }
            }
            sequences
        }
        _ => Vec::new(),
    }
}

pub fn analyze(owner: Address, vaults: &[Address], block: Option<u64>) -> Result<Replay, String> {
    let distinct = vaults.iter().collect::<std::collections::HashSet<_>>().len() == vaults.len();
    if !(1..=3).contains(&vaults.len())
        || owner.is_zero()
        || vaults.contains(&Address::ZERO)
        || !distinct
    {
        return Err(
            "Provide a nonzero wallet and one to three distinct nonzero vault addresses.".into(),
        );
    }
    let fork = Fork::open(block)?;
    let mut reads = Vec::new();
    for &vault in vaults {
        reads.extend([
            call(owner, vault, assetCall {}),
            call(owner, vault, nameCall {}),
            balance(owner, vault),
        ]);
    }
    let first = fork.run(&reads)?;
    let token = first[0].decode::<assetCall>()?;
    if token.is_zero() {
        return Err("Invalid underlying token address.".into());
    }
    let mut shares = Vec::new();
    let mut names = Vec::new();
    let mut reads = vec![
        call(owner, token, symbolCall {}),
        call(owner, token, decimalsCall {}),
    ];
    for (&vault, result) in vaults.iter().zip(first.chunks_exact(3)) {
        if result[0].decode::<assetCall>()? != token {
            return Err("Both vaults must use the same underlying asset.".into());
        }
        let held = result[2].decode::<balanceOfCall>()?;
        if held.is_zero() {
            return Err(format!(
                "The wallet held zero shares in {vault} at block {}.",
                fork.number
            ));
        }
        shares.push(held);
        names.push(
            result[1]
                .decode::<nameCall>()
                .unwrap_or_else(|_| vault.to_string()),
        );
        reads.extend([
            call(owner, vault, previewRedeemCall { shares: held }),
            call(owner, vault, maxWithdrawCall { owner }),
        ]);
    }
    let second = fork.run(&reads)?;
    let symbol = second[0]
        .decode::<symbolCall>()
        .unwrap_or_else(|_| token.to_string());
    let decimals = second[1].decode::<decimalsCall>()?;
    let mut positions = Vec::new();
    let mut hints = Vec::new();
    let mut total = U256::ZERO;
    let mut descriptions = Vec::new();
    for (index, pair) in second[2..].chunks_exact(2).enumerate() {
        let preview = pair[0].decode::<previewRedeemCall>()?;
        total = total
            .checked_add(preview)
            .ok_or("Portfolio exceeds uint256.")?;
        positions.push(preview);
        hints.push(pair[1].decode::<maxWithdrawCall>().ok());
        descriptions.push(Vault {
            address: vaults[index],
            name: names[index].clone(),
            shares_raw: shares[index].to_string(),
            opening_assets: units(preview, decimals),
        });
    }
    let portfolio = Portfolio {
        fork: &fork,
        owner,
        token,
        decimals,
        vaults,
        shares,
        positions,
        hints,
        total,
    };
    let mut runs = Vec::new();
    for order in orders(vaults.len()) {
        runs.push(portfolio.sequence(&order)?);
    }
    Ok(Replay {
        schema_version: 1,
        mode: "ethereum_direct_withdraw",
        chain_id: 1,
        block_number: fork.number,
        block_hash: fork.hash,
        block_timestamp: fork.timestamp,
        simulation_timestamp: fork.simulated_time,
        wallet: owner,
        asset: token,
        symbol,
        decimals,
        position: units(total, decimals),
        vaults: descriptions,
        runs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn threshold(cap: u64, hint: Option<u64>, limit: u64) -> Bound {
        search(U256::from(cap), hint.map(U256::from), |x| {
            Ok((x <= U256::from(limit)).then_some(x))
        })
        .unwrap()
    }
    #[test]
    fn hints_are_advisory() {
        for hint in [None, Some(0), Some(7), Some(49), Some(60), Some(100)] {
            let found = threshold(100, hint, 49);
            assert_eq!(found.amount, U256::from(49));
            assert_eq!(found.rejected, Some(U256::from(50)));
        }
        assert_eq!(threshold(100, Some(0), 100).probes, 1);
    }
    #[test]
    fn dust_and_rpc_failures_are_distinct() {
        assert_eq!(threshold(u64::MAX, None, 1).amount, U256::ONE);
        assert_eq!(threshold(u64::MAX, None, 0).rejected, Some(U256::ONE));
        assert!(search(U256::ONE, None, |_| Err("rpc failure".into())).is_err());
    }
    #[test]
    fn decimal_strings_keep_all_atomic_units() {
        assert_eq!(units(U256::ONE, 18), "0.000000000000000001");
        assert_eq!(units(U256::from(1_700_000), 6), "1.7");
        assert_eq!(units(U256::ZERO, 6), "0");
        assert_eq!(units(U256::MAX, 0), U256::MAX.to_string());
    }
    #[test]
    fn three_vaults_cover_every_order() {
        assert_eq!(orders(1).len(), 1);
        assert_eq!(orders(2), vec![vec![0, 1], vec![1, 0]]);
        assert_eq!(orders(3).len(), 6);
        assert!(orders(4).is_empty());
    }
}
