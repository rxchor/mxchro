use std::{env, time::Duration};
use zbus::{
    blocking::{Proxy, connection::Builder},
    proxy::CacheProperties,
    zvariant::OwnedObjectPath,
};

const SERVICE: &str = "org.freedesktop.login1";

pub(super) struct Session {
    proxy: Proxy<'static>,
    seat: String,
}

impl Session {
    pub(super) fn connect() -> zbus::Result<Self> {
        let connection = Builder::system()?
            .method_timeout(Duration::from_secs(1))
            .build()?;
        let manager = Proxy::new(
            &connection,
            SERVICE,
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )?;
        let path: OwnedObjectPath = match env::var("XDG_SESSION_ID") {
            Ok(id) if !id.is_empty() => manager.call("GetSession", &(id,))?,
            _ => manager.call("GetSessionByPID", &(std::process::id(),))?,
        };
        let proxy: Proxy<'static> = zbus::blocking::proxy::Builder::new(&connection)
            .destination(SERVICE)?
            .path(path)?
            .interface("org.freedesktop.login1.Session")?
            .cache_properties(CacheProperties::No)
            .build()?;
        let (seat, _): (String, OwnedObjectPath) = proxy.get_property("Seat")?;
        let (user, _): (u32, OwnedObjectPath) = proxy.get_property("User")?;
        let remote: bool = proxy.get_property("Remote")?;
        // The uinput devices use the default udev seat, not an arbitrary seat.
        // SAFETY: geteuid has no arguments or memory preconditions.
        if seat != "seat0" || remote || user != unsafe { libc::geteuid() } {
            return Err(zbus::Error::Failure(
                "Mxchro needs a local desktop session on seat0 for this user".into(),
            ));
        }
        Ok(Self { proxy, seat })
    }

    pub(super) fn active_seat(&self) -> zbus::Result<Option<&str>> {
        let active: bool = self.proxy.get_property("Active")?;
        let locked: bool = self.proxy.get_property("LockedHint")?;
        Ok((active && !locked).then_some(self.seat.as_str()))
    }
}
