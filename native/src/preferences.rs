//! Persist only validated, non-conversation parameters per model digest.
use crate::engine::{LoadSettings, Sampling};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub settings: LoadSettings,
    pub sampling: Sampling,
}

impl Preferences {
    fn checked(mut self) -> Result<Self, &'static str> {
        self.sampling.stop.clear();
        self.settings.validate().map_err(|_| "INVALID_SETTINGS")?;
        self.sampling.validate().map_err(|_| "INVALID_SETTINGS")?;
        Ok(self)
    }
}

pub fn access(
    dir: &Path,
    id: &str,
    update: Option<Preferences>,
) -> Result<Option<Preferences>, &'static str> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("INVALID_SETTINGS");
    }
    let path = dir.join(format!("{id}.json"));
    if let Some(values) = update {
        let values = values.checked()?;
        fs::create_dir_all(dir).map_err(|_| "PREFERENCES_IO")?;
        let temp = dir.join(format!(".{id}-{}.tmp", rand::random::<u64>()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|_| "PREFERENCES_IO")?;
        let mut write = || -> std::io::Result<()> {
            file.write_all(&serde_json::to_vec(&values)?)?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&temp);
            return Err(if e.raw_os_error() == Some(libc::ENOSPC) {
                "DISK_FULL"
            } else {
                "PREFERENCES_IO"
            });
        }
        return Ok(Some(values));
    }
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<Preferences>(&bytes)
            .map_err(|_| "INVALID_SETTINGS")?
            .checked()
            .map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("PREFERENCES_IO"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_settings_survive_restart_invalid_writes_and_other_models() {
        let dir = std::env::temp_dir().join(format!("oin-prefs-{}", rand::random::<u64>()));
        let id = "a".repeat(64);
        let prefs = |context| Preferences {
            settings: LoadSettings {
                context,
                ..Default::default()
            },
            sampling: Sampling {
                seed: 77,
                stop: vec!["private canary".into()],
                ..Default::default()
            },
        };
        assert!(access(&dir, "../escape", Some(prefs(512))).is_err());
        access(&dir, &id, Some(prefs(512))).unwrap();
        assert!(access(&dir, &id, Some(prefs(0))).is_err());
        assert!(access(&dir, &"b".repeat(64), None).unwrap().is_none());
        let path = dir.join(format!("{id}.json"));
        assert!(!fs::read_to_string(&path).unwrap().contains("canary"));
        let restored = access(&dir, &id, None).unwrap().unwrap();
        assert_eq!(restored.settings.context, 512);
        assert_eq!(restored.sampling.seed, 77);
        assert!(restored.sampling.stop.is_empty());
        fs::write(&path, b"{").unwrap();
        assert!(access(&dir, &id, None).is_err());
        access(&dir, &id, Some(prefs(1024))).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
