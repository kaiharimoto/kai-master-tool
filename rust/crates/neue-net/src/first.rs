//! Which of a name's addresses is gone to (B1594). A network may announce IPv6 and carry none of it: an address there is never answered
//! and never refused. The library under us gives such a one two thirds of the time there is before it tries the next, so every new
//! connection waited twenty seconds.
//!
//! Here each address is tried for a quarter of a second, in the order the system gives them, and the first that answers is taken. Where none does,
//! those that said nothing are tried again for four times as long, and so on until the time there is has run out: a server that is far
//! away is reached too, some seconds late at the worst. One that said no is not asked again. Nothing is left trying behind it.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ureq::unversioned::transport::{
    ConnectProxyConnector, ConnectionDetails, Connector, NextTimeout, RustlsConnector, TcpConnector, Transport, time,
};

/// How long an address is waited for before the next is tried, the first time.
pub(crate) const SOON: Duration = Duration::from_millis(250);

/// How much longer each time after.
const LONGER: u32 = 4;

/// What an error says of the address it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Of {
    /// Nobody answered in the time there was: it may be asked again.
    Late,
    /// It said no.
    No,
    /// Nothing: it is not the address's, and no other one is asked. A Stop is such.
    Neither,
}

/// The first of `all` that `one` reaches, given an address and how long it may take. `of` says what an error says of its address.
///
/// # Errors
///
/// None was reached before `until`: what was said last, and nothing where none was tried.
pub(crate) fn first<T, E>(
    mut all: Vec<SocketAddr>,
    until: Instant,
    one: &mut dyn FnMut(SocketAddr, Duration) -> Result<T, E>,
    of: &dyn Fn(&E) -> Of,
) -> Result<T, Option<E>> {
    let (mut wait, mut last) = (SOON, None);
    while !all.is_empty() {
        for at in all.clone() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(last);
            }
            // The only one there is has all the time there is.
            match one(at, if all.len() == 1 { left } else { wait.min(left) }) {
                Ok(there) => return Ok(there),
                Err(why) => {
                    match of(&why) {
                        Of::Late => {}
                        Of::No => all.retain(|other| *other != at),
                        Of::Neither => return Err(Some(why)),
                    }
                    last = Some(why);
                }
            }
        }
        wait *= LONGER;
    }
    Err(last)
}

/// How every agent here connects: as the library's own does, but for the order above.
pub(crate) fn connector() -> impl Connector {
    ().chain(ConnectProxyConnector::default()).chain(Soon::default()).chain(RustlsConnector::default())
}

/// The library's own way to one address, asked for each in turn.
#[derive(Debug, Default)]
struct Soon(TcpConnector);

impl<In: Transport> Connector<In> for Soon {
    type Out = <TcpConnector as Connector<In>>::Out;

    fn connect(&self, details: &ConnectionDetails<'_>, chained: Option<In>) -> Result<Option<Self::Out>, ureq::Error> {
        // A proxy's, which is there already.
        if chained.is_some() {
            return self.0.connect(details, chained);
        }
        let most = (*details.timeout.after).min(Duration::from_hours(1));
        let mut one = |at, wait: Duration| {
            let mut addrs = details.addrs.clone();
            addrs.truncate(0);
            addrs.push(at);
            let timeout = NextTimeout { after: time::Duration::Exact(wait), ..details.timeout };
            let one = ConnectionDetails {
                uri: details.uri,
                addrs,
                config: details.config,
                request_level: details.request_level,
                resolver: details.resolver,
                now: (details.current_time)(),
                timeout,
                current_time: details.current_time.clone(),
                run_connector: details.run_connector.clone(),
                register_shutdown: details.register_shutdown.clone(),
            };
            Connector::<In>::connect(&self.0, &one, None)
        };
        let of = |why: &ureq::Error| match why {
            ureq::Error::Timeout(_) => Of::Late,
            // The agent was shut down meanwhile, by a Stop: the library says so of a connection it has made and lets go of.
            ureq::Error::Io(why) if why.kind() == std::io::ErrorKind::NotConnected => Of::Neither,
            ureq::Error::Io(_) => Of::No,
            _ => Of::Neither,
        };
        first(details.addrs.iter().copied().collect(), Instant::now() + most, &mut one, &of)
            .map_err(|why| why.unwrap_or(ureq::Error::Timeout(details.timeout.reason)))
    }
}

#[cfg(test)]
#[path = "first_tests.rs"]
mod tests;
