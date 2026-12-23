//! `core/ai/remote/RemoteApproval.kt`: a yes from the phone, signed by its approval key over exactly what the yes is for, a
//! nonce the desk issued and the time. The signature's own check is the platform's ([`SignatureCheck`]).
//!
//! Parity lane: `remote-messages`.

use std::collections::HashMap;

use crate::kotlinx_class;
use crate::ydk::deck_exports::{base64, unbase64};

kotlinx_class! {
    /// `Approval`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Approval {
        /// The desk's nonce.
        "nonce" => pub nonce: String,
        /// When it was signed.
        "time" => pub time: i64,
        /// The signature, base64.
        "signature" => pub signature: String,
    }
}

/// `SignatureCheck`: ECDSA P-256 with SHA-256, given the pinned public key, what was signed and the signature. The running
/// half hands it in.
pub type SignatureCheck<'a> = &'a dyn Fn(&[u8], &[u8], &[u8]) -> bool;

/// `Nonces.TTL_MS`.
pub const TTL_MS: i64 = 5 * 60_000;
/// `Nonces.MOST`: the most alive on one connection.
pub const MOST: usize = 8;

/// `Nonces`: those the desk issued to each connection: used once, expiring, gone with it.
#[derive(Debug, Clone)]
pub struct Nonces {
    ttl_ms: i64,
    issued: HashMap<String, Vec<(String, i64)>>,
}

impl Default for Nonces {
    fn default() -> Self {
        Self::new(TTL_MS)
    }
}

impl Nonces {
    /// `Nonces(ttlMs)`.
    #[must_use]
    pub fn new(ttl_ms: i64) -> Self {
        Self { ttl_ms, issued: HashMap::new() }
    }

    /// `issue(device, now, random)`: a fresh nonce of sixteen bytes from the platform's secure random; the oldest goes past
    /// [`MOST`].
    pub fn issue(&mut self, device: &str, now: i64, random: impl FnOnce(usize) -> Vec<u8>) -> String {
        let nonce = base64(&random(16)).trim_end_matches('=').replace('+', "-").replace('/', "_");
        let until = now.wrapping_add(self.ttl_ms);
        let mine = self.issued.entry(device.to_string()).or_default();
        mine.retain(|(_, until)| *until > now);
        while mine.len() >= MOST {
            mine.remove(0);
        }
        match mine.iter_mut().find(|(n, _)| *n == nonce) {
            Some((_, was)) => *was = until,
            None => mine.push((nonce.clone(), until)),
        }
        nonce
    }

    /// `consume(device, nonce, now)`: whether it was issued to it, is alive and was never used; used up either way.
    pub fn consume(&mut self, device: &str, nonce: &str, now: i64) -> bool {
        let Some(mine) = self.issued.get_mut(device) else { return false };
        let Some(at) = mine.iter().position(|(n, _)| n == nonce) else { return false };
        let (_, until) = mine.remove(at);
        mine.retain(|(_, until)| *until > now);
        now < until
    }

    /// `drop(device)`: its connection ended.
    pub fn forget(&mut self, device: &str) {
        self.issued.remove(device);
    }

    /// `dropAll(phone)`: on every one of a phone's connections: it was revoked.
    pub fn forget_phone(&mut self, phone: &str) {
        let its = |key: &str| key.strip_prefix(phone).is_some_and(|rest| rest.is_empty() || rest.starts_with('#'));
        self.issued.retain(|key, _| !its(key));
    }
}

/// `Nonces.connection(phone, n)`: the key a connection's nonces are kept under.
#[must_use]
pub fn connection(phone: &str, n: i64) -> String {
    format!("{phone}#{n}")
}

/// `RemoteApproval.SKEW_MS`: how far the phone's clock may be from the desk's.
pub const SKEW_MS: i64 = 2 * 60_000;
const BREAK: &str = "a signed field holds a line break";

/// `RemoteApproval.plain(field)`: no line break, so what is signed can be read one way.
#[must_use]
pub fn plain(field: &str) -> bool {
    !field.contains(['\n', '\r'])
}

/// `RemoteApproval.signed(kind, id, nonce, time)`: the bytes the approval key signs, one field a line.
///
/// # Errors
///
/// A field that holds a line break.
pub fn signed(kind: &str, id: &str, nonce: &str, time: i64) -> Result<Vec<u8>, &'static str> {
    if [kind, id, nonce].into_iter().all(plain) {
        Ok(format!("NMTR1-approve\n{kind}\n{id}\n{nonce}\n{time}").into_bytes())
    } else {
        Err(BREAK)
    }
}

/// What an approval is checked against: the connection it came on and the phone's key.
pub struct Asked<'a> {
    /// The connection, whose nonces it spends.
    pub device: &'a str,
    /// The phone's approval key.
    pub public_key: &'a [u8],
    /// When.
    pub now: i64,
    /// The signature's own check.
    pub check: SignatureCheck<'a>,
}

/// `RemoteApproval.refusal(a, kind, id, …)`: why it approves nothing; its nonce is used up by the asking.
#[must_use]
pub fn refusal(
    a: Option<&Approval>,
    kind: &str,
    id: &str,
    nonces: &mut Nonces,
    asked: &Asked<'_>,
) -> Option<&'static str> {
    let Some(a) = a else { return Some("a yes from the phone needs its owner's unlock: none was signed") };
    let Ok(bytes) = signed(kind, id, &a.nonce, a.time) else { return Some(BREAK) };
    if asked.now.wrapping_sub(a.time).wrapping_abs() > SKEW_MS {
        return Some("its time is more than two minutes from the desk's");
    }
    if !nonces.consume(asked.device, &a.nonce, asked.now) {
        return Some("its nonce was not issued for this, has been used, or has expired");
    }
    let Some(signature) = unbase64(&a.signature) else { return Some("its signature cannot be read") };
    (!(asked.check)(asked.public_key, &bytes, &signature))
        .then_some("its signature is not this phone's approval of this")
}
