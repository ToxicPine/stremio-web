import type { Plugin } from 'vite'
import { once } from 'node:events'
import { proxyStreamingRequest } from './proxy.ts'

export function streamingBuild(mode = 'external'): Plugin {
  if (mode !== 'external' && mode !== 'bundled')
    throw new Error('STREMIO_STREAMING_MODE must be external or bundled')
  return {
    name: 'stremio-streaming-build',
    config: () => ({
      define: { __BUNDLED_STREAMING_SERVER__: mode === 'bundled' },
    }),
    configureServer(server) {
      if (mode !== 'bundled') return
      server.middlewares.use(async (req, res, next) => {
        if (!req.url?.startsWith('/streaming/')) return next()
        const abort = new AbortController()
        res.on('close', () => abort.abort())
        try {
          const headers = new Headers()
          for (const [name, value] of Object.entries(req.headers)) {
            if (typeof value === 'string') headers.set(name, value)
            else if (value)
              for (const entry of value) headers.append(name, entry)
          }
          const iterator = req[Symbol.asyncIterator]()
          const body =
            req.method === 'GET' || req.method === 'HEAD'
              ? undefined
              : new ReadableStream<Uint8Array>({
                  async pull(controller) {
                    const part = await iterator.next()
                    if (part.done) {
                      controller.close()
                      return
                    }
                    const chunk: unknown = part.value
                    if (typeof chunk === 'string')
                      controller.enqueue(new TextEncoder().encode(chunk))
                    else if (chunk instanceof Uint8Array)
                      controller.enqueue(Uint8Array.from(chunk))
                    else controller.error(new Error('Invalid request body'))
                  },
                  cancel() {
                    req.destroy()
                  },
                })
          const request = new Request(
            `http://${req.headers.host ?? 'localhost'}${req.url}`,
            { method: req.method, headers, body, signal: abort.signal },
          )
          const response = await proxyStreamingRequest(
            request,
            process.env.STREMIO_STREAMING_ORIGIN,
          )
          res.statusCode = response.status
          for (const [name, value] of response.headers)
            res.setHeader(name, value)
          const reader = response.body?.getReader()
          if (reader)
            while (!abort.signal.aborted) {
              const part = await reader.read()
              if (part.done) break
              if (!res.write(part.value))
                await once(res, 'drain', { signal: abort.signal })
            }
          res.end()
        } catch (error) {
          if (!abort.signal.aborted) next(error)
        }
      })
    },
  }
}
