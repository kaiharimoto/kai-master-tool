package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.Serializable

/** A private editorial decision. An absent decision leaves the unit open. */
@Serializable
enum class ReviewStatus { OPEN, AUTHOR, EXTERNAL, VERIFIED, CORRECTED, TESTING, REMOVE }

/**
 * One person's review of one revision of a guide unit. Sync treats this whole record as a single
 * decision. Its status, evidence and reviewers cannot be assembled from different devices' edits.
 */
@Serializable
data class ReviewRecord(
    val revision: String,
    val status: ReviewStatus,
    val evidence: String = "",
    val reason: String = "",
    val reviewer: String = "",
    val independent: String = "",
    val counterexample: String = "",
    val at: Long = 0L,
)
