# ExitCheck

ExitCheck simulates direct ERC-4626 withdrawals on Ethereum. Discover a wallet’s Morpho vaults, inspect shared markets, then supply one to three vault addresses and an optional block number. The Rust CLI and local web app measure the asset balance increase and shares burned. Vaults in one replay must have the same underlying token.

## Analyze a wallet

Use a current stable Rust toolchain and Cargo. Run either case from the project or extracted CLI source folder.

```sh
cargo run --locked -- discover --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e
cargo run --locked -- replay --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e --vault 0xdd0f28e19c1780eb6396170735d45153d261490d --vault 0xbeef01735c132ada46aa9aa4c54623caa92a64cb --block 26556648 --out runs/usdc-001
cargo run --locked -- replay --wallet 0xeb417305447d7c58f79ce31f0f313d2c1a548f03 --vault 0xbeef0c075da5d01112ae5cf34d257074fb5ddb2f --block 26500641 --out runs/eurcv-001
cargo run --locked -- scan --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e --block 26556648
cargo run --locked -- local --block 26556648
cargo run --locked -- stress --case pair.toml --steps 4
```

Omitting `--block` resolves the latest finalized Ethereum block once. Discovery ranks positions by previewed assets. `scan` then replays each overlapping same-asset group, using up to three vaults so every withdrawal order is tested. Open the generated `exitcheck.html` offline or read `report.json`. The JSON stores token amounts as decimal strings and shares in raw units. The optional `--json` flag writes an envelope with both the report and HTML to standard output.

| Saved replay | Ethereum state block | Direct withdrawal result |
| --- | ---: | --- |
| USDC-001 | 26,556,648 | Both Gauntlet USDC Prime and Steakhouse USDC orders paid 6,252,423.313667 USDC. |
| WETH-001 | 26,556,648 | Gauntlet WETH Prime then Steakhouse Prime ETH paid 2,562.779238 WETH. The reverse order paid 2,897.699997 WETH. |
| EURCV-001 | 26,500,641 | Steakhouse Prime EURCV returned about 103.13 million EURCV with a zero `maxWithdraw` hint. The next tested request reverted about 231 EURCV higher. |

