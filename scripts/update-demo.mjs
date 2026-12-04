import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const run = args => execFileSync('cargo', args, { cwd: root, stdio: 'inherit' })
run(['run', '--locked', '--', 'analyze', '--case', 'pair.toml', '--out', '.'])
run(['package', '--locked', '--allow-dirty', '--no-verify'])

const metadata = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1'], { cwd: root, encoding: 'utf8' }))
const crate = metadata.packages.find(pkg => pkg.name === 'exitcheck')
const downloads = join(root, 'public', 'downloads')
mkdirSync(downloads, { recursive: true })
copyFileSync(
  join(metadata.target_directory, 'package', `exitcheck-${crate.version}.crate`),
  join(downloads, `exitcheck-cli-${crate.version}.tar.gz`),
)
