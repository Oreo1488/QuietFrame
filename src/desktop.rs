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

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DesktopSettings {
    pub enabled: bool,
    pub photos: Settings,
}

pub struct Profiles {
    pub cfg: Settings,
    other: Option<Settings>,
    pub target: Target,
    pub enabled: bool,
}

impl Profiles {
    pub fn new(lock: Settings, desktop: Option<DesktopSettings>) -> Self {
        Self {
            enabled: desktop.as_ref().is_some_and(|d| d.enabled),
            cfg: lock,
            target: Target::Lock,
            other: desktop.map(|mut d| {
                d.photos.normalize_timing();
                d.photos.mode = d.photos.mode.min(3);
                d.photos
            }),
        }
    }

    pub fn settings(&self, target: Target) -> &Settings {
        if target == self.target {
            &self.cfg
        } else {
            self.other.as_ref().unwrap_or(&self.cfg)
        }
    }

    pub fn desktop(&self) -> DesktopSettings {
        DesktopSettings {
            enabled: self.enabled,
            photos: self.settings(Target::Desktop).clone(),
        }
    }

    pub fn needs_copy(&self) -> bool {
        self.other.is_none()
    }

    pub fn select(&mut self, target: Target) {
        if target != self.target {
            let other = self.other.get_or_insert_with(|| self.cfg.clone());
            other.beige = self.cfg.beige;
            std::mem::swap(&mut self.cfg, other);
            self.target = target;
        }
    }

    pub fn theme(&mut self, beige: bool) {
        self.cfg.beige = beige;
        if let Some(other) = self.other.as_mut() {
            other.beige = beige;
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
    fn upgrade_is_opt_in_and_copies_only_on_first_use() {
        let lock: Settings =
            serde_json::from_str(r#"{"folders":["nature"],"ac":12,"beige":true}"#).unwrap();
        let mut p = Profiles::new(lock, None);
        assert!(!p.enabled && p.needs_copy());
        p.cfg.battery = 33;
        let original = p.cfg.clone();
        p.select(Target::Desktop);
        assert_eq!(p.cfg, original);
        assert!(!p.needs_copy());
        p.cfg.folders.push("desktop-only".into());
        p.cfg.exclude.insert("nature/a.jpg".into());
        p.cfg.ac = 47;
        p.cfg.mode = 2;
        p.enabled = true;
        let desktop = p.desktop();
        p.select(Target::Lock);
        assert_eq!(p.cfg, original);
        p.cfg.folders.clear();
        p.select(Target::Desktop);
        assert_eq!(p.desktop(), desktop);
        assert_eq!(p.cfg.folders.len(), 2);
        assert!(p.settings(Target::Lock).folders.is_empty());
    }

    #[test]
    fn independent_profiles_round_trip_with_one_app_theme() {
        let mut p = Profiles::new(Settings::default(), None);
        p.select(Target::Desktop);
        p.enabled = true;
        p.cfg.folders.push("desktop".into());
        p.cfg.battery = 65;
        p.theme(true);
        let lock = serde_json::to_vec(p.settings(Target::Lock)).unwrap();
        let desk = serde_json::to_vec(&p.desktop()).unwrap();
        let mut loaded = Profiles::new(
            serde_json::from_slice(&lock).unwrap(),
            Some(serde_json::from_slice(&desk).unwrap()),
        );
        assert!(loaded.enabled && loaded.cfg.beige);
        assert!(loaded.cfg.folders.is_empty());
        assert_eq!(loaded.cfg.battery, 5);
        loaded.select(Target::Desktop);
        assert_eq!(loaded.cfg, p.cfg);
        loaded.theme(false);
        loaded.select(Target::Lock);
        assert!(!loaded.cfg.beige);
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
