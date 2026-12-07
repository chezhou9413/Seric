//桌面安装资源与用户可写目录分别定位，支持从 Finder、桌面快捷方式和终端启动。
use std::path::{Path, PathBuf};

//从应用包或便携目录寻找随程序提供的资源，源码运行时可从工程目录读取。
fn bundled_dir(name: &str) -> PathBuf {
    let cwd = PathBuf::from(name);
    #[cfg(windows)]
    if cwd.is_dir() {
        return cwd;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin) = exe.parent()
    {
        #[cfg(target_os = "macos")]
        if bin.ends_with("Contents/MacOS") {
            return bin.join("../Resources").join(name);
        }
        let beside = bin.join(name);
        if beside.is_dir() {
            return beside;
        }
        if let Some(root) = bin.ancestors().find(|p| p.join("Cargo.toml").is_file())
            && root.join(name).is_dir()
        {
            return root.join(name);
        }
    }
    cwd
}

//Unix 桌面的用户数据遵循 XDG 或 macOS Application Support 布局。
#[cfg(not(windows))]
fn user_root(config: bool) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        let _ = config;
        home.join("Library/Application Support/Seric")
    }
    #[cfg(not(target_os = "macos"))]
    {
        let (key, default) = if config { ("XDG_CONFIG_HOME", ".config") } else { ("XDG_DATA_HOME", ".local/share") };
        std::env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(default)).join("seric")
    }
}

//保存自定义插件、教程、语言和工程时使用可写位置。
pub fn user_dir(name: &str) -> PathBuf {
    #[cfg(windows)]
    { bundled_dir(name) }
    #[cfg(not(windows))]
    { user_root(false).join(name) }
}

//Windows 便携版沿用原配置路径，其他桌面从用户配置目录读取设置。
pub fn config_path() -> PathBuf {
    #[cfg(windows)]
    { PathBuf::from("seric_config.json") }
    #[cfg(not(windows))]
    { user_root(true).join("seric_config.json") }
}

//先读取随包资源，再读取用户添加的同类文件。
pub fn resource_dirs(name: &str) -> Vec<PathBuf> {
    let bundled = bundled_dir(name);
    let user = user_dir(name);
    if user == bundled { vec![bundled] } else { vec![bundled, user] }
}

//首次启动可以没有用户目录，其他读取错误交给对应面板展示。
pub fn resource_files(name: &str, errors: &mut Vec<String>) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in resource_dirs(name) {
        match std::fs::read_dir(&dir) {
            Ok(entries) => {
                let start = files.len();
                for entry in entries {
                    match entry {
                        Ok(entry) => files.push(entry.path()),
                        Err(e) => errors.push(format!("读取 {} 失败：{e}", dir.display())),
                    }
                }
                files[start..].sort();
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => errors.push(format!("读取 {} 失败：{e}", dir.display())),
        }
    }
    files
}

//在系统文件管理器中打开目录。
pub fn open_folder(dir: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program).arg(dir).spawn().map(|_| ())
}

//在系统默认浏览器中打开安全的 HTTP/HTTPS 链接。
pub fn open_url(url: &str) -> std::io::Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "仅支持打开 http/https 链接",
        ));
    }
    #[cfg(windows)]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program).arg(url).spawn().map(|_| ())
}
