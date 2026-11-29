package org.stremio.core

import io.github.expo.modules.v2.Event
import io.github.expo.modules.v2.ExpoModule
import io.github.expo.modules.v2.JS
import io.github.expo.modules.v2.Module
import io.github.expo.modules.v2.react.androidContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.stremio.core.generated.Core

@ExpoModule(name = "StremioCore")
class StremioCoreModule : Module() {
    @Event(name = "coreEvent")
    val onCoreEvent = event<String>()

    private val mutex = Mutex()
    private var core: Core? = null

    @JS
    suspend fun initialize(options: String): Unit =
        mutex.withLock {
            withContext(Dispatchers.IO) {
                check(core == null) { "Core initialization has already started" }
                val instance = Core(AndroidHost(androidContext) { onCoreEvent.emit(it) })
                try {
                    instance.initialize(options)
                    core = instance
                } catch (error: Throwable) {
                    instance.shutdown()
                    instance.destroy()
                    throw error
                }
            }
        }

    @JS
    suspend fun request(request: String): String =
        mutex.withLock {
            checkNotNull(core) { "Initialize core before making requests" }.request(request)
        }

    @JS
    suspend fun close(): Unit =
        mutex.withLock {
            withContext(Dispatchers.IO) {
                core?.let { instance ->
                    core = null
                    instance.shutdown()
                    instance.destroy()
                }
            }
        }

    override fun onDestroy() {
        runBlocking(Dispatchers.IO) { close() }
    }
}
