//! `DeskCertificate.kt`, `Pinning.kt` and `MailSeal.kt`: who a desk and its phone are to each other. Each has a P-256 key and
//! a certificate it signed itself; each knows the other by the SHA-256 of that certificate, and by nothing else.
//!
//! - **The certificate** is Kotlin's own fixed shape, written here byte for byte as it writes it, so what either app keeps
//!   the other reads. Nothing in it is believed: it carries a key.
//! - **A pin is the whole judgement** ([`Desks`], [`Phones`]): no authority, no chain, no dates and no host's name, as in
//!   Kotlin. The handshake's own signature is still checked, by the very key the certificate carries.
//! - **What the desk writes to sync is sealed** with the same key ([`seal`], [`open_seal`]).
//! - A key is never shown: not by `Debug`, and not by what goes wrong.

use std::sync::Arc;

use aws_lc_rs::digest;
use aws_lc_rs::encoding::{AsDer, PublicKeyX509Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_ASN1, ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair as _, UnparsedPublicKey,
};
use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use neue_core::ai::remote::remote_mail::{self, Sealed};
use neue_core::kotlin;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, aws_lc_rs as aws};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{NoServerSessionStorage, ResolvesServerCert};
use rustls::sign::{CertifiedKey, Signer, SigningKey};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, SignatureAlgorithm,
    SignatureScheme, version,
};

/// Java's `Base64`: written with its padding, and read with or without.
const JAVA: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// `Base64.getEncoder().encodeToString(bytes)`.
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    JAVA.encode(bytes)
}

/// `Base64.getDecoder().decode(text)`, none where it throws.
#[must_use]
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    JAVA.decode(text).ok()
}

/// The system's random numbers.
///
/// # Errors
///
/// It gave none, and nothing is made without them.
pub fn random(bytes: &mut [u8]) -> Result<(), String> {
    aws_lc_rs::rand::fill(bytes).map_err(|_| "the system gave no random numbers".to_string())
}

/// `Pinning.fingerprint(c)`: the SHA-256 of a certificate's bytes, in small hex: what a pin is, and what the code carries.
#[must_use]
pub fn fingerprint(certificate: &[u8]) -> String {
    let print = digest::digest(&digest::SHA256, certificate);
    print.as_ref().iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().concat()
}

/// `RemoteServer.ECDSA`: whether `signature` is `data`'s by the key whose public half is `public`, an X.509 key's own bytes.
/// Kotlin's reads a key of any curve, and every phone's is P-256: another is refused here.
#[must_use]
pub fn signed_by(public: &[u8], data: &[u8], signature: &[u8]) -> bool {
    // The raw form of a key, which is no X.509 one, is not taken for one.
    public.first() == Some(&SEQUENCE)
        && UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, public).verify(data, signature).is_ok()
}

/// Somebody with a certificate and its key, wherever the key is kept: here, or in Android's Keystore, which signs and never
/// gives it.
pub trait Signs: Send + Sync + std::fmt::Debug {
    /// Its certificate, whole.
    fn certificate(&self) -> &[u8];

    /// `SHA256withECDSA` over `data`.
    ///
    /// # Errors
    ///
    /// Why it was not signed, never with the key.
    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String>;
}

/// `DeskCertificate.Made`: a key and its certificate, kept here.
pub struct Identity {
    key: EcdsaKeyPair,
    certificate: Vec<u8>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Identity")
    }
}

impl Signs for Identity {
    fn certificate(&self) -> &[u8] {
        &self.certificate
    }

    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        let signed = self.key.sign(&SystemRandom::new(), data);
        signed.map(|s| s.as_ref().to_vec()).map_err(|_| "it could not be signed".to_string())
    }
}

/// `RemoteServer.KEY`: where the desk's key is kept, among the app's secrets.
pub const KEY: &str = "remote:desk-key";
/// `RemoteServer.CERT`: where its certificate is.
pub const CERT: &str = "remote:desk-cert";

