import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import { replayApi } from './scripts/replay-api.ts'

export default defineConfig({
  plugins: [react(), replayApi],
  build: { rolldownOptions: { input: ['index.html', 'exitcheck.html'] } },
})
