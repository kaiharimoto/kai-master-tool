//! The machine's own sound, through `cpal`. Each device is opened, held and shut by a thread of its own: a driver that is slow to
//! open keeps nobody waiting, and one that hangs is let go of as soon as it comes back.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{
    Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError, channel, sync_channel,
};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedBufferSize,
    SupportedStreamConfig, SupportedStreamConfigRange,
};
use neue_core::ai::seminar::resample_16k::Resample16k;

use neue_sound::source::{Microphones, Sound, Source};
use neue_sound::speaker::{Feed, Speaker};
use neue_sound::waits::{LOOK_UP, Once};
use neue_takes::microphone::{Ear, Ears, Heard};

/// How many pieces of sound wait to be read: some seconds of them. The device's thread never waits for the reader.
const WAITING: usize = 1024;

/// Whether a stream's trouble is only a hitch, and it goes on.
fn a_hitch(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged)
}

/// Whether a microphone's `trouble` says only that the system's own is another one now (B1604). Windows says so of a microphone that goes
/// on, and in the same words of one that was pulled out where another took its place: [`Doubt`] tells the two apart. Every other trouble
/// of that kind has a message, and ends the stream: lost resources there, a rate another app changed on a Mac.
fn another_is_the_systems(trouble: &cpal::Error) -> bool {
    trouble.kind() == ErrorKind::StreamInvalidated && trouble.message().is_none()
}

/// Whether another app changed the rate of a Mac's microphone: cpal ends the stream, and the microphone is there as before (B1607).
fn another_rate(trouble: &cpal::Error) -> bool {
    trouble.kind() == ErrorKind::StreamInvalidated && trouble.message() == Some("Device sample rate changed")
}

/// How long a microphone may give nothing once another is the system's. One that is there gives pieces in a quiet room too.
const GIVES_AGAIN: Duration = Duration::from_secs(2);

/// Whether a microphone that is no longer the system's own is there at all: nobody says so, and only its sound tells.
struct Doubt {
    begun: Instant,
    /// When it arose, in ms since `begun` and one more; nought for none.
    since: AtomicU64,
    /// When its last sound came, in ms since `begun`.
    last: AtomicU64,
    /// Its rate is another now: it is to be opened anew.
    turned: AtomicBool,
}

impl Doubt {
    fn new(begun: Instant) -> Self {
        Self { begun, since: AtomicU64::new(0), last: AtomicU64::new(0), turned: AtomicBool::new(false) }
    }

    fn at(&self, now: Instant) -> u64 {
        u64::try_from(now.saturating_duration_since(self.begun).as_millis()).unwrap_or(u64::MAX)
    }

    /// Another is the system's now. Said again before any sound came, the first word counts.
    fn arises(&self, now: Instant) {
        let _ = self.since.compare_exchange(0, self.at(now).saturating_add(1), Ordering::Relaxed, Ordering::Relaxed);
    }

    /// Some of its sound came. Called from the device's own thread, which waits for nobody.
    fn goes(&self, now: Instant) {
        self.since.store(0, Ordering::Relaxed);
        self.last.store(self.at(now), Ordering::Relaxed);
    }

    /// Since when it has given nothing.
    fn silent(&self, now: Instant) -> Duration {
        Duration::from_millis(self.at(now).saturating_sub(self.last.load(Ordering::Relaxed)))
    }

    /// Whether it is taken to be gone.
    fn gone(&self, now: Instant) -> bool {
        let since = self.since.load(Ordering::Relaxed);
        since > 0 && self.at(now).saturating_sub(since - 1) >= GIVES_AGAIN.as_millis() as u64
    }
}

/// Kept open for as long as somebody holds `held`'s other end: nothing is ever sent, and that end let go of is what ends it. Whether it
/// is to be opened anew instead, its rate being another.
///
/// # Errors
///
/// The microphone is there no more, and nobody but its silence said so.
fn hold(held: &Receiver<()>, doubt: &Doubt) -> Result<bool, String> {
    while held.recv_timeout(LOOKS) == Err(RecvTimeoutError::Timeout) {
        if doubt.turned.load(Ordering::SeqCst) {
            return Ok(true);
        }
        if doubt.gone(Instant::now()) {
            return Err("another one took its place, and it gives no more sound".to_string());
        }
    }
    Ok(false)
}