impl Identity {
    /// `DeskCertificate.make(name)`: a new key and a certificate for it, good from a day before `now` to the end of 2049.
    ///
    /// # Errors
    ///
    /// The system would not make one.
    pub fn make(name: &str, now: i64) -> Result<Self, String> {
        let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_ASN1_SIGNING).map_err(|_| "no key could be made")?;
        let mut serial = [0; 16];
        random(&mut serial)?;
        Self::certified(key, name, now, serial)
    }

    /// `DeskCertificate.certify(keys, name, now)`, of a key as PKCS#8, with the certificate's number.
    ///
    /// # Errors
    ///
    /// The key does not read, or would not sign.
    pub fn certify(pkcs8: &[u8], name: &str, now: i64, serial: [u8; 16]) -> Result<Self, String> {
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8);
        Self::certified(key.map_err(|_| "the key does not read")?, name, now, serial)
    }

    fn certified(key: EcdsaKeyPair, name: &str, now: i64, mut serial: [u8; 16]) -> Result<Self, String> {
        serial[0] &= 0x7f;
        let public: PublicKeyX509Der<'_> = key.public_key().as_der().map_err(|_| "the key cannot be written")?;
        let tbs = tbs(name, now, serial, public.as_ref());
        drop(public);
        let mut made = Self { key, certificate: Vec::new() };
        let mut signature = vec![0];
        signature.extend(made.sign(&tbs)?);
        made.certificate = tlv(SEQUENCE, &[&tbs, &ecdsa_sha256(), &tlv(BIT_STRING, &[&signature])]);
        Ok(made)
    }

    /// A key, as PKCS#8, and its certificate, as they were kept: none when they do not read or are not each other's.
    #[must_use]
    pub fn read(pkcs8: &[u8], certificate: &[u8]) -> Option<Self> {
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8).ok()?;
        let public: PublicKeyX509Der<'_> = key.public_key().as_der().ok()?;
        let theirs = public_key(certificate) == Some(public.as_ref());
        drop(public);
        theirs.then(|| Self { key, certificate: certificate.to_vec() })
    }

    /// Its key, as PKCS#8 and as Java writes one, to be kept.
    ///
    /// # Errors
    ///
    /// It cannot be written.
    pub fn pkcs8(&self) -> Result<Vec<u8>, String> {
        self.key.to_pkcs8v1().map(|d| d.as_ref().to_vec()).map_err(|_| "the key cannot be written".to_string())
    }

    /// Its public half, an X.509 key's bytes.
    ///
    /// # Errors
    ///
    /// It cannot be written.
    pub fn public(&self) -> Result<Vec<u8>, String> {
        let public: PublicKeyX509Der<'_> =
            self.key.public_key().as_der().map_err(|_| "the key cannot be written".to_string())?;
        Ok(public.as_ref().to_vec())
    }

    /// `RemoteServer.identity(get, put, name)`: the desk's own, kept among the app's secrets: made once, never synced.
    ///
    /// # Errors
    ///
    /// None was kept and none could be made; or what is kept could not be read, which is not none: a new one would take the
    /// desk from every phone that knows it. One that could not be kept is none either.
    pub fn kept(
        get: impl Fn(&str) -> Result<Option<String>, String>,
        mut put: impl FnMut(&str, String) -> Result<(), String>,
        name: &str,
        now: i64,
    ) -> Result<Self, String> {
        let kept = |key| get(key).map(|value| value.as_deref().and_then(unbase64));
        if let (Some(key), Some(certificate)) = (kept(KEY)?, kept(CERT)?)
            && let Some(own) = Self::read(&key, &certificate)
        {
            return Ok(own);
        }
        let made = Self::make(name, now)?;
        put(KEY, base64(&made.pkcs8()?))?;
        put(CERT, base64(&made.certificate))?;
        Ok(made)
    }
}

// ---- The few shapes of a certificate ----

const INTEGER: u8 = 0x02;
const BIT_STRING: u8 = 0x03;
const OID: u8 = 0x06;
const UTF8: u8 = 0x0c;
const UTC_TIME: u8 = 0x17;
const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
/// `[0]`, which holds the version.
const VERSION: u8 = 0xa0;

/// `UNTIL`, 2049's last second.
const UNTIL: &[u8] = b"491231235959Z";
const DAY: i64 = 86_400;

fn tlv(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = vec![tag];
    // No field of this certificate's is longer than two bytes say: a name is cut to 64 letters.
    match body.len() {
        n @ 0..=0x7f => out.push(n as u8),
        n @ 0x80..=0xff => out.extend([0x81, n as u8]),
        n => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend(body);
    out
}

/// `ecdsa-with-SHA256`.
fn ecdsa_sha256() -> Vec<u8> {
    tlv(SEQUENCE, &[&tlv(OID, &[&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]])])
}

