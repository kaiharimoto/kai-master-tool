//! The machine's own sound, through `cpal`. Each device is opened, held and shut by a thread of its own: a driver that is slow to
//! open keeps nobody waiting, and one that hangs is let go of as soon as it comes back.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, channel, sync_channel};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize};
use neue_core::ai::seminar::resample_16k::Resample16k;

use neue_sound::source::{Microphones, Sound, Source};
use neue_sound::speaker::{Feed, Speaker};
use neue_sound::waits::{LOOK_UP, Once};

/// How many pieces of sound wait to be read: some seconds of them. The device's thread never waits for the reader.
const WAITING: usize = 1024;

/// Whether a stream's trouble is only a hitch, and it goes on.
fn a_hitch(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged)
}

/// This machine's microphone in use.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemMicrophones;

impl Microphones for SystemMicrophones {
    fn any(&self) -> bool {
        cpal::default_host().default_input_device().is_some()
    }

    fn open(&self) -> Source {
        let (tells, sound) = sync_channel(WAITING);
        let (holds, held) = channel::<()>();
        let shut = Once::default();
        let done = shut.clone();
        let begun = thread::Builder::new().name("the microphone".to_string()).spawn({
            let tells = tells.clone();
            move || {
                if let Err(why) = listen(&tells, &held) {
                    let _ = tells.try_send(Sound::Gone(why));
                }
                done.done();
            }
        });
        if let Err(why) = begun {
            let _ = tells.try_send(Sound::Gone(why.to_string()));
            shut.done();
        }
        Source::new(sound, Box::new(holds), shut)
    }
}

/// The microphone opened, and held for as long as somebody holds `held`'s other end.
fn listen(tells: &SyncSender<Sound>, held: &Receiver<()>) -> Result<(), String> {
    let device = cpal::default_host().default_input_device().ok_or("there is no microphone")?;
    let config = device.default_input_config().map_err(|why| why.to_string())?;
    let format = config.sample_format();
    let to = tells.clone();
    let stream = match format {
        SampleFormat::I8 => heard::<i8>(&device, config.config(), to),
        SampleFormat::I16 => heard::<i16>(&device, config.config(), to),
        SampleFormat::I24 => heard::<cpal::I24>(&device, config.config(), to),
        SampleFormat::I32 => heard::<i32>(&device, config.config(), to),
        SampleFormat::U8 => heard::<u8>(&device, config.config(), to),
        SampleFormat::U16 => heard::<u16>(&device, config.config(), to),
        SampleFormat::U32 => heard::<u32>(&device, config.config(), to),
        SampleFormat::F32 => heard::<f32>(&device, config.config(), to),
        SampleFormat::F64 => heard::<f64>(&device, config.config(), to),
        other => return Err(format!("the microphone gives {other}, which is not read")),
    }?;
    // Let go of while it opened: it is never started.
    if held.try_recv() == Err(std::sync::mpsc::TryRecvError::Disconnected) {
        return Ok(());
    }
    stream.play().map_err(|why| why.to_string())?;
    let _ = tells.try_send(Sound::Open);
    // Nothing is ever sent: the other end let go of is what ends it.
    let _ = held.recv();
    Ok(())
}

fn heard<T>(device: &cpal::Device, config: StreamConfig, tells: SyncSender<Sound>) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    i32: FromSample<T>,
{
    let mut mixed = Mixed::new(config.channels, config.sample_rate)?;
    let gone = tells.clone();
    let data = move |data: &[T], _: &cpal::InputCallbackInfo| {
        let whole = data.iter().map(|s| (i32::from_sample_(*s) >> 16) as i16);
        let some = mixed.push(whole);
        if !some.is_empty()
            && let Err(TrySendError::Full(_)) = tells.try_send(Sound::Samples(some))
        {
            // Nobody has read for some seconds: what is lost is lost, and the device is not held up.
        }
    };
    let error = move |why: cpal::Error| {
        if !a_hitch(why.kind()) {
            let _ = gone.try_send(Sound::Gone(why.to_string()));
        }
    };
    device.build_input_stream(config, data, error, None).map_err(|why| why.to_string())
}

/// Sound of any number of channels at any rate, as one channel at 16 kHz.
pub struct Mixed {
    channels: usize,
    /// The channels of a frame that is not whole yet, summed, and how many.
    frame: (i32, usize),
    /// Each sample twice or more, for a device slower than 16 kHz (a headset's telephone line, at 8 kHz).
    times: usize,
    down: Resample16k,
}

impl Mixed {
    /// From `channels` at `rate`.
    ///
    /// # Errors
    ///
    /// When there is no such sound.
    pub fn new(channels: u16, rate: u32) -> Result<Self, String> {
        let refused = || format!("the microphone gives {channels} channels at {rate} a second, which are not read");
        if channels == 0 || rate == 0 {
            return Err(refused());
        }
        let times = 16_000_u32.div_ceil(rate).max(1);
        let raised = rate.checked_mul(times).and_then(|rate| i32::try_from(rate).ok()).ok_or_else(refused)?;
        let down = Resample16k::new(raised).ok_or_else(refused)?;
        Ok(Mixed { channels: usize::from(channels), frame: (0, 0), times: times as usize, down })
    }

    /// Some more of it.
    pub fn push(&mut self, samples: impl Iterator<Item = i16>) -> Vec<i16> {
        let mut mono = Vec::new();
        for sample in samples {
            self.frame.0 += i32::from(sample);
            self.frame.1 += 1;
            if self.frame.1 == self.channels {
                let mean = (self.frame.0 / self.channels as i32) as i16;
                mono.extend(std::iter::repeat_n(mean, self.times));
                self.frame = (0, 0);
            }
        }
        self.down.push(&mono)
    }
}