/// `opens`' microphone, held for as long as somebody holds `held`'s other end. `says` is told once it is there, before any of its sound,
/// which is told at `rate` from first to last. Where another app gives it another rate it is opened anew, and tried for a while where it
/// does not open in that very moment.
fn kept<S>(
    rate: u32,
    (tells, held): (&SyncSender<Sound>, &Receiver<()>),
    says: impl FnOnce(),
    mut opens: impl FnMut(bool, &Arc<Doubt>) -> Result<S, String>,
    plays: impl Fn(&S) -> Result<(), String>,
) -> Result<(), String> {
    let let_go = || held.try_recv() == Err(TryRecvError::Disconnected);
    let mut doubt = Arc::new(Doubt::new(Instant::now()));
    let mut stream = opens(true, &doubt)?;
    // Let go of while it opened: it is never started.
    if let_go() {
        return Ok(());
    }
    says();
    let _ = tells.try_send(Sound::Open);
    plays(&stream)?;
    while hold(held, &doubt)? {
        drop(stream);
        if let Some(log) = TOLD.get() {
            log("another app changed the microphone's rate: the recording goes on at the new one");
        }
        let (next, until) = (Arc::new(Doubt::new(Instant::now())), Instant::now() + ANOTHER);
        stream = loop {
            match opens(false, &next) {
                Ok(stream) => break stream,
                Err(why) if Instant::now() >= until => return Err(why),
                Err(_) if let_go() => return Ok(()),
                Err(_) => thread::sleep(LOOKS),
            }
        };
        // What was said meanwhile is lost; that it took as long is not, or all after it would be early.
        let _ = tells.try_send(Sound::Samples(silence(doubt.silent(Instant::now()), rate)));
        plays(&stream)?;
        doubt = next;
    }
    Ok(())
}

/// What opens `device`: the first time as `config` has it, and after that at whatever rate another app has given it, since the two would
/// else change it back and forth. Its sound is `mixes`' of its channels and its rate.
fn opened<'a>(
    device: &'a cpal::Device,
    config: SupportedStreamConfig,
    tells: &'a SyncSender<Sound>,
    mixes: impl Fn(u16, u32) -> Result<Mixed, String> + 'a,
) -> impl FnMut(bool, &Arc<Doubt>) -> Result<cpal::Stream, String> + 'a {
    move |first, doubt| {
        let config = if first { config } else { device.default_input_config().map_err(|why| why.to_string())? };
        built(device, &config, mixes(config.channels(), config.sample_rate())?, tells.clone(), doubt)
    }
}

fn plays(stream: &cpal::Stream) -> Result<(), String> {
    stream.play().map_err(|why| why.to_string())
}

/// `time` of nothing at `rate` samples a second; a minute of it at most.
fn silence(time: Duration, rate: u32) -> Vec<i16> {
    vec![0; (time.min(Duration::from_mins(1)).as_secs_f64() * f64::from(rate)) as usize]
}

/// How often a microphone that is held is asked whether it is still there.
const LOOKS: Duration = Duration::from_millis(200);

static TOLD: OnceLock<fn(&str)> = OnceLock::new();

/// What happens to a device that nobody is told on the screen goes to `log` from now on: the app's own. The first stays.
pub fn logged_by(log: fn(&str)) {
    let _ = TOLD.set(log);
}

/// This machine's microphone in use.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemMicrophones;

/// Whether `device` is more than a name. Linux has a default of each kind whether or not there is any sound in the machine, and only asked
/// what it gives does it say that there is none (B1608). One that somebody else holds is there.
fn is_there(device: &cpal::Device) -> bool {
    !cfg!(target_os = "linux") || device.default_input_config().map_or_else(|why| may_be_there(why.kind()), |_| true)
}

fn may_be_there(why: ErrorKind) -> bool {
    matches!(why, ErrorKind::DeviceBusy | ErrorKind::PermissionDenied)
}

impl Microphones for SystemMicrophones {
    fn any(&self) -> bool {
        cpal::default_host().default_input_device().is_some_and(|device| is_there(&device))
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
    kept(16_000, (tells, held), || {}, opened(&device, config, tells, Mixed::new), plays)
}

/// A name for each device, as the system has it.
fn called(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|said| said.name().to_string())
}

