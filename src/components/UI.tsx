import { useEffect, useRef, useState } from 'react'
import { Check, Copy, Terminal, X, Menu } from 'lucide-react'
import { Link, NavLink, Outlet, useLocation, useSearchParams } from 'react-router-dom'
import { orderQuery, type Order } from '../model'

export function useOrder(): [Order, (order: Order) => void] {
  const [params, setParams] = useSearchParams()
  const order = params.get('order') === 'ba' ? 'ba' : 'ab'
  return [order, (next: Order) => {
    setParams(next === 'ba' ? { order: next } : {}, { replace: true, preventScrollReset: true })
  }]
}

export function OrderSwitch({order, onChange}: {order: Order; onChange: (next: Order) => void}) {
  return <div className="order-switch" data-order={order} role="group" aria-label="Withdrawal order">
    {(['ab','ba'] as const).map(value =>
      <button key={value} type="button" aria-pressed={order === value} onClick={() => onChange(value)}
        aria-label={value === 'ab' ? 'Vault A then Vault B' : 'Vault B then Vault A'}>
        {value === 'ab' ? 'A → B' : 'B → A'}
      </button>)}
  </div>
}

export function AnimatedValue({value}: {value: string}) {
  return <span className="animated-value" key={value} role="img" aria-label={value}>
    {Array.from(value, (character, index) => <span key={index}
      aria-hidden="true" style={{animationDelay: index * 28 + 'ms'}}>{character}</span>)}
  </span>
}

export function CopyCommand({command}: {command: string}) {
  const [feedback, setFeedback] = useState<'copied' | 'select' | null>(null)
  const code = useRef<HTMLElement>(null)
  useEffect(() => {
    if (feedback === null) return
    const timer = window.setTimeout(() => setFeedback(null), 2200)
    return () => window.clearTimeout(timer)
  }, [feedback])

  async function copy() {
    try {
      await navigator.clipboard.writeText(command)
      setFeedback('copied')
    } catch {
      const selection = window.getSelection()
      if (selection && code.current) {
        const range = document.createRange()
        range.selectNodeContents(code.current)
        selection.removeAllRanges()
        selection.addRange(range)
      }
      setFeedback('select')
    }
  }

  return <div className="command">
    <span className="prompt" aria-hidden="true">$</span><code ref={code}>{command}</code>
    <button type="button" className="copy" onClick={copy} aria-label={'Copy command: ' + command} title="Copy command">
      {feedback === 'copied' ? <Check size={15}/> : <Copy size={15}/>}
    </button>
    <span className={feedback ? 'copy-feedback' : 'sr-only'} role="status">
      {feedback === 'copied' ? 'Copied' : feedback === 'select' ? 'Command selected. Use your copy shortcut.' : ''}
    </span>
  </div>
}

export function Brand() {
  return <span className="brand"><span className="brand-mark" aria-hidden="true"><i/><i/><i/></span>ExitCheck</span>
}

export function Layout() {
  const [menu, setMenu] = useState(false)
  const {pathname, search, hash} = useLocation()
  const menuButton = useRef<HTMLButtonElement>(null)
  const query = new URLSearchParams(search).get('order') === 'ba' ? orderQuery('ba') : ''
  useEffect(() => {
    const section = hash && document.getElementById(hash.slice(1))
    if (section) section.scrollIntoView()
    else window.scrollTo(0, 0)
  }, [pathname, hash])
  useEffect(() => {
    const title = pathname === '/' ? 'DeFi liquidity simulator' : pathname === '/report' ? 'Withdrawal report' :
      pathname === '/replay' ? 'Analyze a wallet' :
      pathname === '/docs' ? 'CLI documentation' : pathname === '/research' ? 'Research' :
      pathname === '/research/eurcv-001' ? 'EURCV-001 · Research' :
      pathname === '/research/pair-001' ? 'PAIR-001 · Research' :
      pathname === '/research/usdc-001' ? 'USDC-001 · Research' :
      pathname === '/research/weth-001' ? 'WETH-001 · Research' : 'Page unavailable'
    document.title = 'ExitCheck — ' + title
  }, [pathname])
  useEffect(() => {
    if (!menu) return
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') { setMenu(false); menuButton.current?.focus() }
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [menu])
  const nav = [
    {to:'/' + query, label:'Overview', end:true},
    {to:'/replay', label:'Analyze', end:false},
    {to:'/report' + query, label:'Simulator', end:false},
    {to:'/research', label:'Research', end:false},
    {to:'/docs', label:'Docs', end:false},
  ]
  const close = () => setMenu(false)
  return <>
    <a className="skip" href="#main">Skip to content</a>
    <header className="site-header">
      <div className="shell nav-shell">
        <Link to={'/' + query} onClick={close} aria-label="ExitCheck home"><Brand/></Link>
        <nav id="main-nav" className={menu ? 'site-nav is-open' : 'site-nav'} aria-label="Main navigation">
          {nav.map(item => <NavLink to={item.to} key={item.label} end={item.end} onClick={close}>{item.label}</NavLink>)}
        </nav>
        <div className="nav-tools"><Link className="header-cli" to="/docs" onClick={close}><Terminal size={15}/>Install CLI</Link>
        <button type="button" ref={menuButton} className="menu-button" onClick={() => setMenu(!menu)}
          aria-expanded={menu} aria-controls="main-nav" aria-label={menu ? 'Close navigation' : 'Open navigation'}>
          {menu ? <X size={20}/> : <Menu size={20}/>}</button></div>
      </div>
    </header>
    <main id="main" tabIndex={-1}><Outlet/></main>
    <footer className="site-footer"><div className="shell footer-inner">
      <Link to="/" aria-label="ExitCheck home"><Brand/></Link>
      <small>DeFi liquidity research</small>
      <nav aria-label="Footer navigation"><Link to="/report">Simulator</Link><Link to="/research">Research</Link><Link to="/docs">CLI docs</Link></nav>
    </div></footer>
  </>
}

export function NotFound() {
  return <section className="shell inner-page"><div className="kicker">404</div><h1>Page unavailable.</h1>
    <Link className="btn primary" to="/">Return to overview</Link></section>
}
