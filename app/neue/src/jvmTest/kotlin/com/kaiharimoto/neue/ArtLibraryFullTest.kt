package com.kaiharimoto.neue

import com.kaiharimoto.neue.art.ArtLibrary
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.nio.file.AccessDeniedException
import java.nio.file.FileSystemException
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What stops the download of card art for good: a full disk, and nothing that only has the word in its path (B750). */
class ArtLibraryFullTest {
    private val here: File = Files.createTempDirectory("art").toFile()

    @Test
    fun aFullDiskIsToldByTheSystemsWords() {
        val at = "/home/kim/data/art/900000001.jpg"
        for (e in listOf(
            IOException("No space left on device"),
            IOException("There is not enough Space on the disk"),
            FileSystemException(at, null, "No space left on device"),
            FileNotFoundException("$at (No space left on device)"),
        )) assertTrue(ArtLibrary.diskIsFull(e, here), e.toString())
    }

    @Test
    fun aFolderWithTheWordInItsNameIsNoFullDisk() {
        val at = "/home/kim/Workspace/data/art/900000001.jpg"
        for (e in listOf(
            AccessDeniedException(at),
            FileSystemException(at, null, "Input/output error"),
            FileNotFoundException("$at (Permission denied)"),
            IOException("HTTP 503"),
            IOException(),
        )) assertFalse(ArtLibrary.diskIsFull(e, here), e.toString())
        assertFalse(ArtLibrary.diskIsFull(IOException("HTTP 503"), File(here, "gone")), "a folder that is not there has no room to ask of")
    }
}
