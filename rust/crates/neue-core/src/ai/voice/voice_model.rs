//! `core/ai/voice/Voice.kt`'s `VoiceModel`: the speech models the desk can download for Whisper, whisper.cpp's own files,
//! checked by their SHA-256.
//!
//! Parity lane: `voice`.

/// `VoiceModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceModel {
    /// Quickest, English only.
    TinyEn,
    /// English, quick and accurate on most machines.
    BaseEn,
    /// English, the most accurate.
    SmallEn,
    /// Many languages.
    Base,
}

impl VoiceModel {
    /// `VoiceModel.entries`.
    pub const ALL: [VoiceModel; 4] = [VoiceModel::TinyEn, VoiceModel::BaseEn, VoiceModel::SmallEn, VoiceModel::Base];
    /// `VoiceModel.DEFAULT`.
    const DEFAULT: VoiceModel = VoiceModel::BaseEn;

    /// `VoiceModel.of(id)`: the model a setting names, else the default.
    #[must_use]
    pub fn of(id: Option<&str>) -> Self {
        VoiceModel::ALL.into_iter().find(|m| Some(m.id()) == id).unwrap_or(VoiceModel::DEFAULT)
    }

    /// `id`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            VoiceModel::TinyEn => "tiny.en",
            VoiceModel::BaseEn => "base.en",
            VoiceModel::SmallEn => "small.en",
            VoiceModel::Base => "base",
        }
    }

    /// `label`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            VoiceModel::TinyEn => "Fast",
            VoiceModel::BaseEn => "Standard",
            VoiceModel::SmallEn => "Accurate",
            VoiceModel::Base => "Any language",
        }
    }

    /// `bytes`: how long the file is.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        match self {
            VoiceModel::TinyEn => 77_704_715,
            VoiceModel::BaseEn => 147_964_211,
            VoiceModel::SmallEn => 487_614_201,
            VoiceModel::Base => 147_951_465,
        }
    }

    /// `sha256`: the file's digest.
    #[must_use]
    pub const fn sha256(self) -> &'static str {
        match self {
            VoiceModel::TinyEn => "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
            VoiceModel::BaseEn => "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
            VoiceModel::SmallEn => "c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d",
            VoiceModel::Base => "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        }
    }

    /// `about`.
    #[must_use]
    pub const fn about(self) -> &'static str {
        match self {
            VoiceModel::TinyEn => "Quickest, English only; fine for short commands.",
            VoiceModel::BaseEn => "English, quick and accurate on most machines.",
            VoiceModel::SmallEn => "English, the most accurate; slower on older machines.",
            VoiceModel::Base => "Many languages, as quick as Standard.",
        }
    }

    /// `file`.
    #[must_use]
    pub fn file(self) -> String {
        format!("ggml-{}.bin", self.id())
    }

    /// `url`.
    #[must_use]
    pub fn url(self) -> String {
        format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", self.file())
    }

    /// `megabytes`.
    #[must_use]
    pub const fn megabytes(self) -> u64 {
        self.bytes() / 1_000_000
    }
}
