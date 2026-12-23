package com.kaiharimoto.neue.platform

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

actual suspend fun deliverFile(name: String, mime: String, bytes: ByteArray): String? {
    val extension = name.substringAfterLast('.', "")
    val chosen = SystemDialogs.save("Save $name", name) ?: return null
    // The dialog keeps what was typed; the file keeps its kind.
    val target = if (extension.isNotEmpty() && !chosen.name.endsWith(".$extension", ignoreCase = true)) File(chosen.parentFile, "${chosen.name}.$extension") else chosen
    val written = withContext(Dispatchers.IO) { runCatching { target.writeBytes(bytes) }.isSuccess }
    if (!written) return "${target.name} could not be saved there"
    // A travel copy is opened inside Present. Launching it through the OS prompts for an unrelated program.
    if (!target.name.endsWith(".neuepresent", ignoreCase = true) &&
        !target.name.endsWith(".profile.json", ignoreCase = true)) Platform.open(target)
    return "Saved ${target.name}"
}
