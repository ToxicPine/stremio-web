import { afterAll, expect, test } from 'bun:test'
import { proxyStreamingRequest } from '../../platform/web/proxy'

let last: { url: string; headers: Headers } | undefined
const backend = Bun.serve({
  port: 0,
  fetch(request) {
    last = { url: request.url, headers: new Headers(request.headers) }
    if (new URL(request.url).pathname === '/settings')
      return Response.json({
        baseUrl: 'http://127.0.0.1:11470',
        values: { serverVersion: 'fixture' },
      })
    return new Response('abcd', {
      status: 206,
      headers: {
        'content-type': 'video/mp4',
        'content-range': 'bytes 0-3/8',
        'accept-ranges': 'bytes',
      },
    })
  },
})
afterAll(() => backend.stop(true))
test('advertised media URLs use the public application origin and prefix', async () => {
  const response = await proxyStreamingRequest(
    new Request('https://stremio.example/streaming/settings'),
    backend.url.href,
  )
  expect(await response.json()).toEqual({
    baseUrl: 'https://stremio.example/streaming/',
    values: { serverVersion: 'fixture' },
  })
})
test('media ranges stream through without cookies or app credentials', async () => {
  const response = await proxyStreamingRequest(
    new Request('https://stremio.example/streaming/abc/0?tr=tracker', {
      headers: {
        range: 'bytes=0-3',
        cookie: 'session=private',
        authorization: 'Bearer private',
      },
    }),
    backend.url.href,
  )
  expect(response.status).toBe(206)
  expect(response.headers.get('content-range')).toBe('bytes 0-3/8')
  expect(await response.text()).toBe('abcd')
  expect(last?.headers.get('range')).toBe('bytes=0-3')
  expect(last?.headers.get('cookie')).toBeNull()
  expect(last?.headers.get('authorization')).toBeNull()
  expect(new URL(last?.url ?? 'http://invalid').pathname).toBe('/abc/0')
})
test('cross-site access is rejected and double slash paths cannot select another host', async () => {
  const response = await proxyStreamingRequest(
    new Request('https://stremio.example/streaming/settings', {
      headers: { origin: 'https://other.example' },
    }),
    backend.url.href,
  )
  expect(response.status).toBe(403)
  await proxyStreamingRequest(
    new Request('https://stremio.example/streaming//other.example/path'),
    backend.url.href,
  )
  expect(new URL(last?.url ?? 'http://invalid').origin).toBe(backend.url.origin)
})