/// This machine's speaker in use.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSpeaker;

impl Speaker for SystemSpeaker {
    fn open(&self, feed: Feed) {
        // Where no thread can be started the feed is dropped, and the sound is over.
        let _ = thread::Builder::new().name("the speaker".to_string()).spawn(move || {
            let _ = sounded(feed);
        });
    }
}

/// About how much sound a device holds, so that a sound begun now is heard within a few hundredths of a second.
const HELD: Duration = Duration::from_millis(45);

fn sounded(feed: Feed) -> Result<(), String> {
    let device = cpal::default_host().default_output_device().ok_or("there is no speaker")?;
    let config = device.default_output_config().map_err(|why| why.to_string())?;
    let mut wanted = config.config();
    let frames = (HELD.as_secs_f64() * f64::from(wanted.sample_rate)) as u32;
    if let SupportedBufferSize::Range { min, max } = config.buffer_size()
        && (*min..=*max).contains(&frames)
    {
        wanted.buffer_size = BufferSize::Fixed(frames);
    }
    let stopped = feed.watch();
    let (ends, ended) = channel();
    let stream = match config.sample_format() {
        SampleFormat::I8 => drawn::<i8>(&device, wanted, feed, ends),
        SampleFormat::I16 => drawn::<i16>(&device, wanted, feed, ends),
        SampleFormat::I24 => drawn::<cpal::I24>(&device, wanted, feed, ends),
        SampleFormat::I32 => drawn::<i32>(&device, wanted, feed, ends),
        SampleFormat::U8 => drawn::<u8>(&device, wanted, feed, ends),
        SampleFormat::U16 => drawn::<u16>(&device, wanted, feed, ends),
        SampleFormat::U32 => drawn::<u32>(&device, wanted, feed, ends),
        SampleFormat::F32 => drawn::<f32>(&device, wanted, feed, ends),
        SampleFormat::F64 => drawn::<f64>(&device, wanted, feed, ends),
        other => return Err(format!("the speaker takes {other}, which is not made")),
    }?;
    if stopped() {
        return Ok(());
    }
    stream.play().map_err(|why| why.to_string())?;
    // Until it runs out, the device goes, or it is stopped.
    let mut left = loop {
        match ended.recv_timeout(LOOK_UP) {
            Err(RecvTimeoutError::Timeout) if stopped() => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(left) => break left,
        }
    };
    // What the device still holds is heard to its end.
    while !left.is_zero() && !stopped() {
        let some = left.min(LOOK_UP);
        thread::sleep(some);
        left -= some;
    }
    Ok(())
}

/// The most a device is believed to hold.
const MOST_HELD: Duration = Duration::from_secs(1);

fn drawn<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut feed: Feed,
    ends: std::sync::mpsc::Sender<Duration>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let (channels, rate) = (usize::from(config.channels), config.sample_rate);
    let gone = ends.clone();
    let mut room: Vec<f32> = Vec::new();
    let mut over = false;
    let data = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let at = info.timestamp();
        let ahead = at.playback.duration_since(at.callback).min(MOST_HELD);
        room.resize(out.len(), 0.0);
        let more = !over && feed.draw(&mut room, channels, rate, ahead);
        for (sample, made) in out.iter_mut().zip(&room) {
            *sample = T::from_sample_(*made);
        }
        if !more && !over {
            over = true;
            let these = Duration::from_secs_f64(out.len() as f64 / channels.max(1) as f64 / f64::from(rate.max(1)));
            let _ = ends.send(ahead + these);
        }
    };
    let error = move |why: cpal::Error| {
        if !a_hitch(why.kind()) {
            let _ = gone.send(Duration::ZERO);
        }
    };
    device.build_output_stream(config, data, error, None).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::Mixed;

    fn mixed(channels: u16, rate: u32, samples: &[i16], pieces: usize) -> Vec<i16> {
        let mut mixed = Mixed::new(channels, rate).expect("a sound");
        samples.chunks(pieces).flat_map(|some| mixed.push(some.iter().copied())).collect()
    }

    #[test]
    fn whatever_a_microphone_gives_is_one_channel_at_16_khz() {
        assert_eq!(mixed(1, 16_000, &[1, -2, 3], 2), [1, -2, 3]);
        // Two channels, their mean, whatever pieces they come in.
        for pieces in 1..5 {
            assert_eq!(
                mixed(2, 16_000, &[10, 20, -10, -20, 32767, 32767, -32768, -32768], pieces),
                [15, -15, 32767, -32768]
            );
            assert_eq!(mixed(2, 48_000, &[3, 3, 6, 6, 9, 9, 1, 1, 1, 1, 1, 1], pieces), [6, 1]);
        }
        // Slower than 16 kHz: a telephone line.
        assert_eq!(mixed(1, 8_000, &[5, 9], 1), [5, 5, 9, 9]);
        let second = |rate: u32| mixed(1, rate, &vec![100; rate as usize], 441).len();
        for rate in [8_000, 11_025, 16_000, 22_050, 44_100, 48_000, 96_000, 192_000] {
            assert!((15_990..=16_000).contains(&second(rate)), "{rate}: {}", second(rate));
        }
        assert!(Mixed::new(0, 48_000).is_err() && Mixed::new(2, 0).is_err() && Mixed::new(1, u32::MAX).is_err());
    }
}
