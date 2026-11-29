import { afterEach, expect, test } from 'bun:test'

import { Bridge } from '../../platform/web/bridge'
import type { Validators } from '../../platform/web/bridge'
import { isString, isVoid } from '../../platform/web/validation'

const isNumber = (value: unknown): value is number => typeof value === 'number'
const isNever = (_value: unknown): _value is never => false
const isFunction = (value: unknown): value is () => void =>
  typeof value === 'function'

const cleanup: (() => void)[] = []
afterEach(() => {
  for (const dispose of cleanup.splice(0)) dispose()
})

function connect<
  A extends { [K in keyof A]: (...args: never[]) => unknown },
  B extends { [K in keyof B]: (...args: never[]) => unknown },
>(a: A, b: B, validatorsA: Validators<A>, validatorsB: Validators<B>) {
  const { port1, port2 } = new MessageChannel()
  const left = new Bridge<B>(a, port1, validatorsB)
  const right = new Bridge<A>(b, port2, validatorsA)
  port1.start()
  port2.start()
  cleanup.push(() => {
    left.dispose()
    right.dispose()
    port1.close()
    port2.close()
  })
  return { left, right }
}

test('matches concurrent responses and supports callbacks into the host', async () => {
  const { left, right } = connect(
    { read: () => 'stored' },
    {
      async readFromHost(): Promise<string> {
        return right.call('read', [])
      },
      async double(value: number) {
        await Bun.sleep(value === 1 ? 10 : 0)
        return value * 2
      },
    },
    { read: isString },
    { readFromHost: isString, double: isNumber },
  )
  expect(
    await Promise.all([left.call('double', [1]), left.call('double', [2])]),
  ).toEqual([2, 4])
  expect(await left.call('readFromHost', [])).toBe('stored')
})

test('propagates remote errors and rejects calls after disposal', async () => {
  const { left } = connect(
    {},
    {
      fail() {
        throw new Error('Storage unavailable')
      },
    },
    {},
    { fail: isNever },
  )
  await expect(left.call('fail', [])).rejects.toThrow('Storage unavailable')
  left.dispose()
  await expect(left.call('fail', [])).rejects.toThrow('Bridge is closed')
})

test('disposal rejects pending calls', async () => {
  const { left } = connect(
    {},
    { wait: () => new Promise<void>(() => {}) },
    {},
    { wait: isVoid },
  )
  const pending = left.call('wait', [])
  left.dispose()
  await expect(pending).rejects.toThrow('Bridge is closed')
})

test('uncloneable arguments reject without leaving a pending call', async () => {
  const { left } = connect(
    {},
    { send: (_value: unknown) => {} },
    {},
    { send: isVoid },
  )
  await expect(left.call('send', [() => {}])).rejects.toBeDefined()
})

test('uncloneable results propagate a clone error instead of hanging', async () => {
  const { left } = connect(
    {},
    { send: () => () => {} },
    {},
    { send: isFunction },
  )
  await expect(left.call('send', [])).rejects.toBeDefined()
})

test('rejects malformed responses at the transport boundary', async () => {
  const { port1, port2 } = new MessageChannel()
  const bridge = new Bridge<{ value(): number }>({}, port1, { value: isNumber })
  port1.start()
  port2.addEventListener('message', () => {
    port2.postMessage({ response: { id: 0, result: { data: 'wrong type' } } })
  })
  port2.start()
  cleanup.push(() => {
    bridge.dispose()
    port1.close()
    port2.close()
  })
  await expect(bridge.call('value', [])).rejects.toThrow('Invalid response')
})
