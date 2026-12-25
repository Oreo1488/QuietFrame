use crate::Settings;
use std::time::Duration;

pub const DEFAULT_SECONDS: u64 = 5;
pub const MIN_SECONDS: u64 = 5;
pub const MAX_SECONDS: u64 = 3600;
pub const PRESETS: [u64; 10] = [5, 10, 15, 20, 30, 45, 60, 120, 300, 3600];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Supply {
    Mains,
    Battery,
}

impl Settings {
    /// 0.4 and 0.5 had no version field. Only replace the old defaults,
    /// never a value explicitly selected in the current settings format.
    pub fn normalize_timing(&mut self) {
        if self.timing_version == 0 {
            if self.ac == 15 {
                self.ac = DEFAULT_SECONDS;
            }
            if self.battery == 30 {
                self.battery = DEFAULT_SECONDS;
            }
            self.timing_version = 1;
        }
        self.ac = self.ac.clamp(MIN_SECONDS, MAX_SECONDS);
        self.battery = self.battery.clamp(MIN_SECONDS, MAX_SECONDS);
    }
    pub fn interval(&self, source: Supply) -> u64 {
        match source {
            Supply::Mains => self.ac,
            Supply::Battery => self.battery,
        }
    }
    pub fn set_interval(&mut self, source: Supply, value: u64) {
        let value = value.clamp(MIN_SECONDS, MAX_SECONDS);
        match source {
            Supply::Mains => self.ac = value,
            Supply::Battery => self.battery = value,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Wait(Duration),
    OnlyPhoto,
    LowBattery,
    TooManyErrors,
}

pub fn next_frame(
    cfg: &Settings,
    source: Supply,
    charge: u8,
    photos: usize,
    errors: usize,
    elapsed: Duration,
) -> Next {
    if photos == 1 {
        return Next::OnlyPhoto;
    }
    if errors >= photos.min(12) {
        return Next::TooManyErrors;
    }
    if errors > 0 {
        return Next::Wait(Duration::from_secs(3));
    }
    if source == Supply::Battery && cfg.save_power && charge <= 15 {
        return Next::LowBattery;
    }
    // Target a steady period, with a small rest instead of a burst if decoding overruns.
    let period = Duration::from_secs(cfg.interval(source));
    Next::Wait(
        period
            .saturating_sub(elapsed)
            .max(Duration::from_millis(500)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Supply::*;
    #[test]
    fn old_defaults_migrate_once() {
        let mut s: Settings =
            serde_json::from_str(r#"{"ac":15,"battery":30,"beige":true}"#).unwrap();
        s.normalize_timing();
        assert_eq!((s.ac, s.battery, s.beige), (5, 5, true));
        assert_eq!(
            s,
            Settings {
                beige: true,
                ..Default::default()
            }
        );
        s.set_interval(Mains, 15);
        s.set_interval(Battery, 30);
        let mut reloaded: Settings =
            serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        reloaded.normalize_timing();
        assert_eq!(reloaded, s);
    }
    #[test]
    fn custom_intervals_are_independent() {
        let mut s: Settings = serde_json::from_str(r#"{"ac":45,"battery":120}"#).unwrap();
        s.normalize_timing();
        assert_eq!((s.ac, s.battery), (45, 120));
        s.set_interval(Battery, 17);
        assert_eq!((s.ac, s.battery), (45, 17));
        s.set_interval(Battery, 9999);
        s.set_interval(Mains, 1);
        assert_eq!((s.ac, s.battery), (5, 3600));
    }
    #[test]
    fn timing_and_stop_reasons() {
        let mut s = Settings::default();
        for i in 0..20 {
            let render = Duration::from_millis(50 + i * 80);
            assert_eq!(
                next_frame(&s, Mains, 0, 3, 0, render),
                Next::Wait(Duration::from_secs(5) - render)
            );
        }
        s.battery = 19;
        assert_eq!(
            next_frame(&s, Battery, 16, 2, 0, Duration::ZERO),
            Next::Wait(Duration::from_secs(19))
        );
        assert_eq!(
            next_frame(&s, Battery, 15, 2, 0, Duration::ZERO),
            Next::LowBattery
        );
        s.save_power = false;
        assert_eq!(
            next_frame(&s, Battery, 2, 2, 0, Duration::ZERO),
            Next::Wait(Duration::from_secs(19))
        );
        assert_eq!(
            next_frame(&s, Mains, 255, 2, 0, Duration::from_secs(6)),
            Next::Wait(Duration::from_millis(500))
        );
        assert_eq!(
            next_frame(&s, Mains, 255, 1, 0, Duration::ZERO),
            Next::OnlyPhoto
        );
        assert_eq!(
            next_frame(&s, Mains, 255, 2, 2, Duration::ZERO),
            Next::TooManyErrors
        );
    }
}
