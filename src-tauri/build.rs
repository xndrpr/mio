use std::path::Path;

fn main() {
    // Prefer the prebuilt libmpv from scripts/fetch-libmpv.sh (built for macOS 12+);
    // fall back to Homebrew's (only runs on the macOS it was built for).
    let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("libmpv");
    println!("cargo:rerun-if-changed=libmpv");
    if local.join("libmpv.2.dylib").exists() {
        println!("cargo:rustc-link-search=native={}", local.display());
        // Bundled app: Contents/Frameworks.
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        // Dev builds load straight from src-tauri/libmpv; keep that path out of releases.
        if std::env::var("PROFILE").as_deref() == Ok("debug") {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", local.display());
        }
    } else {
        println!("cargo:rustc-link-search=native=/opt/homebrew/lib");
    }
    println!("cargo:rustc-link-lib=framework=OpenGL");
    tauri_build::build()
}
