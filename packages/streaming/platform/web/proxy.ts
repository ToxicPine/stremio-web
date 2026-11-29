const prefix = '/streaming/'
const hopHeaders = [
  'connection',
  'keep-alive',
  'proxy-authenticate',
  'proxy-authorization',
  'te',
  'trailer',
  'transfer-encoding',
  'upgrade',
  'host',
]

export async function proxyStreamingRequest(
  request: Request,
  backend = 'http://127.0.0.1:11470',
): Promise<Response> {
  const url = new URL(request.url)
  const forwardedProtocol = request.headers.get('x-forwarded-proto')
  if (forwardedProtocol === 'http' || forwardedProtocol === 'https')
    url.protocol = `${forwardedProtocol}:`
  if (!url.pathname.startsWith(prefix))
    return new Response(null, { status: 404 })
  const origin = request.headers.get('origin')
  if (
    (origin && origin !== url.origin) ||
    request.headers.get('sec-fetch-site') === 'cross-site'
  )
    return new Response(null, { status: 403 })
  const target = new URL(backend)
  // Assign the path rather than resolving user input as a URL: //host must
  // never turn this into a proxy to an arbitrary upstream.
  target.pathname = url.pathname.slice(prefix.length - 1)
  target.search = url.search
  const headers = new Headers(request.headers)
  for (const name of [...hopHeaders, 'cookie', 'authorization', 'origin'])
    headers.delete(name)
  headers.set('accept-encoding', 'identity')
  try {
    const upstream = await fetch(target, {
      method: request.method,
      headers,
      body:
        request.method === 'GET' || request.method === 'HEAD'
          ? undefined
          : request.body,
      signal: request.signal,
      redirect: 'manual',
    })
    const responseHeaders = new Headers(upstream.headers)
    for (const name of hopHeaders) responseHeaders.delete(name)
    responseHeaders.delete('access-control-allow-origin')
    if (
      target.pathname === '/settings' &&
      request.method === 'GET' &&
      upstream.ok
    ) {
      const settings: unknown = await upstream.json()
      if (!settings || typeof settings !== 'object' || Array.isArray(settings))
        throw new Error('Invalid streaming settings')
      return Response.json(
        { ...settings, baseUrl: new URL(prefix, url.origin).href },
        { headers: { 'cache-control': 'no-store' } },
      )
    }
    const location = responseHeaders.get('location')
    if (location) {
      const redirect = new URL(location, target)
      if (redirect.origin === target.origin)
        responseHeaders.set(
          'location',
          `${prefix.slice(0, -1)}${redirect.pathname}${redirect.search}`,
        )
    }
    return new Response(upstream.body, {
      status: upstream.status,
      statusText: upstream.statusText,
      headers: responseHeaders,
    })
  } catch (error) {
    if (request.signal.aborted) throw error
    console.error('Streaming backend request failed:', error)
    return Response.json(
      { error: 'Playback is temporarily unavailable.' },
      { status: 502 },
    )
  }
}
