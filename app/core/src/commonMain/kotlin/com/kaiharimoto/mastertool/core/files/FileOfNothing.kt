package com.kaiharimoto.mastertool.core.files

/**
 * Whether [text] is what a power cut leaves of a file: nothing at all, blanks, or the zeros a disk gives for what was never
 * written. There is nothing in it to lose, so it is as good as no file, where one that does not read is never written over.
 */
fun isFileOfNothing(text: String): Boolean = text.all { it == '\u0000' || it.isWhitespace() }
