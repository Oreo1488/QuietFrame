use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(super) struct Look {
    pub theme: u8,
    pub hue: u16,
    pub list: bool,
    pub effect: u8,
    pub reduce: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: 1,
            hue: 9,
            list: false,
            effect: 0,
            reduce: false,
        }
    }
}
impl Look {
    pub fn load(beige: bool) -> Self {
        let mut state: Self = fs::read(data("appearance.json"))
            .ok()
            .and_then(|x| serde_json::from_slice(&x).ok())
            .unwrap_or(Self {
                theme: if beige { 2 } else { 1 },
                ..Self::default()
            });
        state.theme = state.theme.min(3);
        state.hue = state.hue.min(360);
        state.effect = state.effect.min(2);
        state
    }
    pub fn colors(&self, light: bool) -> Palette {
        let h = self.hue;
        let c = |s, l| tone(h, s, l);
        let warm = |s, l| tone(38, s, l);
        if self.theme == 2 || (self.theme == 0 && light) {
            return Palette {
                bg: warm(42, 87),
                layer: warm(56, 93),
                raised: warm(46, 83),
                line: c(21, 52),
                text: warm(26, 15),
                dim: warm(15, 32),
                primary: c(57, 30),
                on_primary: warm(80, 97),
                select: c(60, 84),
                accent: c(48, 20),
                warm: tone(h + 40, 62, 27),
                hover: c(39, 79),
                danger: 0x9d3230,
                success: 0x266346,
                stage: warm(36, 77),
            };
        }
        let mut p = Palette {
            bg: c(20, 10),
            layer: c(17, 16),
            raised: c(16, 22),
            text: c(48, 94),
            dim: c(22, 78),
            line: c(21, 48),
            primary: c(100, 83),
            on_primary: c(70, 16),
            select: c(35, 30),
            accent: c(93, 86),
            warm: tone(h + 39, 85, 75),
            hover: c(20, 27),
            danger: 0xffb5aa,
            success: 0x92d9ad,
            stage: c(17, 13),
        };
        if self.theme == 3 {
            p.bg = 0;
            p.layer = 0;
            p.raised = 0x141414;
            p.line = 0x555555;
            p.text = 0xf8f8f8;
            p.dim = 0xbfbfbf;
            p.select = c(42, 19);
            p.hover = 0x242424;
        }
        p
    }
}
pub(super) fn tone(h: u16, s: u16, l: u16) -> u32 {
    let l = l as f32 / 100.;
    let a = (s as f32 / 100.) * l.min(1. - l);
    let channel = |n: f32| {
        let k = (n + h as f32 / 30.) % 12.;
        ((l - a * (k - 3.).min(9. - k).clamp(-1., 1.)) * 255.).round() as u32
    };
    (channel(0.) << 16) | (channel(8.) << 8) | channel(4.)
}
