use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=web");
    println!("cargo:rerun-if-changed=web/index.html");
    println!("cargo:rerun-if-changed=web/server.rb");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
    // OUT_DIR = target/<profile>/build/<pkg>/<hash>/out; the CLI looks for <exe dir>/web.
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let profile_name = std::env::var("PROFILE").unwrap_or_default();
    let Some(profile) = out
        .ancestors()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some(profile_name.as_str()))
    else {
        return;
    };
    let dst = profile.join("web");
    let _ = std::fs::create_dir_all(&dst);
    for name in ["index.html", "server.rb"] {
        let f = src.join(name);
        if f.is_file() {
            let _ = std::fs::copy(&f, dst.join(name));
        }
    }
}
