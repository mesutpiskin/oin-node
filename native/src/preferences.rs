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
        persist(dir, &path, &values)?;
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

fn persist(dir: &Path, path: &Path, values: &impl Serialize) -> Result<(), &'static str> {
    fs::create_dir_all(dir).map_err(|_| "PREFERENCES_IO")?;
    let temp = dir.join(format!(".settings-{}.tmp", rand::random::<u64>()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|_| "PREFERENCES_IO")?;
    let mut write = || -> std::io::Result<()> {
        file.write_all(&serde_json::to_vec(values)?)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    };
    if let Err(e) = write() {
        let _ = fs::remove_file(&temp);
        return Err(if e.raw_os_error() == Some(libc::ENOSPC) {
            "DISK_FULL"
        } else {
            "PREFERENCES_IO"
        });
    }

    Ok(())
}

use std::collections::BTreeMap;
type Profiles = BTreeMap<String, Preferences>;

/// Named profiles are shared across models. Persist only typed settings.
/// A name is a key inside JSON and is never interpreted as a path.
pub fn profiles(
    dir: &Path,
    name: Option<String>,
    values: Option<Preferences>,
) -> Result<Profiles, &'static str> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().map_err(|_| "PREFERENCES_IO")?;
    let path = dir.join("profiles.json");
    let mut all = Profiles::new();
    match fs::read(&path) {
        Ok(bytes) => {
            for (key, value) in
                serde_json::from_slice::<Profiles>(&bytes).map_err(|_| "INVALID_SETTINGS")?
            {
                all.insert(key, value.checked()?);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err("PREFERENCES_IO"),
    }
    if let Some(key) = name {
        if key.trim() != key
            || key.is_empty()
            || key.chars().count() > 32
            || key.chars().any(char::is_control)
            || ["Fast", "Balanced", "Quality", "Custom"]
                .iter()
                .any(|n| key.eq_ignore_ascii_case(n))
        {
            return Err("INVALID_PROFILE");
        }
        if let Some(settings) = values {
            if all.len() >= 32 || all.contains_key(&key) {
                return Err("INVALID_PROFILE");
            }
            all.insert(key, settings.checked()?);
        } else if all.remove(&key).is_none() {
            return Err("INVALID_PROFILE");
        }
        persist(dir, &path, &all)?;
    } else if values.is_some() {
        return Err("INVALID_PROFILE");
    }
    Ok(all)
}

#[test]
fn profiles_preserve_independent_settings_without_prompt_data() {
    let dir = std::env::temp_dir().join(format!("oin-profiles-{}", rand::random::<u64>()));
    let save = |key: &str, seed| {
        profiles(
            &dir,
            Some(key.into()),
            Some(Preferences {
                settings: LoadSettings::default(),
                sampling: Sampling {
                    seed,
                    stop: vec!["private marker".into()],
                    ..Default::default()
                },
            }),
        )
    };
    assert!(save("Fast", 4).is_err());
    save("Draft", 5).unwrap();
    save("Long", 6).unwrap();
    assert!(save("Draft", 7).is_err());
    let list = profiles(&dir, None, None).unwrap();
    assert_eq!(list["Draft"].sampling.seed, 5);
    assert_eq!(list["Long"].sampling.seed, 6);
    assert!(!fs::read_to_string(dir.join("profiles.json"))
        .unwrap()
        .contains("private marker"));
    profiles(&dir, Some("Draft".into()), None).unwrap();
    assert_eq!(profiles(&dir, None, None).unwrap().len(), 1);
    fs::remove_dir_all(dir).unwrap();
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
