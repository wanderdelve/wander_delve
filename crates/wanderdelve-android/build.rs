//! What the library needs of the linker on Android.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    // meshopt is C++, and asks for the runtime other Linuxes have. Android's libstdc++ is only a
    // stub, so the NDK's own runtime goes in the library.
    println!("cargo:rustc-link-arg=-lc++_static");
    println!("cargo:rustc-link-arg=-lc++abi");
    // Anything missing fails the build here, rather than the app as it opens.
    println!("cargo:rustc-link-arg=-Wl,-z,defs");
}
