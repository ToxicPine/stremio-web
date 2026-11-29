package org.stremio.core.tests

import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.runBlocking
import org.stremio.core.generated.BridgeException
import org.stremio.core.generated.Core
import org.stremio.core.generated.Host
import org.stremio.core.generated.HttpRequest
import org.stremio.core.generated.HttpResponse

private class MemoryHost : Host {
    val storage = mutableMapOf<String, String>()
    val events = mutableListOf<String>()

    override fun getStorage(key: String) = storage[key]

    override fun setStorage(
        key: String,
        value: String?,
    ) {
        if (value == null) storage.remove(key) else storage[key] = value
    }

    // Background network effects are allowed to fail; initialization is offline.
    override fun fetch(request: HttpRequest): HttpResponse = throw BridgeException.Failed("offline fixture")

    override fun emit(event: String) {
        synchronized(events) { events.add(event) }
    }
}

fun main() =
    runBlocking {
        val host = MemoryHost()
        val core = Core(host)
        try {
            try {
                core.request("""{"method":"getState","args":{"field":"ctx"}}""")
                error("Request before initialization was accepted")
            } catch (_: BridgeException) {
            }
            core.initialize("""{"appVersion":"test","platform":"android"}""")
            check(host.storage.containsKey("installation_id"))
            val state = core.request("""{"method":"getState","args":{"field":"ctx"}}""")
            check(state.contains("\"profile\""))
            val encoded = core.request("""{"method":"encodeStream","args":{"stream":{"url":"https://example.com/video.mp4"}}}""")
            check(encoded != "null")
            val decoded = core.request("""{"method":"decodeStream","args":{"stream":$encoded}}""")
            check(decoded == """{"url":"https://example.com/video.mp4"}""")
            coroutineScope {
                (1..20).map { async { core.request("""{"method":"getState","args":{"field":"ctx"}}""") } }.awaitAll()
            }
            try {
                core.request("""{"method":"dispatch","args":{"action":{},"field":null,"locationHash":""}}""")
                error("Malformed action was accepted")
            } catch (_: BridgeException) {
            }
        } finally {
            core.shutdown()
            core.destroy()
        }
        // Deterministic teardown must make the process-wide runtime reusable.
        val reopened = Core(MemoryHost())
        try {
            reopened.initialize("""{"appVersion":"reopened","platform":"android"}""")
        } finally {
            reopened.shutdown()
            reopened.destroy()
        }
        println("Kotlin → UniFFI → Rust: initialization, state, streams, errors, concurrency, and teardown passed")
    }
