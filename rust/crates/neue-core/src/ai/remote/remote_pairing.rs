//! `core/ai/remote/RemotePairing.kt`: pairing a phone with the desk: a window the person opens for ten minutes, one phone a
//! window. The phone proves it read the code by an HMAC of its own certificate's fingerprint under the one-time secret, and
//! only then is it pinned; five failures close the window. The TLS is the platform's.
//!
//! Parity lane: `remote-door`.

use crate::duel::lounge::lounge_auth::{hex, hmac_sha256, same};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `RemotePairing.WINDOW_MS`.
pub const WINDOW_MS: i64 = 10 * 60_000;
/// `RemotePairing.SECRET_BYTES`.
pub const SECRET_BYTES: usize = 16;
/// `RemotePairing.MOST_FAILURES`.
pub const MOST_FAILURES: i32 = 5;
/// `RemotePairing.MOST`: the longest request read, in characters.
pub const MOST: usize = 2_000;
const MARK: &str = "NMTR1:";

/// `PairingWindow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingWindow {
    /// The one-time secret.
    pub secret: Vec<u8>,
    /// When it was opened.
    pub opened_at: i64,
    /// When it ends.
    pub until: i64,
    /// Failures so far.
    pub failures: i32,
    /// A phone was paired.
    pub used: bool,
    /// Failures closed it.
    pub closed: bool,
}

impl PairingWindow {
    /// `open(now)`.
    #[must_use]
    pub fn open(&self, now: i64) -> bool {
        !self.used && !self.closed && now < self.until
    }

    /// `secondsLeft(now)`.
    #[must_use]
    pub fn seconds_left(&self, now: i64) -> i64 {
        if self.open(now) { self.until.wrapping_sub(now).wrapping_add(999) / 1000 } else { 0 }
    }

    /// `RemotePairing.fail(window)`: a failure that is no attempt at all; the fifth closes it.
    pub fn fail(&mut self) {
        self.failures = self.failures.wrapping_add(1);
        if self.failures >= MOST_FAILURES {
            self.closed = true;
        }
    }
}

/// `RemotePairing.open(now, random)`: a window, its secret from the platform's secure random.
///
/// # Errors
///
/// The secret is not [`SECRET_BYTES`] long.
pub fn open(now: i64, random: impl FnOnce(usize) -> Vec<u8>) -> Result<PairingWindow, &'static str> {
    let secret = random(SECRET_BYTES);
    if secret.len() != SECRET_BYTES {
        return Err("the pairing secret is 16 bytes");
    }
    let until = now.wrapping_add(WINDOW_MS);
    Ok(PairingWindow { secret, opened_at: now, until, failures: 0, used: false, closed: false })
}

/// `RemotePairing.proof(secret, certFingerprint)`: what the phone sends to prove it read the code.
#[must_use]
pub fn proof(secret: &[u8], cert_fingerprint: &str) -> Vec<u8> {
    hmac_sha256(secret, kotlin::lowercase(cert_fingerprint).as_bytes())
}

/// `RemotePairing.Outcome`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// `Paired`: this certificate is to be pinned; the window is spent.
    Paired(String),
    /// `Refused`.
    Refused {
        /// Why, for the log.
        why: &'static str,
        /// Whether this failure closed the window.
        closed: bool,
    },
}

fn is_fingerprint(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `RemotePairing.attempt(window, now, certFingerprint, proof, known)`: a phone's attempt. A certificate the desk already
/// pins never pairs again.
pub fn attempt(
    window: Option<&mut PairingWindow>,
    now: i64,
    cert_fingerprint: &str,
    shown: &[u8],
    known: &[String],
) -> Outcome {
    let Some(window) = window.filter(|w| w.open(now)) else {
        return Outcome::Refused { why: NO_WINDOW, closed: false };
    };
    let print = kotlin::lowercase(cert_fingerprint);
    let why = if !is_fingerprint(&print) {
        "the certificate's fingerprint is not a SHA-256"
    } else if known.contains(&print) {
        "that certificate is already paired"
    } else if !same(shown, &proof(&window.secret, &print)) {
        "the proof does not match the code shown on the desk"
    } else {
        window.used = true;
        return Outcome::Paired(print);
    };
    window.fail();
    Outcome::Refused { why, closed: window.closed }
}

/// `RemotePairing.qr(address, port, secret, deskFingerprint)`.
#[must_use]
pub fn qr(address: &str, port: i32, secret: &[u8], desk_fingerprint: &str) -> String {
    format!("{MARK}{address}:{port}:{}:{}", hex(secret), kotlin::lowercase(desk_fingerprint))
}

/// `RemotePairing.Code`: what the phone read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    /// The desk's address on the home network.
    pub address: String,
    /// Its port.
    pub port: i32,
    /// The one-time secret.
    pub secret: Vec<u8>,
    /// The desk's certificate's fingerprint.
    pub desk_fingerprint: String,
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok());
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else { return None };
    pairs.iter().map(|[a, b]| Some(digit(*a)? * 16 + digit(*b)?)).collect()
}

/// `RemotePairing.read(text)`: none when it is no pairing code.
#[must_use]
pub fn read(text: &str) -> Option<Code> {
    let parts: Vec<&str> = kotlin::trim(text).strip_prefix(MARK)?.split(':').collect();
    let [address, port, secret, print] = parts[..] else { return None };
    let print = kotlin::lowercase(print);
    Some(Code {
        address: address.to_string(),
        port: kotlin::to_int_or_null(port).filter(|p| (1..=65535).contains(p))?,
        secret: unhex(secret).filter(|s| s.len() == SECRET_BYTES)?,
        desk_fingerprint: Some(print).filter(|p| is_fingerprint(p))?,
    })
}

kotlinx_class! {
    /// `RemotePairing.Request`: what an unpinned phone sends, and nothing else. The certificate it is about is never in it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Request {
        /// Its name.
        "name" => pub name: String,
        /// Its proof, base64.
        "proof" => pub proof: String,
        /// Its approval key's public half, base64.
        "approvalKey" => pub approval_key: String,
    }
}

/// `RemotePairing.NO_WINDOW`.
pub const NO_WINDOW: &str = "no pairing window is open";
/// `RemotePairing.NOT_TAKEN`: said on the phone the desk did not pair, though it was reached: whoever saw the code may have been
/// first with it.
pub const NOT_TAKEN: &str = "The desk did not take this code. Its time may be up, or another phone may have used it. On your \
     computer, look at the phones listed in Settings › Assistant › Runs & usage › Remote, unpair any that is not yours, then \
     choose Pair a phone again.";

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `RemotePairing.encode(r)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn encode(r: &Request) -> Result<String, Failure> {
    kotlinx::encode(r, &JSON)
}

/// `RemotePairing.request(text)`: none for anything else an unpinned connection sends.
#[must_use]
pub fn request(text: &str) -> Option<Request> {
    if kotlin::length(text) > MOST {
        return None;
    }
    let r: Request = kotlinx::decode(text, &JSON).ok()?;
    (!kotlin::is_blank(&r.proof) && !kotlin::is_blank(&r.approval_key)).then_some(r)
}