/// What is signed of a certificate.
fn tbs(name: &str, now: i64, serial: [u8; 16], public: &[u8]) -> Vec<u8> {
    // Half a letter at the cut is written as Java writes one.
    let name: String = char::decode_utf16(name.encode_utf16().take(64)).map(|c| c.unwrap_or('?')).collect();
    let name = if kotlin::is_blank(&name) { "Neue Master Tool".to_string() } else { name };
    // 2.5.4.3, the common name.
    let common = tlv(SEQUENCE, &[&tlv(OID, &[&[0x55, 0x04, 0x03]]), &tlv(UTF8, &[name.as_bytes()])]);
    let subject = tlv(SEQUENCE, &[&tlv(SET, &[&common])]);
    let from = utc_time(now.div_euclid(1000) - DAY);
    let validity = tlv(SEQUENCE, &[&tlv(UTC_TIME, &[from.as_bytes()]), &tlv(UTC_TIME, &[UNTIL])]);
    let version = tlv(VERSION, &[&tlv(INTEGER, &[&[2]])]);
    // A number is written without the noughts before it, but for one that keeps it from reading as less than nought.
    let zeros = serial.windows(2).take_while(|two| two[0] == 0 && two[1] < 0x80).count();
    let serial = tlv(INTEGER, &[&serial[zeros..]]);
    tlv(SEQUENCE, &[&version, &serial, &ecdsa_sha256(), &subject, &validity, &subject, public])
}

/// `yyMMddHHmmss'Z'` of a second since 1970.
fn utc_time(second: i64) -> String {
    let (days, rest) = (second.div_euclid(DAY), second.rem_euclid(DAY));
    // The days since 1 March of the year 0, by four hundred years at a time.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{:02}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z", year.rem_euclid(100))
}

/// The next of `from`: its tag, all of it, and what is in it. None when it does not read.
fn next<'a>(from: &mut &'a [u8]) -> Option<(u8, &'a [u8], &'a [u8])> {
    let (&tag, &first) = (from.first()?, from.get(1)?);
    let (at, long) = match first {
        0..=0x7f => (2, usize::from(first)),
        0x81 => (3, usize::from(*from.get(2)?)),
        0x82 => (4, usize::from(*from.get(2)?) << 8 | usize::from(*from.get(3)?)),
        _ => return None,
    };
    let whole = from.get(..at + long)?;
    *from = &from[at + long..];
    Some((tag, whole, &whole[at..]))
}

/// The key a certificate carries, an X.509 key's own bytes: none when it is no certificate, or something comes after it.
#[must_use]
pub fn public_key(certificate: &[u8]) -> Option<&[u8]> {
    let mut all = certificate;
    let (SEQUENCE, _, mut inside) = next(&mut all)? else { return None };
    let (SEQUENCE, _, mut tbs) = next(&mut inside)? else { return None };
    if !all.is_empty() {
        return None;
    }
    // The version, the serial number, the algorithm, who made it, its dates and whose it is; then the key.
    for tag in [VERSION, INTEGER, SEQUENCE, SEQUENCE, SEQUENCE, SEQUENCE] {
        if next(&mut tbs)?.0 != tag {
            return None;
        }
    }
    let (SEQUENCE, key, _) = next(&mut tbs)? else { return None };
    Some(key)
}

// ---- `MailSeal` ----

/// `MailSeal.seal(identity, path, payload)`: `payload` for `path`, sealed by the desk.
///
/// # Errors
///
/// It could not be signed.
pub fn seal(desk: &dyn Signs, path: &str, payload: &str) -> Result<String, String> {
    let sig = desk.sign(&remote_mail::sealed_bytes(path, payload))?;
    let sealed = Sealed { v: 1, payload: payload.to_string(), cert: base64(desk.certificate()), sig: base64(&sig) };
    remote_mail::write_sealed(&sealed).map_err(|why| format!("{why:?}"))
}

