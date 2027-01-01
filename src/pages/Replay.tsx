import { useEffect, useRef, useState, type FormEvent } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { Activity, ArrowUpRight, Check, Code2, Download, LoaderCircle, Play, Wallet } from 'lucide-react'
import { OrderSwitch } from '../components/UI'
import { downloadReport, downloadText, type Order } from '../model'
import usd from '../cases/usdc-001.json'
import weth from '../cases/weth-001.json'
import eur from '../cases/eurcv-001.json'
import './replay.css'

type Step = Omit<typeof usd.runs[number]['steps'][number], 'max_withdraw_hint' | 'next_reverted'> & {
  max_withdraw_hint: string | null
  next_reverted: string | null
}
type Replay = Omit<typeof usd, 'runs'> & {
  runs: { total: string; remaining: string; steps: Step[] }[]
}
type Result = {report: Replay; html?: string}
const examples = [
  {id:'usdc-001', title:'Gauntlet + Steakhouse', subtitle:'Two vaults · USDC', report:usd},
  {id:'weth-001', title:'Gauntlet + Steakhouse ETH', subtitle:'Two vaults · WETH', report:weth},
  {id:'eurcv-001', title:'Steakhouse Prime', subtitle:'One vault · EURCV', report:eur},
]
const fields = [
  ['wallet','Wallet address'], ['a','Vault A'], ['b','Vault B'], ['c','Vault C'], ['block','Ethereum block'],
] as const
type Discovery = {
  positions: {vault: string; name: string; symbol: string; assets: string}[]
  groups: {symbol: string; vaults: string[]; shared_markets: {market: string; constrained: boolean}[]}[]
}

// Keep exact decimal strings for the audit trail, including 18-decimal assets.
function amount(value: string) {
  const [whole, fraction] = value.split('.')
  const integer = BigInt(whole).toLocaleString('en-US')
  if (!fraction) return integer
  if (fraction.length <= 6) return integer + '.' + fraction
  if (whole === '0' && /^0{4}/.test(fraction)) return '<0.0001'
  return '≈ ' + integer + '.' + fraction.slice(0, 4)
}

function Balance({value}: {value: string}) {
  return <span title={value}>{amount(value)}</span>
}

function ReplayResult({result}: {result:Result}) {
  const [runIndex,setRunIndex] = useState(0)
  const {report,html} = result
  const run = report.runs[runIndex] ?? report.runs[0]
  const paired = report.runs.length > 1
  const order: Order = runIndex === 1 ? 'ba' : 'ab'
  const partial = run.steps.some(s=>s.next_reverted !== null)
  const unit = report.symbol
  return <section className="replay-result" aria-label="Replay results">
    <div className="result-heading"><span className="panel-title"><Check size={16}/>{html?'Replay complete':'Saved replay'}</span>
      <span className="small-label">Block {report.block_number.toLocaleString('en-US')}</span></div>
    <div className="result-body">
      <div className="result-top"><div className="kicker">{partial?'Tested lower bound':'Received'} · {unit}</div>
        {report.runs.length === 2 && <OrderSwitch order={order} onChange={next=>setRunIndex(next==='ba'?1:0)}/>}</div>
      <h2><Balance value={run.total}/></h2>
      <div className="result-sums"><span>Opening value <b><Balance value={report.position}/></b></span>
        <span>Remaining <b><Balance value={run.remaining}/></b></span></div>
      {paired && <div className="replay-comparison">
        {report.runs.map((item,i)=><button type="button" key={i} aria-pressed={run===item} onClick={()=>setRunIndex(i)}>
          <span>{item.steps.map(s=>report.vaults[s.vault].name).join(' → ')}</span>
          <strong><Balance value={item.total}/> {unit}</strong>
        </button>)}
      </div>}
      <h3>Withdrawal steps</h3>
      {run.steps.map((step,i)=>{
        const vault = report.vaults[step.vault]
        return <details key={runIndex+'-'+step.vault} className="replay-step" open={!paired}>
          <summary>{i+1}. {vault.name}<b><Balance value={step.received}/> {unit}</b></summary>
          <dl>
            <div><dt>Vault</dt><dd>{vault.address}</dd></div>
            <div><dt>Preview at step</dt><dd>{step.preview_assets}</dd></div>
            <div><dt>maxWithdraw hint</dt><dd>{step.max_withdraw_hint ?? 'Unavailable'}</dd></div>
            <div><dt>Received</dt><dd>{step.received}</dd></div>
            {step.next_reverted !== null && <div><dt>Smallest tested revert</dt><dd>{step.next_reverted}</dd></div>}
            <div><dt>Shares burned, raw</dt><dd>{step.shares_burned_raw}</dd></div>
            <div><dt>Withdrawal probes</dt><dd>{step.probes}</dd></div>
          </dl>
        </details>
      })}
      <p className="replay-note">{partial?'The successful amount is a lower bound. The next tested amount reverted. Remaining assets may become available later.':'The wallet’s asset balance and vault shares were checked after each successful withdrawal.'}</p>
      <details className="replay-step"><summary>Replay details</summary>
        <dl><div><dt>Wallet</dt><dd>{report.wallet}</dd></div><div><dt>Block hash</dt><dd>{report.block_hash}</dd></div>
        <div><dt>Underlying asset</dt><dd>{report.asset}</dd></div>
        <div><dt>Simulation time</dt><dd>{new Date(report.simulation_timestamp*1000).toISOString()}</dd></div></dl>
      </details>
      <div className="action-row">
        <button className="btn secondary" type="button" onClick={()=>downloadText('report.json',JSON.stringify(report,null,2),'application/json')}><Code2 size={15}/>JSON</button>
        {html && <button className="btn primary" type="button" onClick={()=>report.runs.length===2?downloadReport(order,html):downloadText('exitcheck.html',html,'text/html;charset=utf-8')}><Download size={15}/>Save HTML</button>}
      </div>
    </div>
  </section>
}

