package org.stremio.streaming

import io.github.expo.modules.v2.ExpoModule
import io.github.expo.modules.v2.JS
import io.github.expo.modules.v2.Module
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import io.github.expo.modules.v2.react.androidContext
import org.stremio.streaming.generated.StreamingService
import org.stremio.streaming.generated.probeMediaJson
import org.stremio.streaming.generated.remuxMedia
import java.util.concurrent.atomic.AtomicBoolean

@ExpoModule(name = "StremioStreaming")
class StremioStreamingModule : Module() {
    private val mutex = Mutex()
    private val destroyed = AtomicBoolean(false)
    private var service: StreamingService? = null

    @JS
    suspend fun start(): String = mutex.withLock {
        check(!destroyed.get()) { "Streaming module is destroyed" }
        withContext(Dispatchers.IO) {
            StreamingTls.initialize(androidContext.applicationContext)
            service?.url() ?: StreamingService(
                androidContext.filesDir.resolve("streaming").absolutePath,
                0.toUShort()
            ).also { service = it }.url()
        }
    }

    @JS
    suspend fun stop(): Unit = mutex.withLock {
        withContext(Dispatchers.IO) {
            service?.let { instance ->
                service = null
                instance.shutdown()
                instance.destroy()
            }
        }
    }

    override fun onDestroy() {
        destroyed.set(true)
        // Cleanup must outlive this hook without blocking Android's main thread.
        CoroutineScope(Dispatchers.IO).launch { stop() }
    }

    @JS
    suspend fun probe(path: String): String =
        withContext(Dispatchers.IO) { probeMediaJson(path) }

    @JS
    suspend fun remux(input: String, output: String): Unit =
        withContext(Dispatchers.IO) { remuxMedia(input, output) }
}
