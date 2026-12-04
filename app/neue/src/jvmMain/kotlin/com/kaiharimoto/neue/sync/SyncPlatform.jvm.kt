package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.neue.platform.SystemDialogs
import java.io.File
import java.security.SecureRandom

actual object SyncPlatform {
    actual fun folderStore(folder: String): SyncStore = FileFolderStore(File(folder))

    /** The folder chooser, through [SystemDialogs]: the system's own on macOS, Swing's set to folders elsewhere. */
    actual suspend fun pickFolder(): String? = SystemDialogs.folder("Choose the folder to sync with")?.absolutePath

    actual fun folderLabel(folder: String): String = folder.replaceFirst(System.getProperty("user.home").orEmpty(), "~").ifBlank { folder }

    actual val deviceName: String by lazy {
        (System.getenv("COMPUTERNAME") ?: runCatching { java.net.InetAddress.getLocalHost().hostName }.getOrNull())
            ?.removeSuffix(".local")?.takeIf { it.isNotBlank() } ?: "This computer"
    }

    private val secure = SecureRandom()

    actual fun random(length: Int): String {
        val chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~"
        return String(CharArray(length) { chars[secure.nextInt(chars.length)] })
    }
}
