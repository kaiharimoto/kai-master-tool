//! `core/ai/avatar`: Ai's face. Only the names of its twenty faces are here, which the World's avatar wears one of
//! (R7.6a); the rig that draws them is a later slice's.

/// `Expression`: one of Ai's twenty faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Expression {
    Idle,
    Listening,
    Thinking,
    Working,
    Reading,
    Speaking,
    Found,
    Done,
    Waiting,
    Oops,
    Surprised,
    Wink,
    Sad,
    Sleeping,
    Waking,
    Delighted,
    Love,
    Shy,
    Angry,
    Crying,
}

impl Expression {
    /// `id`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Reading => "reading",
            Self::Speaking => "speaking",
            Self::Found => "found",
            Self::Done => "done",
            Self::Waiting => "waiting",
            Self::Oops => "oops",
            Self::Surprised => "surprised",
            Self::Wink => "wink",
            Self::Sad => "sad",
            Self::Sleeping => "sleeping",
            Self::Waking => "waking",
            Self::Delighted => "delighted",
            Self::Love => "love",
            Self::Shy => "shy",
            Self::Angry => "angry",
            Self::Crying => "crying",
        }
    }
}
