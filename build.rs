// Embed the same photo glyph used in the app bar, including small taskbar sizes.
use std::{env, fs, path::PathBuf, process::Command};
fn pixel(x: f64, y: f64) -> (u32, u32) {
    // All coordinates refer to a 32-unit design grid.
    let distance = |dx: f64, dy: f64| {
        ((x - 16.).abs() - dx)
            .max(0.)
            .hypot(((y - 16.).abs() - dy).max(0.))
    };
    if distance(8., 8.) > 8. {
        return (0, 0);
    }
    let frame = distance(6., 5.);
    let peaks = if x < 12. {
        28. - x
    } else if x < 16. {
        x + 4.
    } else if x < 21. {
        36. - x
    } else {
        x - 6.
    };
    let mark = (2.9..5.).contains(&frame)
        || (x - 12.).hypot(y - 12.0) < 1.95
        || ((6.0..=26.0).contains(&x) && (y - peaks).abs() < 1.3);
    (if mark { 255 } else { 0 }, 255)
}
fn icon() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut bytes = Vec::new();
    for n in sizes {
        let start = bytes.len();
        for v in [40, n, 2 * n, 0x200001, 0, 4 * n * n, 0, 0, 0, 0] {
            bytes.extend(v.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let (mut fg, mut a) = (0, 0);
                for j in 0..4 {
                    for i in 0..4 {
                        let pos = |k| (k as f64 + 0.5) * 8. / n as f64;
                        let (v, alpha) = pixel(pos(4 * x + i), pos(4 * y + j));
                        fg += v;
                        a += alpha;
                    }
                }
                for c in [216u32, 138, 53] {
                    bytes.push((c + (255 - c) * fg / a.max(1)) as u8);
                }
                bytes.push((a / 16) as u8);
            }
        }
        bytes.resize(bytes.len() + (n.div_ceil(32) * 4 * n) as usize, 0);
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend(((bytes.len() - start) as u32).to_le_bytes());
        header.extend(((6 + 16 * sizes.len() + start) as u32).to_le_bytes());
    }
    header.extend(bytes);
    header
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("app.ico"), icon()).unwrap();
    fs::write(dir.join("app.rc"), "1 ICON \"app.ico\"\n").unwrap();
    let msvc = target.ends_with("msvc");
    let mut cmd = if msvc {
        Command::new("rc.exe")
    } else {
        let mut c = Command::new(env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres"
            } else {
                "x86_64-w64-mingw32-windres"
            }
            .to_string()
        }));
        if let Ok(cc) = env::var("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER") {
            if cc.contains("gcc") {
                c.arg(format!("--preprocessor={cc}"))
                    .args(["--preprocessor-arg=-E", "--preprocessor-arg=-xc"]);
            }
        }
        c
    };
    let out = if msvc { "app.res" } else { "app.o" };
    if msvc {
        cmd.args(["/nologo", "/fo", "app.res", "app.rc"]);
    } else {
        cmd.args(["-i", "app.rc", "-O", "coff", "-o", out]);
    }
    if cmd.current_dir(&dir).status().is_ok_and(|s| s.success()) {
        println!(
            "cargo:rustc-link-arg-bin=quietframe={}",
            dir.join(out).display()
        );
    } else {
        println!("cargo:warning=Windows resource compiler not found, using default icon");
    }
}
