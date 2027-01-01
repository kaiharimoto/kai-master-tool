//! `core/ai/remote/RemoteDevices.kt`: the phones paired with this desk, public halves only, in `ai/remote/devices.json`: this
//! desk's alone, a bare array for good.
//!
//! Parity lane: `remote-messages`.

use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `RemoteDevice`: a paired phone.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RemoteDevice {
        /// Its name.
        "name" => pub name: String,
        /// Its certificate's SHA-256, the only one the desk takes from it.
        "fingerprint" => pub fingerprint: String,
        /// Its approval key's public half, base64.
        "approvalKey" => pub approval_key: String,
        /// When it was paired.
        "pairedAt" => pub paired_at: i64,
        /// When it was last seen.
        "lastSeen" => pub last_seen: i64 = 0,
    }
}

/// `RemoteDevices.PATH`.
pub const PATH: &str = "remote/devices.json";
/// `RemoteDevices.MOST`.
pub const MOST: usize = 10;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `RemoteDevices.read(text)`: unreadable is none.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<RemoteDevice> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `RemoteDevices.write(list)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(list: &[RemoteDevice]) -> Result<String, Failure> {
    kotlinx::encode(&list.to_vec(), &JSON)
}

/// `RemoteDevices.pin(list, d)`: the list with it, in the place of one of its certificate; none past [`MOST`].
#[must_use]
pub fn pin(list: &[RemoteDevice], d: &RemoteDevice) -> Option<Vec<RemoteDevice>> {
    let mut out: Vec<RemoteDevice> = list.iter().filter(|x| x.fingerprint != d.fingerprint).cloned().collect();
    if out.len() >= MOST {
        return None;
    }
    let name = take(kotlin::trim(&d.name), 40);
    let name = if kotlin::is_blank(&name) { "A phone".to_string() } else { name };
    out.push(RemoteDevice { name, ..d.clone() });
    Some(out)
}

/// `RemoteDevices.revoke(list, fingerprint)`.
#[must_use]
pub fn revoke(list: &[RemoteDevice], fingerprint: &str) -> Vec<RemoteDevice> {
    let gone = kotlin::lowercase(fingerprint);
    list.iter().filter(|d| d.fingerprint != gone).cloned().collect()
}

/// `RemoteDevices.of(list, fingerprint)`: the pinned phone a peer's certificate is.
#[must_use]
pub fn of<'a>(list: &'a [RemoteDevice], fingerprint: &str) -> Option<&'a RemoteDevice> {
    let shown = kotlin::lowercase(fingerprint);
    list.iter().find(|d| d.fingerprint == shown)
}

/// `RemoteDevices.shown(name)`: the name a phone gave itself as it is shown: one plain line, so that it can never pose as a row of
/// its own.
#[must_use]
pub fn shown(name: &str) -> String {
    let name = one_line::flat(name, 40);
    if kotlin::is_blank(&name) { "A phone".to_string() } else { name }
}

/// `RemoteDevices.paired(name)`: said at the desk as a phone is paired: whoever saw the code may have been first with it, and
/// gives its own name.
#[must_use]
pub fn paired(name: &str) -> String {
    let name = one_line::quoted(&shown(name), one_line::MAX);
    format!("A phone was paired just now: {name}. If it is not yours, unpair it.")
}

/// The most of a reason that is written down: a phone's own words may stand in it.
const WHY: usize = 300;

/// `RemoteDevices.logLine(device, accepted, why)`: never a key, nor the name its owner gave the phone. One line, whatever a phone's message had
/// in it, where Kotlin writes the reason as it is.
#[must_use]
pub fn log_line(device: Option<&RemoteDevice>, accepted: bool, why: &str) -> String {
    let name = if device.is_some() { "a paired phone" } else { "an unknown phone" };
    let came = if accepted { "accepted" } else { "refused" };
    let why: String = one_line::joined(why).chars().take(WHY).collect();
    let why = if kotlin::is_blank(&why) { String::new() } else { format!(" ({why})") };
    format!("Remote: {name}: {came}{why}")
}
