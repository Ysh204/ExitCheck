import { Activity, BookOpen, Box, ChevronRight, CirclePlay, GitCompareArrows, Layers3, Network, Route, Wallet } from 'lucide-react'
import { Link } from 'react-router-dom'
import { AnimatedValue, CopyCommand, OrderSwitch, useOrder } from '../components/UI'
import { FlowGraphic } from '../components/FlowGraphic'
import { asset, best, coverage, format, orderQuery, report, runFor, worst } from '../model'

export function Home() {
  const [order, setOrder] = useOrder()
  const run = runFor(order)
  const reportUrl = '/report' + orderQuery(order)
  return <>
    <div className="hero-wrap">
      <div className="shell hero">
        <div className="hero-copy">
          <div className="kicker"><span className="kicker-line"/>DeFi liquidity simulator</div>
          <h1>How much can<br/>you <em>withdraw?</em></h1>
          <p>Rehearse your exit across DeFi vaults. See how shared liquidity and withdrawal order change what you can take out.</p>
          <div className="hero-actions">
            <Link className="btn primary" to="/replay"><Wallet size={16}/>Analyze wallet</Link>
            <Link className="btn secondary" to={reportUrl}><CirclePlay size={16}/>Explore simulator</Link>
          </div>
          <CopyCommand command="exitcheck analyze --case pair.toml"/>
        </div>
        <section className="flow-panel" aria-labelledby="flow-title">
          <div className="flow-head">
            <div className="panel-title" id="flow-title"><Activity size={15}/>Withdrawal flow</div>
            <span className="fixture-tag"><span/>Synthetic demo</span>
          </div>
          <FlowGraphic order={order}/>
          <div className="flow-readout">
            <div aria-live="polite"><span className="small-label">Withdrawable</span>
              <div className="hero-amount"><AnimatedValue value={format(run.total)}/> <small>{asset}</small></div>
            </div>
            <div className="sequence"><span className="small-label">Withdrawal order</span>
              <OrderSwitch order={order} onChange={setOrder}/>
            </div>
          </div>
          <div className="flow-meter"><span style={{width:coverage(run.total)}}/></div>
          <div className="flow-foot"><span>{coverage(run.total)} of position</span><span>Direct route</span></div>
        </section>
      </div>
    </div>
    <section className="overview-stats" aria-label="Synthetic case summary"><div className="shell stats-grid">
      <div><span><Layers3 size={15}/>Opening position</span><strong>{format(report.position)} <small>{asset}</small></strong></div>
      <div><span><Network size={15}/>Portfolio composition</span><strong>{report.case.vaults.length} <small>vaults</small> <i>/</i> {report.case.markets.length} <small>markets</small></strong></div>
      <div><span><GitCompareArrows size={15}/>Order spread</span><strong>{format(best-worst)} <small>{asset}</small></strong></div>
      <div><span><Route size={15}/>Sequences tested</span><strong>2 <small>of</small> 2</strong></div>
    </div></section>
    <section className="shell anatomy-section">
      <div className="section-intro"><div className="kicker"><span className="kicker-line"/>Inside the simulation</div>
      <h2>Why order changes the result</h2>
      <p>Tested alone, {report.case.vaults[0].name} pays {format(report.isolated[0])} {asset} and {report.case.vaults[1].name} pays {format(report.isolated[1])} {asset}. In sequence, the second vault can draw only from liquidity the first leaves behind.</p>
      <Link className="text-link" to={reportUrl}>Inspect the withdrawal steps <ChevronRight size={15}/></Link></div>
      <div className="market-table">
        <div className="mini-cap"><Network size={15}/>Market access <span>{asset}</span></div>
        <table><thead><tr><th>Liquidity source</th>{report.case.vaults.map(v=><th key={v.name}>{v.name}</th>)}</tr></thead><tbody>
          {report.case.markets.map(m => <tr key={m.id}><th scope="row"><Box size={14}/>{m.name}</th>
            {report.case.vaults.map(v => <td key={v.name}>{format(v.queue.find(q=>q.market === m.id)?.capacity ?? 0)}</td>)}</tr>)}
        </tbody></table>
      </div>
    </section>
    <section className="research-strip"><div className="shell research-teaser">
      <div><div className="kicker"><span className="kicker-line"/>Historical replay · EURCV-001</div>
        <h2>One vault, two measures of liquidity.</h2>
        <p>See how a direct withdrawal returned 103.13 million EURCV from Steakhouse Prime while maxWithdraw reported zero.</p></div>
      <Link className="paper-link" to="/research/eurcv-001">Read the case file <BookOpen size={16}/></Link>
    </div></section>
  </>
}
