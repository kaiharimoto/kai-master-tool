//! A take's two files (`CameraFramesTest.kt`), by the bytes Kotlin's app writes.

use std::fs;

use neue_core::present::record::{take, wav};
use neue_takes::frames::{self, Reader, Track, Writer};
use neue_takes::sound;

fn picture(n: usize) -> Vec<u8> {
    (0..100 + n).map(|i| (n * 7 + i) as u8).collect()
}

fn moments(reader: &Reader) -> Vec<i64> {
    reader.entries().iter().map(|entry| entry.at).collect()
}

/// The moments of the pictures kept of a camera whose pictures come at `moments`.
fn kept_of(moments: &[i64]) -> Vec<i64> {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let mut writer = Writer::new(&path).expect("begun");
    for at in moments {
        writer.write(b"one", *at).expect("written");
    }
    writer.close().expect("closed");
    Reader::open(&path).expect("whole").entries().iter().map(|entry| entry.at).collect()
}

/// Where a system runs its timers together a camera's pictures come in twos, and one of each two was thrown away: a take of
/// fifteen pictures a second, as both of GitHub's Macs made on 25 December.
#[test]
fn pictures_that_come_two_at_a_time_are_both_kept() {
    let pairs: Vec<i64> = (0..45).flat_map(|i| [i * 200 / 3, i * 200 / 3 + 1]).collect();
    let kept = kept_of(&pairs);
    assert_eq!(kept.len(), 90, "{kept:?}");
    assert!(kept.windows(2).all(|two| frames::slot(two[1]) == frames::slot(two[0]) + 1), "one a slot: {kept:?}");
    assert!(
        kept.iter().zip(&pairs).all(|(kept, came)| (0..=34).contains(&(kept - came))),
        "none early, none later than one slot"
    );
    // A camera twice as quick still leaves thirty a second, and never runs ahead of the clock.
    let quick: Vec<i64> = (0..180).map(|i| i * 50 / 3).collect();
    let kept = kept_of(&quick);
    assert!((89..=92).contains(&kept.len()), "{} of three seconds", kept.len());
    assert!(kept.last().is_some_and(|last| last - quick[179] <= 34), "{kept:?}");
    // Three at once are two: the third is as late as a picture nobody would miss.
    assert_eq!(kept_of(&[100, 100, 100]).len(), 2);
}

/// The second of two that come together at a take's very end stood in the place after it, 33 ms past the take.
#[test]
fn a_take_holds_no_picture_past_its_end() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let ended = |moments: &[i64], end: i64| {
        let mut writer = Writer::new(&path).expect("begun");
        for (n, at) in (0..).zip(moments) {
            writer.write(&picture(n), *at).expect("written");
        }
        writer.close_at(end).expect("closed");
        let mut reader = Reader::open(&path).expect("whole");
        let kept: Vec<i64> = reader.entries().iter().map(|entry| entry.at).collect();
        assert!((0..).zip(0..kept.len()).all(|(n, i)| reader.read(i).expect("read") == picture(n)));
        kept
    };
    assert_eq!(ended(&[4_400, 4_500, 4_500], 4_500), [4_400, 4_500]);
    assert_eq!(ended(&[4_400, 4_500, 4_500], 4_533), [4_400, 4_500, 4_533]);
    assert_eq!(ended(&[], 0), Vec::<i64>::new());
    // And no frame of a video, in Kotlin's app either, asks for one there: the last comes before the take ends.
    for fps in [30, 60] {
        assert!((1..5_000).all(|ms| take::ms_of(take::frames(ms, fps) - 1, fps) < ms));
    }
}

#[test]
fn pictures_are_kept_in_their_slots_and_read_back_in_order() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let mut writer = Writer::new(&path).expect("begun");
    let kept =
        [(0, 0), (1, 10), (2, 100), (3, 80), (4, 133)].map(|(n, at)| writer.write(&picture(n), at).expect("written"));
    // The second is in the first's thirtieth of a second and goes into the next, and the fourth's moment is behind the last.
    assert_eq!((kept, writer.count()), ([true, true, true, false, true], 4));
    writer.close().expect("closed");
    assert!(frames::is_frames(&path));
    let mut reader = Reader::open(&path).expect("one of these");
    assert_eq!(moments(&reader), [0, 33, 100, 133]);
    for (i, n) in [0, 1, 2, 4].into_iter().enumerate() {
        assert_eq!(reader.read(i).expect("read"), picture(n));
    }
    assert!(reader.read(4).is_err());
}

#[test]
fn a_track_hands_each_frame_the_newest_picture_once() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let mut writer = Writer::new(&path).expect("begun");
    for n in 0..10 {
        assert!(writer.write(&picture(n), n as i64 * 100).expect("written"));
    }
    writer.close().expect("closed");
    let mut track = Track::new(Reader::open(&path).expect("one of these"));
    let wanted = [
        (0, Some(0)),
        (33, None),
        (66, None),
        (100, Some(1)),
        (550, Some(5)),
        (560, None),
        (10_000, Some(9)),
        (20_000, None),
    ];
    for (at, n) in wanted {
        assert_eq!(track.advance_to(at).expect("read"), n.map(picture), "at {at}");
    }
}