/// `MailSeal.open(text, path, pinned)`: what is in it, when the desk whose certificate is `pinned` sealed it for `path`: none
/// when it is unsealed, another's, another path's or changed since.
#[must_use]
pub fn open_seal(text: Option<&str>, path: &str, pinned: &str) -> Option<String> {
    let sealed = remote_mail::read_sealed(text)?;
    let certificate = unbase64(&sealed.cert)?;
    if !kotlin::equals_ignore_case(&fingerprint(&certificate), pinned) {
        return None;
    }
    let bytes = remote_mail::sealed_bytes(path, &sealed.payload);
    signed_by(public_key(&certificate)?, &bytes, &unbase64(&sealed.sig)?).then_some(sealed.payload)
}

// ---- `Pinning`, over rustls ----

/// Whose certificates are pinned now: asked at every handshake.
pub type Pins = Box<dyn Fn(&str) -> bool + Send + Sync>;

/// `Pinning.checkClientTrusted`: the desk's judgement of a phone.
struct Phones {
    pins: Pins,
    /// `admitUnpinned`: the pairing window's.
    admits: Box<dyn Fn() -> bool + Send + Sync>,
}

/// `Pinning.checkServerTrusted`: the phone's judgement of a desk.
struct Desks {
    pins: Pins,
}

impl std::fmt::Debug for Phones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Phones")
    }
}

impl std::fmt::Debug for Desks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Desks")
    }
}

const REFUSED: Error = Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure);
const SCHEME: SignatureScheme = SignatureScheme::ECDSA_NISTP256_SHA256;

/// A pinned certificate stands alone: one that comes with others is refused.
fn alone(certificate: &CertificateDer<'_>, others: &[CertificateDer<'_>]) -> Result<String, Error> {
    if others.is_empty() { Ok(fingerprint(certificate)) } else { Err(REFUSED) }
}

/// The handshake signed by the key of the certificate shown.
fn handshake(
    message: &[u8],
    certificate: &CertificateDer<'_>,
    dss: &DigitallySignedStruct,
) -> Result<HandshakeSignatureValid, Error> {
    let own = public_key(certificate).is_some_and(|key| signed_by(key, message, dss.signature()));
    if dss.scheme == SCHEME && own {
        Ok(HandshakeSignatureValid::assertion())
    } else {
        Err(Error::InvalidCertificate(CertificateError::BadSignature))
    }
}

impl ClientCertVerifier for Phones {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        certificate: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        let print = alone(certificate, others)?;
        if (self.pins)(&print) || (self.admits)() { Ok(ClientCertVerified::assertion()) } else { Err(REFUSED) }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        handshake(message, certificate, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        handshake(message, certificate, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SCHEME]
    }
}

impl ServerCertVerifier for Desks {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let print = alone(certificate, others)?;
        if (self.pins)(&print) { Ok(ServerCertVerified::assertion()) } else { Err(REFUSED) }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        handshake(message, certificate, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        handshake(message, certificate, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SCHEME]
    }
}

/// One's own certificate, shown to whoever asks.
#[derive(Debug)]
struct Own(Arc<CertifiedKey>);

#[derive(Debug, Clone)]
struct OwnKey(Arc<dyn Signs>);

impl Own {
    fn of(who: Arc<dyn Signs>) -> Arc<Self> {
        let certificate = CertificateDer::from(who.certificate().to_vec());
        Arc::new(Self(Arc::new(CertifiedKey::new(vec![certificate], Arc::new(OwnKey(who))))))
    }
}

impl ResolvesServerCert for Own {
    fn resolve(&self, _: rustls::server::ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }
}

impl rustls::client::ResolvesClientCert for Own {
    fn resolve(&self, _: &[&[u8]], _: &[SignatureScheme]) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }

    fn has_certs(&self) -> bool {
        true
    }
}

impl SigningKey for OwnKey {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        offered.contains(&SCHEME).then(|| Box::new(self.clone()) as Box<dyn Signer>)
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::ECDSA
    }
}

impl Signer for OwnKey {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.sign(message).map_err(Error::General)
    }

    fn scheme(&self) -> SignatureScheme {
        SCHEME
    }
}

