//! D-Bus, as this library uses it.

use std::pin::Pin;
use std::task::Poll;
use std::time::Duration;

use futures_core::Stream as _;
use zbus::message::Type;
use zbus::{Connection, MatchRule, Message, MessageStream, OwnedVariant, Result};

/// The portals.
pub(super) const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// Where they are.
pub(super) const DESKTOP: &str = "/org/freedesktop/portal/desktop";

/// The person's own bus. A desktop that does not answer in this time counts as
/// one that has nothing to say; D-Bus itself would wait for 25 seconds.
pub(super) async fn session() -> Result<Connection> {
    const PATIENCE: Duration = Duration::from_secs(5);
    zbus::connection::Builder::session()
        .method_timeout(PATIENCE)
        .build()
        .await
}

/// The signals of one interface at one path.
pub(super) async fn signals(
    bus: &Connection,
    path: &str,
    interface: &str,
    member: &str,
) -> Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .path(path)
        .interface(interface)
        .member(member)
        .build()?;
    MessageStream::for_match_rule(rule.into_owned(), bus, None).await
}

/// The next message of any of `streams`. Nothing once all have ended.
pub(super) async fn next(streams: &mut [MessageStream]) -> Option<Message> {
    std::future::poll_fn(|context| {
        let mut open = false;
        for stream in &mut *streams {
            match Pin::new(stream).poll_next(context) {
                Poll::Ready(Some(Ok(message))) => return Poll::Ready(Some(message)),
                // One that could not be read is no reason to stop.
                Poll::Ready(Some(Err(_))) => {
                    context.waker().wake_by_ref();
                    open = true;
                }
                Poll::Ready(None) => {}
                Poll::Pending => open = true,
            }
        }
        if open {
            Poll::Pending
        } else {
            Poll::Ready(None)
        }
    })
    .await
}

/// A property of an object.
pub(super) async fn property(
    bus: &Connection,
    name: &str,
    path: &str,
    interface: &str,
    property: &str,
) -> Option<OwnedVariant> {
    let reply = bus
        .call_method(
            Some(name),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, property),
        )
        .await
        .ok()?;
    reply.body().deserialize().ok()
}