/// What a take listens at: the video's own rate where the microphone has it, then a disc's (`DeskMic.FORMATS`), then its own.
fn for_a_take(device: &cpal::Device) -> Result<SupportedStreamConfig, String> {
    let own = device.default_input_config().map_err(|why| why.to_string())?;
    let same = |range: &SupportedStreamConfigRange| {
        range.channels() == own.channels() && range.sample_format() == own.sample_format()
    };
    let all: Vec<_> = device.supported_input_configs().into_iter().flatten().filter(same).collect();
    let at = |rate: u32| all.iter().find_map(|range| range.try_with_sample_rate(rate));
    Ok([48_000, 44_100].into_iter().find_map(at).unwrap_or(own))
}

impl Ears for SystemMicrophones {
    fn names(&self) -> Vec<String> {
        let host = cpal::default_host();
        let own = host.default_input_device().filter(is_there).as_ref().and_then(called);
        let all = host.input_devices().into_iter().flatten().filter_map(|device| called(&device));
        let mut names: Vec<String> = Vec::new();
        for name in own.into_iter().chain(all) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    fn listen(&self, name: Option<&str>) -> Ear {
        let (tells, sound) = sync_channel(WAITING);
        let (rates, rate) = sync_channel(1);
        let (holds, held) = channel::<()>();
        let name = name.map(str::to_string);
        let gone = tells.clone();
        let begun = thread::Builder::new().name("a take's microphone".to_string()).spawn(move || {
            if let Err(why) = recorded(name.as_deref(), &tells, &rates, &held) {
                let _ = tells.try_send(Sound::Gone(why));
            }
        });
        if let Err(why) = begun {
            let _ = gone.try_send(Sound::Gone(why.to_string()));
        }
        drop(gone);
        Box::new(move || {
            // Kept for as long as it is asked: let go of, the device is shut.
            let _ = &holds;
            match sound.recv_timeout(LOOK_UP) {
                Ok(Sound::Open) => rate.try_recv().map_or(Heard::Waiting, Heard::Open),
                Ok(Sound::Samples(samples)) => Heard::Samples(samples),
                Ok(Sound::Gone(why)) => Heard::Gone(why),
                Err(RecvTimeoutError::Timeout) => Heard::Waiting,
                Err(RecvTimeoutError::Disconnected) => Heard::Gone("its thread ended".to_string()),
            }
        })
    }
}

/// The microphone called `name`, else the system's own, opened for a take, and held as [`listen`] holds it.
fn recorded(
    name: Option<&str>,
    tells: &SyncSender<Sound>,
    rates: &SyncSender<u32>,
    held: &Receiver<()>,
) -> Result<(), String> {
    let host = cpal::default_host();
    let named = |name: &str| host.input_devices().ok()?.find(|device| called(device).as_deref() == Some(name));
    let device = name.and_then(named).or_else(|| host.default_input_device()).ok_or("there is no microphone")?;
    let config = for_a_take(&device)?;
    let rate = config.sample_rate();
    let says = || _ = rates.try_send(rate);
    kept(
        rate,
        (tells, held),
        says,
        opened(&device, config, tells, move |channels, its| Mixed::at(channels, its, rate)),
        plays,
    )
}

/// `device`'s stream, whatever its samples are, each piece `mixed` and told.
fn built(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    mixed: Mixed,
    to: SyncSender<Sound>,
    doubt: &Arc<Doubt>,
) -> Result<cpal::Stream, String> {
    let format = config.sample_format();
    let config = config.config();
    match format {
        SampleFormat::I8 => heard::<i8>(device, config, mixed, to, doubt),
        SampleFormat::I16 => heard::<i16>(device, config, mixed, to, doubt),
        SampleFormat::I24 => heard::<cpal::I24>(device, config, mixed, to, doubt),
        SampleFormat::I32 => heard::<i32>(device, config, mixed, to, doubt),
        SampleFormat::U8 => heard::<u8>(device, config, mixed, to, doubt),
        SampleFormat::U16 => heard::<u16>(device, config, mixed, to, doubt),
        SampleFormat::U32 => heard::<u32>(device, config, mixed, to, doubt),
        SampleFormat::F32 => heard::<f32>(device, config, mixed, to, doubt),
        SampleFormat::F64 => heard::<f64>(device, config, mixed, to, doubt),
        other => Err(format!("the microphone gives {other}, which is not read")),
    }
}

fn heard<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut mixed: Mixed,
    tells: SyncSender<Sound>,
    doubt: &Arc<Doubt>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    i32: FromSample<T>,
{
    let gone = tells.clone();
    let (comes, doubt) = (Arc::clone(doubt), Arc::clone(doubt));
    let data = move |data: &[T], _: &cpal::InputCallbackInfo| {
        comes.goes(Instant::now());
        let whole = data.iter().map(|s| (i32::from_sample_(*s) >> 16) as i16);
        let some = mixed.push(whole);
        if !some.is_empty()
            && let Err(TrySendError::Full(_)) = tells.try_send(Sound::Samples(some))
        {
            // Nobody has read for some seconds: what is lost is lost, and the device is not held up.
        }
    };
    let error = move |why: cpal::Error| {
        if another_is_the_systems(&why) {
            doubt.arises(Instant::now());
            if let Some(log) = TOLD.get() {
                log("the system's microphone changed: the recording goes on with the one it began with");
            }
        } else if another_rate(&why) {
            doubt.turned.store(true, Ordering::SeqCst);
        } else if !a_hitch(why.kind()) {
            let _ = gone.try_send(Sound::Gone(why.to_string()));
        }
    };
    device.build_input_stream(config, data, error, None).map_err(|why| why.to_string())
}

/// Sound of any number of channels at any rate, as one channel: at 16 kHz, or at its own rate for a take.
pub struct Mixed {
    channels: usize,
    /// The channels of a frame that is not whole yet, summed, and how many.
    frame: (i32, usize),
    /// Each sample twice or more, for a device slower than 16 kHz (a headset's telephone line, at 8 kHz).
    times: usize,
    down: Option<Resample16k>,
    /// From the rate it has to the one it is told at.
    turned: Option<Turned>,
}

/// Sound at one rate made sound at another, along the line between each two samples.
struct Turned {
    /// How many of its samples one that is told takes.
    step: f64,
    /// The last sample there was, and how far past it the next that is told stands.
    last: Option<i16>,
    past: f64,
}

impl Turned {
    fn push(&mut self, samples: &[i16]) -> Vec<i16> {
        let mut out = Vec::new();
        for &next in samples {
            if let Some(last) = self.last {
                while self.past < 1.0 {
                    let (from, to) = (f64::from(last), f64::from(next));
                    out.push((from + (to - from) * self.past).round() as i16);
                    self.past += self.step;
                }
                self.past -= 1.0;
            }
            self.last = Some(next);
        }
        out
    }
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
        Ok(Mixed {
            channels: usize::from(channels),
            frame: (0, 0),
            times: times as usize,
            down: Some(down),
            turned: None,
        })
    }

