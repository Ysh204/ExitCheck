use std::env;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LOCAL_RPC: &str = "http://127.0.0.1:8545";
const LOCAL_ADDR: &str = "127.0.0.1:8545";

pub fn anvil_path() -> Option<String> {
    anvil_candidates()
        .into_iter()
        .find(|candidate| anvil_works(candidate))
}

fn anvil_candidates() -> Vec<String> {
    let mut candidates = Vec::new();
    if cfg!(windows) {
        candidates.push("anvil.exe".into());
        candidates.push("anvil".into());
    } else {
        candidates.push("anvil".into());
    }
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        let foundry = PathBuf::from(home).join(".foundry").join("bin");
        let binary = if cfg!(windows) { "anvil.exe" } else { "anvil" };
        candidates.push(foundry.join(binary).to_string_lossy().into_owned());
    }
    candidates
}

fn anvil_works(candidate: &str) -> bool {
    Command::new(candidate)
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some()
}

pub fn instructions(block: Option<u64>) -> String {
    let rpc = crate::config::rpc_url();
    let fork = block
        .map(|number| format!(" --fork-block-number {number}"))
        .unwrap_or_default();
    format!(
        "Local execution uses an Anvil fork of Ethereum state.\n\
         1. Install Foundry so `anvil` is on PATH.\n\
         2. Run: exitcheck local{block_flag}\n\
         3. Set EXITCHECK_RPC_URL={LOCAL_RPC}\n\
         4. Re-run discover, replay or scan against the local node.\n\
         Manual start: anvil --fork-url {rpc}{fork}\n\
         Anvil present: {}",
        if anvil_path().is_some() { "yes" } else { "no" },
        block_flag = block
            .map(|number| format!(" --block {number}"))
            .unwrap_or_default(),
    )
}

pub fn run(block: Option<u64>) -> Result<(), String> {
    if port_open() {
        println!(
            "A local node is already listening on {LOCAL_RPC}.\n\
             Set EXITCHECK_RPC_URL={LOCAL_RPC} and re-run discover, replay or scan."
        );
        return Ok(());
    }
    let Some(anvil) = anvil_path() else {
        println!("{}", instructions(block));
        return Ok(());
    };
    start(&anvil, block)
}

fn start(anvil: &str, block: Option<u64>) -> Result<(), String> {
    let rpc = crate::config::rpc_url();
    let mut command = Command::new(anvil);
    command
        .args(["--fork-url", &rpc, "--host", "127.0.0.1", "--port", "8545"])
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if let Some(number) = block {
        command.args(["--fork-block-number", &number.to_string()]);
    }
    let mut child = command
        .spawn()
        .map_err(|err| format!("Could not start Anvil: {err}"))?;
    if let Err(error) = wait_until_ready(&mut child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    println!(
        "Local Anvil fork is running at {LOCAL_RPC}.\n\
         Set EXITCHECK_RPC_URL={LOCAL_RPC} and re-run discover, replay or scan.\n\
         Press Ctrl+C to stop Anvil."
    );
    let status = child
        .wait()
        .map_err(|err| format!("Anvil stopped unexpectedly: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Anvil exited with {status}."))
    }
}

fn wait_until_ready(child: &mut std::process::Child) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().map_err(|err| err.to_string())? {
            return Err(format!(
                "Anvil exited before the local node was ready ({status}). Check the fork RPC and block."
            ));
        }
        if rpc_ready() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    Err("Anvil did not open http://127.0.0.1:8545 within 45 seconds.".into())
}

fn port_open() -> bool {
    LOCAL_ADDR
        .parse::<SocketAddr>()
        .ok()
        .and_then(|addr| TcpStream::connect_timeout(&addr, Duration::from_millis(200)).ok())
        .is_some()
}

fn rpc_ready() -> bool {
    let Ok(addr) = LOCAL_ADDR.parse::<SocketAddr>() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(200)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"eth_chainId","params":[]}"#;
    let request = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:8545\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = String::new();
    stream.read_to_string(&mut response).is_ok() && response.contains("\"result\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructions_name_the_local_rpc() {
        let text = instructions(Some(26556648));
        assert!(text.contains("http://127.0.0.1:8545"));
        assert!(text.contains("--block 26556648"));
        assert!(text.contains("exitcheck local"));
    }

    #[test]
    fn foundry_home_is_a_candidate() {
        let candidates = anvil_candidates();
        assert!(candidates.iter().any(|path| path.contains(".foundry")));
    }
}
