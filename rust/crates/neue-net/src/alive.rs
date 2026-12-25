//! A connection whose other end went without a goodbye (a lid shut, a network gone): the system asks after it by itself, in
//! packets any computer answers without its app knowing, so an older app answers too. Nothing of ours is sent.

use std::time::Duration;

use socket2::{SockRef, TcpKeepalive};

/// How long nothing is heard before the system asks whether the other end is there.
pub const IDLE: Duration = Duration::from_secs(10);
/// How long each question waits for its answer.
pub const EVERY: Duration = Duration::from_secs(5);
/// How many questions go unanswered before the connection is ended.
pub const ASKS: u32 = 3;

/// `socket` asked after while it is quiet, and ended when nobody answers. A system that will not have it is left as it was:
/// the connection works all the same.
pub(crate) fn asked_after<'s, S>(socket: &'s S)
where
    SockRef<'s>: From<&'s S>,
{
    let socket = SockRef::from(socket);
    let asks = TcpKeepalive::new().with_time(IDLE).with_interval(EVERY).with_retries(ASKS);
    let _ = socket.set_tcp_keepalive(&asks);
    // The system asks nothing while words of ours wait for an answer: it sends them again instead, for a quarter of an hour on
    // Linux. Windows gives up on them within half a minute by itself; macOS has no such setting here, and takes minutes.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let _ = socket.set_tcp_user_timeout(Some(IDLE + EVERY * ASKS));
}
