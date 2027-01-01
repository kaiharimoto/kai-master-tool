//! Reading aloud on a desk (`Voice.jvm.kt`'s `speaker`): the system's own voice, a program of its own. `say` on a Mac, Windows'
//! speech synthesiser, speech-dispatcher or eSpeak on Linux.
//!
//! A program is started with a list of arguments, never a shell's line, and the words are handed to it on its standard input
//! where it takes them there: they are nothing's option and stand in no list of what runs. Its end is waited for by looking up
//! a hundred times a second, so a stop ends it at once.

use std::io::Write as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};

use crate::waits::LOOK_UP;

/// How many times a program that hushes another is looked up at before it is ended itself.
const HUSHES: usize = 5;

/// The programs that read aloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// A Mac's `say`.
    Say,
    /// Windows' `System.Speech`, by way of PowerShell.
    PowerShell,
    /// speech-dispatcher's `spd-say`.
    SpeechDispatcher,
    /// `espeak-ng`.
    EspeakNg,
    /// `espeak`.
    Espeak,
}

/// The arguments a program is told to be quiet with.
pub type Hush = &'static [&'static str];

/// How a program is started, and what it is handed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The program's name.
    pub program: &'static str,
    /// Its arguments, each its own.
    pub arguments: Vec<String>,
    /// What goes in on its standard input; none where it takes its words as an argument.
    pub input: Option<String>,
    /// What is run once it was stopped, where its voice is another program's.
    pub hush: Option<Hush>,
}

/// `toInt()`: towards nought, as Kotlin's.
fn whole(x: f32) -> i32 {
    x as i32
}

/// PowerShell's script. The words come in on one line of base64: plain letters, whatever code page the console has.
fn powershell(speed: i32) -> String {
    format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = {speed}; \
         $s.Speak([System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String([Console]::In.ReadLine())))"
    )
}

impl Reader {
    /// The one this computer has; none where it has none.
    pub fn here() -> Option<Self> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let there = |name: &str| std::env::split_paths(&path).any(|folder| runs(&folder.join(name)));
        Reader::of(std::env::consts::OS, &there)
    }

    fn of(os: &str, there: &dyn Fn(&str) -> bool) -> Option<Self> {
        match os {
            "macos" => Some(Reader::Say),
            "windows" => Some(Reader::PowerShell),
            _ => [Reader::SpeechDispatcher, Reader::EspeakNg, Reader::Espeak]
                .into_iter()
                .find(|reader| there(reader.program())),
        }
    }

    const fn program(self) -> &'static str {
        match self {
            Reader::Say => "say",
            Reader::PowerShell => "powershell",
            Reader::SpeechDispatcher => "spd-say",
            Reader::EspeakNg => "espeak-ng",
            Reader::Espeak => "espeak",
        }
    }

    /// How `text` is read at `rate`, 1 the voice's own pace.
    pub fn start(self, text: &str, rate: f32) -> Start {
        let own = |arguments: &[&str]| arguments.iter().map(ToString::to_string).collect::<Vec<_>>();
        let said = || Some(text.to_string());
        let mut hush = None;
        let (arguments, input) = match self {
            Reader::Say => (own(&["-r", &whole(185.0 * rate).to_string(), "-f", "-"]), said()),
            Reader::PowerShell => {
                let speed = whole((rate - 1.0) * 10.0).clamp(-10, 10);
                let script = powershell(speed);
                (own(&["-NoProfile", "-NonInteractive", "-Command", &script]), Some(base64(text.as_bytes()) + "\n"))
            }
            // It takes its words as an argument alone, after the mark that ends its options. The voice is its server's: ended,
            // the program leaves it speaking, so it is told to stop too.
            Reader::SpeechDispatcher => {
                hush = Some(&["-S"][..]);
                let speed = whole((rate - 1.0) * 60.0).clamp(-100, 100);
                (own(&["--wait", "-r", &speed.to_string(), "--", text]), None)
            }
            Reader::EspeakNg | Reader::Espeak => {
                (own(&["-s", &whole(175.0 * rate).to_string(), "-b", "1", "--stdin"]), said())
            }
        };
        Start { program: self.program(), arguments, input, hush }
    }
}

