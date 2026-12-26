//! Starts the application behind a notification whose sender is gone.
//!
//! An application hears about a tap on its notification only while it runs. For one that was
//! closed since, the tap would do nothing, so its desktop entry is started instead, if the
//! notification names one in the `desktop-entry` hint. The application finds the id of the
//! notification in `COSMIC_NOTIFICATION_ID` and can open what it was about.

use cosmic_launch::{EntryLauncher, Executable, Launcher};
use freedesktop_desktop_entry as fde;
use std::collections::BTreeMap;
use std::sync::Arc;
use zbus::Connection;

/// More than the application and the applets keep.
const KEEP: usize = 400;

/// Who sent a notification.
#[derive(Debug, Clone)]
pub struct Origin {
    /// The unique name of the sender on the bus. The bus never gives it to anybody else.
    pub sender: String,
    pub desktop_entry: String,
}

/// The senders of the notifications that name a desktop entry.
#[derive(Debug, Default)]
pub struct Origins(BTreeMap<u32, Origin>);

impl Origins {
    pub fn insert(&mut self, id: u32, origin: Option<Origin>) {
        // An update without the hint must not leave the old one.
        self.0.remove(&id);
        if let Some(origin) = origin {
            self.0.insert(id, origin);
        }
        while self.0.len() > KEEP {
            self.0.pop_first();
        }
    }

    pub fn remove(&mut self, id: u32) -> Option<Origin> {
        self.0.remove(&id)
    }
}

/// Starts the application if its notification `id` was tapped after it had left the bus.
pub async fn if_closed(session: &Connection, origin: Origin, id: u32, token: String) {
    let alive = async {
        let name = zbus::names::BusName::try_from(origin.sender.as_str())?;
        let bus = zbus::fdo::DBusProxy::new(session).await?;
        Ok::<_, zbus::Error>(bus.name_has_owner(name).await?)
    };
    match alive.await {
        Ok(false) => {}
        Ok(true) => return,
        Err(err) => {
            tracing::error!("cannot tell whether the sender of {id} still runs: {err}");
            return;
        }
    }
    let Some(entry) = find(&origin.desktop_entry) else {
        tracing::warn!("no desktop entry for the closed sender of {id}");
        return;
    };
    let locales: Arc<[String]> = fde::get_languages_from_env().into();
    let launcher = EntryLauncher::new(Arc::new(entry), locales);
    let environment = [
        ("XDG_ACTIVATION_TOKEN", token.clone()),
        ("DESKTOP_STARTUP_ID", token),
        ("COSMIC_NOTIFICATION_ID", id.to_string()),
    ]
    .map(|(name, value)| (name.to_owned(), value));
    let no_files: &[&str] = &[];
    let result = Launcher::new(&launcher)
        .env_vars(environment)
        .working_directory(launcher.working_directory())
        .spawn(session, no_files)
        .await;
    match result {
        Ok(()) => tracing::info!("started the closed sender of {id}"),
        Err(err) => tracing::error!("cannot start the closed sender of {id}: {err}"),
    }
}

/// The installed application with this id. The first directory wins, also when it hides it.
fn find(id: &str) -> Option<fde::DesktopEntry> {
    let id = id.strip_suffix(".desktop").unwrap_or(id);
    fde::Iter::new(fde::default_paths())
        .filter_map(|path| fde::DesktopEntry::from_path(path, None::<&[&str]>).ok())
        .find(|entry| entry.appid == id)
        .filter(|entry| {
            !entry.hidden()
                && entry.exec().is_some()
                && entry.type_().is_none_or(|kind| kind == "Application")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_follow_updates_and_stay_few() {
        let origin = || Origin {
            sender: ":1.1".into(),
            desktop_entry: "app".into(),
        };
        let mut origins = Origins::default();
        origins.insert(1, Some(origin()));
        origins.insert(1, None);
        assert!(origins.remove(1).is_none());
        for id in 1..=KEEP as u32 + 1 {
            origins.insert(id, Some(origin()));
        }
        assert!(origins.remove(1).is_none());
        assert!(origins.remove(2).is_some());
        assert!(origins.remove(2).is_none());
    }
}
