fn main() {
    // libmpv from Homebrew (bundled into the .app later).
    println!("cargo:rustc-link-search=native=/opt/homebrew/lib");
    println!("cargo:rustc-link-lib=framework=OpenGL");
    tauri_build::build()
}
