// Adapted from Stremio/stremio-core, stremio-core-web/src/bridge.js
// Revision 9d3dee7f58f5a8931039d220a27c4590769231c8.
// Copyright © 2019 SmartCode OOD. MIT: ../rust/LICENSE.

type Methods<T> = { [K in keyof T]: (...args: never[]) => unknown }

export type Validators<T extends Methods<T>> = {
  [K in keyof T]: (value: unknown) => value is Awaited<ReturnType<T[K]>>
}

interface Endpoint {
  postMessage(message: unknown): void
  addEventListener(
    type: 'message',
    listener: (event: MessageEvent) => void,
  ): void
  removeEventListener(
    type: 'message',
    listener: (event: MessageEvent) => void,
  ): void
}

type Message =
  | { request: { id: number; path: [string]; args: unknown[] } }
  | { response: { id: number; result: { data: unknown } | { error: unknown } } }

export class Bridge<Remote extends Methods<Remote>> {
  private nextId = 0
  private closed = false
  private pending = new Map<
    number,
    { resolve: (value: unknown) => void; reject: (error: unknown) => void }
  >()

  constructor(
    private scope: object,
    private endpoint: Endpoint,
    private validators: Validators<Remote>,
  ) {
    endpoint.addEventListener('message', this.onMessage)
  }

  private onMessage = ({ data }: MessageEvent<Message>) => {
    if (!data || typeof data !== 'object') return
    if ('response' in data) {
      const { id, result } = data.response
      const callbacks = this.pending.get(id)
      if (!callbacks) return
      this.pending.delete(id)
      if ('error' in result) callbacks.reject(result.error)
      else callbacks.resolve(result.data)
    } else if ('request' in data) {
      void this.respond(data.request)
    }
  }

  private async respond({
    id,
    path,
    args,
  }: Extract<Message, { request: unknown }>['request']) {
    let result: Extract<Message, { response: unknown }>['response']['result']
    try {
      const [method] = path
      if (path.length !== 1 || !Object.hasOwn(this.scope, method)) {
        throw new Error(`Unknown bridge method: ${path.join('.')}`)
      }
      const fn: unknown = Reflect.get(this.scope, method)
      if (typeof fn !== 'function')
        throw new Error(`Not a bridge method: ${method}`)
      result = { data: await Reflect.apply(fn, this.scope, args) }
    } catch (error) {
      result = { error }
    }
    if (this.closed) return
    try {
      this.endpoint.postMessage({ response: { id, result } })
    } catch (error) {
      this.endpoint.postMessage({ response: { id, result: { error } } })
    }
  }

  call<K extends keyof Remote & string>(
    method: K,
    args: Parameters<Remote[K]>,
  ): Promise<Awaited<ReturnType<Remote[K]>>> {
    if (this.closed) return Promise.reject(new Error('Bridge is closed'))
    const id = this.nextId++
    return new Promise((resolve, reject) => {
      this.pending.set(id, {
        resolve: (value) => {
          const validate = this.validators[method]
          if (validate(value)) resolve(value)
          else
            reject(new Error(`Invalid response from bridge method: ${method}`))
        },
        reject,
      })
      try {
        this.endpoint.postMessage({ request: { id, path: [method], args } })
      } catch (error) {
        this.pending.delete(id)
        reject(error)
      }
    })
  }

  dispose(error = new Error('Bridge is closed')) {
    this.closed = true
    this.endpoint.removeEventListener('message', this.onMessage)
    for (const callbacks of this.pending.values()) callbacks.reject(error)
    this.pending.clear()
  }
}
