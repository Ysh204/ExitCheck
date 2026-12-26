use std::process::Command;

pub fn anvil_path() -> Option<String> {
    let name = if cfg!(windows) { "anvil.exe" } else { "anvil" };
    Command::new(name)
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|_| name.to_owned())
}

pub fn instructions(block: Option<u64>) -> String {
    let rpc = crate::config::rpc_url();
    let fork = block
        .map(|number| format!(" --fork-block-number {number}"))
        .unwrap_or_default();
    format!(
        "Local execution uses an Anvil fork of Ethereum state.\n\
         1. Install Foundry so `anvil` is on PATH.\n\
         2. Run: anvil --fork-url {rpc}{fork}\n\
         3. Set EXITCHECK_RPC_URL=http://127.0.0.1:8545\n\
         4. Re-run discover, replay or scan against the local node.\n\
         Anvil present: {}",
        if anvil_path().is_some() { "yes" } else { "no" }
    )
}
