use alloy_primitives::{Address, Bytes, B256};
use alloy_sol_types::SolCall;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Serialize)]
pub struct Call {
    from: Address,
    to: Address,
    data: Bytes,
}

pub fn call(from: Address, to: Address, input: impl SolCall) -> Call {
    Call {
        from,
        to,
        data: input.abi_encode().into(),
    }
}

#[derive(Clone, Deserialize)]
struct Failure {
    code: i64,
    message: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    status: String,
    return_data: Bytes,
    error: Option<Failure>,
}

impl Outcome {
    pub fn decode<C: SolCall>(&self) -> Result<C::Return, String> {
        if self.status != "0x1" {
            return Err(format!("{} failed in the simulation.", C::SIGNATURE));
        }
        C::abi_decode_returns_validate(&self.return_data).map_err(|_| {
            format!(
                "Unexpected response from {}. Check the contract and block.",
                C::SIGNATURE
            )
        })
    }

    pub fn reverted(&self) -> Result<bool, String> {
        match (self.status.as_str(), &self.error) {
            ("0x1", None) => Ok(false),
            ("0x0", Some(err))
                if err.code == 3
                    || err.code == -3200
                    || {
                        let message = err.message.to_ascii_lowercase();
                        message.contains("execution reverted") || message.contains("execution failed")
                    } =>
            {
                Ok(true)
            }
            _ => Err("The node reported an execution error other than a contract revert. Replay stopped.".into()),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Block {
    number: String,
    timestamp: String,
    hash: B256,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Simulation {
    number: String,
    timestamp: String,
    parent_hash: B256,
    calls: Vec<Outcome>,
}

pub struct Node {
    url: String,
    agent: ureq::Agent,
}

fn simulation_ok(
    parent_hash: B256,
    number: u64,
    timestamp: u64,
    calls: usize,
    expected_hash: B256,
    expected_number: u64,
    expected_time: u64,
    expected_calls: usize,
    anvil: bool,
) -> bool {
    if timestamp != expected_time || calls != expected_calls {
        return false;
    }
    if anvil {
        (parent_hash == expected_hash || parent_hash == B256::ZERO)
            && (number == expected_number || number == expected_number + 1)
    } else {
        parent_hash == expected_hash && number == expected_number + 1
    }
}

fn quantity(s: &str) -> Result<u64, String> {
    s.strip_prefix("0x")
        .and_then(|v| u64::from_str_radix(v, 16).ok())
        .ok_or_else(|| "Invalid Ethereum quantity returned by the node.".into())
}

impl Node {
    fn request<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, String> {
        let payload = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        for attempt in 0..3 {
            let response = self.agent.post(&self.url).send_json(&payload);
            let mut response = match response {
                Ok(response) => response,
                Err(ureq::Error::StatusCode(429 | 502..=504) | ureq::Error::Timeout(_) | ureq::Error::Io(_)) if attempt < 2 => {
                    std::thread::sleep(Duration::from_millis(600 << attempt));
                    continue;
                }
                Err(ureq::Error::StatusCode(code)) => return Err(format!("Ethereum RPC returned HTTP {code} for {method}.")),
                Err(_) => return Err(format!("Ethereum RPC request failed for {method}. Check EXITCHECK_RPC_URL and network access.")),
            };
            let mut body: Value = response
                .body_mut()
                .read_json()
                .map_err(|_| format!("Invalid JSON response to {method}."))?;
            if body["id"] != 1 || body["jsonrpc"] != "2.0" {
                return Err("Unexpected Ethereum RPC response.".into());
            }
            if let Some(error) = body.get("error") {
                let message = error["message"].as_str().unwrap_or("").to_ascii_lowercase();
                let code = error["code"].as_i64().unwrap_or_default();
                let transient = message.contains("rate limit")
                    || message.contains("too many requests")
                    || message.contains("state is not available")
                    || message.contains("historical state");
                if transient && attempt < 2 {
                    std::thread::sleep(Duration::from_millis(800 << attempt));
                    continue;
                }
                let reason = if message.contains("historical")
                    || message.contains("state")
                    || message.contains("missing trie")
                {
                    "Use an archive RPC with state for this block."
                } else if code == -32601 {
                    "Choose a node with eth_simulateV1 support."
                } else if transient {
                    "The node is rate limiting requests. Retry later or set EXITCHECK_RPC_URL."
                } else {
                    "Check the block and the node's simulation limits."
                };
                return Err(format!("RPC error {code} on {method}. {reason}"));
            }
            if body["result"].is_null() {
                return Err(format!(
                    "{method} returned no result. Check the block number."
                ));
            }
            return serde_json::from_value(body["result"].take())
                .map_err(|_| format!("Unexpected {method} result."));
        }
        unreachable!()
    }
}

pub struct Fork {
    node: Node,
    pub number: u64,
    pub hash: B256,
    pub timestamp: u64,
    pub simulated_time: u64,
    anvil: bool,
    cache: Mutex<HashMap<String, Vec<Outcome>>>,
}

impl Fork {
    pub fn open(block: Option<u64>) -> Result<Self, String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            .max_redirects(0)
            .build();
        let node = Node {
            agent: config.into(),
            url: crate::config::rpc_url(),
        };
        let chain: String = node.request("eth_chainId", json!([]))?;
        if quantity(&chain)? != 1 {
            return Err("This replay requires Ethereum mainnet (chain ID 1).".into());
        }
        let tag = block.map_or_else(|| "finalized".into(), |b| format!("{b:#x}"));
        let base: Block = node.request("eth_getBlockByNumber", json!([tag, false]))?;
        let number = quantity(&base.number)?;
        if block.is_some_and(|b| b != number) || number == u64::MAX {
            return Err("The RPC returned a different block than requested.".into());
        }
        let timestamp = quantity(&base.timestamp)?;
        let simulated_time = timestamp
            .checked_add(12)
            .ok_or("Invalid block timestamp.")?;
        let client: String = node
            .request("web3_clientVersion", json!([]))
            .unwrap_or_default();
        Ok(Self {
            node,
            number,
            hash: base.hash,
            timestamp,
            simulated_time,
            anvil: client.to_ascii_lowercase().contains("anvil"),
            cache: Mutex::new(HashMap::new()),
        })
    }

    // Each request runs a single temporary child block. Repeating the chosen
    // prefix restores the same post-withdrawal state for every subsequent probe.
    pub fn run(&self, calls: &[Call]) -> Result<Vec<Outcome>, String> {
        let key = serde_json::to_string(calls).unwrap_or_default();
        if let Some(cached) = self.cache.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
            return Ok(cached);
        }
        let params = json!([{
            "validation":false,
            "blockStateCalls":[{"blockOverrides":{"time":format!("{:#x}",self.simulated_time)},"calls":calls}]
        },format!("{:#x}",self.number)]);
        let [result]: [Simulation; 1] = self.node.request("eth_simulateV1", params)?;
        if !simulation_ok(
            result.parent_hash,
            quantity(&result.number)?,
            quantity(&result.timestamp)?,
            result.calls.len(),
            self.hash,
            self.number,
            self.simulated_time,
            calls.len(),
            self.anvil,
        ) {
            return Err("The simulated block, parent hash, timestamp or call count changed. Replay stopped.".into());
        }
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, result.calls.clone());
        }
        Ok(result.calls)
    }

