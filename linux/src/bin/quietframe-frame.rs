use quietframe_omarchy::{player, Paths};

fn main() {
    let Ok(p) = Paths::find() else { return };
    match std::env::args().nth(1).as_deref() {
        Some("--prepare") => {
            if let Err(e) = player::prepare(&p) {
                p.log(&format!("{e:#}"));
            }
        }
        None => {
            let path = player::tick(&p).unwrap_or_else(|e| {
                p.log(&format!("{e:#}"));
                p.fallback
            });
            println!("{}", path.display());
        }
        _ => std::process::exit(2),
    }
}
