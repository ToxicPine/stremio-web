import { afterEach, beforeEach, expect, mock, test } from 'bun:test'

const listeners = new Set<(json: string) => void>()
let initialize = async (_options: string): Promise<void> => {}
let closed = 0
let initialized = 0
const native = {
  addListener(_event: string, listener: (json: string) => void) {
    listeners.add(listener)
    return {
      remove: () => {
        listeners.delete(listener)
      },
    }
  },
  async initialize(options: string) {
    initialized++
    await initialize(options)
  },
  async request(_request: string) {
    return '{"profile":{}}'
  },
  async close() {
    closed++
  },
}
await mock.module('expo', () => ({ requireNativeModule: () => native }))
const { createCoreClient } = await import('../../platform/android/index')

const options = { appVersion: 'test', onEvent: () => {} }
let client: ReturnType<typeof createCoreClient> | undefined
// The adapter intentionally queues disposal behind pending initialization.
async function settled() {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}
beforeEach(() => {
  closed = 0
  initialized = 0
  initialize = async () => {}
})
afterEach(async () => {
  client?.dispose()
  client = undefined
  await settled()
  expect(listeners.size).toBe(0)
})

test('rejects competing owners and validates native response JSON', async () => {
  client = createCoreClient(options)
  await client.ready
  expect(() => createCoreClient(options)).toThrow('already active')
  expect(await client.getState('ctx')).toEqual({ profile: {} })
  client.dispose()
  await expect(client.getState('ctx')).rejects.toThrow('disposed')
})

test('queues a replacement behind initialization and disposal', async () => {
  const pending = Promise.withResolvers<void>()
  initialize = () => (initialized === 1 ? pending.promise : Promise.resolve())
  const first = createCoreClient(options)
  await settled()
  first.dispose()
  client = createCoreClient(options)
  await settled()
  expect(initialized).toBe(1)
  pending.resolve()
  await client.ready
  expect(initialized).toBe(2)
  expect(closed).toBe(1)
})

test('a failed client cannot close or release a later owner', async () => {
  initialize = async () => {
    throw new Error('storage unavailable')
  }
  const failed = createCoreClient(options)
  await expect(failed.ready).rejects.toThrow('storage unavailable')
  initialize = async () => {}
  client = createCoreClient(options)
  await client.ready
  failed.dispose()
  await settled()
  expect(closed).toBe(0)
  expect(() => createCoreClient(options)).toThrow('already active')
})