#[test]
fn a_file_cut_short_reads_up_to_its_last_whole_picture() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    let mut writer = Writer::new(&path).expect("begun");
    for n in 0..5 {
        writer.write(&picture(n), n as i64 * 40).expect("written");
    }
    writer.close().expect("closed");
    let whole = fs::read(&path).expect("its bytes");
    for (cut, left) in [(0, 5), (1, 4), (10, 4), (104, 4), (115, 4), (116, 4), (117, 3)] {
        fs::write(&path, &whole[..whole.len() - cut]).expect("cut");
        let mut reader = Reader::open(&path).expect("one of these");
        assert_eq!(reader.entries().len(), left, "{cut} bytes short");
        assert_eq!(reader.read(left - 1).expect("read"), picture(left - 1));
    }
    // One the app closed on before its first bytes were written holds nothing, and that is no failure.
    fs::write(&path, []).expect("emptied");
    assert!(Reader::open(&path).expect("nothing").entries().is_empty() && !frames::is_frames(&path));
}

#[test]
fn a_file_as_kotlin_writes_it_is_read_and_written_byte_for_byte() {
    let mut bytes = b"NMTCAMF1".to_vec();
    bytes.extend([0, 0, 0, 0, 0, 0, 0, 33, 0, 0, 0, 3, 0xFF, 0xD8, 1]);
    bytes.extend([0, 0, 0, 0, 0, 0, 3, 0xE8, 0, 0, 0, 2, 0xFF, 0xD9]);
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.frames");
    fs::write(&path, &bytes).expect("written");
    let mut reader = Reader::open(&path).expect("one of these");
    assert_eq!(moments(&reader), [33, 1_000]);
    assert_eq!((reader.read(0).expect("one"), reader.read(1).expect("two")), (vec![0xFF, 0xD8, 1], vec![0xFF, 0xD9]));
    let mut writer = Writer::new(&path).expect("begun");
    assert!(writer.write(&[0xFF, 0xD8, 1], 33).expect("one") && writer.write(&[0xFF, 0xD9], 1_000).expect("two"));
    writer.close().expect("closed");
    assert_eq!(fs::read(&path).expect("its bytes"), bytes);
}

#[test]
fn a_file_that_is_not_one_is_said_so() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("camera.mkv");
    fs::write(&path, [0x1A, 0x45, 0xDF, 0xA3, 1, 2, 3, 4, 5, 6]).expect("written");
    assert!(!frames::is_frames(&path) && Reader::open(&path).is_err());
    assert!(!frames::is_frames(&dir.path().join("nothing")));
    assert!(sound::Reader::open(&path).expect("read").is_none());
    // A picture said to be larger than any is where the file ends.
    let mut bytes = frames::MAGIC.to_vec();
    bytes.extend([0; 8]);
    bytes.extend((frames::MOST_BYTES as u32 + 1).to_be_bytes());
    fs::write(&path, bytes).expect("written");
    assert!(Reader::open(&path).expect("one of these").entries().is_empty());
}

#[test]
fn a_wav_is_written_and_read_in_each_frames_samples() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    let samples: Vec<i16> = (0..4_800).map(|i| i % 256).collect();
    let mut writer = sound::Writer::new(&path, 48_000, 1).expect("begun");
    writer.write(&samples).expect("heard");
    writer.silence(4_800).expect("silent");
    writer.close().expect("closed");
    let bytes = fs::read(&path).expect("its bytes");
    assert_eq!((&bytes[..wav::HEADER], bytes.len()), (&wav::header(48_000, 1, 19_200)[..], wav::HEADER + 19_200));
    let mut reader = sound::Reader::open(&path).expect("read").expect("a WAV");
    assert_eq!((reader.rate(), reader.channels()), (48_000, 1));
    assert_eq!(reader.take(1_600).expect("a frame's"), samples[..1_600]);
    assert_eq!(reader.take(3_200).expect("the next"), samples[1_600..3_200]);
    assert!(reader.take(3_000).expect("nothing new").is_empty());
    // Past the file's end there is silence, so the sound is as long as the pictures.
    let rest = reader.take(12_000).expect("the rest");
    assert_eq!((&rest[..1_600], rest.len()), (&samples[3_200..], 8_800));
    assert!(rest[1_600..].iter().all(|sample| *sample == 0));
}

#[test]
fn a_wav_the_app_ended_on_is_read_to_its_end() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("audio.wav");
    let mut writer = sound::Writer::new(&path, 44_100, 2).expect("begun");
    writer.write(&[1, -2, 3, -4, 5]).expect("heard");
    // Never closed: its header still says nothing was written.
    drop(writer);
    let mut reader = sound::Reader::open(&path).expect("read").expect("a WAV");
    assert_eq!(reader.take(2).expect("both channels"), [1, -2, 3, -4]);
    assert_eq!(reader.take(3).expect("silence"), [0, 0]);
}
