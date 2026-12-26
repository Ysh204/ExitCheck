import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join, normalize, resolve, sep } from 'node:path'
import { loadEnv } from './load-env.mjs'
import { handleDiscover, handleHealth, handleReplay } from './replay-handler.mjs'

loadEnv()

const root = resolve(process.cwd(), 'dist')
const port = Number(process.env.EXITCHECK_PORT || 4173)
const host = process.env.EXITCHECK_HOST || '127.0.0.1'
const types = {
  '.css': 'text/css; charset=utf-8',
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
}

function sendFile(res, file) {
  res.statusCode = 200
  res.setHeader('Content-Type', types[extname(file)] || 'application/octet-stream')
  createReadStream(file).pipe(res)
}

function safeFile(urlPath) {
  const decoded = decodeURIComponent(urlPath.split('?')[0])
  const relative = normalize(decoded).replace(/^([/\\])+/, '')
  const file = resolve(root, relative)
  if (file !== root && !file.startsWith(root + sep)) return null
  return file
}

const server = createServer(async (req, res) => {
  const path = req.url?.split('?')[0] || '/'
  if (path === '/api/health') return handleHealth(req, res)
  if (path === '/api/replay') return handleReplay(req, res)
  if (path === '/api/discover') return handleDiscover(req, res)
  if (!existsSync(root)) {
    res.statusCode = 503
    res.setHeader('Content-Type', 'text/plain; charset=utf-8')
    res.end('Build the website with npm run build before starting the ExitCheck server.')
    return
  }
  const requested = safeFile(path === '/' ? '/index.html' : path)
  if (requested && existsSync(requested) && statSync(requested).isFile()) return sendFile(res, requested)
  const fallback = join(root, 'index.html')
  if (existsSync(fallback)) return sendFile(res, fallback)
  res.statusCode = 404
  res.end('Not found')
})

server.listen(port, host, () => {
  console.log(`ExitCheck server http://${host}:${port}`)
})
