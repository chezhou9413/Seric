//让引擎插件按库名加载旁边的原生运行时，分发时可以移动整个目录。
fn main() {
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libseric_ffi.so"),
        Ok("macos") => println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libseric_ffi.dylib"),
        _ => {}
    }
}
