import { useState } from 'react'
import { Link } from 'react-router-dom'
import { BookOpen, CalendarDays, ChevronLeft, ChevronRight, Database, ExternalLink, Search } from 'lucide-react'

const records = [
  {id:'EURCV-001', type:'Historical', date:'26 Nov 2026', title:'One vault, two measures of liquidity.', description:'A direct withdrawal of 103.13 million EURCV succeeded with maxWithdraw reporting zero.', state:'Direct route tested', path:'/research/eurcv-001'},
  {id:'PAIR-001', type:'Control', date:'Synthetic fixture', title:'Same queue, different exits.', description:'Two withdrawal sequences compete for the same 8,000 USDC in a shared market.', state:'Reproducible', path:'/research/pair-001'},
  {id:'USDC-001', type:'Historical', date:'Block 26,556,648', title:'Two vaults, the same proceeds.', description:'A wallet holding Gauntlet USDC Prime and Steakhouse USDC received 6.25 million USDC in either order.', state:'Both orders tested', path:'/replay?case=usdc-001'},
]
const source = 'https://cryptoslate.com/morphos-largest-euro-stablecoin-vault-is-e13-8-million-short-of-covering-its-biggest-depositors-exit/'
const docs = 'https://docs.morpho.org/developers/earn/tutorials/force-deallocate/'
const vault = 'https://app.morpho.org/ethereum/vault/0xbeef0C075Da5D01112AE5cF34d257074fB5DDB2f/steakhouse-prime-eurcv'

export function ResearchIndex() {
  const [filter,setFilter] = useState('All')
  const [query,setQuery] = useState('')
  const visible = records.filter(record => (filter==='All' || filter===record.type) &&
    [record.id,record.title,record.description,record.state].join(' ').toLowerCase().includes(query.trim().toLowerCase()))
  return <div className="paper-page"><div className="shell journal">
    <div className="crumbs"><Link to="/">Overview</Link><span>/</span>Research</div>
    <div className="journal-heading"><div className="kicker"><span className="kicker-line"/>ExitCheck research</div>
      <h1>The liquidity notebook<span>.</span></h1>
      <p>Ethereum withdrawal replays and reproducible controls for understanding how portfolios exit.</p></div>
    <div className="research-tools"><div className="filters" role="group" aria-label="Filter cases by type">
      {['All','Historical','Control'].map(item=><button type="button" key={item} aria-pressed={filter===item} onClick={()=>setFilter(item)}>
        {item==='All'?'All cases':item==='Control'?'Controls':'Historical'}</button>)}</div>
      <label className="search"><Search size={16}/><input type="search" value={query} onChange={e=>setQuery(e.target.value)} placeholder="Search case files" aria-label="Search case files"/></label>
    </div>
    <div className="case-list" aria-live="polite">
      {visible.map(record=><Link to={record.path} className="case-row" key={record.id}>
        <div className="case-id"><span>{record.id}</span><small>{record.type}</small></div>
        <div className="case-copy"><h2>{record.title}</h2><p>{record.description}</p>
          <div><span className="case-status ready">{record.state}</span><span>{record.date}</span></div></div>
        <ChevronRight size={22}/>
      </Link>)}
      {visible.length===0 && <div className="empty-state"><h2>No matching case files</h2><button type="button" onClick={()=>{setFilter('All');setQuery('')}}>Clear filters</button></div>}
    </div>
  </div></div>
}

export function ResearchArticle({historical}: {historical:boolean}) {
  const record = historical ? records[0] : records[1]
  return <div className="paper-page"><article className="article">
    <Link to="/research" className="back-link"><ChevronLeft size={16}/>All research</Link>
    <div className="kicker"><span className="kicker-line"/>{record.id} / {record.type==='Control'?'Synthetic control':'Historical replay'}</div>
    <h1>{record.title}</h1>
    <div className="article-meta"><span><CalendarDays size={14}/>{record.date}</span><span className="case-status ready">{record.state}</span></div>
    {historical ? <>
      <p className="lead">A large depositor’s balance, the liquidity shown in a vault interface and the proceeds of a direct withdrawal can each tell a different story.</p>
      <h2>The reported snapshot</h2>
      <p>On 26 November 2026, the largest address in Steakhouse Prime EURCV reportedly held a position worth 120.99 million EURCV. The interface displayed about 107.22 million EURCV in liquidity. Coverage of the case reported a lower ordinary withdrawal limit at Ethereum block 26,500,641.</p>
      <figure className="article-figure"><figcaption>Reported capacity <span>Million EURCV</span></figcaption>
        {[['Largest position',120.99],['Displayed liquidity',107.22],['Direct limit',103.1]].map(([name,value],i)=><div className="article-bar" key={name}>
          <div><span>{name}</span><b>{i===2?'≈ ':''}{value}</b></div><div className="paper-track"><span style={{width:Number(value)/120.99*100+'%'}}/></div>
        </div>)}
      </figure>
      <h2>What ExitCheck measured</h2>
      <p>We started with Ethereum block 26,500,641 and simulated a temporary child block 12 seconds later. The vault returned zero for <code>maxWithdraw</code>. In 20 direct withdrawal probes, the largest successful call increased the holder’s balance by 103,130,467.24 EURCV. A request for 103,130,698.02 EURCV reverted.</p>
      <p>That leaves a search interval of about 231 EURCV, assuming larger requests continue to revert. About 17.86 million EURCV of the opening value remained after the successful call.</p>
      <p className="research-note">This replay tests a single vault’s direct route. The earlier interface reading came from a separate snapshot. Forced deallocation and other alternative routes still need separate tests.</p>
      <Link className="btn paper-btn" to="/replay?case=eurcv-001"><Database size={15}/>Inspect and rerun EURCV-001</Link>
      <h2>Source material</h2><div className="sources">
        <a href={source} target="_blank" rel="noreferrer">Original EURCV snapshot and methodology · CryptoSlate <ExternalLink size={14}/></a>
        <a href={vault} target="_blank" rel="noreferrer">Steakhouse Prime EURCV · Morpho <ExternalLink size={14}/></a>
        <a href={docs} target="_blank" rel="noreferrer">Direct and force-deallocated withdrawals · Morpho <ExternalLink size={14}/></a>
      </div>
    </> : <>
      <p className="lead">Two vaults can reach the same markets in exactly the same order and still give their shared owner different results.</p>
      <h2>The control</h2><p>The wallet holds an 8,000 USDC position in each vault. Both draw first from market X, which has 8,000 USDC free, then from market Y, which also has 8,000. Vault A can access all of Y. Vault B can access only 1,000 there.</p>
      <h2>Reverse the sequence</h2><p>With A first, A takes 8,000 from X and B receives 1,000 from Y. With B first, B takes 8,000 from X and A can still withdraw its full 8,000 from Y. Reversing the sequence changes immediate proceeds by 7,000 USDC.</p>
      <p className="research-note">This deterministic fixture uses whole tokens, fixed capacities and one turn per vault. Its purpose is to test a mechanism. It does not estimate how often the effect occurs on-chain.</p>
      <h2>Reproduce the control</h2><p>The bundled Rust CLI computes both sequences from the same file. Each market draw records free liquidity before and after the step.</p>
      <div className="action-row"><Link className="btn paper-btn" to="/report"><Database size={15}/>Inspect results</Link><Link className="btn paper-light" to="/docs"><BookOpen size={15}/>Run locally</Link></div>
    </>}
  </article></div>
}
