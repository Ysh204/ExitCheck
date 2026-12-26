import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter, Route, Routes } from 'react-router-dom'
import '@fontsource/ibm-plex-mono/latin-400.css'
import '@fontsource/instrument-serif/latin-400.css'
import '@fontsource/instrument-serif/latin-400-italic.css'
import { Layout, NotFound } from './components/UI'
import { Home } from './pages/Home'
import { ReportPage } from './pages/Report'
import { ReplayPage } from './pages/Replay'
import { ResearchArticle, ResearchIndex } from './pages/Research'
import { Docs } from './pages/Docs'
import './styles.css'
import './content.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode><BrowserRouter><Routes>
    <Route element={<Layout/>}>
      <Route index element={<Home/>}/>
      <Route path="report" element={<ReportPage/>}/>
      <Route path="replay" element={<ReplayPage/>}/>
      <Route path="research" element={<ResearchIndex/>}/>
      <Route path="research/eurcv-001" element={<ResearchArticle caseId="eurcv-001"/>}/>
      <Route path="research/pair-001" element={<ResearchArticle caseId="pair-001"/>}/>
      <Route path="research/usdc-001" element={<ResearchArticle caseId="usdc-001"/>}/>
      <Route path="research/weth-001" element={<ResearchArticle caseId="weth-001"/>}/>
      <Route path="docs" element={<Docs/>}/>
      <Route path="*" element={<NotFound/>}/>
    </Route>
  </Routes></BrowserRouter></StrictMode>,
)
