import { Bridge } from './bridge'
import { createClient } from '../shared/client'
import type { ClientOptions, CoreApi, HostApi } from '../shared/types'
import { coreValidators } from './validation'

export type { CoreOptions, CoreRequest, JsonValue } from '../shared/types'

export function createCoreClient(options: ClientOptions) {
  const worker = new Worker(new URL('./worker.ts', import.meta.url), {
    type: 'module',
  })
  const host: HostApi = {
    getLocationHash: () => window.location.hash,
    getStorageItem: (key) => window.localStorage.getItem(key),
    setStorageItem: (key, value) => window.localStorage.setItem(key, value),
    removeStorageItem: (key) => window.localStorage.removeItem(key),
    onCoreEvent: (event) => {
      options.onEvent(event)
    },
  }
  const bridge = new Bridge<CoreApi>(host, worker, coreValidators)
  const onError = (event: ErrorEvent) =>
    bridge.dispose(new Error(event.message || 'Core worker failed'))
  worker.addEventListener('error', onError)
  const { onEvent: _onEvent, ...initOptions } = options
  return createClient(
    {
      ready: bridge.call('init', [initOptions]),
      request: (request) => bridge.call('request', [request]),
      dispose() {
        bridge.dispose()
        worker.removeEventListener('error', onError)
        worker.terminate()
      },
    },
    () => window.location.hash,
  )
}
