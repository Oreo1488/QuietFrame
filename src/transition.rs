//! Bounded-size, in-memory animation frames. Windows only receives the final JPEG.
use image::{imageops, RgbImage};
use std::time::Duration;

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
    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Blur => 850,
            Self::Fade => 650,
            Self::Cut => 0,
        })
    }
}

/// The working surfaces never scale with the number of monitors or the album size.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}
impl Frame {
    pub fn from_rgb(image: &RgbImage) -> Self {
        let (w, h) = image.dimensions();
        let edge = w.max(h);
        if edge > 1440 {
            Self::pack(&imageops::thumbnail(
                image,
                (w * 1440 / edge).max(1),
                (h * 1440 / edge).max(1),
            ))
        } else {
            Self::pack(image)
        }
    }
    fn pack(image: &RgbImage) -> Self {
        let pixels = image
            .pixels()
            .map(|p| u32::from_le_bytes([p[2], p[1], p[0], 255]))
            .collect();
        Self {
            width: image.width(),
            height: image.height(),
            pixels,
        }
    }
    fn blurred(&self) -> Self {
        // Average before downsampling so thin lines don't shimmer. The small
        // Gaussian is computed once for each endpoint, never on every tick.
        let bytes = self.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
        let img = image::RgbaImage::from_raw(self.width, self.height, bytes).unwrap();
        let small = imageops::thumbnail(&img, (self.width / 14).max(1), (self.height / 14).max(1));
        let soft = imageops::blur(&small, 1.25);
        let enlarged = imageops::resize(
            &soft,
            self.width,
            self.height,
            imageops::FilterType::Triangle,
        );
        let pixels = enlarged.pixels().map(|p| u32::from_le_bytes(p.0)).collect();
        Self {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}

pub struct Sequence<'a> {
    old: &'a Frame,
    next: &'a Frame,
    soft: Option<(Frame, Frame)>,
    buffer: Frame,
    pub duration: Duration,
}
impl<'a> Sequence<'a> {
    pub fn new(old: &'a Frame, next: &'a Frame, effect: Effect) -> Option<Self> {
        if effect == Effect::Cut || old.width != next.width || old.height != next.height {
            return None;
        }
        let soft = (effect == Effect::Blur).then(|| (old.blurred(), next.blurred()));
        Some(Self {
            old,
            next,
            soft,
            buffer: Frame {
                width: old.width,
                height: old.height,
                pixels: vec![0; old.pixels.len()],
            },
            duration: effect.duration(),
        })
    }
    pub fn at(&mut self, elapsed: Duration) -> &Frame {
        if elapsed.is_zero() {
            return self.old;
        }
        if elapsed >= self.duration {
            return self.next;
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        let (a, b, f) = match &self.soft {
            Some((out, _)) if t < 0.32 => (self.old, out, t / 0.32),
            Some((_, incoming)) if t > 0.68 => (incoming, self.next, (t - 0.68) / 0.32),
            Some((out, incoming)) => (out, incoming, (t - 0.32) / 0.36),
            None => (self.old, self.next, t),
        };
        let mix = (256. * f * f * (3. - 2. * f)).round().min(256.) as u32;
        // Two independent 8-bit channels in one integer with room for the weights.
        let pair =
            |x: u32, y: u32| ((x & 0xff00ff) * (256 - mix) + (y & 0xff00ff) * mix) >> 8 & 0xff00ff;
        for ((dst, x), y) in self.buffer.pixels.iter_mut().zip(&a.pixels).zip(&b.pixels) {
            *dst = 0xff000000 | pair(*x, *y) | (pair(x >> 8, y >> 8) << 8);
        }
        &self.buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    #[test]
    fn fade_interpolates_each_component_and_ends_on_the_exact_new_photo() {
        let a = Frame::from_rgb(&RgbImage::from_pixel(32, 32, Rgb([255, 0, 20])));
        let b = Frame::from_rgb(&RgbImage::from_pixel(32, 32, Rgb([1, 220, 60])));
        let mut seq = Sequence::new(&a, &b, Effect::Fade).unwrap();
        assert_eq!(seq.at(Duration::ZERO).pixels, a.pixels);
        assert_eq!(seq.at(seq.duration / 2).pixels[0], 0xff806e28);
        assert_eq!(seq.at(seq.duration).pixels, b.pixels);
        assert_eq!(seq.at(Duration::from_secs(1)).pixels, b.pixels);
    }
    #[test]
    fn blur_softens_an_edge_and_recovers_detail() {
        let pic = Frame::from_rgb(&RgbImage::from_fn(280, 140, |x, _| {
            Rgb([if x >= 140 { 255 } else { 0 }; 3])
        }));
        let mut seq = Sequence::new(&pic, &pic, Effect::Blur).unwrap();
        let center = seq.at(seq.duration / 2);
        assert!((60..190).contains(&(center.pixels[139] & 255)));
        assert!((60..190).contains(&(center.pixels[140] & 255)));
        assert_eq!(seq.at(seq.duration).pixels, pic.pixels);
    }
    #[test]
    fn reduced_motion_cut_and_resize_do_not_animate() {
        let a = Frame::from_rgb(&RgbImage::new(4, 4));
        let b = Frame::from_rgb(&RgbImage::new(4, 8));
        for effect in [
            Effect::selected(0, false),
            Effect::selected(1, false),
            Effect::selected(2, true),
            Effect::selected(5, true),
        ] {
            assert!(Sequence::new(&a, &a, effect).is_none());
        }
        assert!(Sequence::new(&a, &b, Effect::Fade).is_none());
        assert_eq!(Effect::selected(0, true), Effect::Blur);
        assert_eq!(Effect::selected(1, true), Effect::Fade);
    }
}
