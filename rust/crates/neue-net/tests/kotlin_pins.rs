//! The Kotlin lines the phone remote is ported from, held to the Kotlin source: they are `:neue`'s, which no lane can call.
//! When one of them changes, this fails, and the port, its tests and the pin change together.

use std::fs;
use std::path::PathBuf;

const REMOTE: &str = "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/remote";
const TESTS: &str = "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/remote";

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &str, &[&str])] = &[
    (
        REMOTE,
        "DeskCertificate.kt",
        &[
            "oid(CN), utf8(name.take(64).ifBlank { \"Neue Master Tool\" })",
            "it[0] = (it[0].toInt() and 0x7f).toByte()",
            "explicit(0, integer(BigInteger.valueOf(2))),",
            "seq(utcTime(now.minusSeconds(86_400)), utcTime(UNTIL)),",
            "Instant.parse(\"2049-12-31T23:59:59Z\")",
            "seq(oid(\"1.2.840.10045.4.3.2\"))",
        ],
    ),
    (
        REMOTE,
        "Pinning.kt",
        &[
            "if (fingerprint(c) in pins()) return",
            "if (admitUnpinned()) return",
            "if (fingerprint(c) !in pins()) throw CertificateException(\"not the desk this phone paired with\")",
            "if (chain == null || chain.size != 1) throw CertificateException(\"a pinned certificate stands alone\")",
        ],
    ),
    (
        REMOTE,
        "MailSeal.kt",
        &[
            "initSign(identity.keys.private); update(RemoteMail.sealedBytes(path, payload))",
            "if (!Pinning.fingerprint(cert).equals(pinned, ignoreCase = true)) return null",
        ],
    ),
    (
        REMOTE,
        "RemoteServer.kt",
        &[
            "require(lan(address)) { \"the remote listens on a private LAN address only, never ${address.hostAddress}\" }",
            "admitUnpinned = { pairing && synchronized(lock) { window?.open(now()) == true } },",
            "s.needClientAuth = true",
            "Slots<SSLSocket>(MOST_OPEN, perSource = UNPROVED_PER_ADDRESS)",
            "said(\"too many connections at once\")",
            "said(\"unfinished handshakes gave up their places\")",
            "\"an unpaired phone through the door: pairing is on the home network only\"",
            "\"only a pairing request may come from an unpaired phone\"",
            "\"${RemoteDevices.MOST} phones are paired: unpair one first\"",
            "log(\"Remote: a phone was unpaired; its connections were closed.\")",
            "const val MOST_OPEN = 5",
            "const val DOOR_MOST_OPEN = 4",
            "const val HANDSHAKE_MS = 10_000L",
            "const val UNPROVED_PER_ADDRESS = 2",
            "const val IDLE_MS = 30 * 60_000",
            "const val FEED_MS = 2_000L",
            "\"TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256\", \"TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384\",",
            "!a.isAnyLocalAddress && (a.isLoopbackAddress || a.isSiteLocalAddress) && a is Inet4Address",
            "if (b.length >= most) throw IOException(\"a line past $most characters\")",
            "const val KEY = \"remote:desk-key\"",
            "const val CERT = \"remote:desk-cert\"",
        ],
    ),
    (
        REMOTE,
        "PhoneLink.kt",
        &[
            "RemoteServer.lineOf(reader, RemoteFeed.BYTES_MOST + 1_024)",
            "RemoteMessages.ambiguity(m)?.let { return Reply(null, it) }",
            "sign(RemoteApproval.signed(kind, id, n, now))",
            "error(\"The desk closed the connection.\")",
            "error(\"The desk issued no nonce.\")",
            "?.takeIf { why -> why != RemotePairing.NO_WINDOW } ?: RemotePairing.NOT_TAKEN",
            "} catch (e: IOException) {",
            "unanswered = true",
            "const val TIMEOUT_MS = 10_000",
        ],
    ),
    (
        REMOTE,
        "DoorRelay.kt",
        &["if (!opened.await(PhoneLink.TIMEOUT_MS.toLong(), TimeUnit.MILLISECONDS)) {", "const val CHUNK = 16 * 1024"],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/lounge",
        "LoungeServer.kt",
        &["val socket = withContext(Dispatchers.IO) { Socket(InetAddress.getLoopbackAddress(), end) }"],
    ),
    (
        TESTS,
        "RemoteThroughDoorTest.kt",
        &[
            "fun aPairedPhoneTalksSignedThroughTheDoorWithoutThePasscode() {",
            "fun noPhonePairsThroughTheDoor() {",
            "fun anotherCertificateIsRefusedBothWaysThroughTheDoor() {",
            "fun aRevokedPhoneIsCutOffLiveThroughTheDoor() {",
        ],
    ),
    (
        TESTS,
        "RemoteServerTest.kt",
        &[
            "fun aPhonePairsOverItsOwnCertificateAndThenTalksSigned() {",
            "fun aSignatureOverANonceTheDeskNeverIssuedIsRefused() {",
            "fun anUnpairedPhoneInTheWindowMayOnlyPair() {",
            "fun aRevokedPhoneIsCutOffLive() {",
            "fun theDoorIsOnTheLanAlone() {",
            "fun theDesksIdentityIsMadeOnceAndKept() {",
            "fun aTls12PhoneIsHeardWithForwardSecrecyOnly() {",
            "fun thePhonesOwnLinkPairsAndTalks() {",
            "fun anotherSocketClosingLeavesTheLiveLinesYesGood() {",
            "fun aLineWithNoEndClosesTheConnection() {",
            "fun aFullListRefusesPairing() {",
            "fun theDoorServesAFewConnectionsAtOnce() {",
            "fun stalledHandshakesCannotShutOutAPinnedPhone() {",
            "fun oneAddressCannotFloodTheDoor() {",
            "fun aStrangerInThePairingWindowStaysUnproved() {",
        ],
    ),
    (
        TESTS,
        "RemoteTlsTest.kt",
        &["fun anotherCertificateOnEitherSideIsRefused() {", "fun theWindowAdmitsAnUnpinnedPhoneToPairOnly() {"],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/remote",
        "RemoteDevices.kt",
        &["\"A phone was paired just now: ${OneLine.quoted(shown(name))}. If it is not yours, unpair it.\""],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/remote",
        "RemotePairing.kt",
        &[
            "const val NO_WINDOW = \"no pairing window is open\"",
            "The desk did not take this code. Its time may be up, or another phone may have used it. On your computer, look at the ",
            "phones listed in Settings › Assistant › Runs & usage › Remote, unpair any that is not yours, then choose Pair a phone again.",
        ],
    ),
    (
        "app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/remote",
        "RemoteMessages.kt",
        &[
            "Not known: this was sent, and the desk did not say what came of it. Look at your desk before you send it again.",
        ],
    ),
    (TESTS, "MailSealTest.kt", &["fun aReplyFileSwappedInIsNotBelieved() {"]),
];

#[test]
fn the_kotlin_lines_the_remote_is_ported_from_are_still_there() {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for (folder, file, lines) in PINS {
        let source = fs::read_to_string(repository.join(folder).join(file)).unwrap_or_else(|why| {
            panic!("{file} cannot be read ({why}): find where what it says went, and pin it here")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange the port in rust/crates/neue-net to match the new Kotlin, then pin the new line here."
            );
        }
    }
}
