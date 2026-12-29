//! Applications whose notifications do not pop up. The owner chooses them on the card of an application, which the
//! home screen of the tablet edition shows. Its file holds more than this; the rest is ignored here.

use cosmic_config::{Config, ConfigGet};
use serde::Deserialize;
use std::collections::BTreeMap;

const APP_ID: &str = "io.github.cosmic_ext.AppSettings";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct App {
    quiet: bool,
    names: Vec<String>,
}

/// Whether a notification from an application with one of these names is not to pop up. Reads the file each time: that is
/// rare, and nothing has to watch it.
pub fn is_quiet<'a>(names: impl IntoIterator<Item = &'a str>) -> bool {
    let Ok(config) = Config::new(APP_ID, 1) else {
        return false;
    };
    let apps: BTreeMap<String, App> = config.get("apps").unwrap_or_default();
    matches(&apps, names)
}

fn matches<'a>(apps: &BTreeMap<String, App>, names: impl IntoIterator<Item = &'a str>) -> bool {
    names.into_iter().any(|name| {
        let name = name.strip_suffix(".desktop").unwrap_or(name);
        let same = |own: &String| own.eq_ignore_ascii_case(name);
        !name.is_empty()
            && apps
                .iter()
                .any(|(id, app)| app.quiet && (same(id) || app.names.iter().any(same)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_quiet_applications_are_quiet() {
        let app = |quiet, name: &str| App {
            quiet,
            names: vec![name.into()],
        };
        let apps = BTreeMap::from([
            ("rocks.zapfast.ZapFast".to_owned(), app(true, "ZapFast")),
            ("rustcord".to_owned(), app(false, "RustCord")),
        ]);
        assert!(matches(&apps, ["", "zapfast"]));
        assert!(matches(&apps, ["rocks.zapfast.ZapFast.desktop"]));
        assert!(!matches(&apps, ["rustcord", "RustCord"]));
        assert!(!matches(&apps, [""]));
    }
}
