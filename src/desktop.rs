//! Desktop settings are separate so changing them can never add a private
//! photo to the collection shown before sign-in.
use crate::Settings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Lock,
    Desktop,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DesktopSettings {
    pub enabled: bool,
    pub pause_fullscreen: bool,
    pub photos: Settings,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            pause_fullscreen: true,
            photos: Settings::default(),
        }
    }
}

pub struct Profiles {
    pub cfg: Settings,
    other: Settings,
    pub target: Target,
    pub enabled: bool,
    pub pause_fullscreen: bool,
}

impl Profiles {
    pub fn new(lock: Settings, desktop: Option<DesktopSettings>) -> Self {
        let mut desktop = desktop.unwrap_or_default();
        desktop.photos.normalize_timing();
        desktop.photos.mode = desktop.photos.mode.min(3);
        Self {
            enabled: desktop.enabled,
            pause_fullscreen: desktop.pause_fullscreen,
            cfg: lock,
            target: Target::Lock,
            other: desktop.photos,
        }
    }

    pub fn settings(&self, target: Target) -> &Settings {
        if target == self.target {
            &self.cfg
        } else {
            &self.other
        }
    }

    pub fn desktop(&self) -> DesktopSettings {
        DesktopSettings {
            enabled: self.enabled,
            pause_fullscreen: self.pause_fullscreen,
            photos: self.settings(Target::Desktop).clone(),
        }
    }

    pub fn select(&mut self, target: Target) {
        if target != self.target {
            std::mem::swap(&mut self.cfg, &mut self.other);
            self.target = target;
        }
    }
}

// Lock, display power and suspend notifications may arrive in any order.
// Clearing one reason for a pause must not clear any of the others.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pause {
    pub locked: bool,
    pub disconnected: bool,
    pub display_off: bool,
    pub suspended: bool,
}

impl Pause {
    pub fn active(self) -> bool {
        self.locked || self.disconnected || self.display_off || self.suspended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_defaults_on_for_new_and_existing_desktops_and_stays_out_of_lock_settings() {
        assert!(Profiles::new(Settings::default(), None).pause_fullscreen);
        let old = serde_json::from_str(r#"{"enabled":true,"photos":{"ac":25}}"#).unwrap();
        let mut profiles = Profiles::new(Settings::default(), Some(old));
        assert!(profiles.enabled && profiles.pause_fullscreen);
        profiles.select(Target::Desktop);
        profiles.pause_fullscreen = false;
        profiles.select(Target::Lock);
        assert!(serde_json::to_value(&profiles.cfg)
            .unwrap()
            .get("pause_fullscreen")
            .is_none());
        let saved = serde_json::to_string(&profiles.desktop()).unwrap();
        let loaded = Profiles::new(profiles.cfg, Some(serde_json::from_str(&saved).unwrap()));
        assert!(!loaded.pause_fullscreen);
        assert_eq!(loaded.settings(Target::Desktop).ac, 25);
    }

    #[test]
    fn old_lock_settings_are_preserved_without_seeding_a_new_desktop() {
        let lock: Settings =
            serde_json::from_str(r#"{"folders":["nature"],"ac":12,"beige":true}"#).unwrap();
        let mut p = Profiles::new(lock.clone(), None);
        assert!(!p.enabled);
        p.select(Target::Desktop);
        assert!(p.cfg.files.is_empty() && p.cfg.folders.is_empty());
        p.cfg.files.push("home.jpg".into());
        p.cfg.battery = 65;
        p.enabled = true;
        p.select(Target::Lock);
        assert_eq!(p.cfg, lock);
        let serialized = serde_json::to_vec(&p.desktop()).unwrap();
        let mut loaded = Profiles::new(lock, Some(serde_json::from_slice(&serialized).unwrap()));
        assert!(loaded.enabled);
        assert!(loaded.cfg.files.is_empty() && loaded.cfg.beige);
        loaded.select(Target::Desktop);
        assert_eq!(loaded.cfg.battery, 65);
        assert_eq!(loaded.cfg.files, vec![std::path::PathBuf::from("home.jpg")]);
        assert!(loaded.cfg.folders.is_empty());
    }

    #[test]
    fn waking_with_a_locked_session_does_not_resume_desktop() {
        let mut pause = Pause::default();
        assert!(!pause.active());
        pause.locked = true;
        pause.suspended = true;
        pause.display_off = true;
        pause.suspended = false;
        pause.display_off = false;
        assert!(pause.active());
        pause.disconnected = true;
        pause.locked = false;
        assert!(pause.active());
        pause.disconnected = false;
        assert!(!pause.active());
        pause.display_off = true;
        assert!(pause.active());
    }
}
