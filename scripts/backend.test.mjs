import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { loadEnv, parseEnv } from './load-env.mjs'
import { argumentsFor, discoverArguments } from './replay-handler.mjs'

test('parseEnv reads comments, quotes and blanks', () => {
  const values = parseEnv('# rpc\nEXITCHECK_RPC_URL="https://example.invalid"\n\nEXITCHECK_PORT=4173\n')
  assert.equal(values.EXITCHECK_RPC_URL, 'https://example.invalid')
  assert.equal(values.EXITCHECK_PORT, '4173')
})

test('discoverArguments accepts a wallet and optional block', () => {
  assert.deepEqual(
    discoverArguments({ wallet: '0x9fc3dc011b461664c835f2527fffb1169b3c213e', block: '26556648' }),
    ['discover', '--json', '--wallet', '0x9fc3dc011b461664c835f2527fffb1169b3c213e', '--block', '26556648'],
  )
  assert.equal(discoverArguments({ wallet: 'bad' }), null)
})

test('argumentsFor accepts one to three vaults and an optional block', () => {
  assert.deepEqual(
    argumentsFor({
      wallet: '0x9fc3dc011b461664c835f2527fffb1169b3c213e',
      vaults: ['0xdd0f28e19c1780eb6396170735d45153d261490d'],
      block: '26556648',
    }),
    [
      'replay', '--json',
      '--wallet', '0x9fc3dc011b461664c835f2527fffb1169b3c213e',
      '--vault', '0xdd0f28e19c1780eb6396170735d45153d261490d',
      '--block', '26556648',
    ],
  )
  assert.equal(argumentsFor({ wallet: 'bad', vaults: [] }), null)
  assert.equal(argumentsFor({
    wallet: '0x9fc3dc011b461664c835f2527fffb1169b3c213e',
    vaults: [
      '0xdd0f28e19c1780eb6396170735d45153d261490d',
      '0xbeef01735c132ada46aa9aa4c54623caa92a64cb',
      '0xbeef050ecd6a16c4e7bffbb52ebba7846c4b8cd4',
      '0xbeef0046fcab1de47e41fb75bb3dc4dfc94108e3',
    ],
  }), null)
  assert.deepEqual(
    argumentsFor({
      wallet: '0xeb417305447d7c58f79ce31f0f313d2c1a548f03',
      vaults: ['0xbeef0c075da5d01112ae5cf34d257074fb5ddb2f', '0xbeef01735c132ada46aa9aa4c54623caa92a64cb'],
    }),
    [
      'replay', '--json',
      '--wallet', '0xeb417305447d7c58f79ce31f0f313d2c1a548f03',
      '--vault', '0xbeef0c075da5d01112ae5cf34d257074fb5ddb2f',
      '--vault', '0xbeef01735c132ada46aa9aa4c54623caa92a64cb',
    ],
  )
  assert.equal(argumentsFor({
    wallet: '0x9fc3dc011b461664c835f2527fffb1169b3c213e',
    vaults: ['0xdd0f28e19c1780eb6396170735d45153d261490d'],
    block: '12a',
  }), null)
})

test('loadEnv fills missing keys and keeps existing process values', () => {
  const dir = mkdtempSync(join(tmpdir(), 'exitcheck-env-'))
  const file = join(dir, '.env')
  writeFileSync(file, 'EXITCHECK_RPC_URL=https://from-file.invalid\nEXITCHECK_PORT=4173\n')
  const previousRpc = process.env.EXITCHECK_RPC_URL
  const previousPort = process.env.EXITCHECK_PORT
  process.env.EXITCHECK_RPC_URL = 'https://from-process.invalid'
  delete process.env.EXITCHECK_PORT
  try {
    loadEnv(file)
    assert.equal(process.env.EXITCHECK_RPC_URL, 'https://from-process.invalid')
    assert.equal(process.env.EXITCHECK_PORT, '4173')
  } finally {
    if (previousRpc === undefined) delete process.env.EXITCHECK_RPC_URL
    else process.env.EXITCHECK_RPC_URL = previousRpc
    if (previousPort === undefined) delete process.env.EXITCHECK_PORT
    else process.env.EXITCHECK_PORT = previousPort
  }
})
