import { isJsonValue } from '../shared/json'
import type { Validators } from './bridge'
import type { CoreApi, HostApi } from '../shared/types'

export function isString(value: unknown): value is string {
  return typeof value === 'string'
}

export function isVoid(value: unknown): value is void {
  return value === undefined
}

function isNullableString(value: unknown): value is string | null {
  return value === null || isString(value)
}

export const coreValidators: Validators<CoreApi> = {
  init: isVoid,
  request: isJsonValue,
}

export const hostValidators: Validators<HostApi> = {
  getLocationHash: isString,
  getStorageItem: isNullableString,
  setStorageItem: isVoid,
  removeStorageItem: isVoid,
  onCoreEvent: isVoid,
}
