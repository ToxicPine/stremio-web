import { requireNativeModule } from 'expo'
import type { EventSubscription } from 'expo'
import { createClient } from '../shared/client'
import type { ClientOptions } from '../shared/types'
import { isJsonValue } from '../shared/json'

export type { CoreOptions, CoreRequest, JsonValue } from '../shared/types'

// Expo's Kotlin type generator is not available in SDK 58. Only the small
// platform transport lives here; its payload types come from Rust derives.
interface CoreModule {
  addListener(
    event: 'coreEvent',
    listener: (json: string) => void,
  ): EventSubscription
  initialize(options: string): Promise<void>
  request(request: string): Promise<string>
  close(): Promise<void>
}

let owner: symbol | undefined
let closing: Promise<void> = Promise.resolve()

export function createCoreClient(
  options: ClientOptions & { getLocationHash?: () => string },
) {
  if (owner) throw new Error('A Stremio core client is already active')
  const module = requireNativeModule<CoreModule>('StremioCore')
  const session = Symbol('core session')
  owner = session
  const { onEvent, getLocationHash = () => '', ...initOptions } = options
  let disposed = false
  let started = false
  const subscription = module.addListener('coreEvent', (json) => {
    const event: unknown = JSON.parse(json)
    if (!isJsonValue(event)) throw new Error('Invalid event from Stremio core')
    if (started && !disposed) onEvent(event)
  })
  const ready = closing.then(async () => {
    started = true
    try {
      await module.initialize(JSON.stringify(initOptions))
    } catch (error) {
      subscription.remove()
      if (owner === session) owner = undefined
      throw error
    }
  })
  return createClient(
    {
      ready,
      async request(request) {
        if (disposed) throw new Error('Core client is disposed')
        const result: unknown = JSON.parse(
          await module.request(JSON.stringify(request)),
        )
        if (!isJsonValue(result))
          throw new Error('Invalid response from Stremio core')
        return result
      },
      dispose() {
        if (disposed) return
        disposed = true
        subscription.remove()
        if (owner === session) owner = undefined
        closing = ready.then(
          () => module.close(),
          () => {},
        )
        void closing.catch(() => {})
      },
    },
    getLocationHash,
  )
}
