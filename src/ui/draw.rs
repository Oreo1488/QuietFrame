use super::media::Bitmap;
use crate::win::wide;
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::{Gdi::*, GdiPlus as gp},
};

#[derive(Copy, Clone)]
pub struct Palette {
    pub bg: u32,
    pub layer: u32,
    pub raised: u32,
    pub line: u32,
    pub text: u32,
    pub dim: u32,
    pub accent: u32,
    pub select: u32,
    pub primary: u32,
    pub on_primary: u32,
    pub success: u32,
    pub danger: u32,
    pub warm: u32,
    pub hover: u32,
    pub stage: u32,
}
pub fn palette(beige: bool) -> Palette {
    if beige {
        Palette {
            bg: 0xE9DECC,
            layer: 0xF5ECDB,
            raised: 0xEDE2D0,
            line: 0xD6C6AD,
            text: 0x302B25,
            dim: 0x716352,
            accent: 0x116354,
            select: 0xD4E1CD,
            primary: 0x196958,
            on_primary: 0xFFF2D9,
            success: 0x237053,
            danger: 0xA4422C,
            warm: 0xAB631C,
            hover: 0xE8DAC3,
            stage: 0xDED2BE,
        }
    } else {
        Palette {
            bg: 0x16191E,
            layer: 0x21252C,
            raised: 0x2B3039,
            line: 0x353C46,
            text: 0xEFF3F8,
            dim: 0xABB6C6,
            accent: 0x7ABFFF,
            select: 0x243F58,
            primary: 0x358AD8,
            on_primary: 0xFFFFFF,
            success: 0x73DBAD,
            danger: 0xFF998E,
            warm: 0xF3BF73,
            hover: 0x303743,
            stage: 0x13161B,
        }
    }
}
pub fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub const SMALL: usize = 0;
pub const BODY: usize = 1;
pub const STRONG: usize = 2;
pub const NAME: usize = 3;
pub const TITLE: usize = 4;
pub const BRAND: usize = 5;
pub const TINY: usize = 6;
pub const LEFT: u32 = DT_LEFT;
pub const CENTER: u32 = DT_CENTER;
pub const RIGHT: u32 = DT_RIGHT;
pub type R = RECT;
pub fn r(x: i32, y: i32, w: i32, h: i32) -> R {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub trait RectExt {
    fn w(self) -> i32;
    fn h(self) -> i32;
    fn pad(self, p: i32) -> Self;
    fn contains(self, x: i32, y: i32) -> bool;
}
impl RectExt for R {
    fn w(self) -> i32 {
        self.right - self.left
    }
    fn h(self) -> i32 {
        self.bottom - self.top
    }
    fn pad(self, p: i32) -> Self {
        r(
            self.left + p,
            self.top + p,
            self.w() - 2 * p,
            self.h() - 2 * p,
        )
    }
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}
pub struct Fonts([HFONT; 7]);
impl Fonts {
    pub fn new(scale: f32) -> Self {
        let sizes = [
            (13, 400),
            (14, 400),
            (14, 600),
            (16, 600),
            (23, 600),
            (20, 650),
            (12, 400),
        ];
        Self(sizes.map(|(size, weight)| unsafe {
            CreateFontW(
                -(size as f32 * scale).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            )
        }))
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in self.0 {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}

pub struct Session(usize);
impl Session {
    pub fn init() -> anyhow::Result<Self> {
        let mut token = 0;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 1,
        };
        anyhow::ensure!(
            unsafe { gp::GdiplusStartup(&mut token, &input, null_mut()) } == 0,
            "Не удалось запустить GDI+"
        );
        Ok(Self(token))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { gp::GdiplusShutdown(self.0) }
    }
}

struct Label {
    bounds: R,
    text: Vec<u16>,
    color: u32,
    font: HFONT,
    align: u32,
}
pub struct Canvas<'a> {
    dc: HDC,
    g: *mut gp::GpGraphics,
    fonts: &'a Fonts,
    scale: f32,
    labels: RefCell<Vec<Label>>,
    pub p: Palette,
}
impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        // Finish all vector drawing before touching the underlying DC. Text is rendered
        // at the monitor's native resolution rather than resampled with the photos.
        unsafe {
            gp::GdipDeleteGraphics(self.g);
            SetBkMode(self.dc, TRANSPARENT as i32);
            for mut l in self.labels.get_mut().drain(..) {
                let old = SelectObject(self.dc, l.font);
                SetTextColor(self.dc, bgr(l.color));
                DrawTextW(
                    self.dc,
                    l.text.as_mut_ptr(),
                    -1,
                    &mut l.bounds,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | l.align,
                );
                SelectObject(self.dc, old);
            }
        }
    }
}
impl<'a> Canvas<'a> {
    pub fn new(dc: HDC, fonts: &'a Fonts, scale: f32, p: Palette) -> Self {
        unsafe {
            let mut g = null_mut();
            gp::GdipCreateFromHDC(dc, &mut g);
            gp::GdipSetPageUnit(g, gp::UnitPixel);
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
            gp::GdipScaleWorldTransform(g, scale, scale, gp::MatrixOrderAppend);
            Self {
                dc,
                g,
                fonts,
                scale,
                p,
                labels: RefCell::new(vec![]),
            }
        }
    }
    pub fn text(&self, q: R, s: &str, font: usize, c: u32, align: u32) {
        if q.w() < 5 || q.h() < 1 {
            return;
        }
        let f = |x: i32| (x as f32 * self.scale).round() as i32;
        self.labels.borrow_mut().push(Label {
            bounds: RECT {
                left: f(q.left),
                top: f(q.top),
                right: f(q.right),
                bottom: f(q.bottom),
            },
            text: wide(s),
            font: self.fonts.0[font],
            color: c,
            align,
        });
    }
    fn brush(&self, c: u32, draw: impl FnOnce(*mut gp::GpBrush)) {
        unsafe {
            let mut b = null_mut();
            gp::GdipCreateSolidFill(0xff000000 | c, &mut b);
            draw(b.cast());
            gp::GdipDeleteBrush(b.cast());
        }
    }
    fn pen(&self, c: u32, width: f32, draw: impl FnOnce(*mut gp::GpPen)) {
        unsafe {
            let mut p = null_mut();
            gp::GdipCreatePen1(0xff000000 | c, width, gp::UnitWorld, &mut p);
            gp::GdipSetPenStartCap(p, gp::LineCapRound);
            gp::GdipSetPenEndCap(p, gp::LineCapRound);
            gp::GdipSetPenLineJoin(p, gp::LineJoinRound);
            draw(p);
            gp::GdipDeletePen(p);
        }
    }
    fn path(&self, q: R, rad: i32, draw: impl FnOnce(*mut gp::GpPath)) {
        unsafe {
            let mut path = null_mut();
            gp::GdipCreatePath(gp::FillModeWinding, &mut path);
            let d = (rad * 2).min(q.w()).min(q.h()).max(1);
            for (x, y, start) in [
                (q.left, q.top, 180.),
                (q.right - d, q.top, 270.),
                (q.right - d, q.bottom - d, 0.),
                (q.left, q.bottom - d, 90.),
            ] {
                gp::GdipAddPathArcI(path, x, y, d, d, start, 90.);
            }
            gp::GdipClosePathFigure(path);
            draw(path);
            gp::GdipDeletePath(path);
        }
    }
    pub fn box_(&self, q: R, rad: i32, c: u32) {
        if q.w() <= 0 || q.h() <= 0 {
            return;
        }
        self.brush(c, |b| unsafe {
            if rad > 0 {
                self.path(q, rad, |path| {
                    gp::GdipFillPath(self.g, b, path);
                });
            } else {
                gp::GdipFillRectangleI(self.g, b, q.left, q.top, q.w(), q.h());
            }
        })
    }
    pub fn panel(&self, q: R, rad: i32, c: u32, border: u32) {
        self.box_(q, rad, border);
        self.box_(q.pad(1), rad - 1, c)
    }
    pub fn dot(&self, x: i32, y: i32, d: i32, c: u32) {
        self.brush(c, |b| unsafe {
            gp::GdipFillEllipseI(self.g, b, x, y, d, d);
        })
    }
    fn outline(&self, q: R, rad: i32, c: u32) {
        self.pen(c, 1.65, |p| {
            self.path(q, rad, |path| unsafe {
                gp::GdipDrawPath(self.g, p, path);
            })
        });
    }
    pub fn image(&self, q: R, b: &Bitmap, rad: i32) {
        if q.w() <= 0 || q.h() <= 0 {
            return;
        }
        unsafe {
            let mut bmp = null_mut();
            // PixelFormat32bppARGB. The Vec storage stays alive until GdipDisposeImage.
            if gp::GdipCreateBitmapFromScan0(
                b.w,
                b.h,
                4 * b.w,
                0x26200a,
                b.pixels.as_ptr(),
                &mut bmp,
            ) != 0
            {
                return;
            }
            let k = (q.w() as f32 / b.w as f32).max(q.h() as f32 / b.h as f32);
            let (w, h) = (
                (k * b.w as f32).ceil() as i32,
                (k * b.h as f32).ceil() as i32,
            );
            self.path(q, rad, |path| {
                gp::GdipSetClipPath(self.g, path, gp::CombineModeReplace);
                gp::GdipSetInterpolationMode(self.g, gp::InterpolationModeBilinear);
                gp::GdipSetPixelOffsetMode(self.g, gp::PixelOffsetModeHalf);
                gp::GdipDrawImageRectI(
                    self.g,
                    bmp.cast(),
                    q.left + (q.w() - w) / 2,
                    q.top + (q.h() - h) / 2,
                    w,
                    h,
                );
                gp::GdipSetPixelOffsetMode(self.g, gp::PixelOffsetModeDefault);
                gp::GdipResetClip(self.g);
            });
            gp::GdipDisposeImage(bmp.cast());
        }
    }
    pub fn logo(&self, x: i32, y: i32) {
        let p = self.p;
        self.box_(r(x, y, 33, 33), 9, p.primary);
        self.outline(r(x + 6, y + 7, 21, 19), 4, p.on_primary);
        self.dot(x + 10, y + 11, 4, p.on_primary);
        self.lines(
            x,
            y,
            &[(7, 22), (12, 18), (16, 21), (22, 15), (27, 20)],
            p.on_primary,
            2.,
        );
    }
    fn lines(&self, x: i32, y: i32, data: &[(i32, i32)], c: u32, width: f32) {
        let points: Vec<_> = data
            .iter()
            .map(|(a, b)| gp::Point { X: x + a, Y: y + b })
            .collect();
        self.pen(c, width, |p| unsafe {
            gp::GdipDrawLinesI(self.g, p, points.as_ptr(), points.len() as i32);
        })
    }
    pub fn icon(&self, x: i32, y: i32, s: Icon, c: u32) {
        use Icon::*;
        let line = |data: &[(i32, i32)]| self.lines(x, y, data, c, 1.7);
        let draw = |a, b, w, h, rad| self.outline(r(x + a, y + b, w, h), rad, c);
        let arc = |a, b, w, start, sweep| {
            self.pen(c, 1.7, |p| unsafe {
                gp::GdipDrawArcI(self.g, p, x + a, y + b, w, w, start, sweep);
            })
        };
        match s {
            Folder | Add | Remove => {
                line(&[
                    (2, 15),
                    (2, 5),
                    (3, 4),
                    (8, 4),
                    (10, 6),
                    (17, 6),
                    (18, 7),
                    (18, 15),
                    (17, 16),
                    (3, 16),
                    (2, 15),
                ]);
                if s == Add || s == Remove {
                    line(&[(7, 11), (13, 11)]);
                    if s == Add {
                        line(&[(10, 8), (10, 14)]);
                    }
                }
            }
            Windows => {
                for a in [2, 11] {
                    for b in [2, 11] {
                        self.box_(r(x + a, y + b, 7, 7), 1, c);
                    }
                }
            }
            Next => {
                line(&[(4, 3), (13, 10), (4, 17), (4, 3)]);
                line(&[(16, 3), (16, 17)]);
            }
            Sync => {
                arc(3, 3, 14, -155., 120.);
                arc(3, 3, 14, 25., 120.);
                line(&[(16, 2), (16, 6), (12, 6)]);
                line(&[(4, 18), (4, 14), (8, 14)]);
            }
            Lock => {
                draw(3, 8, 14, 10, 2);
                arc(6, 2, 8, 180., 180.);
                line(&[(6, 6), (6, 8)]);
                line(&[(14, 6), (14, 8)]);
                line(&[(10, 12), (10, 14)]);
            }
            Sun => {
                arc(6, 6, 8, 0., 360.);
                for (a, b) in [
                    (0, 1),
                    (1, 0),
                    (0, -1),
                    (-1, 0),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                    (-1, -1),
                ] {
                    let k = if a * b == 0 { 7 } else { 5 };
                    line(&[
                        (10 + a * k, 10 + b * k),
                        (10 + a * (k + 2), 10 + b * (k + 2)),
                    ]);
                }
            }
            Moon => {
                arc(2, 2, 16, 16., 238.);
                line(&[(8, 2), (7, 6), (8, 9), (11, 12), (14, 13), (18, 12)]);
            }
            Play => {
                let pts = [
                    gp::Point { X: x + 5, Y: y + 3 },
                    gp::Point {
                        X: x + 17,
                        Y: y + 10,
                    },
                    gp::Point {
                        X: x + 5,
                        Y: y + 17,
                    },
                ];
                self.brush(c, |b| unsafe {
                    gp::GdipFillPolygonI(self.g, b, pts.as_ptr(), 3, gp::FillModeWinding);
                });
            }
            Stop => self.box_(r(x + 4, y + 4, 12, 12), 2, c),
            Monitor => {
                draw(2, 3, 16, 11, 2);
                line(&[(10, 15), (10, 17)]);
                line(&[(6, 17), (14, 17)]);
            }
            Power => {
                draw(1, 5, 16, 10, 2);
                line(&[(19, 9), (19, 11)]);
                self.box_(r(x + 4, y + 8, 8, 4), 1, c);
            }
            Journal => {
                draw(3, 2, 14, 16, 2);
                for b in [6, 10, 14] {
                    line(&[(7, b), (if b == 14 { 10 } else { 13 }, b)]);
                }
            }
            Left => line(&[(12, 5), (7, 10), (12, 15)]),
            Right => line(&[(8, 5), (13, 10), (8, 15)]),
            Back => {
                line(&[(9, 4), (3, 10), (9, 16)]);
                line(&[(3, 10), (17, 10)]);
            }
            Up => line(&[(5, 12), (10, 7), (15, 12)]),
            Down => line(&[(5, 8), (10, 13), (15, 8)]),
            Close => {
                line(&[(5, 5), (15, 15)]);
                line(&[(5, 15), (15, 5)]);
            }
            Check => line(&[(5, 10), (9, 14), (15, 6)]),
            Zoom => {
                for (a, b) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    line(&[
                        (10 + a * 3, 10 + b * 7),
                        (10 + a * 7, 10 + b * 7),
                        (10 + a * 7, 10 + b * 3),
                    ]);
                }
            }
            Photo => {
                draw(2, 3, 16, 14, 2);
                line(&[(3, 14), (7, 10), (10, 13), (14, 9), (18, 13)]);
                self.dot(x + 6, y + 6, 3, c);
            }
            Plus => {
                line(&[(4, 10), (16, 10)]);
                line(&[(10, 4), (10, 16)]);
            }
            Clock => {
                arc(2, 2, 16, 0., 360.);
                line(&[(10, 5), (10, 10), (13, 12)]);
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Windows,
    Next,
    Add,
    Folder,
    Remove,
    Sync,
    Lock,
    Sun,
    Moon,
    Play,
    Stop,
    Monitor,
    Power,
    Journal,
    Left,
    Right,
    Up,
    Down,
    Back,
    Close,
    Check,
    Zoom,
    Photo,
    Plus,
    Clock,
}