    /// From `channels`, at whatever rate they come.
    ///
    /// # Errors
    ///
    /// When there are none.
    pub fn whole(channels: u16) -> Result<Self, String> {
        if channels == 0 {
            return Err("the microphone gives no channels".to_string());
        }
        Ok(Mixed { channels: usize::from(channels), frame: (0, 0), times: 1, down: None, turned: None })
    }

    /// From `channels` at `rate`, at `told` whatever that is.
    ///
    /// # Errors
    ///
    /// When there is no such sound.
    pub fn at(channels: u16, rate: u32, told: u32) -> Result<Self, String> {
        let whole = Self::whole(channels)?;
        if rate == 0 || told == 0 {
            return Err("the microphone gives no sound".to_string());
        }
        let step = f64::from(rate) / f64::from(told);
        let turned = (rate != told).then_some(Turned { step, last: None, past: 0.0 });
        Ok(Mixed { turned, ..whole })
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
        match &mut self.down {
            Some(down) => down.push(&mono),
            None => match &mut self.turned {
                Some(turned) => turned.push(&mono),
                None => mono,
            },
        }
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

/// A sound that several devices may play one after another: one has it at a time.
type Shared = Arc<Mutex<Feed>>;

/// How a device stopped playing a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// The sound ran out, and the device holds so much of it still.
    Over(Duration),
    /// The device went, or is no longer the one in use.
    Gone,
}

/// How long the system is given to have another speaker once one has gone: headphones pulled out, a headset switched off; and a microphone
/// to open again at another rate.
const ANOTHER: Duration = Duration::from_secs(5);
/// A speaker that has played for so long was there, and the next that goes has as long again.
const PLAYED: Duration = Duration::from_secs(1);

fn sounded(feed: Feed) -> Result<(), String> {
    carried(feed, on_the_systems)
}

/// `feed` played to its end or until it is stopped, each time on the speaker that `opens`. Java's own sound went on by itself as headphones
/// came or went, and so does this, from the sample it had come to (B1605).
///
/// # Errors
///
/// There is no speaker, or there was none again.
fn carried<S>(feed: Feed, mut opens: impl FnMut(&Shared, Sender<Ended>) -> Result<S, String>) -> Result<(), String> {
    let stopped = feed.watch();
    let feed = Arc::new(Mutex::new(feed));
    let (ends, ended) = channel();
    let mut stream = opens(&feed, ends)?;
    let (mut ended, mut begun) = (ended, Instant::now());
    // Until when another is looked for.
    let mut until = None;
    loop {
        match ended.recv_timeout(LOOK_UP) {
            _ if stopped() => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Ended::Over(left)) => {
                lasts(left, &stopped);
                return Ok(());
            }
            Ok(Ended::Gone) | Err(RecvTimeoutError::Disconnected) => {
                // Let go of before the next is opened: no two draw on one sound.
                drop(stream);
                if begun.elapsed() >= PLAYED {
                    until = None;
                } else if until.is_some() {
                    // Nor in haste.
                    thread::sleep(LOOK_UP * 10);
                }
                let until = *until.get_or_insert_with(|| Instant::now() + ANOTHER);
                stream = loop {
                    let (ends, next) = channel();
                    match opens(&feed, ends) {
                        Ok(stream) => {
                            (ended, begun) = (next, Instant::now());
                            break stream;
                        }
                        Err(why) if Instant::now() >= until => return Err(why),
                        Err(_) => thread::sleep(LOOK_UP),
                    }
                    if stopped() {
                        return Ok(());
                    }
                };
                // One that goes as soon as it is opened is not opened for ever.
                if Instant::now() >= until {
                    return Err("no speaker stayed".to_string());
                }
            }
        }
    }
}

