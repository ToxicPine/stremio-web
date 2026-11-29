import { resolve, dirname } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { proxyStreamingRequest } from './proxy'

export async function runWeb(bundled: boolean) {
  const project = resolve(
    dirname(fileURLToPath(import.meta.url)),
    '../../../..',
  )
  const root = resolve(project, 'apps/web')
  const dev = process.argv[2] === 'dev'
  process.env.STREMIO_STREAMING_MODE = bundled ? 'bundled' : 'external'
  if (bundled) {
    const backend = new URL(
      process.env.STREMIO_STREAMING_ORIGIN ??
        `http://127.0.0.1:${process.env.STREMIO_STREAMING_PORT ?? 11470}`,
    )
    if (
      backend.protocol !== 'http:' ||
      backend.hostname !== '127.0.0.1' ||
      backend.pathname !== '/' ||
      backend.search ||
      backend.hash ||
      backend.username ||
      backend.password
    )
      throw new Error('Bundled streaming requires a loopback HTTP origin')
    process.env.STREMIO_STREAMING_ORIGIN = backend.origin
    process.env.STREMIO_STREAMING_PORT = backend.port || '80'
  }
  const children: ReturnType<typeof Bun.spawn>[] = []
  let stopped = false
  let web: ReturnType<typeof Bun.serve> | undefined
  function stop() {
    if (stopped) return
    stopped = true
    void web?.stop(true)
    for (const child of children) child.kill('SIGTERM')
  }
  process.on('SIGTERM', stop)
  process.on('SIGINT', stop)
  process.on('exit', stop)
  function spawn(command: string[]) {
    const child = Bun.spawn(command, {
      cwd: root,
      env: process.env,
      stdin: 'inherit',
      stdout: 'inherit',
      stderr: 'inherit',
    })
    children.push(child)
    return child
  }
  async function startBackend() {
    const origin =
      process.env.STREMIO_STREAMING_ORIGIN ?? 'http://127.0.0.1:11470'
    let occupied = false
    try {
      occupied = (
        await fetch(`${origin}/heartbeat`, { signal: AbortSignal.timeout(300) })
      ).ok
    } catch {
      /* An unused backend port is expected. */
    }
    if (occupied)
      throw new Error('The streaming backend port is already in use')
    const backend = spawn([
      process.env.STREMIO_STREAMING_COMMAND ?? 'stremio-streaming',
    ])
    for (let attempt = 0; attempt < 100; attempt++) {
      if (stopped) throw new Error('Startup cancelled')
      if (backend.exitCode !== null)
        throw new Error('Streaming backend exited during startup')
      try {
        if (
          (
            await fetch(`${origin}/settings`, {
              signal: AbortSignal.timeout(500),
            })
          ).ok
        )
          return
      } catch {
        /* Wait for the child to bind its listener. */
      }
      await Bun.sleep(100)
    }
    throw new Error('Streaming backend did not become ready')
  }
  function record(value: unknown): value is Record<string, unknown> {
    return value !== null && typeof value === 'object'
  }
  try {
    if (bundled) await startBackend()
    if (dev)
      spawn([
        process.execPath,
        '--bun',
        resolve(root, '../../node_modules/vite/bin/vite.js'),
        'dev',
        '--port',
        '3000',
        ...process.argv.slice(3),
      ])
    else {
      const entry: unknown = await import(
        pathToFileURL(resolve(root, 'dist/server/server.js')).href
      )
      if (
        !record(entry) ||
        !record(entry.default) ||
        typeof entry.default.fetch !== 'function'
      )
        throw new Error('Build the web app before starting it')
      const handle = entry.default.fetch
      const client = resolve(root, 'dist/client')
      web = Bun.serve({
        hostname: process.env.HOST ?? '127.0.0.1',
        port: Number(process.env.PORT ?? 3000),
        idleTimeout: 0,
        async fetch(request) {
          if (
            bundled &&
            new URL(request.url).pathname.startsWith('/streaming/')
          )
            return proxyStreamingRequest(
              request,
              process.env.STREMIO_STREAMING_ORIGIN,
            )
          const path = resolve(client, `.${new URL(request.url).pathname}`)
          if (
            path.startsWith(`${client}/`) &&
            (request.method === 'GET' || request.method === 'HEAD')
          ) {
            const file = Bun.file(path)
            if (await file.exists())
              return new Response(request.method === 'HEAD' ? null : file, {
                headers: {
                  'content-type': file.type,
                  'cache-control': path.startsWith(`${client}/assets/`)
                    ? 'public, max-age=31536000, immutable'
                    : 'no-cache',
                },
              })
          }
          const response: unknown = await handle(request)
          if (!(response instanceof Response))
            throw new Error('Invalid web server response')
          return response
        },
      })
      console.log(`Stremio: ${web.url}`)
    }
    if (children.length) {
      const code = await Promise.race(children.map((child) => child.exited))
      const intentional = stopped
      stop()
      await Promise.all(children.map((child) => child.exited))
      process.exitCode = intentional ? 0 : code || 1
    }
  } catch (error) {
    stop()
    throw error
  }
}