The EURCV case uses the holder and state block identified in [CryptoSlate’s original report](https://cryptoslate.com/morphos-largest-euro-stablecoin-vault-is-e13-8-million-short-of-covering-its-biggest-depositors-exit/). Its interface figures were observed separately. The USDC pair illustrates a real portfolio where reversing the order gave equal proceeds.

### How the replay works

1. Resolve the chain ID, block hash and timestamp. Each [eth_simulateV1](https://geth.ethereum.org/docs/interacting-with-geth/rpc/ns-eth) request starts from that block and executes in a temporary child block 12 seconds later. The engine checks the returned parent hash, block number, timestamp and response length every time.
2. Read the owner’s shares and value them with `previewRedeem` in the simulation. Try a direct `withdraw` up to the opening value. Verify the actual token and share balance changes.
3. After a revert, use `maxWithdraw` as a search hint. Probe up to 20 candidate amounts and check one atomic unit if needed. Partial results are tested lower bounds. The interval up to the smallest tested revert assumes success is monotonic. RPC failures stop the run.
4. For each second vault probe, replay the first successful withdrawal within the same temporary block. Reverse the order from the original state. Each vault receives one turn. The tool models direct calls as the holder with transaction validation disabled. Wallet permissions, actual transaction inclusion, gas costs, Public Allocator and forced deallocation are outside the test.

The default public endpoint is `https://eth.drpc.org`. Copy `.env.example` if you want a reminder of that setting, then set `EXITCHECK_RPC_URL` in the shell that starts the CLI or local server to choose another mainnet provider. It must support `eth_simulateV1` and retain the requested state. Public wallet and vault addresses are sent to that provider. Replays use read-only RPC requests and require no private key.

`exitcheck local` starts an Anvil fork on `http://127.0.0.1:8545` when Foundry is installed, including `~/.foundry/bin`. If a node is already listening there, the command leaves it running. Point `EXITCHECK_RPC_URL` at that local node to replay against the fork. Anvil 1.3 reports the simulated block with a zero parent hash and the fork block number, and it reports a reverted call as `execution failed`. ExitCheck accepts that metadata and those revert results from Anvil. On Windows with WSL, run the command from Ubuntu so it uses the Foundry install in WSL.

## Synthetic control

The included synthetic portfolio holds 8,000 USDC in each vault. Both vaults can draw from the shared market first. Vault A can draw 8,000 USDC from the fallback market, while Vault B can draw only 1,000 there.

| Withdrawal order | Received | Still in the vaults |
| --- | ---: | ---: |
| Vault A → Vault B | 9,000 USDC | 7,000 USDC |
| Vault B → Vault A | 16,000 USDC | 0 USDC |

## Run the website

On Windows with WSL, open the checkout from Ubuntu with `cd /mnt/d/projects/ExitCheck`. Use the Node.js and Rust toolchains installed in WSL. If `nvm` is installed, `nvm use` reads `.nvmrc`.

Use Node.js 20.19+ on the 20.x line, or 22.12+ on a newer line, and npm. From the project folder run:

```sh
npm ci
npm run dev
```

Open [Analyze a wallet](http://127.0.0.1:5173/replay) at the local address printed by Vite. The development and preview servers build the Rust CLI on demand for new replays. The first build can take a few minutes. After `npm run build`, `npm run serve` starts a standalone server on [http://127.0.0.1:4173](http://127.0.0.1:4173) with the same `/api/replay` backend. Copy `.env` from `.env.example` if you want the CLI and server to read `EXITCHECK_RPC_URL` from a file. The website includes three saved Ethereum cases and bundles its fonts locally.

| Path | What you can do |
| --- | --- |
| `/` | Switch the withdrawal order and see the proceeds change. |
| `/replay` | Enter addresses, test a pinned or finalized block, or load a saved case. |
| `/report` | Inspect each market draw, compare sequences and export HTML or JSON. |
| `/report?order=ba` | Share the report with Vault B selected first. |
| `/exitcheck.html` | Open the standalone sample directly. The generated file also opens from disk. |
| `/research` | Search and filter case files. |
| `/research/eurcv-001` | Inspect the direct withdrawal interval and rerun the historical case. |
| `/research/usdc-001` | Read the two-vault USDC replay where both orders paid the same proceeds. |
| `/research/weth-001` | Read the two-vault WETH replay where reversing the order changed the proceeds, then inspect the saved case. |
| `/research/pair-001` | Read the explanation of the reproducible two-vault control. |
| `/docs` | Get the Rust source, download the case and copy the CLI commands. |

## Run the CLI

Install a current stable Rust toolchain with Cargo. The downloadable CLI archive includes the crate and the sample case. From its extracted folder or the project checkout, run the sample with Cargo.

```sh
cargo run --locked -- analyze --case pair.toml --out runs/pair
```

Open `runs/pair/exitcheck.html` in a browser. It includes both orders, the per-vault steps and the market balances in one file. It works offline, including its order selector and expandable tables. Use `runs/pair/report.json` for machine-readable results.

To install the command locally:

```sh
cargo install --path . --locked
exitcheck demo
exitcheck analyze --case pair.toml
```

To try another case, copy `pair.toml` and edit the two positions, the free liquidity of each market and the ordered capacities in each vault's queue. All amounts are nonnegative whole tokens of the same asset. Both runs start with identical balances. Each step draws the smallest of the remaining position, the vault's capacity for that market and the liquidity still available there.

## Project layout

| Location | Responsibility |
| --- | --- |
| `cli/rpc.rs`, `cli/replay.rs` | Pin Ethereum state, execute ordered contract calls, verify balance changes and bound partial exits. |
| `cli/discover.rs`, `cli/morpho.rs` | Find Morpho vault positions, shared markets and constrained liquidity. |
| `scripts/replay-handler.mjs`, `scripts/server.mjs` | Local backend. Vite and `npm run serve` share `/api/replay`, `/api/discover` and `/api/health`. |
| `cli/model.rs` | Validate the case, reset balances per run and record every withdrawal. |
| `cli/html.rs`, `cli/standalone.html` | Render the portable report with inline CSS and native HTML controls. |
| `pair.toml`, `report.json`, `exitcheck.html` | Sample input and outputs from the Rust model. |
| `src/model.ts` | Read the generated results, format amounts and preserve the selected order on export. |
| `src/components/` | Navigation, order selector, command copying and the original canvas flow graphic. |
| `src/pages/` | React pages for the overview, report, research and CLI documentation. |

## Build and verify

```sh
npm run fixtures
cargo test --locked
npm test
npm run build
npm run preview
```

GitHub Actions runs `cargo test --locked`, `npm test` and `npm run build` on pushes to `main` and on pull requests.

`npm run fixtures` regenerates the two sample outputs and the downloadable CLI source archive. A normal web build uses the included files and requires only Node and npm. Vite writes the static site to `dist/`. A static host should serve existing files first, including `exitcheck.html`, and fall back to `index.html` for application routes.

Static hosting of `dist/` supports browsing the saved results and synthetic control. New replays require `npm run dev`, `npm run serve`, or the Rust CLI. A Vercel deploy of this site uses `vercel.json` so application routes fall back to `index.html`.

This project is released under the MIT License. See `LICENSE`.