/// Whether there is a program at `path`.
fn runs(path: &Path) -> bool {
    let Ok(file) = path.metadata() else { return false };
    #[cfg(unix)]
    let may = std::os::unix::fs::PermissionsExt::mode(&file.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let may = true;
    file.is_file() && may
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for some in bytes.chunks(3) {
        let bits = some.iter().fold(0_u32, |bits, b| bits << 8 | u32::from(*b)) << (8 * (3 - some.len()));
        for at in 0..4 {
            let letter = LETTERS[(bits >> (18 - 6 * at) & 63) as usize];
            out.push(if at <= some.len() { char::from(letter) } else { '=' });
        }
    }
    out
}

/// A program reading, and what is run once it was stopped.
struct Running {
    /// Which reading it is.
    number: u64,
    child: Child,
    hush: Option<(&'static str, Hush)>,
}

/// What is being read.
#[derive(Default)]
struct Reading {
    /// The program reading.
    running: Option<Running>,
    /// The number of the last reading asked for: one before it is not wanted.
    last: u64,
    /// The app is ending.
    closed: bool,
}

impl Reading {
    /// The program ended, if one runs, and waited for: a program killed is gone in a moment.
    fn end(&mut self) {
        let Some(Running { mut child, hush, .. }) = self.running.take() else { return };
        let _ = child.kill();
        let _ = child.wait();
        if let Some((program, arguments)) = hush
            && let Ok(mut hushing) = quiet(Command::new(program).args(arguments)).stdin(Stdio::null()).spawn()
        {
            // Its server may not answer: it is given a moment, not waited for.
            for _ in 0..HUSHES {
                if !matches!(hushing.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(LOOK_UP);
            }
            let _ = hushing.kill();
            let _ = hushing.wait();
        }
    }
}

/// A program that says nothing in our name and opens no window.
fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW
        std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    }
    command.stdout(Stdio::null()).stderr(Stdio::null())
}

/// How a voice is started to read some words at a pace.
type Starts = Box<dyn Fn(&str, f32) -> Start + Send + Sync>;

/// The desk's voice, one reading at a time.
pub struct Aloud {
    start: Option<Starts>,
    reading: Mutex<Reading>,
}

impl Aloud {
    /// This computer's own voice.
    pub fn here() -> Self {
        Aloud::by(Reader::here())
    }

    /// `reader`'s, or none.
    pub fn by(reader: Option<Reader>) -> Self {
        let start = reader.map(|reader| Box::new(move |text: &str, rate| reader.start(text, rate)) as Starts);
        Aloud { start, reading: Mutex::default() }
    }

    /// A voice that is started as `start` says: a made-up one.
    pub fn made_up(start: impl Fn(&str, f32) -> Start + Send + Sync + 'static) -> Self {
        Aloud { start: Some(Box::new(start)), reading: Mutex::default() }
    }

    fn reading(&self) -> std::sync::MutexGuard<'_, Reading> {
        self.reading.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `canSpeak`.
    pub fn can_speak(&self) -> bool {
        self.start.is_some()
    }

    /// `speak(text, rate)`: it returns once it is read, stopped or not `wanted`. What was being read stops first.
    pub fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool) {
        let Some(start) = &self.start else { return };
        let start = start(text, rate);
        let number = {
            let mut reading = self.reading();
            // Asked first: one that is late must not end the reading that took its place.
            if reading.closed || !wanted() {
                return;
            }
            reading.end();
            let input = if start.input.is_some() { Stdio::piped() } else { Stdio::null() };
            let Ok(mut child) = quiet(Command::new(start.program).args(&start.arguments)).stdin(input).spawn() else {
                return;
            };
            if let (Some(mut input), Some(words)) = (child.stdin.take(), start.input) {
                // On a thread of its own: a program that does not read must not hold the voice, and one that ends lets it go.
                let hand = std::thread::Builder::new().name("the words read aloud".to_string());
                let _ = hand.spawn(move || input.write_all(words.as_bytes()));
            }
            reading.last += 1;
            let number = reading.last;
            let hush = start.hush.map(|arguments| (start.program, arguments));
            reading.running = Some(Running { number, child, hush });
            number
        };
        loop {
            std::thread::sleep(LOOK_UP);
            let mut reading = self.reading();
            let Some(running) = reading.running.as_mut().filter(|running| running.number == number) else { return };
            match running.child.try_wait() {
                Ok(None) if wanted() => {}
                Ok(Some(_)) => {
                    reading.running = None;
                    return;
                }
                Ok(None) | Err(_) => return reading.end(),
            }
        }
    }

    /// `stopSpeaking()`.
    pub fn stop(&self) {
        self.reading().end();
    }

    /// It stops, and nothing is read from now on.
    pub fn close(&self) {
        let mut reading = self.reading();
        reading.closed = true;
        reading.end();
    }
}