/// `RemoteServer.SUITES`: TLS 1.3's own, and 1.2's ECDHE with ECDSA and AES-GCM, for phones before Android 10.
fn provider() -> Arc<CryptoProvider> {
    use aws::cipher_suite as suite;
    let cipher_suites = vec![
        suite::TLS13_AES_256_GCM_SHA384,
        suite::TLS13_AES_128_GCM_SHA256,
        suite::TLS13_CHACHA20_POLY1305_SHA256,
        suite::TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384,
        suite::TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256,
    ];
    Arc::new(CryptoProvider { cipher_suites, ..aws::default_provider() })
}

/// The desk's end: `who` it is, whose phones are pinned, and whether one that is not may come in to pair. A phone that shows
/// no certificate is refused. No session is ever carried on: a phone let go would come back in by one.
///
/// # Errors
///
/// The library would not take it.
pub fn desk_end(
    who: Arc<dyn Signs>,
    pins: Pins,
    admits: Box<dyn Fn() -> bool + Send + Sync>,
) -> Result<ServerConfig, Error> {
    let mut config = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&version::TLS13, &version::TLS12])?
        .with_client_cert_verifier(Arc::new(Phones { pins, admits }))
        .with_cert_resolver(Own::of(who));
    config.session_storage = Arc::new(NoServerSessionStorage {});
    config.send_tls13_tickets = 0;
    Ok(config)
}

/// The phone's end: `who` it is, and the one desk it knows.
///
/// # Errors
///
/// The library would not take it.
pub fn phone_end(who: Arc<dyn Signs>, desk: &str) -> Result<ClientConfig, Error> {
    let desk = desk.to_ascii_lowercase();
    let mut config = ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&version::TLS13, &version::TLS12])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Desks { pins: Box::new(move |print| print == desk) }))
        .with_client_cert_resolver(Own::of(who));
    config.resumption = rustls::client::Resumption::disabled();
    config.enable_sni = false;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every day a certificate's two-figure year can say, counted here one at a time.
    #[test]
    fn a_day_is_written_as_the_calendar_has_it() {
        let mut second = 1;
        for year in 1970..2050 {
            let leap = year % 4 == 0;
            for (month, days) in
                [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].iter().enumerate()
            {
                for day in 1..=*days {
                    assert_eq!(utc_time(second), format!("{:02}{:02}{day:02}000001Z", year % 100, month + 1));
                    second += DAY;
                }
            }
        }
        assert_eq!(utc_time(DAY - 1), "700101235959Z");
    }

    #[test]
    fn no_two_certificates_have_one_number_and_one_shown_with_others_is_refused() {
        let made = || Identity::make("made up", 0).expect("made");
        let number = |of: &Identity| {
            let (_, _, mut whole) = next(&mut of.certificate.as_slice()).expect("reads");
            let (_, _, mut inside) = next(&mut whole).expect("reads");
            let _version = next(&mut inside).expect("a version");
            next(&mut inside).expect("a number").2.to_vec()
        };
        let (one, other) = (made(), made());
        assert!(number(&one) != number(&other) && number(&one).len() > 8);
        let shown = |of: &Identity| CertificateDer::from(of.certificate.clone());
        assert_eq!(alone(&shown(&one), &[]).ok(), Some(fingerprint(&one.certificate)));
        assert!(alone(&shown(&one), &[shown(&other)]).is_err());
    }

    #[test]
    fn a_number_keeps_one_nought_where_it_would_read_as_less_than_nothing() {
        let first = |serial: [u8; 3]| {
            let mut whole = [1; 16];
            whole[..3].copy_from_slice(&serial);
            let tbs = tbs("made up", 0, whole, &[]);
            let (_, _, mut inside) = next(&mut tbs.as_slice()).expect("reads");
            let _version = next(&mut inside).expect("a version");
            next(&mut inside).expect("a number").2[..2].to_vec()
        };
        assert_eq!(first([0, 0x80, 2]), [0, 0x80]);
        assert_eq!(first([0, 0x7f, 2]), [0x7f, 2]);
        assert_eq!(first([0, 0, 0xff]), [0, 0xff]);
        assert_eq!(first([5, 0, 0]), [5, 0]);
    }

    #[test]
    fn a_seals_first_version_goes_unsaid() {
        let desk = Identity::make("made up", 0).expect("made");
        assert!(
            !seal(&desk, "a/b", "{}").expect("sealed").contains("\"v\""),
            "the first version goes unsaid, as Kotlin has it"
        );
    }
}
