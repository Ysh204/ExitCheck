import type { IncomingMessage, ServerResponse } from 'node:http'
import type { Plugin } from 'vite'
import { handleDiscover, handleHealth, handleReplay } from './replay-handler.mjs'

function route(req: IncomingMessage, res: ServerResponse, next: () => void) {
  const path = req.url?.split('?')[0]
  if (path === '/api/health') return handleHealth(req, res)
  if (path === '/api/replay') return handleReplay(req, res)
  if (path === '/api/discover') return handleDiscover(req, res)
  next()
}

export const replayApi: Plugin = {
  name: 'exitcheck-local-replay',
  configureServer(server) { server.middlewares.use(route) },
  configurePreviewServer(server) { server.middlewares.use(route) },
}
