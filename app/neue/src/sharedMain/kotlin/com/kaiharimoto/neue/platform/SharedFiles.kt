package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ydk.FileNames
import java.io.File

/**
 * The file handed to a share sheet: [name]'s, in [folder], made when it is not there. The name is a person's ("Fire/Water"),
 * so it is first made one a file may have ([FileNames.safe]): a slash named a folder that is not there, and the write closed
 * the app (2026-12, B505).
 */
fun sharedFile(folder: File, name: String): File = File(folder.apply { mkdirs() }, FileNames.safe(name))