/// What the device still holds is heard to its end.
fn lasts(mut left: Duration, stopped: &impl Fn() -> bool) {
    while !left.is_zero() && !stopped() {
        let some = left.min(LOOK_UP);
        thread::sleep(some);
        left -= some;
    }
}

/// `feed` begun on the speaker that the system has in use now.
fn on_the_systems(feed: &Shared, ends: Sender<Ended>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("there is no speaker")?;
    let config = device.default_output_config().map_err(|why| why.to_string())?;
    let mut wanted = config.config();
    let frames = (HELD.as_secs_f64() * f64::from(wanted.sample_rate)) as u32;
    if let SupportedBufferSize::Range { min, max } = config.buffer_size()
        && (*min..=*max).contains(&frames)
    {
        wanted.buffer_size = BufferSize::Fixed(frames);
    }
    let feed = Arc::clone(feed);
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
    stream.play().map_err(|why| why.to_string())?;
    Ok(stream)
}

/// The most a device is believed to hold.
const MOST_HELD: Duration = Duration::from_secs(1);

fn drawn<T>(
    device: &cpal::Device,
    config: StreamConfig,
    feed: Shared,
    ends: Sender<Ended>,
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
        // Nobody else holds it while this device plays.
        let more = !over && feed.lock().unwrap_or_else(PoisonError::into_inner).draw(&mut room, channels, rate, ahead);
        for (sample, made) in out.iter_mut().zip(&room) {
            *sample = T::from_sample_(*made);
        }
        if !more && !over {
            over = true;
            let these = Duration::from_secs_f64(out.len() as f64 / channels.max(1) as f64 / f64::from(rate.max(1)));
            let _ = ends.send(Ended::Over(ahead + these));
        }
    };
    let error = move |why: cpal::Error| {
        if !a_hitch(why.kind()) {
            let _ = gone.send(Ended::Gone);
        }
    };
    device.build_output_stream(config, data, error, None).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Sender, channel, sync_channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use cpal::{Error, ErrorKind};

    use super::{
        ANOTHER, Doubt, Ended, Mixed, Shared, a_hitch, another_is_the_systems, another_rate, carried, hold, kept,
        silence,
    };
    use neue_sound::source::Sound;
    use neue_sound::speaker::{self, Feed, Playing, Speaker};

    /// Only the word that the system's own microphone is another now leaves one open; whatever else ends a stream still does (B1604).
    #[test]
    fn a_new_microphone_of_the_systems_is_no_end_of_the_one_in_use() {
        let ends = |why: &Error| !another_is_the_systems(why) && !a_hitch(why.kind());
        assert!(another_is_the_systems(&ErrorKind::StreamInvalidated.into()));
        for why in ["the audio engine was reset", "Device sample rate changed"] {
            assert!(ends(&Error::with_message(ErrorKind::StreamInvalidated, why)), "{why}");
        }
        assert!(ends(&ErrorKind::DeviceNotAvailable.into()));
        assert!(ends(&Error::with_message(ErrorKind::DeviceNotAvailable, "Device disconnected")));
        for hitch in [ErrorKind::Xrun, ErrorKind::RealtimeDenied, ErrorKind::DeviceChanged] {
            assert!(!ends(&hitch.into()) && !another_is_the_systems(&hitch.into()), "{hitch:?}");
        }
    }

    #[test]
    fn a_microphone_that_gives_nothing_once_another_took_its_place_is_gone() {
        let begun = Instant::now();
        let at = |ms: u64| begun + Duration::from_millis(ms);
        let doubt = Doubt::new(begun);
        assert!(!doubt.gone(at(60_000)), "nobody said a word");
        doubt.arises(at(0));
        assert!(!doubt.gone(at(1_999)) && doubt.gone(at(2_000)));
        // One that is there goes on giving, and is asked anew at the next word.
        doubt.goes(at(5_000));
        assert!(!doubt.gone(at(60_000)));
        doubt.arises(at(70_000));
        doubt.arises(at(71_500));
        assert!(!doubt.gone(at(71_999)) && doubt.gone(at(72_000)), "said twice it is the first that counts");
    }

    /// Another app that changes the rate of a Mac's microphone ends no recording: it is opened anew (B1607). Nothing else is.
    #[test]
    fn a_microphone_whose_rate_is_another_now_is_opened_anew() {
        let trouble = |kind: ErrorKind, why: &'static str| Error::with_message(kind, why);
        assert!(another_rate(&trouble(ErrorKind::StreamInvalidated, "Device sample rate changed")));
        assert!(!another_rate(&trouble(ErrorKind::StreamInvalidated, "the audio engine was reset")));
        assert!(!another_rate(&trouble(ErrorKind::DeviceNotAvailable, "Device disconnected")));
        assert!(!another_rate(&ErrorKind::StreamInvalidated.into()));
        let (holds, held) = channel::<()>();
        let begun = Instant::now();
        let doubt = Doubt::new(begun);
        doubt.goes(begun + Duration::from_millis(1_200));
        assert_eq!(doubt.silent(begun + Duration::from_millis(1_500)), Duration::from_millis(300));
        doubt.turned.store(true, Ordering::SeqCst);
        // Let go of in the end, so that one that is held on to for ever falls and does not hang.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(9));
            drop(holds);
        });
        assert_eq!(hold(&held, &doubt), Ok(true));
        assert_eq!(silence(Duration::from_millis(300), 48_000), vec![0; 14_400]);
        assert_eq!(silence(Duration::from_hours(1), 10).len(), 600);
    }

    /// The one before is let go of first, a first refusal is no end, and the time it took is there as silence, told at the rate of the start.
    #[test]
    fn a_recording_goes_on_past_a_change_of_its_microphones_rate() {
        struct Open(Arc<AtomicUsize>, Arc<Doubt>);
        impl Drop for Open {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let (tells, told) = sync_channel(99);
        let (holds, held) = channel::<()>();
        let holds = Mutex::new(Some(holds));
        let (open, played, mut firsts) = (Arc::new(AtomicUsize::new(0)), AtomicUsize::new(0), Vec::new());
        let ended = kept(
            1_000,
            (&tells, &held),
            || tells.try_send(Sound::Samples(vec![1])).expect("room"),
            |first, doubt| {
                assert_eq!(open.load(Ordering::SeqCst), 0, "two at once");
                firsts.push(first);
                if firsts.len() == 2 {
                    return Err("busy".to_string());
                }
                open.fetch_add(1, Ordering::SeqCst);
                Ok(Open(Arc::clone(&open), Arc::clone(doubt)))
            },
            |stream| {
                // Its first sound comes at once; then the rate turns, and the second time it is let go of.
                stream.1.goes(Instant::now());
                tells.try_send(Sound::Samples(vec![2])).map_err(|why| why.to_string())?;
                let mut holds = holds.lock().expect("its other end");
                if played.fetch_add(1, Ordering::SeqCst) == 0 {
                    stream.1.turned.store(true, Ordering::SeqCst);
                } else {
                    *holds = None;
                }
                Ok(())
            },
        );
        assert_eq!((ended, firsts.as_slice(), open.load(Ordering::SeqCst)), (Ok(()), &[true, false, false][..], 0));
        let all: Vec<Sound> = told.try_iter().collect();
        let [Sound::Samples(says), Sound::Open, Sound::Samples(first), Sound::Samples(silent), Sound::Samples(last)] =
            all.as_slice()
        else {
            panic!("{all:?}")
        };
        assert_eq!((says.as_slice(), first.as_slice(), last.as_slice()), (&[1][..], &[2][..], &[2][..]));
        assert!(silent.iter().all(|sample| *sample == 0) && (200..5_000).contains(&silent.len()), "{}", silent.len());
    }

    /// The rate a take was begun at is its file's to the end, whatever the microphone gives.
    #[test]
    fn sound_at_another_rate_is_told_at_the_first() {
        let told = |rate: u32, to: u32, samples: &[i16], pieces: usize| -> Vec<i16> {
            let mut mixed = Mixed::at(1, rate, to).expect("a sound");
            samples.chunks(pieces).flat_map(|some| mixed.push(some.iter().copied())).collect()
        };
        assert_eq!(told(48_000, 48_000, &[1, -2, 3], 2), [1, -2, 3]);
        let line: Vec<i16> = (0..=10).map(|n| n * 100).collect();
        for pieces in 1..5 {
            assert_eq!(told(2, 4, &line[..4], pieces), [0, 50, 100, 150, 200, 250]);
            assert_eq!(told(4, 2, &line[..6], pieces), [0, 200, 400]);
        }
        for (rate, to) in [(44_100, 48_000), (48_000, 44_100), (96_000, 48_000), (8_000, 48_000)] {
            let second = told(rate, to, &vec![7; rate as usize], 441);
            assert!(
                second.len().abs_diff(to as usize) <= 6 && second.iter().all(|sample| *sample == 7),
                "{rate}: {}",
                second.len()
            );
        }
        assert!(Mixed::at(0, 1, 1).is_err() && Mixed::at(1, 0, 1).is_err() && Mixed::at(1, 1, 0).is_err());
    }

    #[test]
    fn one_held_is_held_until_it_is_let_go_of_or_gone() {
        let (holds, held) = channel::<()>();
        let long_ago = Instant::now().checked_sub(Duration::from_secs(9)).expect("a while");
        let doubt = Doubt::new(long_ago);
        doubt.arises(long_ago);
        assert_eq!(hold(&held, &doubt), Err("another one took its place, and it gives no more sound".to_string()));
        doubt.goes(Instant::now());
        let lets_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            let now = Instant::now();
            drop(holds);
            now
        });
        assert_eq!(hold(&held, &doubt), Ok(false));
        assert!(Instant::now() >= lets_go.join().expect("let go of"));
    }

    /// A speaker that hands what it is to play to the test.
    #[derive(Default)]
    struct Kept(Mutex<Option<Feed>>);

    impl Speaker for Kept {
        fn open(&self, feed: Feed) {
            *self.0.lock().expect("a feed") = Some(feed);
        }
    }

    /// The samples 1 to `n` begun, and what a device would play of them.
    fn begun(n: i16) -> (Playing, Feed) {
        let kept = Kept::default();
        let pcm: Arc<[i16]> = (1..=n).collect();
        let playing = speaker::play(&kept, pcm, 1_000, 0).expect("a sound");
        let feed = kept.0.lock().expect("a feed").take().expect("open");
        (playing, feed)
    }

    /// `n` samples drawn as a device does, into `all`. Whether there is more.
    fn draws(feed: &Shared, n: usize, all: &mut Vec<i16>) -> bool {
        let mut out = vec![0.0; n];
        let more = feed.lock().expect("a feed").draw(&mut out, 1, 1_000, Duration::ZERO);
        all.extend(out.iter().map(|sample| (sample * 32_768.0).round() as i16).filter(|sample| *sample != 0));
        more
    }

    /// Headphones pulled out and put in again: the sound goes on from where it was, and is whole (B1605).
    #[test]
    fn a_sound_goes_on_with_the_next_speaker_from_where_it_was() {
        let (playing, feed) = begun(900);
        let (mut all, mut opened) = (Vec::new(), 0);
        let played = carried(feed, |feed: &Shared, ends: Sender<Ended>| {
            opened += 1;
            // For a moment there is none, as the system turns to the next.
            if opened == 2 {
                return Err("there is no speaker".to_string());
            }
            assert!(!playing.over(), "opening {opened}");
            let more = draws(feed, 300, &mut all);
            let _ = ends.send(if more && opened < 9 { Ended::Gone } else { Ended::Over(Duration::ZERO) });
            Ok(())
        });
        assert_eq!((played, opened), (Ok(()), 5));
        assert_eq!(all, (1..=900).collect::<Vec<_>>(), "none twice and none left out");
        assert!(playing.over() && playing.heard() == Duration::from_millis(900));
    }

    /// Pulled out again and again over a day, each time after a while: none of it adds up to an end.
    #[test]
    fn headphones_may_come_and_go_as_often_as_they_like() {
        let (_playing, feed) = begun(900);
        let (mut opened, asked) = (0, Instant::now());
        let played = carried(feed, |_: &Shared, ends: Sender<Ended>| {
            opened += 1;
            let ended = if opened < 8 { Ended::Gone } else { Ended::Over(Duration::ZERO) };
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1_100));
                let _ = ends.send(ended);
            });
            Ok(())
        });
        assert_eq!((played, opened), (Ok(()), 8));
        assert!(asked.elapsed() > ANOTHER + Duration::from_secs(3));
    }

    /// With no speaker from the start nothing is waited for, and a stop is heard while the next is looked for.
    #[test]
    fn no_speaker_is_waited_for_that_never_was() {
        let none = |_: &Shared, _: Sender<Ended>| Err::<(), _>("there is no speaker".to_string());
        let (playing, feed) = begun(9);
        assert!(carried(feed, none).is_err() && playing.over());

        let (playing, feed) = begun(900);
        let mut opened = 0;
        let asked = Instant::now();
        let played = carried(feed, |_: &Shared, ends: Sender<Ended>| {
            opened += 1;
            match opened {
                1 => ends.send(Ended::Gone).map_err(|why| why.to_string()),
                9 => {
                    playing.stop();
                    Err("there is no speaker".to_string())
                }
                _ => Err("there is no speaker".to_string()),
            }
        });
        assert_eq!((played, opened), (Ok(()), 9));
        assert!(asked.elapsed() < ANOTHER);
    }

    /// One that goes each time it is opened ends the sound after a while, and is not opened as fast as the machine can.
    #[test]
    fn a_speaker_that_never_stays_ends_the_sound() {
        let (playing, feed) = begun(900);
        let (mut opened, asked) = (0, Instant::now());
        let played = carried(feed, |_: &Shared, ends: Sender<Ended>| {
            opened += 1;
            ends.send(Ended::Gone).map_err(|why| why.to_string())
        });
        assert!(played.is_err() && playing.over() && asked.elapsed() >= ANOTHER);
        assert!((3..=60).contains(&opened), "opened {opened} times");
    }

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
        // For a take, at its own rate.
        let mut whole = Mixed::whole(2).expect("a sound");
        assert_eq!(whole.push([10, 20, -10].into_iter()), [15]);
        assert_eq!(whole.push([-20, 7, 9].into_iter()), [-15, 8]);
        assert!(Mixed::whole(0).is_err());
        assert!(Mixed::new(0, 48_000).is_err() && Mixed::new(2, 0).is_err() && Mixed::new(1, u32::MAX).is_err());
    }
}
