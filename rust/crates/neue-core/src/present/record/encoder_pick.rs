//! `core/present/record/EncoderPick.kt`: which video encoder a render asks for, best first on each system, and what goes
//! round it: the machine's own H.264, then VP9, always in an MP4; never the bundled `OpenH264`, which has no patent licence.
//!
//! Parity lane: `take-media`.

use crate::ai::long_to_double;
use crate::kotlin;
use crate::layout::double_to_int;

/// `MAC`.
pub const MAC: &str = "MAC";
/// `WINDOWS`.
pub const WINDOWS: &str = "WINDOWS";
/// `LINUX`.
pub const LINUX: &str = "LINUX";
/// `VP9`: the free one every build carries.
pub const VP9: &str = "libvpx-vp9";
/// `MEDIACODEC`: a phone's or a tablet's own.
pub const MEDIACODEC: &str = "h264_mediacodec";
/// `NEVER`: not asked for, whatever a list says.
pub const NEVER: [&str; 3] = ["libopenh264", "libx264", "libx265"];
/// `AUDIO_RATE`: the sound's, in the video.
pub const AUDIO_RATE: i32 = 48_000;
/// `AUDIO_BITRATE`.
pub const AUDIO_BITRATE: i32 = 160_000;

/// `order(os)`.
#[must_use]
pub fn order(os: &str) -> &'static [&'static str] {
    match os {
        MAC => &["h264_videotoolbox", VP9],
        WINDOWS => &["h264_mf", "h264_nvenc", "h264_qsv", "h264_amf", VP9],
        _ => &["h264_nvenc", VP9],
    }
}

/// `pick(os, opens)`: the first that starts.
#[must_use]
pub fn pick(os: &str, opens: impl Fn(&str) -> bool) -> Option<&'static str> {
    order(os).iter().copied().find(|codec| opens(codec))
}

/// `isH264(codec)`.
#[must_use]
pub fn is_h264(codec: &str) -> bool {
    codec.starts_with("h264")
}

/// `container(codec)`: an MP4 whichever.
#[must_use]
pub fn container(_codec: &str) -> &'static str {
    "mp4"
}

/// `audioCodec(codec)`: the sound's beside it.
#[must_use]
pub fn audio_codec(codec: &str) -> &'static str {
    if is_h264(codec) { "aac" } else { "libopus" }
}

/// `describe(codec)`: for a take's line.
#[must_use]
pub fn describe(codec: &str) -> &'static str {
    if is_h264(codec) { "H.264 MP4" } else { "VP9 MP4" }
}

/// `options(codec)`: the encoder's own.
#[must_use]
pub fn options(codec: &str) -> &'static [(&'static str, &'static str)] {
    match codec {
        VP9 => &[("deadline", "realtime"), ("cpu-used", "8"), ("row-mt", "1"), ("lag-in-frames", "0")],
        "h264_videotoolbox" => &[("allow_sw", "1")],
        "h264_nvenc" => &[("preset", "p5")],
        _ => &[],
    }
}

/// `pixelFormat(codec)`: how the pictures are handed to it.
#[must_use]
pub fn pixel_format(codec: &str) -> &'static str {
    if codec == "h264_mf" || codec == "h264_qsv" { "nv12" } else { "yuv420p" }
}

/// `bitrate(width, height, fps)`: about 8 Mb/s at 1080p30.
#[must_use]
pub fn bitrate(width: i32, height: i32, fps: i32) -> i32 {
    let pixels = i64::from(width).wrapping_mul(i64::from(height)).wrapping_mul(i64::from(fps));
    double_to_int(long_to_double(pixels) * 0.13).clamp(2_000_000, 20_000_000)
}

/// `osOf(osName)`: the system a JVM's `os.name` names.
#[must_use]
pub fn os_of(os_name: &str) -> &'static str {
    let n = kotlin::lowercase(os_name);
    if n.contains("mac") || n.contains("darwin") {
        MAC
    } else if n.contains("win") {
        WINDOWS
    } else {
        LINUX
    }
}