    pub fn eth_call(&self, to: Address, data: Bytes) -> Result<Bytes, String> {
        let result: String = self.node.request(
            "eth_call",
            json!([{ "to": to, "data": data }, format!("{:#x}", self.number)]),
        )?;
        result
            .parse()
            .map_err(|_| "Invalid eth_call return data.".into())
    }

    pub fn read<C: SolCall>(&self, to: Address, input: C) -> Result<C::Return, String> {
        let data = self.eth_call(to, input.abi_encode().into())?;
        C::abi_decode_returns_validate(&data).map_err(|_| {
            format!(
                "Unexpected response from {}. Check the contract and block.",
                C::SIGNATURE
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_rpc_requires_the_child_block() {
        let hash = B256::repeat_byte(7);
        assert!(simulation_ok(hash, 11, 100, 1, hash, 10, 100, 1, false));
        assert!(!simulation_ok(B256::ZERO, 10, 100, 1, hash, 10, 100, 1, false));
        assert!(!simulation_ok(hash, 10, 100, 1, hash, 10, 100, 1, false));
    }

    #[test]
    fn anvil_accepts_its_simulate_metadata() {
        let hash = B256::repeat_byte(7);
        assert!(simulation_ok(B256::ZERO, 10, 100, 1, hash, 10, 100, 1, true));
        assert!(simulation_ok(hash, 11, 100, 1, hash, 10, 100, 1, true));
        assert!(!simulation_ok(B256::ZERO, 10, 99, 1, hash, 10, 100, 1, true));
    }

    #[test]
    fn anvil_execution_failed_is_a_revert() {
        let outcome: Outcome = serde_json::from_value(json!({
            "status": "0x0",
            "returnData": "0x",
            "error": {"code": -3200, "message": "execution failed"}
        }))
        .unwrap();
        assert!(outcome.reverted().unwrap());
    }
}

