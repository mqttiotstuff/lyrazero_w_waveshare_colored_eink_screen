//! Preferences kept between sessions, in the home folder of the user.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Address that receives the picture, such as `http://192.168.0.50:8080/image`.
    pub device_url: String,
    /// Folder of the last opened picture.
    pub last_folder: Option<PathBuf>,
}

/// `$XDG_CONFIG_HOME/epd-studio/settings.json`, normally in `~/.config`.
pub fn path() -> Result<PathBuf, String> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    absolute("XDG_CONFIG_HOME")
        .or_else(|| absolute("HOME").map(|home| home.join(".config")))
        .map(|config| config.join("epd-studio").join("settings.json"))
        .ok_or_else(|| "No home folder: the settings cannot be kept.".to_string())
}

impl Preferences {
    pub fn load() -> Result<Self, String> {
        Self::load_from(&path()?)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&path()?)
    }

    fn load_from(path: &Path) -> Result<Self, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(format!("Cannot read {}: {err}", path.display())),
        };
        serde_json::from_str(&text).map_err(|err| format!("Cannot read {}: {err}", path.display()))
    }

    fn save_to(&self, path: &Path) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            // Written beside, then renamed, so a crash cannot leave half a file.
            let new = path.with_extension("json.new");
            fs::write(&new, serde_json::to_string_pretty(self)?)?;
            fs::rename(&new, path)
        };
        write().map_err(|err| format!("Cannot save {}: {err}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("epd-studio-prefs-{}", std::process::id()));
        let path = folder.join("epd-studio").join("settings.json");
        assert_eq!(
            Preferences::load_from(&path).unwrap(),
            Preferences::default()
        );

        let prefs = Preferences {
            device_url: "http://192.168.0.50:8080/image".into(),
            last_folder: Some("/home/someone/Pictures".into()),
        };
        prefs.save_to(&path).unwrap();
        assert_eq!(Preferences::load_from(&path).unwrap(), prefs);

        // A file from another version keeps what is known.
        fs::write(&path, r#"{ "device_url": "http://a/", "later": 1 }"#).unwrap();
        assert_eq!(
            Preferences::load_from(&path).unwrap().device_url,
            "http://a/"
        );

        fs::write(&path, "broken").unwrap();
        assert!(Preferences::load_from(&path).is_err());
        let _ = fs::remove_dir_all(folder);
    }
}
