use super::{Engine, Route, Shell, SOFT};
use anyhow::{Context, Result};
use quietframe::transition::Effect;
use std::cell::RefCell;
use windows::Win32::Foundation::E_NOTIMPL;

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Prepare(usize, usize),
    Advance(usize),
    Pin(usize),
    Set(usize),
}
use Step::*;

#[derive(Default)]
struct Desktop {
    steps: RefCell<Vec<Step>>,
    active: Option<usize>,
    unsupported: bool,
    unavailable: bool,
}

impl Shell for Desktop {
    fn new() -> Result<Self> {
        Ok(Self::default())
    }
    fn prepare(&mut self, count: usize, old: usize) -> Result<()> {
        self.steps.get_mut().push(Prepare(count, old));
        anyhow::ensure!(!self.unavailable, "SetSlideshow unavailable");
        self.active = Some(old);
        Ok(())
    }
    fn show(&mut self, target: usize) -> Result<&'static str> {
        assert!(self.active.is_some());
        self.steps.get_mut().push(Advance(target));
        if self.unsupported {
            return Err(windows::core::Error::from_hresult(E_NOTIMPL)).context("AdvanceSlideshow");
        }
        Ok("AdvanceSlideshow ✓")
    }
    fn still(&self, slot: usize) -> Result<()> {
        assert!(self.active.is_none());
        self.steps.borrow_mut().push(Set(slot));
        Ok(())
    }
    fn stop(&mut self) {
        if let Some(old) = self.active.take() {
            self.steps.get_mut().push(Pin(old));
        }
    }
}

#[test]
fn unsupported_advance_primes_every_photo_without_a_minute_of_direct_changes() {
    let mut engine = Engine::new();
    engine.desktop = Some(Desktop {
        unsupported: true,
        ..Default::default()
    });
    let mut old = 0;
    // The diagnostic selects fade then blur. Continue immediately with
    // multiple consecutive timer ticks, including another effect change.
    for (i, effect) in [
        Effect::Fade,
        Effect::Blur,
        Effect::Blur,
        Effect::Blur,
        Effect::Fade,
        Effect::Fade,
    ]
    .into_iter()
    .enumerate()
    {
        let mut route = engine.begin(old, effect);
        let blur = effect == Effect::Blur;
        let target = 1 - old;
        let mut expected = vec![Prepare(if blur { 3 } else { 2 }, old)];
        if i == 0 {
            expected.push(Advance(target));
        }
        expected.push(Pin(old));
        if blur {
            engine.show(SOFT, &mut route, effect).unwrap();
            expected.push(Set(SOFT));
        }
        engine.show(target, &mut route, effect).unwrap();
        expected.push(Set(target));
        assert_eq!(route, Route::Prepared);
        assert_eq!(engine.desktop.as_ref().unwrap().steps.take(), expected);
        old = target;
    }
    assert_eq!(engine.begin(old, Effect::Cut), Route::Direct);
    assert!(engine.desktop.unwrap().steps.take().is_empty());
}

#[test]
fn working_slideshow_advances_both_halves_without_restarting() {
    let mut engine = Engine::<Desktop>::new();
    let mut route = engine.begin(0, Effect::Blur);
    engine.show(SOFT, &mut route, Effect::Blur).unwrap();
    engine.show(1, &mut route, Effect::Blur).unwrap();
    assert_eq!(route, Route::Slideshow);
    assert_eq!(
        engine.desktop.unwrap().steps.take(),
        [Prepare(3, 0), Advance(SOFT), Advance(1)]
    );
}

#[test]
fn broken_setup_still_backs_off() {
    let mut engine = Engine::new();
    engine.desktop = Some(Desktop {
        unavailable: true,
        ..Default::default()
    });
    for old in [0, 1] {
        let mut route = engine.begin(old, Effect::Fade);
        assert_eq!(route, Route::Direct);
        engine.show(1 - old, &mut route, Effect::Fade).unwrap();
    }
    assert_eq!(
        engine.desktop.unwrap().steps.take(),
        [Prepare(2, 0), Set(1), Set(0)]
    );
}
