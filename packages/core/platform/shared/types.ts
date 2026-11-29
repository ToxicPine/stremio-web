export type { CoreOptions, CoreRequest, JsonValue } from '#core/contract.ts'
import type { CoreOptions, CoreRequest, JsonValue } from '#core/contract.ts'

export interface CoreApi {
  init(options: CoreOptions): Promise<void>
  request(request: CoreRequest): JsonValue
}

export interface HostApi {
  getLocationHash(): string
  getStorageItem(key: string): string | null
  setStorageItem(key: string, value: string): void
  removeStorageItem(key: string): void
  onCoreEvent(event: JsonValue): void
}

export type ClientOptions = CoreOptions & {
  onEvent: (event: JsonValue) => void
}