export function ReplayPage() {
  const [params] = useSearchParams()
  const initial = examples.find(item=>item.id===params.get('case'))
  return <ReplayForm key={initial?.id ?? 'new'} initial={initial?.report}/>
}

function ReplayForm({initial}: {initial?:Replay}) {
  const [form,setForm] = useState({
    wallet:initial?.wallet ?? '', a:initial?.vaults[0].address ?? '',
    b:initial?.vaults[1]?.address ?? '', c:initial?.vaults[2]?.address ?? '',
    block:initial?.block_number.toString() ?? '',
  })
  const [discovery,setDiscovery] = useState<Discovery | null>(null)
  const [result,setResult] = useState<Result | null>(initial?{report:initial}:null)
  const [error,setError] = useState('')
  const [busy,setBusy] = useState(false)
  const active = useRef<AbortController | null>(null)
  useEffect(()=>()=>active.current?.abort(),[])

  async function submit(event:FormEvent) {
    event.preventDefault()
    if (active.current) return
    const vaults = [form.a,form.b,form.c].filter(Boolean)
    if (new Set(vaults.map(value=>value.toLowerCase())).size !== vaults.length) {
      setError('Choose distinct vaults or leave the extra vault fields blank.')
      return
    }
    setError('')
    setBusy(true)
    setResult(null)
    const controller = new AbortController()
    active.current = controller
    try {
      const response = await fetch('/api/replay',{
        method:'POST', headers:{'Content-Type':'application/json'},
        body:JSON.stringify({wallet:form.wallet,vaults,block:form.block}), signal:controller.signal,
      })
      if (!response.headers.get('content-type')?.includes('application/json')) {
        throw new Error('Start the local ExitCheck server with npm run dev or npm run serve to run a new replay.')
      }
      const payload = await response.json()
      if (!response.ok) throw new Error(payload.error || 'Replay failed. Please retry.')
      if (payload.report?.mode !== 'ethereum_direct_withdraw' || !payload.html) throw new Error('Unexpected replay response.')
      setResult(payload)
    } catch (err) {
      if (!controller.signal.aborted) setError(err instanceof Error ? err.message : 'Connection failed. Please retry.')
    } finally {
      active.current = null
      setBusy(false)
    }
  }

  return <div className="shell inner-page replay-page">
    <div className="crumbs"><Link to="/">Overview</Link><span>/</span>Analyze</div>
    <div className="page-heading"><div><div className="kicker"><span className="kicker-line"/>Ethereum · ERC-4626</div>
      <h1>Analyze a wallet<span className="title-dot">.</span></h1>
      <p>Find a wallet’s Morpho vaults, then test direct withdrawals across one to three vaults that share the same asset.</p>
    </div></div>
    <div className="replay-layout">
      <form className="replay-form" onSubmit={submit}>
        <fieldset disabled={busy}>
          <legend className="panel-title"><Wallet size={16}/>Portfolio</legend>
          {fields.map(([key,label])=>{
            const block = key==='block'
            return <label key={key}><span>{label}{(block || key==='b' || key==='c') && <small>Optional</small>}</span>
              <input name={key} value={form[key]} autoComplete="off" spellCheck={false}
                required={key==='wallet'||key==='a'} inputMode={block?'numeric':'text'} maxLength={block?15:42}
                pattern={block?'[0-9]{1,15}':'0x[a-fA-F0-9]{40}'}
                title={block?'Enter a decimal block number':'Enter a 0x-prefixed Ethereum address'}
                placeholder={block?'Latest finalized block':'0x…'}
                onChange={e=>{setForm({...form,[key]:e.target.value.trim()});setResult(null);setError('')}}/>
            </label>
          })}
          <button className="btn secondary" type="button" onClick={async()=>{
            if (!form.wallet) { setError('Enter a wallet address to find vaults.'); return }
            setError(''); setBusy(true); setDiscovery(null)
            try {
              const response = await fetch('/api/discover',{
                method:'POST', headers:{'Content-Type':'application/json'},
                body:JSON.stringify({wallet:form.wallet,block:form.block}),
              })
              if (!response.headers.get('content-type')?.includes('application/json')) {
                throw new Error('Start the local ExitCheck server with npm run dev or npm run serve to find vaults.')
              }
              const payload = await response.json()
              if (!response.ok) throw new Error(payload.error || 'Discovery failed. Please retry.')
              setDiscovery(payload)
              const sameAsset = payload.groups?.find((group:Discovery['groups'][number])=>group.vaults.length>1)
              const chosen = (sameAsset?.vaults ?? payload.positions?.map((item:{vault:string})=>item.vault) ?? []).slice(0,3)
              setForm(current=>({...current,a:chosen[0] ?? current.a,b:chosen[1] ?? '',c:chosen[2] ?? ''}))
            } catch (err) {
              setError(err instanceof Error ? err.message : 'Connection failed. Please retry.')
            } finally { setBusy(false) }
          }}>Find vaults</button>
          <button className="btn primary" type="submit">{busy?<LoaderCircle className="spin" size={16}/>:<Play size={15}/>}{busy?'Simulating withdrawals…':'Run replay'}</button>
        </fieldset>
        {discovery && <div className="replay-discovery">
          <h2>Discovered positions</h2>
          {discovery.positions.map(item=><button type="button" key={item.vault} className="example-link" onClick={()=>setForm(current=>{
            if (!current.a) return {...current,a:item.vault}
            if (!current.b) return {...current,b:item.vault}
            return {...current,c:item.vault}
          })}>
            <span><strong>{item.name}</strong><small>{item.assets} {item.symbol}</small></span>
          </button>)}
          {discovery.groups.filter(group=>group.shared_markets.length>0).map(group=><p key={group.symbol} className="replay-note">
            {group.symbol}: {group.shared_markets.length} shared market{group.shared_markets.length===1?'':'s'}
            {group.shared_markets.some(market=>market.constrained)?' · some markets are tighter than the vaults’ combined supply':''}
          </p>)}
        </div>}
        {busy && <button type="button" className="text-link" onClick={()=>active.current?.abort()}>Cancel replay</button>}
        {error && <p role="alert" className="replay-error">{error}</p>}
        <p className="replay-note">Read-only simulation. The local engine sends public addresses to the configured Ethereum RPC, which defaults to dRPC. No signature is needed.</p>
        {initial && <Link className="text-link" to="/replay">Clear example</Link>}
      </form>
      <div aria-live="polite" className="replay-output">
        {busy ? <section className="replay-empty"><Activity size={28}/><h2>Replaying contract calls…</h2>
          <p>Each attempt starts from the same Ethereum state. A partial exit can take several probes.</p></section>
        : result ? <ReplayResult result={result}/> :
        <section className="replay-empty"><div className="kicker">Saved Ethereum replays</div>
          <h2>Try a public example</h2>
          <p>Inspect the measured balance changes, then rerun the same wallet and block.</p>
          {examples.map(item=><Link key={item.id} className="example-link" to={'/replay?case='+item.id}
            onClick={()=>{
              if (initial === item.report) {
                setForm({wallet:initial.wallet,a:initial.vaults[0].address,b:initial.vaults[1]?.address ?? '',c:initial.vaults[2]?.address ?? '',block:String(initial.block_number)})
                setResult({report:initial})
                setError('')
              }
            }}>
            <span><strong>{item.title}</strong><small>{item.subtitle} · Block {item.report.block_number.toLocaleString('en-US')}</small></span><ArrowUpRight size={19}/>
          </Link>)}
          <p>ExitCheck starts from the selected block and simulates calls 12 seconds later. It tests the direct vault route. Alternative liquidity routes and transaction costs are outside this replay.</p>
        </section>}
      </div>
    </div>
  </div>
}
