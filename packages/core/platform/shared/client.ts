import type { CoreRequest, JsonValue } from './types'

export interface Transport {
  ready: Promise<void>
  request(request: CoreRequest): Promise<JsonValue>
  dispose(): void
}

// Public API shared by the Worker/Wasm and Expo/Kotlin transports.
export function createClient(transport: Transport, location: () => string) {
  async function request(value: CoreRequest) {
    await transport.ready
    return transport.request(value)
  }
  return {
    ready: transport.ready,
    getState: (field: JsonValue) =>
      request({ method: 'getState', args: { field } }),
    async dispatch(action: JsonValue, field: JsonValue = null) {
      await request({
        method: 'dispatch',
        args: { action, field, locationHash: location() },
      })
    },
    async analytics(event: JsonValue) {
      await request({
        method: 'analytics',
        args: { event, locationHash: location() },
      })
    },
    decodeStream: (stream: string) =>
      request({ method: 'decodeStream', args: { stream } }),
    async encodeStream(stream: JsonValue) {
      const value = await request({ method: 'encodeStream', args: { stream } })
      if (value !== null && typeof value !== 'string')
        throw new Error('Invalid encoded stream from core')
      return value
    },
    dispose: () => transport.dispose(),
  }
}
