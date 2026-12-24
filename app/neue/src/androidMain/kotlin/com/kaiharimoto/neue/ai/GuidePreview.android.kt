package com.kaiharimoto.neue.ai

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import java.io.ByteArrayInputStream
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal actual suspend fun presentGuideHome(html: String, finish: String?, tuner: Boolean) {
    val context = Platform.context
    val id = UUID.randomUUID().toString()
    withContext(Dispatchers.IO) {
        val folder = File(context.cacheDir, "guide-$id").apply { mkdirs() }
        folder.resolve("guide.html").writeText(html)
        if (finish != null) folder.resolve("tuner.html").writeText(finish)
    }
    context.startActivity(Intent(context, GuidePreviewActivity::class.java)
        .putExtra("draft", id).putExtra("tuner", tuner && finish != null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** App-only WebView. Only the two generated pages are reachable, with no bridge or network. */
class GuidePreviewActivity : Activity() {
    private lateinit var view: WebView
    private lateinit var folder: File
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = UUID.fromString(intent.getStringExtra("draft") ?: return finish())
        folder = File(cacheDir, "guide-$id")
        view = WebView(this)
        view.settings.apply {
            javaScriptEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            blockNetworkLoads = true
        }
        view.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse {
                val url = request.url
                val page = url.path?.removePrefix("/")
                if (url.scheme == "https" && url.host == "guide.invalid" && (page == "guide.html" || page == "tuner.html")) {
                    val file = folder.resolve(page)
                    if (file.isFile) {
                        val said = mapOf("Content-Security-Policy" to GUIDE_POLICY)
                        return WebResourceResponse("text/html", "utf-8", 200, "OK", said, file.inputStream())
                    }
                }
                return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(byteArrayOf()))
            }
        }
        setContentView(view)
        val start = if (intent.getBooleanExtra("tuner", false)) "tuner.html" else "guide.html"
        view.loadUrl("https://guide.invalid/$start")
    }
    override fun onDestroy() {
        if (::view.isInitialized) view.destroy()
        if (isFinishing && ::folder.isInitialized) {
            folder.resolve("guide.html").delete()
            folder.resolve("tuner.html").delete()
            folder.delete()
        }
        super.onDestroy()
    }
}
