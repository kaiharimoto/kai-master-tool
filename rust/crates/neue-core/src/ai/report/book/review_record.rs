//! `core/ai/report/book/ReviewRecord.kt`: a person's decision on one revision of a guide's passage.
//!
//! Parity lane: `guide-review`.

use crate::{kotlinx_class, kotlinx_enum};

kotlinx_enum! {
    /// `ReviewStatus`.
    pub enum ReviewStatus {
        /// Not decided.
        Open = "OPEN",
        /// The author's to answer.
        Author = "AUTHOR",
        /// Someone else's to check.
        External = "EXTERNAL",
        /// Checked.
        Verified = "VERIFIED",
        /// Checked once it was corrected.
        Corrected = "CORRECTED",
        /// Being tested.
        Testing = "TESTING",
        /// To be taken out.
        Remove = "REMOVE",
    }
}

kotlinx_class! {
    /// `ReviewRecord`: one decision, synced whole.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReviewRecord {
        /// The passage's revision it was made on.
        "revision" => pub revision: String,
        /// The decision.
        "status" => pub status: ReviewStatus,
        /// The source or an evidence id.
        "evidence" => pub evidence: String = String::new(),
        /// Why.
        "reason" => pub reason: String = String::new(),
        /// Who decided.
        "reviewer" => pub reviewer: String = String::new(),
        /// Who else checked.
        "independent" => pub independent: String = String::new(),
        /// The exception tested.
        "counterexample" => pub counterexample: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}
