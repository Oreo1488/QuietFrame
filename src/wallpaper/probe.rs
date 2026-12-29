//! Opt-in, brief visual check. Only sample points that belong to Explorer's
//! desktop, never save an image, colors, window names or file paths.
use super::{active_desktop, log};
use std::{ptr::null_mut, sync::mpsc, thread, time::Duration};
use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

type Sample = [Option<u32>; 12];

fn sample() -> Sample {
    let mut out = [None; 12];
    unsafe {
        let shell = GetShellWindow();
        let mut pid = 0;
        if shell.is_null() || GetWindowThreadProcessId(shell, &mut pid) == 0 {
            return out;
        }
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return out;
        }
        for (i, point) in out.iter_mut().enumerate() {
            let x = w * (i as i32 % 4 + 1) / 5;
            let y = h * (i as i32 / 4 + 1) / 4;
            let root = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
            let mut owner = 0;
            if root.is_null() || GetWindowThreadProcessId(root, &mut owner) == 0 || owner != pid {
                continue;
            }
            let mut name = [0u16; 24];
            let len = GetClassNameW(root, name.as_mut_ptr(), name.len() as i32);
            if root != shell
                && !name[..len as usize]
                    .iter()
                    .copied()
                    .eq("WorkerW".encode_utf16())
            {
                continue;
            }
            let rgb = GetPixel(dc, x, y);
            if rgb != CLR_INVALID {
                *point = Some(rgb);
            }
        }
        ReleaseDC(null_mut(), dc);
    }
    out
}

#[derive(Default)]
struct Counts {
    checks: usize,
    changes: usize,
}
impl Counts {
    fn compare(&mut self, prev: &Sample, now: &Sample) {
        let mut visible = 0;
        let mut changed = 0;
        for (a, b) in prev.iter().zip(now) {
            if let (Some(a), Some(b)) = (a, b) {
                visible += 1;
                if (0..3).any(|i| ((a >> (i * 8)) as u8).abs_diff((b >> (i * 8)) as u8) >= 3) {
                    changed += 1;
                }
            }
        }
        if visible >= 3 {
            self.checks += 1;
            if changed >= 2 {
                self.changes += 1;
            }
        }
    }
}

pub struct Probe {
    stop: mpsc::Sender<()>,
    thread: thread::JoinHandle<Counts>,
}
impl Probe {
    pub fn start() -> Self {
        let mut previous = sample();
        let (stop, rx) = mpsc::channel();
        let thread = thread::spawn(move || {
            let mut counts = Counts::default();
            for _ in 0..65 {
                if !matches!(
                    rx.recv_timeout(Duration::from_millis(45)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) || !active_desktop()
                {
                    break;
                }
                let next = sample();
                counts.compare(&previous, &next);
                previous = next;
            }
            counts
        });
        Self { stop, thread }
    }
    pub fn finish(self, label: &str) {
        let _ = self.stop.send(());
        let counts = self.thread.join().unwrap_or_default();
        let msg = if counts.checks < 8 {
            "мало видимых точек, сверните другие окна"
        } else if counts.changes >= 4 {
            "видно несколько этапов"
        } else if counts.changes == 0 {
            "изменений не обнаружено"
        } else {
            "мало этапов, возможна резкая смена"
        };
        log(&format!(
            "Тест • {label} • {msg} • изменений {} из {}",
            counts.changes, counts.checks
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_occlusion_and_one_moving_point() {
        let a = [Some(0x203040); 12];
        let mut b = a;
        let mut c = Counts::default();
        c.compare(&a, &[None; 12]);
        b[0] = Some(0xe03040);
        c.compare(&a, &b);
        assert_eq!((c.checks, c.changes), (1, 0));
        b[7] = Some(0x204440);
        c.compare(&a, &b);
        assert_eq!((c.checks, c.changes), (2, 1));
    }
}
