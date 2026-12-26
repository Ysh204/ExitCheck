use std::{env, fs};

pub fn morpho_api() -> String {
    if let Ok(url) = env::var("EXITCHECK_MORPHO_API") {
        let trimmed = url.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    dotenv_value("EXITCHECK_MORPHO_API")
        .map(|url| url.trim_end_matches('/').to_owned())
        .unwrap_or_else(|| "https://api.morpho.org".into())
}

pub fn rpc_url() -> String {
    if let Ok(url) = env::var("EXITCHECK_RPC_URL") {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    dotenv_value("EXITCHECK_RPC_URL").unwrap_or_else(|| "https://eth.drpc.org".into())
}

fn dotenv_value(name: &str) -> Option<String> {
    let text = fs::read_to_string(".env").ok()?;
    parse_env(&text, name)
}

pub fn parse_env(text: &str, name: &str) -> Option<String> {
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != name {
            continue;
        }
        let mut value = value.trim();
        if (value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\''))
        {
            value = &value[1..value.len() - 1];
        }
        if !value.is_empty() {
            return Some(value.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quoted_and_plain_rpc_values() {
        let text = "# comment\nEXITCHECK_RPC_URL=\"https://example.invalid\"\nOTHER=1\n";
        assert_eq!(
            parse_env(text, "EXITCHECK_RPC_URL").as_deref(),
            Some("https://example.invalid")
        );
        assert_eq!(parse_env("EXITCHECK_RPC_URL=https://plain.invalid\n", "EXITCHECK_RPC_URL").as_deref(), Some("https://plain.invalid"));
        assert_eq!(parse_env("OTHER=1\n", "EXITCHECK_RPC_URL"), None);
        assert_eq!(parse_env("EXITCHECK_RPC_URL=\n", "EXITCHECK_RPC_URL"), None);
        assert_eq!(
            parse_env("  EXITCHECK_RPC_URL = 'https://quoted.invalid'  \n", "EXITCHECK_RPC_URL").as_deref(),
            Some("https://quoted.invalid")
        );
    }
}
