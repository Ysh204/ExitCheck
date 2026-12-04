import { useState } from 'react'
import { Link } from 'react-router-dom'
import { Box, ChevronDown, Code2, Download, FileText, GitCompareArrows, Layers3, ListTree, Network } from 'lucide-react'
import { AnimatedValue, OrderSwitch, useOrder } from '../components/UI'
import { asset, best, coverage, downloadReport, downloadText, format, orderName, report, runFor, worst, type Run } from '../model'

function StepRow({step, number}: {step: Run['steps'][number]; number: number}) {
  const [expanded,setExpanded] = useState(false)
  const vault = report.case.vaults[step.vault]
  return <div className="step">
    <button type="button" className="step-main" onClick={()=>setExpanded(!expanded)} aria-expanded={expanded}
        aria-controls={'draws-' + step.vault}>
      <span className={'vault-symbol vault-' + step.vault}>{String.fromCharCode(65+step.vault)}</span>
      <span className="step-name"><strong>{vault.name}</strong><small>Step {number} · {step.draws.length} {step.draws.length===1?'market checked':'markets checked'}</small></span>
      <span className="step-amount">{format(step.received)} <small>{asset}</small></span>
      <ChevronDown size={16} className={expanded?'flipped':''}/>
    </button>
    <div className="step-detail" hidden={!expanded} id={'draws-' + step.vault}>
      <div className="wrap-table"><table className="numeric-table"><thead><tr><th>Market</th><th>Free before</th><th>Drawn</th><th>Free after</th></tr></thead>
        <tbody>{step.draws.map(draw=><tr key={draw.market}>
          <th scope="row">{report.case.markets.find(m=>m.id===draw.market)?.name}</th>
          <td>{format(draw.free_before)}</td><td>{format(draw.amount)}</td><td>{format(draw.free_after)}</td>
        </tr>)}</tbody></table></div>
    </div>
  </div>
}

export function ReportPage() {
  const [order,setOrder] = useOrder()
  const run = runFor(order)
  return <div className="shell inner-page report-page">
    <div className="crumbs"><Link to="/">Overview</Link><span>/</span>Simulator</div>
    <div className="page-heading">
      <div><div className="kicker"><span className="kicker-line"/>Synthetic case · {asset}</div><h1>Withdrawal report<span className="title-dot">.</span></h1>
        <p>Compare two direct exits from the same {format(report.position)} {asset} portfolio.</p></div>
      <div className="action-row"><button type="button" className="btn secondary" onClick={()=>downloadText('report.json', JSON.stringify(report,null,2),'application/json')}><Code2 size={15}/>JSON</button>
      <button type="button" className="btn primary" onClick={()=>downloadReport(order)}><Download size={15}/>Save HTML</button></div>
    </div>
    <section className="report-hero">
      <div className="report-hero-top"><span className="panel-title"><GitCompareArrows size={17}/>Withdrawal sequence</span><OrderSwitch order={order} onChange={setOrder}/></div>
      <div className="report-metrics" aria-live="polite">
        <div className="main-metric"><span className="small-label">Withdrawn</span><strong><AnimatedValue value={format(run.total)}/> <small>{asset}</small></strong></div>
        <div className={run.remaining > 0 ? 'constrained' : ''}><span className="small-label">Remaining exposure</span><strong><AnimatedValue value={format(run.remaining)}/> <small>{asset}</small></strong></div>
        <div><span className="small-label">Exit coverage</span><strong><AnimatedValue value={coverage(run.total)}/></strong></div>
      </div>
      <div className="flow-meter"><span style={{width:coverage(run.total)}}/></div>
      <div className="flow-foot"><span>{orderName(run)}</span><span>One pass per vault</span></div>
    </section>
    <div className="report-columns">
      <section className="data-panel">
        <div className="panel-h"><ListTree size={18}/><h2>Withdrawal steps</h2></div>
        <p className="panel-sub">Inspect each step to see how market liquidity changes.</p>
        {run.steps.map((step,index)=><StepRow key={order+step.vault} step={step} number={index+1}/>)}
        <div className="step-summary"><span className="small-label">Total received</span><span>{format(run.total)} {asset}</span></div>
      </section>
      <section className="data-panel">
        <div className="panel-h"><GitCompareArrows size={18}/><h2>Order comparison</h2></div>
        <p className="panel-sub">Both sequences begin with identical market balances.</p>
        {report.runs.map((candidate,i)=><button key={i} type="button" className="comparison" aria-pressed={run===candidate} onClick={()=>setOrder(i===0?'ab':'ba')}>
          <span className="comparison-line"><span>{orderName(candidate)}</span><b>{format(candidate.total)} <small>{asset}</small></b></span>
          <span className="comparison-track"><i style={{width:coverage(candidate.total)}}/></span>
        </button>)}
        <div className="step-summary"><span className="small-label">Order spread</span><span>{format(best-worst)} {asset}</span></div>
      </section>
    </div>
    <section className="report-market"><div className="section-heading"><div><div className="kicker"><Network size={14}/>Dependencies</div><h2>Where the liquidity comes from</h2></div></div>
      <div className="market-cards">{report.case.markets.map(m=><div key={m.id} className="market-card">
        <div className="market-card-head"><Box size={19}/><h3>{m.name}</h3><span className="table-meta">{m.id}</span></div>
        <p>{report.case.vaults.every(v=>v.queue[0]?.market===m.id)?'Both vaults draw here first. Each successful exit reduces the balance available to the next.':'Each vault can draw up to its capacity here, subject to the remaining market balance.'}</p>
        <dl><div><dt>Opening liquidity</dt><dd>{format(m.liquidity)} {asset}</dd></div>
          {report.case.vaults.map(v=><div key={v.name}><dt>{v.name} capacity</dt><dd>{format(v.queue.find(q=>q.market===m.id)?.capacity ?? 0)} {asset}</dd></div>)}</dl>
      </div>)}</div>
    </section>
    <div className="model-note"><Layers3 size={18}/><div><h3>Simulation assumptions</h3><p>Whole-token amounts, fixed capacities and one exit per vault. Both orders exclude gas, fees and interest. Remaining exposure represents the position left after the tested sequence.</p></div></div>
    <Link className="text-link" to="/docs"><FileText size={16}/>Reproduce this report locally</Link>
  </div>
}
