use crate::model::{Report, Run};
use std::fmt::Write;

pub fn render_replay(report: &crate::replay::Replay) -> String {
    let asset = escape(&report.symbol);
    let mut content=format!(
        "<div class='eyebrow'>Ethereum · block {}</div><h1>Direct withdrawal replay<span>.</span></h1>\
        <p class='intro'>Opening value {} {asset} · one direct withdrawal per vault.</p>\
        <p class='order-caption'>Wallet {}<br>Block hash {}<br>Asset {}<br>State time {} · simulated time {} (Unix seconds)</p>",
        report.block_number,report.position,report.wallet,report.block_hash,report.asset,report.block_timestamp,report.simulation_timestamp);
    let orders: Vec<_> = report
        .runs
        .iter()
        .map(|run| {
            run.steps
                .iter()
                .map(|s| escape(&report.vaults[s.vault].name))
                .collect::<Vec<_>>()
                .join(" → ")
        })
        .collect();
    if orders.len() > 1 {
        let mut rules = Vec::new();
        let mut labels = String::new();
        for (index, order) in orders.iter().enumerate() {
            write!(
                content,
                "<input class='radio' id='o{index}' type='radio' name='order' {} aria-labelledby='label{index}'>",
                if index == 0 { "checked" } else { "" }
            )
            .unwrap();
            write!(
                labels,
                "<label id='label{index}' for='o{index}'>{}</label>",
                order
            )
            .unwrap();
            for other in 0..orders.len() {
                if other != index {
                    rules.push(format!("#o{index}:checked~.order-{other}"));
                }
            }
        }
        write!(
            content,
            "<style>{}{{display:none}}</style><h2>Withdrawal order</h2><div class='switch'>{labels}</div>",
            rules.join(",")
        )
        .unwrap();
    }
    for (i, run) in report.runs.iter().enumerate() {
        write!(content,"<section class='order order-{i}'><h2>{}</h2><div class='metrics'><div><small>Received</small><strong>{}</strong></div><div><small>Remaining</small><strong>{}</strong></div><div><small>Asset</small><strong>{asset}</strong></div></div><h2>Withdrawal steps</h2>",orders[i],run.total,run.remaining).unwrap();
        for step in &run.steps {
            let vault = &report.vaults[step.vault];
            write!(content,"<details open><summary>{} · {} {asset} received</summary><p class='order-caption'>{}</p><table><tbody>",escape(&vault.name),step.received,vault.address).unwrap();
            for (label, value) in [
                ("Opening assets", vault.opening_assets.as_str()),
                ("Preview at this step", &step.preview_assets),
                (
                    "maxWithdraw hint",
                    step.max_withdraw_hint.as_deref().unwrap_or("Unavailable"),
                ),
                ("Shares burned (raw)", &step.shares_burned_raw),
                (
                    "Smallest tested revert",
                    step.next_reverted.as_deref().unwrap_or("None"),
                ),
            ] {
                write!(content, "<tr><th>{label}</th><td>{value}</td></tr>").unwrap();
            }
            content.push_str("</tbody></table></details>");
        }
        content.push_str("</section>");
    }
    include_str!("standalone.html")
        .replace("{{METHOD}}", "Read-only eth_simulateV1 replay in a temporary child block. Each received amount was verified against the wallet balance. A partial withdrawal is a tested lower bound. Search assumes monotonic success. Remaining assets may be withdrawable later. Direct routes only.")
        .replace("{{CONTENT}}",&content)
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn grouped(value: u64) -> String {
    if value < 1000 {
        return value.to_string();
    }
    format!("{},{:03}", grouped(value / 1000), value % 1000)
}

fn percent(received: u64, position: u64) -> String {
    if position == 0 {
        return "—".into();
    }
    let percent = format!("{:.2}", received as f64 / position as f64 * 100.0);
    format!("{}%", percent.trim_end_matches('0').trim_end_matches('.'))
}

fn render_run(report: &Report<'_>, run: &Run<'_>, index: usize, sequence: &str) -> String {
    let case = report.case;
    let asset = escape(&case.asset);
    let mut html = format!(
        "<section class='order order-{index}' aria-label='{sequence}'>\
        <div class='metrics'><div><small>Withdrawn</small><strong>{} <em>{asset}</em></strong></div>\
        <div><small>Remaining exposure</small><strong>{} <em>{asset}</em></strong></div>\
        <div><small>Exit coverage</small><strong>{}</strong></div></div>\
        <progress value='{}' max='{}' aria-label='Withdrawal coverage'></progress>\
        <p class='order-caption'>{sequence} · one pass per vault</p><h2>Withdrawal steps</h2>",
        grouped(run.total), grouped(run.remaining), percent(run.total, report.position),
        run.total, report.position.max(1)
    );
    for (step_index, step) in run.steps.iter().enumerate() {
        let name = escape(&case.vaults[step.vault].name);
        write!(
            html,
            "<details open><summary>Step {} · {name}<b>{} {asset}</b></summary>",
            step_index + 1,
            grouped(step.received)
        )
        .unwrap();
        if step.draws.is_empty() {
            html.push_str("<p class='empty'>The opening position in this vault was zero.</p>");
        } else {
            html.push_str("<div class='scroll'><table><thead><tr><th scope='col'>Market</th><th scope='col'>Free before</th><th scope='col'>Drawn</th><th scope='col'>Free after</th></tr></thead><tbody>");
            for draw in &step.draws {
                let market = case
                    .markets
                    .iter()
                    .find(|m| m.id == draw.market)
                    .expect("validated market");
                write!(
                    html,
                    "<tr><th scope='row'>{}</th><td>{}</td><td>{}</td><td>{}</td></tr>",
                    escape(&market.name),
                    grouped(draw.free_before),
                    grouped(draw.amount),
                    grouped(draw.free_after)
                )
                .unwrap();
            }
            html.push_str("</tbody></table></div>");
        }
        html.push_str("</details>");
    }
    html.push_str("</section>");
    html
}

pub fn render(report: &Report<'_>) -> String {
    let case = report.case;
    let asset = escape(&case.asset);
    let names = case.vaults.each_ref().map(|vault| escape(&vault.name));
    let sequences = report
        .runs
        .each_ref()
        .map(|run| run.order.map(|i| names[i].as_str()).join(" → "));
    let mut content = format!(
        "<div class='eyebrow'>Synthetic case · {asset}</div><h1>Withdrawal report<span>.</span></h1>\
        <p class='intro'>{} · {} {asset} across two vaults. Both withdrawal orders start from the same market balances.</p>\
        <h2>Withdrawal order</h2><input class='radio' type='radio' id='o0' name='order' checked aria-labelledby='label0'>\
        <input class='radio' type='radio' id='o1' name='order' aria-labelledby='label1'>\
        <div class='switch' role='group' aria-label='Withdrawal order'><label for='o0' id='label0'>{}</label>\
        <label for='o1' id='label1'>{}</label></div>",
        escape(&case.name), grouped(report.position), sequences[0], sequences[1]
    );
    for (index, run) in report.runs.iter().enumerate() {
        content.push_str(&render_run(report, run, index, &sequences[index]));
    }
    write!(content, "<section class='markets'><h2>Market access</h2><p>Opening liquidity and the most each vault can draw from each market, in {asset}.</p>\
        <div class='scroll'><table><thead><tr><th scope='col'>Market</th><th scope='col'>Free liquidity</th><th scope='col'>{}</th><th scope='col'>{}</th></tr></thead><tbody>", names[0], names[1]).unwrap();
    for market in &case.markets {
        write!(
            content,
            "<tr><th scope='row'>{}</th><td>{}</td>",
            escape(&market.name),
            grouped(market.liquidity)
        )
        .unwrap();
        for vault in &case.vaults {
            let allocation = vault.queue.iter().find(|entry| entry.market == market.id);
            let capacity = allocation.map_or(0, |entry| entry.capacity);
            write!(content, "<td>{}</td>", grouped(capacity)).unwrap();
        }
        content.push_str("</tr>");
    }
    write!(content, "</tbody></table></div><p>Simulating each vault alone gives a combined {} {asset}.</p></section>",
        grouped(report.isolated.iter().sum())).unwrap();
    include_str!("standalone.html")
        .replace("{{METHOD}}", "This synthetic case uses whole-token amounts, fixed allocations and one turn per vault. Fees and interest are excluded.")
        .replace("{{CONTENT}}", &content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model;

    #[test]
    fn synthetic_report_includes_both_orders() {
        let case: model::Case = toml::from_str(include_str!("../pair.toml")).unwrap();
        let report = model::analyze(&case).unwrap();
        let html = render(&report);
        assert!(html.contains("Vault A → Vault B"));
        assert!(html.contains("Vault B → Vault A"));
        assert!(html.contains("9,000"));
        assert!(html.contains("16,000"));
        assert!(html.contains("Shared market"));
        assert!(!html.contains("{{CONTENT}}"));
        assert!(!html.contains("{{METHOD}}"));
    }

    #[test]
    fn html_escapes_case_text() {
        let mut case: model::Case = toml::from_str(include_str!("../pair.toml")).unwrap();
        case.name = "A <vault> & \"quote\"".into();
        case.vaults[0].name = "Vault <A>".into();
        let report = model::analyze(&case).unwrap();
        let html = render(&report);
        assert!(html.contains("A &lt;vault&gt; &amp; &quot;quote&quot;"));
        assert!(html.contains("Vault &lt;A&gt;"));
        assert!(!html.contains("Vault <A>"));
    }
}
