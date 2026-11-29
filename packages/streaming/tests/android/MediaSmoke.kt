package org.stremio.streaming.tests

import org.stremio.streaming.generated.MediaException
import org.stremio.streaming.generated.probeMedia
import org.stremio.streaming.generated.probeMediaJson
import org.stremio.streaming.generated.remuxMedia
import org.stremio.streaming.generated.StreamingService

fun main(args: Array<String>) {
    val input = probeMedia(args[0])
    check(input.streams.any { it.codec == "aac" && it.kind == "audio" })
    check(input.durationUs != null)
    check(probeMediaJson(args[0]).contains("aac"))
    remuxMedia(args[0], args[1])
    val output = probeMedia(args[1])
    check(output.streams.any { it.codec == "aac" })
    remuxMedia(args[3], args[4])
    check(probeMedia(args[4]).streams.any { it.codec == "aac" })
    val failedOutput = args[1] + ".unsupported-container"
    try {
        remuxMedia(args[0], failedOutput)
        error("Unsupported muxer was accepted")
    } catch (_: MediaException) { }
    check(!java.io.File(failedOutput).exists())
    try {
        remuxMedia(args[0], args[1])
        error("Existing output was overwritten")
    } catch (_: MediaException) { }
    val service = StreamingService(args[2], 0.toUShort())
    try {
        val base = java.net.URI(service.url())
        check(base.path.trim('/').length == 64)
        val unscoped = java.net.URI("http", base.authority, "/settings", null, null).toURL().openConnection()
        check(unscoped is java.net.HttpURLConnection)
        check(unscoped.responseCode == 404)
        unscoped.disconnect()
        val settings = base.resolve("settings").toURL().readText()
        check(settings.contains("btMaxConnections"))
        check(settings.contains("serverVersion"))
    } finally {
        service.shutdown()
        service.destroy()
    }
    try {
        probeMedia("/missing/stremio-fixture")
        error("Missing input was accepted")
    } catch (_: MediaException) { }
    println("Kotlin → UniFFI → Rust → FFmpeg: probe, remux, and errors passed")
}
