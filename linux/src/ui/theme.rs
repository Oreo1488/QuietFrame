use super::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Look {
    pub theme: usize,
    pub hue: u16,
    pub list: bool,
    pub reduce: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: 1,
            hue: 9,
            list: false,
            reduce: false,
        }
    }
}
impl Look {
    pub(super) fn load(paths: &Paths, beige: bool) -> Self {
        if let Ok(raw) = fs::read(paths.config.join("appearance.json")) {
            if let Ok(mut saved) = serde_json::from_slice::<Self>(&raw) {
                saved.theme = saved.theme.min(3);
                saved.hue = saved.hue.min(360);
                return saved;
            }
        }
        let light = fs::read_to_string(paths.config.join("theme"))
            .map(|s| s.trim() == "beige")
            .unwrap_or(beige);
        Self {
            theme: if light { 2 } else { 1 },
            ..Default::default()
        }
    }
}
fn tone(hue: u16, s: f64, l: f64) -> String {
    let c = (1. - (2. * l - 1.).abs()) * s;
    let h = f64::from(hue % 360) / 60.;
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let channel = |v: f64| ((v + l - c * 0.5) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", channel(r), channel(g), channel(b))
}
pub const HUES: [u16; 6] = [9, 43, 155, 205, 265, 326];
impl Ui {
    pub(super) fn save_look(&self, look: Look) {
        let result = self.paths.save_appearance(&look);
        if let Err(e) = result {
            self.dialog(&format!("Не удалось сохранить оформление: {e}"), false);
        }
        self.look.set(look);
        self.palette();
    }
    pub(super) fn palette(&self) {
        let v = self.look.get();
        let light = v.theme == 2
            || (v.theme == 0
                && gtk::Settings::default().is_some_and(|s| {
                    !s.is_gtk_application_prefer_dark_theme()
                        && !s
                            .gtk_theme_name()
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains("dark")
                }));
        let c = |s, l| tone(v.hue, s, l);
        let colors = if light {
            [
                "#efe4d2".into(),
                "#f9f0e2".into(),
                "#e8d9c2".into(),
                "#30271b".into(),
                "#655947".into(),
                "#d7c8b7".into(),
                c(0.58, 0.26),
                c(0.54, 0.27),
                c(0.55, 0.84),
                "#a4422c".into(),
                "#fffaf3".into(),
            ]
        } else {
            [
                if v.theme == 3 {
                    "#000000".into()
                } else {
                    c(0.21, 0.095)
                },
                if v.theme == 3 {
                    c(0.16, 0.065)
                } else {
                    c(0.17, 0.16)
                },
                c(0.16, 0.22),
                c(0.39, 0.94),
                c(0.18, 0.77),
                c(0.17, 0.29),
                c(0.89, 0.74),
                c(0.95, 0.81),
                c(0.37, 0.29),
                "#ffa99e".into(),
                c(0.57, 0.145),
            ]
        };
        let mut text = String::new();
        for (name, color) in [
            "bg",
            "layer",
            "raised",
            "fg",
            "dim",
            "edge",
            "accent",
            "primary",
            "tint",
            "danger",
            "onprimary",
        ]
        .iter()
        .zip(&colors)
        {
            text.push_str(&format!("@define-color {name} {color};\n"));
        }
        text.push_str(include_str!("style.css"));
        for (i, hue) in HUES.iter().enumerate() {
            text.push_str(&format!("#qf button.hue{i} {{background:{};min-height:23px;min-width:26px; border-radius:24px;}}",tone(*hue,0.78,0.74)));
        }
        for (i, k) in [2, 8, 5, 6, 7].iter().enumerate() {
            text.push_str(&format!(
                "#qf .tone{i} {{background:{};border-radius:9px;min-height:26px;}}",
                colors[*k]
            ));
        }
        if v.reduce {
            text.push_str("#qf * {transition:none;}");
        }
        if let Err(e) = self.css.load_from_data(text.as_bytes()) {
            eprintln!("{e}");
        }
    }
}
