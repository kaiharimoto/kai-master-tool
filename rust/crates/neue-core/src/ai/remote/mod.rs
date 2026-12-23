//! `core/ai/remote`: the phone remote (R6.5b): what a paired phone may send the desk ([`remote_messages`]) and what the desk
//! checks before it does it. A grant is signed by the phone's approval key over what the phone showed ([`remote_approval`]),
//! with a nonce the desk issued; the desk works out what it showed again. A phone is pinned at pairing ([`remote_pairing`],
//! [`remote_devices`]); its connections are held to places ([`slots`], [`door_throttle`]); with no line it writes letters
//! into sync ([`remote_mail`]). What it is shown is the feed ([`remote_feed`], [`remote_notices`]).
//!
//! The signature, the certificates and TLS are the running half's (R6.7): here are the bytes to sign, and every check but
//! that one.

pub mod approval_key_plan;
pub mod door_throttle;
pub mod remote_approval;
pub mod remote_devices;
pub mod remote_feed;
pub mod remote_mail;
pub mod remote_messages;
pub mod remote_notices;
pub mod remote_pairing;
pub mod slots;
