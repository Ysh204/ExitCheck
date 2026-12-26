import { execFile } from 'node:child_process'
import { existsSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { loadEnv } from './load-env.mjs'

const execute = promisify(execFile)
const address = /^0x[0-9a-f]{40}$/i
const binaryName = process.platform === 'win32' ? 'exitcheck.exe' : 'exitcheck'

let cachedBinary = null

export function argumentsFor(input) {
  if (!input || typeof input !== 'object') return null
  const { wallet, vaults, block } = input
  if (typeof wallet !== 'string' || !address.test(wallet) ||
      !Array.isArray(vaults) || vaults.length < 1 || vaults.length > 3 ||
      vaults.some(v => typeof v !== 'string' || !address.test(v))) return null
  const args = ['replay', '--json', '--wallet', wallet]
  for (const vault of vaults) args.push('--vault', vault)
  if (block !== undefined && block !== '') {
    if (typeof block !== 'string' || !/^[0-9]{1,15}$/.test(block)) return null
    args.push('--block', block)
  }
  return args
}

function existingBinary() {
  for (const folder of ['release', 'debug']) {
    const candidate = join(process.cwd(), 'target', folder, binaryName)
    if (existsSync(candidate)) return candidate
  }
  return null
}

function sourcesChangedSince(binary) {
  const builtAt = statSync(binary).mtimeMs
  const cliDir = join(process.cwd(), 'cli')
  if (existsSync(cliDir)) {
    for (const name of readdirSync(cliDir)) {
      if (!name.endsWith('.rs')) continue
      if (statSync(join(cliDir, name)).mtimeMs > builtAt) return true
    }
  }
  for (const name of ['Cargo.toml', 'Cargo.lock']) {
    const file = join(process.cwd(), name)
    if (existsSync(file) && statSync(file).mtimeMs > builtAt) return true
  }
  return false
}

export function reusableBinary() {
  if (cachedBinary && existsSync(cachedBinary) && !sourcesChangedSince(cachedBinary)) return cachedBinary
  const existing = existingBinary()
  if (existing && !sourcesChangedSince(existing)) return existing
  return null
}

async function resolveBinary(options) {
  const reusable = reusableBinary()
  if (reusable) {
    cachedBinary = reusable
    return reusable
  }
  const build = await execute('cargo', ['build', '--locked', '--bin', 'exitcheck', '--message-format=json'], options)
  const built = build.stdout.trim().split('\n')
    .filter(Boolean)
    .map(line => JSON.parse(line)).find(event => event.target?.name === 'exitcheck' && event.executable)
  cachedBinary = built?.executable ?? existingBinary()
  return cachedBinary
}

function fail(res, status, error) {
  res.statusCode = status
  res.setHeader('Content-Type', 'application/json')
  res.setHeader('Cache-Control', 'no-store')
  res.end(JSON.stringify({ error }))
}

export async function handleReplay(req, res) {
  loadEnv()
  res.setHeader('Content-Type', 'application/json')
  res.setHeader('Cache-Control', 'no-store')
  if (req.method !== 'POST' || !req.headers['content-type']?.startsWith('application/json')) {
    return fail(res, 400, 'Send a JSON replay request.')
  }
  if (req.headers.origin && req.headers.origin !== 'http://' + req.headers.host && req.headers.origin !== 'https://' + req.headers.host) {
    return fail(res, 403, 'Run the replay from your local ExitCheck page.')
  }
  let args
  try {
    let text = ''
    req.setEncoding('utf8')
    for await (const part of req) {
      text += part
      if (text.length > 2048) return fail(res, 413, 'Replay request is too large.')
    }
    args = argumentsFor(JSON.parse(text))
  } catch {
    return fail(res, 400, 'Invalid replay request.')
  }
  if (!args) return fail(res, 400, 'Check your wallet, vaults and Ethereum block number.')
  const abort = new AbortController()
  res.once('close', () => abort.abort())
  const options = { windowsHide: true, signal: abort.signal, timeout: 180_000, maxBuffer: 4_000_000 }
  try {
    const binary = await resolveBinary(options)
    if (!binary) return fail(res, 503, 'Build the ExitCheck CLI with cargo build --locked and try again.')
    const { stdout } = await execute(binary, args, options)
    res.end(stdout)
  } catch (error) {
    if (abort.signal.aborted) return
    const failure = error
    const message = failure.stderr?.trim()
    if (message?.startsWith('exitcheck: ')) return fail(res, 422, message.slice(11))
    if (failure.killed) return fail(res, 504, 'The replay timed out. Try a smaller case or another Ethereum RPC.')
    return fail(res, 503, 'The local replay engine is unavailable. Install Rust and run cargo build --locked in this project.')
  }
}

export function discoverArguments(input) {
  if (!input || typeof input !== 'object') return null
  const { wallet, block } = input
  if (typeof wallet !== 'string' || !address.test(wallet)) return null
  const args = ['discover', '--json', '--wallet', wallet]
  if (block !== undefined && block !== '') {
    if (typeof block !== 'string' || !/^[0-9]{1,15}$/.test(block)) return null
    args.push('--block', block)
  }
  return args
}

async function readJson(req, res) {
  let text = ''
  req.setEncoding('utf8')
  for await (const part of req) {
    text += part
    if (text.length > 2048) {
      fail(res, 413, 'Request is too large.')
      return null
    }
  }
  return JSON.parse(text)
}

export async function handleDiscover(req, res) {
  loadEnv()
  res.setHeader('Content-Type', 'application/json')
  res.setHeader('Cache-Control', 'no-store')
  if (req.method !== 'POST' || !req.headers['content-type']?.startsWith('application/json')) {
    return fail(res, 400, 'Send a JSON discovery request.')
  }
  if (req.headers.origin && req.headers.origin !== 'http://' + req.headers.host && req.headers.origin !== 'https://' + req.headers.host) {
    return fail(res, 403, 'Run discovery from your local ExitCheck page.')
  }
  let args
  try {
    const body = await readJson(req, res)
    if (res.writableEnded) return
    args = discoverArguments(body)
  } catch {
    return fail(res, 400, 'Invalid discovery request.')
  }
  if (!args) return fail(res, 400, 'Check your wallet and Ethereum block number.')
  const abort = new AbortController()
  res.once('close', () => abort.abort())
  const options = { windowsHide: true, signal: abort.signal, timeout: 180_000, maxBuffer: 4_000_000 }
  try {
    const binary = await resolveBinary(options)
    if (!binary) return fail(res, 503, 'Build the ExitCheck CLI with cargo build --locked and try again.')
    const { stdout } = await execute(binary, args, options)
    res.end(stdout)
  } catch (error) {
    if (abort.signal.aborted) return
    const failure = error
    const message = failure.stderr?.trim()
    if (message?.startsWith('exitcheck: ')) return fail(res, 422, message.slice(11))
    if (failure.killed) return fail(res, 504, 'Discovery timed out. Try another Ethereum RPC.')
    return fail(res, 503, 'The local replay engine is unavailable. Install Rust and run cargo build --locked in this project.')
  }
}

export function handleHealth(_req, res) {
  loadEnv()
  const binary = reusableBinary() || existingBinary()
  res.statusCode = 200
  res.setHeader('Content-Type', 'application/json')
  res.setHeader('Cache-Control', 'no-store')
  res.end(JSON.stringify({
    ok: true,
    engine: binary ? 'ready' : 'missing',
    rpc: process.env.EXITCHECK_RPC_URL || 'https://eth.drpc.org',
  }))
}
