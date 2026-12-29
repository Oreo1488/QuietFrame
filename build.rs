use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    fs::copy("app.manifest", dir.join("app.manifest")).unwrap();
    fs::copy("app.ico", dir.join("app.ico")).unwrap();
    fs::write(
        dir.join("app.rc"),
        r#"1 ICON "app.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION 1,0,0,2
PRODUCTVERSION 1,0,0,2
FILEFLAGS 2
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductName", "QuietFrame"
   VALUE "FileDescription", "QuietFrame"
   VALUE "FileVersion", "1.0.0-beta.1+fix.1"
   VALUE "ProductVersion", "1.0.0-beta.1+fix.1"
   VALUE "OriginalFilename", "QuietFrame.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,
    )
    .unwrap();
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
        println!("cargo:rustc-link-arg-bin=quietframe=/MANIFEST:NO");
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
