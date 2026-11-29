/// <reference lib="webworker" />
// Adapted from Stremio/stremio-core, stremio-core-web/src/worker.js
// Revision 9d3dee7f58f5a8931039d220a27c4590769231c8.
// Copyright © 2019 SmartCode OOD. MIT: ../../rust/LICENSE.

import initialize, * as core from '#core/stremio_core_bridge.js'
import wasmUrl from '#core/stremio_core_bridge_bg.wasm?url'

import { Bridge } from './bridge'
import type { CoreApi, HostApi } from '../shared/types'
import { hostValidators } from './validation'

declare const self: DedicatedWorkerGlobalScope & {
  app_version: string
  shell_version?: string
  client_info: string
  get_location_hash: () => Promise<string>
  local_storage_get_item: (key: string) => Promise<string | null>
  local_storage_set_item: (key: string, value: string) => Promise<void>
  local_storage_remove_item: (key: string) => Promise<void>
}
const scope = self

let initialized = false
const api: CoreApi = {
  async init({
    appVersion,
    shellVersion,
    platform,
    os,
    notificationTemplates,
  }) {
    if (initialized) throw new Error('Core initialization has already started')
    initialized = true
    scope.app_version = appVersion
    scope.shell_version = shellVersion
    scope.client_info = JSON.stringify({ platform, os, notificationTemplates })
    scope.get_location_hash = () => bridge.call('getLocationHash', [])
    scope.local_storage_get_item = (key) => bridge.call('getStorageItem', [key])
    scope.local_storage_set_item = (key, value) =>
      bridge.call('setStorageItem', [key, value])
    scope.local_storage_remove_item = (key) =>
      bridge.call('removeStorageItem', [key])
    await initialize({ module_or_path: wasmUrl })
    await core.initialize_runtime((event) => {
      void bridge.call('onCoreEvent', [event])
    })
  },
  request: core.request,
}

const bridge = new Bridge<HostApi>(api, scope, hostValidators)
