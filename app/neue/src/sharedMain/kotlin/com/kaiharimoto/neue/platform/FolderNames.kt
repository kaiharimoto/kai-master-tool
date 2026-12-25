package com.kaiharimoto.neue.platform

import java.io.File

/**
 * The names a disk has as they are written. Windows' disks and a Mac's have one file for `Readme.md` and `README.md`, where a tablet's
 * and Linux's have two: there a file can be asked for by a name it does not have, and be written over or deleted by it (B1064).
 *
 * For one sync or one restore: each folder is listed once, and only where it matters, however many files of it are asked for. [folds] has it take every disk for one of
 * those, for a test.
 */
class FolderNames(private val folds: Boolean = false) {
    private val held = HashMap<File, MutableSet<String>>()

    /**
     * The folders asked for by a spelling they do not have, each with the one it has: they hold files, and so stand in the way. By
     * the path's own letters and never by [File], since two of those that differ in capitals alone are one to Windows, and the
     * folder's own name would be taken for the other's.
     */
    private val stand = HashMap<String, File>()

    /** How many folders were listed, for a test. */
    internal var listings = 0
        private set

    private fun list(folder: File): List<String> {
        listings++
        return folder.list().orEmpty().toList()
    }

    private fun names(folder: File): MutableSet<String> = held.getOrPut(folder) { list(folder).toHashSet() }

    /**
     * Whether another file than [rel] is what the disk has below [root] by that name, or by a folder's on the way to it. A folder of
     * another spelling with no file in it is in nobody's way: with [clear] it is given the name asked for.
     */
    fun other(root: File, rel: String, clear: Boolean = false): Boolean {
        val parts = rel.split('/')
        var folder = root
        for ((i, part) in parts.withIndex()) {
            val at = File(folder, part)
            if (at.path in stand) return true
            if (part !in names(folder)) {
                if (!there(folder, at)) return false
                // One made since the folder was listed is listed now.
                held.remove(folder)
                if (part !in names(folder)) {
                    val own = File(folder, names(folder).firstOrNull { it.equals(part, ignoreCase = true) } ?: part)
                    if (i == parts.lastIndex || !own.isDirectory) return true
                    if (files(own)) {
                        stand[at.path] = own
                        return true
                    }
                    if (!clear) return false
                    if (!own.renameTo(at)) return true
                    held.clear()
                    stand.clear()
                }
            }
            folder = at
        }
        return false
    }

    private fun there(folder: File, at: File): Boolean = if (folds) names(folder).any { it.equals(at.name, ignoreCase = true) } else at.exists()

    /** Whether [folder] has a file in it, at any depth, but for hidden and half-written ones. */
    private fun files(folder: File): Boolean = list(folder).map { File(folder, it) }
        .any { if (it.isDirectory) files(it) else it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }

    /** [rel] was written below [root]. */
    fun made(root: File, rel: String) {
        var folder = root
        for (part in rel.split('/')) {
            held[folder]?.add(part)
            folder = File(folder, part)
        }
    }

    /** [rel] was deleted below [root]. */
    fun gone(root: File, rel: String) {
        val file = File(root, rel)
        held[file.parentFile]?.remove(file.name)
        // The folder it was in may be empty now.
        stand.values.removeAll { file.startsWith(it) }
    }
}