impl Drop for Aloud {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_own_voice() {
        let none = |_: &str| false;
        assert_eq!(Reader::of("macos", &none), Some(Reader::Say));
        assert_eq!(Reader::of("windows", &none), Some(Reader::PowerShell));
        assert_eq!(Reader::of("linux", &none), None);
        assert_eq!(Reader::of("linux", &|_| true), Some(Reader::SpeechDispatcher));
        assert_eq!(Reader::of("linux", &|name| name.starts_with("espeak")), Some(Reader::EspeakNg));
        assert_eq!(Reader::of("linux", &|name| name == "espeak"), Some(Reader::Espeak));
        assert!(!Aloud::by(None).can_speak() && Aloud::by(Some(Reader::Say)).can_speak());
    }

    /// A folder by a voice's name, or a file nobody may run, is no voice.
    #[cfg(unix)]
    #[test]
    fn a_program_is_a_file_that_may_be_run() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().expect("a folder");
        let at = |name: &str| folder.path().join(name);
        std::fs::create_dir(at("espeak")).expect("made");
        for (name, mode) in [("read", 0o644), ("run", 0o755)] {
            std::fs::write(at(name), "x").expect("written");
            std::fs::set_permissions(at(name), std::fs::Permissions::from_mode(mode)).expect("allowed");
        }
        assert_eq!(["espeak", "read", "run", "none"].map(|name| runs(&at(name))), [false, false, true, false]);
    }

    #[test]
    fn the_words_are_never_an_option_nor_a_piece_of_a_script() {
        let words = "--version'); \"$(x)\" `y`\n\u{e9}\u{2026}";
        for reader in [Reader::Say, Reader::PowerShell, Reader::EspeakNg, Reader::Espeak] {
            let start = reader.start(words, 1.0);
            assert!(start.arguments.iter().all(|argument| !argument.contains("version")), "{start:?}");
            assert!(start.hush.is_none());
        }
        assert_eq!(Reader::Say.start(words, 1.0).input.as_deref(), Some(words));
        assert_eq!(Reader::EspeakNg.start(words, 1.0).input.as_deref(), Some(words));
        assert_eq!(Reader::PowerShell.start("d\u{e9}j\u{e0} vu", 1.0).input.as_deref(), Some("ZMOpasOgIHZ1\n"));
        let spoken = Reader::SpeechDispatcher.start(words, 1.0);
        assert_eq!(spoken.arguments, ["--wait", "-r", "0", "--", words]);
        assert_eq!((spoken.input, spoken.hush), (None, Some(&["-S"][..])));
    }

    #[test]
    fn a_pace_is_each_program_s_own_number() {
        let said = |reader: Reader, rate: f32| reader.start("x", rate).arguments;
        assert_eq!(said(Reader::Say, 1.0), ["-r", "185", "-f", "-"]);
        assert_eq!(said(Reader::Say, 1.25)[1], "231");
        assert_eq!(said(Reader::EspeakNg, 0.5), ["-s", "87", "-b", "1", "--stdin"]);
        assert_eq!(said(Reader::SpeechDispatcher, 0.5)[2], "-30");
        assert_eq!(said(Reader::SpeechDispatcher, 9.0)[2], "100");
        assert_eq!(said(Reader::SpeechDispatcher, -9.0)[2], "-100");
        let speed = |rate| said(Reader::PowerShell, rate)[3].split("Rate = ").nth(1).map(|s| s[..3].to_string());
        assert_eq!(speed(1.5).as_deref(), Some("5; "));
        assert_eq!(speed(9.0).as_deref(), Some("10;"));
        assert_eq!(speed(0.5).as_deref(), Some("-5;"));
        assert_eq!(speed(-9.0).as_deref(), Some("-10"));
    }

    #[test]
    fn base64_is_the_one_everybody_reads() {
        let all = ["", "f", "fo", "foo", "foob", "fooba", "foobar"].map(|s| base64(s.as_bytes()));
        assert_eq!(all, ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"]);
        assert_eq!(base64(&[255, 239, 190]), "/+++");
    }
}
