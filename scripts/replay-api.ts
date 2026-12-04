import { execFile } from 'node:child_process'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { promisify } from 'node:util'
import type { Plugin } from 'vite'

const execute = promisify(execFile)
const address = /^0x[0-9a-f]{40}$/i

function argumentsFor(input: unknown) {
  if (!input || typeof input !== 'object') return null
  const { wallet, vaults, block } = input as Record<string, unknown>
  if (typeof wallet !== 'string' || !address.test(wallet) ||
      !Array.isArray(vaults) || vaults.length < 1 || vaults.length > 2 ||
      vaults.some(v => typeof v !== 'string' || !address.test(v))) return null
  const args = ['replay', '--json', '--wallet', wallet]
  for (const vault of vaults) args.push('--vault', vault)
  if (block !== undefined && block !== '') {
    if (typeof block !== 'string' || !/^[0-9]{1,15}$/.test(block)) return null
    args.push('--block', block)
  }
  return args
}

// The browser can only pass wallet, vaults and block. RPC configuration stays
// with the local CLI. Each request receives its own in-memory report.
async function replay(req: IncomingMessage, res: ServerResponse) {
  res.setHeader('Content-Type', 'application/json')
  res.setHeader('Cache-Control', 'no-store')
  function fail(status: number, error: string) {
    res.statusCode = status
    res.end(JSON.stringify({ error }))
  }
  if (req.method !== 'POST' || !req.headers['content-type']?.startsWith('application/json')) {
    return fail(400, 'Send a JSON replay request.')
  }
  if (req.headers.origin && req.headers.origin !== 'http://' + req.headers.host && req.headers.origin !== 'https://' + req.headers.host) {
    return fail(403, 'Run the replay from your local ExitCheck page.')
  }
  let args
  try {
    let text = ''
    req.setEncoding('utf8')
    for await (const part of req) {
      text += part
      if (text.length > 2048) return fail(413, 'Replay request is too large.')
    }
    args = argumentsFor(JSON.parse(text))
  } catch {
    return fail(400, 'Invalid replay request.')
  }
  if (!args) return fail(400, 'Check your wallet, vaults and Ethereum block number.')
  const abort = new AbortController()
  res.once('close', () => abort.abort())
  const options = { windowsHide: true, signal: abort.signal, timeout: 180_000, maxBuffer: 4_000_000 }
  try {
    const build = await execute('cargo', ['build', '--quiet', '--locked', '--bin', 'exitcheck', '--message-format=json'], options)
    const binary = build.stdout.trim().split('\n')
      .map(line => JSON.parse(line)).find(event => event.target?.name === 'exitcheck' && event.executable)
    if (!binary) return fail(503, 'Build the ExitCheck CLI with cargo build --locked and try again.')
    const {stdout} = await execute(binary.executable, args, options)
    res.end(stdout)
  } catch (error) {
    if (abort.signal.aborted) return
    const failure = error as { stderr?: string; killed?: boolean; code?: string }
    const message = failure.stderr?.trim()
    if (message?.startsWith('exitcheck: ')) return fail(422, message.slice(11))
    if (failure.killed) return fail(504, 'The replay timed out. Try a smaller case or another Ethereum RPC.')
    return fail(503, 'The local replay engine is unavailable. Install Rust and run cargo build --locked in this project.')
  }
}

export const replayApi: Plugin = {
  name: 'exitcheck-local-replay',
  configureServer(server) { server.middlewares.use('/api/replay', replay) },
  configurePreviewServer(server) { server.middlewares.use('/api/replay', replay) },
}
