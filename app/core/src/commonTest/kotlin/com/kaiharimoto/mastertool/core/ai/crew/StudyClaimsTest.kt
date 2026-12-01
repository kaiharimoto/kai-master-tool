package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Slice h: a study and an exam are never together on the board; a sleep or a worker on the same deck waits for either. */
class StudyClaimsTest {
    @Test
    fun aStudyAndAnExamOfOneDeckNeverHoldTogether() = runTest {
        val board = ClaimBoard()
        assertNull(board.take("study/c1", StudyClaims.study("d1"), wait = false))
        assertNotNull(board.take("exam/c1", StudyClaims.exam("d1"), wait = false), "an exam waits for the study")
        assertNotNull(board.take("crew/t1", listOf(Claim("playbook:d1", write = true)), wait = false), "a worker writing the playbook waits")
        // Another deck is free.
        assertNull(board.take("exam/c2", StudyClaims.exam("d2"), wait = false))
        board.release("study/c1")
        assertNull(board.take("exam/c1", StudyClaims.exam("d1"), wait = false))
        // A study and a sleep wait for the exam.
        assertNotNull(board.take("study/c4", StudyClaims.study("d1"), wait = false))
        assertNotNull(board.take("sleep/d1#1", listOf(Claim("brain:d1", write = true)), wait = false))
        // A course with no deck claims nothing.
        assertTrue(StudyClaims.study("").isEmpty() && StudyClaims.exam("").isEmpty())
    }
}
