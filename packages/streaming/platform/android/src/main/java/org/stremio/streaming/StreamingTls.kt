package org.stremio.streaming

import android.content.Context

internal object StreamingTls {
    init { System.loadLibrary("stremio_streaming") }
    external fun initialize(context: Context)
}
