use std::{env, path::PathBuf, process::{Command, Stdio}};

//为各个 Windows 可执行文件嵌入同一图标和工作区版本。
pub fn main() {
    println!("cargo:rerun-if-changed=../../assets/seric.rc");
    println!("cargo:rerun-if-changed=../../assets/seric.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let compiler = ["x86_64-w64-mingw32-windres", "llvm-windres", "windres"].into_iter()
        .find(|name| Command::new(name).arg("--version").stdout(Stdio::null())
            .status().is_ok_and(|s| s.success()))
        .expect("请将 LLVM-MinGW 的 windres 加入 PATH");
    let assets = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../../assets");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let bins: &[&str] = if env::var("CARGO_PKG_NAME").as_deref() == Ok("seric-editor") {
        &["seric-editor", "seric-plugin-host"]
    } else { &["seric"] };
    let template = std::fs::read_to_string(assets.join("seric.rc")).expect("读取 Windows 资源模板失败");
    for bin in bins {
        let obj = out.join(format!("{bin}.res.o"));
        let rc = out.join(format!("{bin}.rc"));
        let content = template.replace("SERIC_VERSION_PARTS", &format!("{},0", version.replace('.', ",")))
            .replace("SERIC_VERSION", &format!("\"{version}\""))
            .replace("SERIC_BINARY", &format!("\"{bin}\""))
            .replace("SERIC_FILENAME", &format!("\"{bin}.exe\""));
        std::fs::write(&rc, content).expect("写入 Windows 资源文件失败");
        let status = Command::new(compiler).arg("-I").arg(&assets).arg("-i").arg(rc)
            .args(["-O", "coff", "-o"]).arg(&obj)
            .status().expect("无法运行 Windows 资源编译器");
        assert!(status.success(), "编译 {bin} 的 Windows 图标和版本资源失败");
        println!("cargo:rustc-link-arg-bin={bin}={}", obj.display());
    }
}
