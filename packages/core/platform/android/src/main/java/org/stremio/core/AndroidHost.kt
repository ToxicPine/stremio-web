package org.stremio.core

import android.content.Context
import org.stremio.core.generated.BridgeException
import org.stremio.core.generated.Host
import org.stremio.core.generated.HttpRequest
import org.stremio.core.generated.HttpResponse
import java.net.HttpURLConnection
import java.net.URI

internal class AndroidHost(
    context: Context,
    private val emitEvent: (String) -> Unit,
) : Host {
    private val storage = context.getSharedPreferences("stremio-core", Context.MODE_PRIVATE)

    override fun getStorage(key: String): String? = guarded { storage.getString(key, null) }

    override fun setStorage(
        key: String,
        value: String?,
    ) = guarded {
        val editor = storage.edit()
        if (value == null) editor.remove(key) else editor.putString(key, value)
        check(editor.commit()) { "Could not persist Stremio core storage" }
    }

    override fun fetch(request: HttpRequest): HttpResponse =
        guarded {
            val url = URI(request.url).toURL()
            require(url.protocol == "http" || url.protocol == "https") { "Unsupported transport" }
            val connection = url.openConnection() as HttpURLConnection
            try {
                connection.connectTimeout = 30_000
                connection.readTimeout = 30_000
                connection.requestMethod = request.method
                request.headers.forEach { (key, value) -> connection.setRequestProperty(key, value) }
                request.body?.let { body ->
                    connection.doOutput = true
                    connection.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
                }
                val status = connection.responseCode
                val body = if (status in 200..299) connection.inputStream else connection.errorStream
                HttpResponse(status.toUShort(), body?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: "")
            } finally {
                connection.disconnect()
            }
        }

    override fun emit(event: String) {
        emitEvent(event)
    }

    private inline fun <T> guarded(block: () -> T): T =
        try {
            block()
        } catch (error: Exception) {
            throw BridgeException.Failed(error.message ?: error.javaClass.simpleName)
        }
}
