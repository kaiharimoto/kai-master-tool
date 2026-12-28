package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.browser.ChromeFinder
import com.kaiharimoto.neue.platform.Platform
import java.nio.file.Files
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal actual suspend fun presentGuideHome(html: String, finish: String?, tuner: Boolean) {
    withContext(Dispatchers.IO) {
        // Give each draft its own directory. A later preview cannot replace the open book's linked tuner.
        val folder = Files.createTempDirectory("neue-guide-").toFile().apply { deleteOnExit() }
        fun page(name: String, content: String) = folder.resolve(name).apply {
            deleteOnExit()
            writeText(content)
        }
        val guide = page("guide.html", html)
        val studio = finish?.let { page("tuner.html", it) }
        val target = if (tuner && studio != null) studio else guide
        // Use a dedicated window so scrolling and pointer feedback run directly on the browser compositor.
        val browser = ChromeFinder.find("")
        if (browser == null || runCatching {
                ProcessBuilder(browser.absolutePath, "--app=" + target.toPath().toUri().toASCIIString()).start()
            }.isFailure
        ) check(Platform.opens(target)) { "The guide could not be opened. It is at ${target.absolutePath}" }
    }
}
