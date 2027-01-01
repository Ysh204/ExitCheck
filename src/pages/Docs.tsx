import { Link } from 'react-router-dom'
import { Braces, ChevronRight, Download, FileCode2, FileText, FolderCode, Terminal } from 'lucide-react'
import { CopyCommand } from '../components/UI'
import { asset, caseText, downloadText, format, orderName, report } from '../model'

const sections=[['install','Install the CLI'],['replay','Replay a wallet'],['case-file','Prepare a case'],['analyze','Run a simulation'],['export','Export a report']]
export function Docs() {
  return <div className="shell inner-page docs-page">
    <div className="crumbs"><Link to="/">Overview</Link><span>/</span>Documentation</div>
    <div className="docs-layout">
      <aside className="docs-aside"><div className="kicker">Getting started</div><nav aria-label="Documentation sections">
        {sections.map(([id,title])=><a key={id} href={'#'+id}>{title}</a>)}
      </nav><a className="source-download" href="/downloads/exitcheck-cli-0.1.0.tar.gz" download><FolderCode size={15}/>Download CLI source</a></aside>
      <div className="docs-content"><div className="kicker"><Terminal size={15}/>CLI documentation</div><h1>Run ExitCheck locally<span className="title-dot">.</span></h1>
        <p className="intro">Test direct withdrawals against pinned Ethereum state or reproduce the synthetic two-vault control. Both modes export JSON and offline HTML.</p>
        <section id="install"><h2>Install the CLI</h2>
          <p>Use a current stable Rust toolchain with Cargo. From the project checkout, run the command below. The downloadable source archive includes the same crate and sample case. Extract it and open its top-level folder before installing.</p>
          <CopyCommand command="cargo install --path . --locked"/>
          <a className="text-link" href="/downloads/exitcheck-cli-0.1.0.tar.gz" download><Download size={15}/>CLI source · tar.gz</a>
        </section>
        <section id="replay"><h2>Replay a wallet</h2>
          <p>Use <code>exitcheck discover --wallet</code> to list Morpho vaults and shared markets. Positions are ranked by previewed assets. <code>exitcheck scan --wallet</code> then replays each overlapping same-asset group, using up to three vaults. Replay one to three ERC-4626 vaults with the same asset. Two vaults compare both orders. Three vaults test every sequence.</p>
          <CopyCommand command="exitcheck discover --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e"/>
          <CopyCommand command="exitcheck scan --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e --block 26556648"/>
          <CopyCommand command="exitcheck replay --wallet 0x9fc3dc011b461664c835f2527fffb1169b3c213e --vault 0xdd0f28e19c1780eb6396170735d45153d261490d --vault 0xbeef01735c132ada46aa9aa4c54623caa92a64cb --block 26556648 --out runs/usdc-001"/>
          <p>Omit <code>--block</code> for the latest finalized block. Each probe runs 12 seconds after the chosen block in simulated time. The CLI uses public dRPC by default. Set <code>EXITCHECK_RPC_URL</code> to use another Ethereum RPC with <code>eth_simulateV1</code> and historical state support. <code>exitcheck local --block 26556648</code> starts an Anvil fork when Foundry is installed, then set <code>EXITCHECK_RPC_URL=http://127.0.0.1:8545</code>.</p>
          <CopyCommand command="exitcheck local --block 26556648"/>
          <p>Each result verifies the wallet’s asset increase and share reduction. A partial result gives a tested lower bound and the smallest request that reverted. Search assumes that larger amounts keep reverting. The RPC receives the public addresses.</p>
          <Link className="text-link" to="/replay">Analyze a wallet <ChevronRight size={15}/></Link>
        </section>
        <section id="case-file"><h2>Prepare a synthetic case</h2><p>The bundled <code>pair.toml</code> defines the two vaults, their positions, market liquidity and withdrawal queues. All amounts in this model are whole tokens.</p>
          <details className="code-reveal"><summary><FileCode2 size={16}/>View pair.toml <ChevronRight size={14}/></summary><pre>{caseText}</pre></details>
          <button className="text-link" type="button" onClick={()=>downloadText('pair.toml',caseText,'text/plain')}><Download size={15}/>Download case file</button>
        </section>
        <section id="analyze"><h2>Run a simulation</h2><p>From the directory containing the case file, compare both sequences. The built-in <code>exitcheck demo</code> also works from any directory.</p>
          <CopyCommand command="exitcheck analyze --case pair.toml"/>
          <pre className="terminal-output"><span>{report.case.name} · synthetic</span>{report.runs.map(run =>
            '\n' + orderName(run) + '   ' + format(run.total) + ' ' + asset + ' withdrawn')}</pre>
        </section>
        <section id="export"><h2>Export a report</h2><p>Pass an output directory to write the order results and every market draw. A repeat run replaces the two report files in that directory.</p>
          <CopyCommand command="exitcheck analyze --case pair.toml --out runs/pair"/>
          <div className="file-rows"><div><FileText/><a href="/exitcheck.html"><code>exitcheck.html</code></a><span>Standalone offline report</span></div><div><Braces/><code>report.json</code><span>Machine-readable results</span></div></div>
          <Link to="/report" className="text-link">Open the sample report <ChevronRight size={15}/></Link>
        </section>
      </div>
    </div>
  </div>
}
