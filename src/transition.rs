//! Native wallpaper slideshow planning. The OS supplies the dissolve.
//! A third, softened image supplies the middle of a blur transition.
use image::{imageops, RgbImage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Blur,
    Fade,
    Cut,
}
impl Effect {
    pub fn selected(index: u8, animations: bool) -> Self {
        match (index, animations) {
            (0, true) => Self::Blur,
            (1, true) => Self::Fade,
            _ => Self::Cut,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Blur => "Размытие",
            Self::Fade => "Плавно",
            Self::Cut => "Сразу",
        }
    }
}

pub const SOFT: usize = 2;
/// Slots are in filename order A, B, optional transition. With two or
/// three items, every distinct pair is one step apart in the ring.
pub fn forward(from: usize, to: usize, len: usize) -> Option<bool> {
    if !(2..=3).contains(&len) || from >= len || to >= len || from == to {
        return None;
    }
    Some((from + 1) % len == to)
}

/// Keep a small color sample rather than a display-sized buffer between photos.
pub fn sample(image: &RgbImage) -> RgbImage {
    let (w, h) = image.dimensions();
    let step = w.max(h).div_ceil(160).max(1);
    imageops::thumbnail(image, (w / step).max(1), (h / step).max(1))
}
pub fn midpoint(old: &RgbImage, next: &RgbImage, size: (u32, u32)) -> Option<RgbImage> {
    if old.dimensions() != next.dimensions() {
        return None;
    }
    let mut middle = old.clone();
    for (out, incoming) in middle.as_mut().iter_mut().zip(next.as_raw()) {
        *out = ((*out as u16 + *incoming as u16) / 2) as u8;
    }
    let soft = imageops::blur(&middle, 1.7);
    Some(imageops::resize(
        &soft,
        size.0,
        size.1,
        imageops::FilterType::Triangle,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn routes_both_ends_and_blur_without_an_extra_photo() {
        for old in [0, 1] {
            let next = 1 - old;
            assert_eq!(forward(old, next, 2), Some(true));
            assert_eq!(forward(old, SOFT, 3), Some(old == 1));
            assert_eq!(forward(SOFT, next, 3), Some(old == 1));
            assert_eq!(forward(old, old, 2), None);
            assert_eq!(forward(old, SOFT, 2), None);
        }
    }
    #[test]
    fn real_middle_image_blends_and_softens_edges() {
        let old = sample(&RgbImage::from_fn(1920, 1080, |x, _| {
            Rgb([if x < 960 { 255 } else { 0 }, 0, 0])
        }));
        let next = sample(&RgbImage::from_pixel(1920, 1080, Rgb([0, 0, 255])));
        assert_eq!(old.dimensions(), (160, 90));
        let mid = midpoint(&old, &next, (640, 360)).unwrap();
        assert_eq!(mid[(20, 20)], Rgb([127, 0, 127]));
        assert!((25..105).contains(&mid[(319, 180)][0]));
        assert_eq!(mid[(600, 20)], Rgb([0, 0, 127]));
        assert!(midpoint(&old, &RgbImage::new(3, 4), (640, 360)).is_none());
    }
    #[test]
    fn respects_reduced_motion_and_invalid_options() {
        assert_eq!(Effect::selected(0, false), Effect::Cut);
        assert_eq!(Effect::selected(1, false), Effect::Cut);
        assert_eq!(Effect::selected(2, true), Effect::Cut);
        assert_eq!(Effect::selected(9, true), Effect::Cut);
        assert_eq!(Effect::selected(0, true), Effect::Blur);
        assert_eq!(Effect::selected(1, true), Effect::Fade);
    }
}
