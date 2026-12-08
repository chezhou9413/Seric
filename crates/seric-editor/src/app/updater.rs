// 基于 GitHub Git 仓库 Releases 的后台自动更新器（检查、下载、SHA-256 校验、解压与重启替换）

use super::updater_crypto;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

// 远程 Git 仓库最新发行版元数据
#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub repo_slug: String,
    pub version: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size: u64,
    pub sha256_url: Option<String>,
    pub asset_digest_sha256: Option<String>,
}

// 更新状态机阶段
#[derive(Debug)]
pub enum UpdatePhase {
    Idle,
    Checking,
    UpToDate { latest_version: String },
    Available(ReleaseInfo),
    Downloading { info: ReleaseInfo, stage: String },
    ReadyToRestart {
        info: ReleaseInfo,
        staged_root: PathBuf,
        staging_dir: tempfile::TempDir,
    },
    Error(String),
}

enum UpdateEvent {
    CheckDone {
        manual: bool,
        result: Result<ReleaseInfo, String>,
    },
    StageProgress(String),
    DownloadDone {
        info: ReleaseInfo,
        result: Result<(PathBuf, tempfile::TempDir), String>,
    },
}

// 后台更新任务控制器
pub struct UpdateManager {
    pub phase: UpdatePhase,
    pub show_modal: bool,
    rx: Option<Receiver<UpdateEvent>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    download_worker: Option<std::thread::JoinHandle<()>>,
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            show_modal: false,
            rx: None,
            cancel_flag: None,
            download_worker: None,
        }
    }
}

impl Drop for UpdateManager {
    //退出编辑器时先停止传输，让下载线程回收自己的临时目录。
    fn drop(&mut self) {
        self.cancel_download();
        self.rx = None;
        if let Some(worker) = self.download_worker.take() {
            let _ = worker.join();
        }
    }
}

impl UpdateManager {
    // 当前是否有正在运行的后台检查或下载任务
    pub fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading { .. }
        )
    }

    // 返回已发现待安装的版本号（供顶栏柔和徽章提示）
    pub fn available_version(&self) -> Option<&str> {
        match &self.phase {
            UpdatePhase::Available(info) | UpdatePhase::ReadyToRestart { info, .. } => {
                Some(&info.version)
            }
            _ => None,
        }
    }

    // 启动后台版本检查（manual=false 时静默检查，发现未跳过的新版本再弹窗提示）
    pub fn start_check(&mut self, repo_url: &str, manual: bool) {
        if self.is_busy() {
            return;
        }
        let repo = repo_url.trim().to_string();
        let (tx, rx) = mpsc::channel();
        self.phase = UpdatePhase::Checking;
        self.rx = Some(rx);
        self.cancel_flag = None;
        if manual {
            self.show_modal = true;
        }
        std::thread::spawn(move || {
            let result = fetch_latest_release(&repo);
            let _ = tx.send(UpdateEvent::CheckDone { manual, result });
        });
    }

    // 用户确认后启动后台下载、SHA-256 校验与安全解压
    pub fn start_download(&mut self, info: ReleaseInfo) {
        if self.is_busy() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        self.phase = UpdatePhase::Downloading {
            info: info.clone(),
            stage: "正在下载更新包...".to_string(),
        };
        self.rx = Some(rx);
        self.cancel_flag = Some(cancel);
        self.download_worker = Some(std::thread::spawn(move || {
            let result = download_and_stage_update(&info, &cancel_worker, |msg| {
                let _ = tx.send(UpdateEvent::StageProgress(msg.to_string()));
            });
            let _ = tx.send(UpdateEvent::DownloadDone { info, result });
        }));
    }

    //传输进程退出后，由完成事件将界面退回可下载状态。
    pub fn cancel_download(&mut self) {
        if let Some(flag) = &self.cancel_flag {
            flag.store(true, Ordering::SeqCst);
        }
    }

    //更新进程启动后接管临时目录，其他退出路径由 TempDir 回收。
    pub fn apply_staged(&mut self) -> Result<(), String> {
        match std::mem::replace(&mut self.phase, UpdatePhase::Idle) {
            UpdatePhase::ReadyToRestart { staged_root, staging_dir, .. } => {
                launch_staged_update_and_prepare_exit(&staged_root, staging_dir.path())?;
                let _ = staging_dir.keep();
                Ok(())
            }
            phase => {
                self.phase = phase;
                Err("当前没有已就绪的更新包".to_string())
            }
        }
    }

    // 每帧非阻塞轮询后台事件，返回需要汇报到状态栏的可选消息
    pub fn poll(&mut self, skipped_version: &str) -> Option<String> {
        let rx = self.rx.as_ref()?;
        let mut status = None;
        let mut done = false;
        while let Ok(ev) = rx.try_recv() {
            match ev {
                UpdateEvent::CheckDone { manual, result } => {
                    done = true;
                    match result {
                        Ok(info) => {
                            let current = env!("CARGO_PKG_VERSION");
                            if is_newer_version(current, &info.version) {
                                let skipped = !manual
                                    && !skipped_version.is_empty()
                                    && skipped_version.trim_start_matches(['v', 'V'])
                                        == info.version;
                                status = Some(format!(
                                    "发现新版本 v{}（当前 v{current}）",
                                    info.version
                                ));
                                self.phase = UpdatePhase::Available(info);
                                if !skipped {
                                    self.show_modal = true;
                                }
                            } else {
                                let latest = info.version;
                                self.phase = UpdatePhase::UpToDate {
                                    latest_version: latest.clone(),
                                };
                                if manual {
                                    status = Some(format!("当前已是最新版本（v{current}）"));
                                }
                            }
                        }
                        Err(err) => {
                            if manual {
                                status = Some(format!("检查更新失败：{err}"));
                            }
                            self.phase = UpdatePhase::Error(err);
                        }
                    }
                }
                UpdateEvent::StageProgress(stage) => {
                    if let UpdatePhase::Downloading { stage: current, .. } = &mut self.phase {
                        *current = stage;
                    }
                }
                UpdateEvent::DownloadDone { info, result } => {
                    done = true;
                    if self
                        .cancel_flag
                        .as_ref()
                        .is_some_and(|f| f.load(Ordering::SeqCst))
                    {
                        self.phase = UpdatePhase::Available(info);
                        continue;
                    }
                    match result {
                        Ok((staged_root, staging_dir)) => {
                            status = Some(format!("v{} 已下载校验就绪，点击重启完成更新", info.version));
                            self.phase = UpdatePhase::ReadyToRestart {
                                info,
                                staged_root,
                                staging_dir,
                            };
                            self.show_modal = true;
                        }
                        Err(err) => {
                            status = Some(format!("下载更新失败：{err}"));
                            self.phase = UpdatePhase::Error(err);
                            self.show_modal = true;
                        }
                    }
                }
            }
        }
        if done {
            self.rx = None;
            self.cancel_flag = None;
            self.download_worker = None;
        }
        status
    }
}

// 解析 GitHub Git 仓库地址（支持 HTTPS、SSH、.git 后缀与 owner/repo 简写）
pub fn parse_github_repo(input: &str) -> Result<(String, String), String> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("更新源仓库地址不能为空".to_string());
    }
    let rest = if let Some(s) = trimmed.strip_prefix("https://github.com/") {
        s
    } else if let Some(s) = trimmed.strip_prefix("http://github.com/") {
        s
    } else if let Some(s) = trimmed.strip_prefix("git@github.com:") {
        s
    } else if let Some(s) = trimmed.strip_prefix("github.com/") {
        s
    } else if trimmed.contains("://") || trimmed.contains('@') {
        return Err("当前仅支持 GitHub 仓库地址（例如 https://github.com/owner/repo）".to_string());
    } else {
        trimmed
    };

    let mut parts = rest.split('/').filter(|p| !p.is_empty());
    let owner = parts
        .next()
        .ok_or_else(|| "仓库地址缺少用户名或组织名".to_string())?;
    let raw_repo = parts
        .next()
        .ok_or_else(|| "仓库地址缺少仓库名称".to_string())?;
    let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);

    let valid = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !valid(owner) || !valid(repo) {
        return Err(format!("仓库名称格式无效: {owner}/{repo}"));
    }
    Ok((owner.to_string(), repo.to_string()))
}

// 解析语义化版本号（兼容 v 前缀与预发布后缀）
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, String)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let clean = clean.split('+').next().unwrap_or(clean);
    let (core, pre) = match clean.split_once('-') {
        Some((c, p)) => (c, p.to_string()),
        None => (clean, String::new()),
    };
    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next()?.parse::<u64>().ok()?;
    let patch = match nums.next() {
        Some(p) => p.parse::<u64>().ok()?,
        None => 0,
    };
    if nums.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre))
}

// 比较候选版本是否严格高于当前版本
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_semver(current), parse_semver(candidate)) else {
        return false;
    };
    match (cand.0, cand.1, cand.2).cmp(&(cur.0, cur.1, cur.2)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (cur.3.is_empty(), cand.3.is_empty()) {
            (false, true) => true,
            (true, false) => false,
            (true, true) => false,
            (false, false) => cand.3 > cur.3,
        },
    }
}

// 判断当前是否运行在源码开发构建目录（Cargo target/），避免误覆盖开发构建产物
pub fn is_dev_source_build() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return true;
    };
    let Some(parent) = exe.parent() else {
        return true;
    };
    let in_target = parent
        .ancestors()
        .any(|p| p.file_name().and_then(|n| n.to_str()) == Some("target"));
    let has_cargo = parent.ancestors().any(|p| p.join("Cargo.toml").is_file());
    in_target && has_cargo
}

// 解析 .sha256 文本文件或 API digest 中的 64 位十六进制摘要
pub fn parse_sha256_text(text: &str) -> Option<String> {
    let token = text
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(text.trim())
        .split_whitespace()
        .next()?;
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

#[derive(Deserialize)]
struct GitHubReleaseResp {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn platform_asset_suffixes() -> &'static [&'static str] {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        &["windows-x64.zip"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        &["linux-x86_64.tar.gz"]
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        &["macos-arm64.zip", "macos-universal.zip"]
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        &["macos-x86_64.zip", "macos-universal.zip"]
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
    )))]
    {
        &[]
    }
}

fn configure_hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
}

fn curl_binary() -> &'static str {
    #[cfg(windows)]
    {
        "curl.exe"
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn fetch_latest_release(repo_url: &str) -> Result<ReleaseInfo, String> {
    let (owner, repo) = parse_github_repo(repo_url)?;
    let api_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let ua = format!("Seric-Editor/{}", env!("CARGO_PKG_VERSION"));

    let mut cmd = Command::new(curl_binary());
    configure_hidden(&mut cmd);
    let output = cmd
        .args([
            "--silent",
            "--show-error",
            "--location",
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            "-w",
            "\n%{http_code}",
            &api_url,
        ])
        .output()
        .map_err(|e| format!("无法调用系统 curl 检查更新: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "网络请求失败，请检查网络连接".to_string()
        } else {
            format!("连接 GitHub 失败: {stderr}")
        });
    }

    let raw = String::from_utf8_lossy(&output.stdout);
    let (body, code_str) = raw
        .rsplit_once('\n')
        .ok_or_else(|| "GitHub 响应格式异常".to_string())?;
    let code = code_str.trim().parse::<u16>().unwrap_or(0);
    match code {
        200 => {}
        404 => return Err(format!("仓库 {owner}/{repo} 尚未发布任何 Release")),
        403 | 429 => return Err("GitHub API 触发频率限制，请稍后再试".to_string()),
        _ => return Err(format!("GitHub API 返回 HTTP {code}")),
    }

    let parsed: GitHubReleaseResp =
        serde_json::from_str(body).map_err(|e| format!("解析 Release 元数据失败: {e}"))?;
    let version = parsed.tag_name.trim_start_matches(['v', 'V']).to_string();
    if parse_semver(&version).is_none() {
        return Err(format!("最新标签 {} 不是有效的语义化版本号", parsed.tag_name));
    }

    let suffixes = platform_asset_suffixes();
    let matched = suffixes.iter().find_map(|sfx| {
        parsed.assets.iter().find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(sfx) && !lower.ends_with(".sha256")
        })
    });
    let sha256_url = matched.and_then(|asset| {
        let want = format!("{}.sha256", asset.name);
        parsed
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&want))
            .map(|a| a.browser_download_url.clone())
    });

    let title = if parsed.name.trim().is_empty() {
        format!("Seric v{version}")
    } else {
        parsed.name
    };
    Ok(ReleaseInfo {
        repo_slug: format!("{owner}/{repo}"),
        version,
        title,
        notes: parsed.body,
        published_at: parsed.published_at,
        html_url: parsed.html_url,
        asset_name: matched.map(|a| a.name.clone()),
        download_url: matched.map(|a| a.browser_download_url.clone()),
        asset_size: matched.map(|a| a.size).unwrap_or(0),
        sha256_url,
        asset_digest_sha256: matched
            .and_then(|a| a.digest.as_deref())
            .and_then(parse_sha256_text),
    })
}

fn download_and_stage_update(
    info: &ReleaseInfo,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(&str),
) -> Result<(PathBuf, tempfile::TempDir), String> {
    let url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "该版本未提供当前系统平台的发行包，请前往 GitHub 发布页手动获取".to_string())?;
    if !url.starts_with("https://") {
        return Err("拒绝下载非 HTTPS 的更新包链接".to_string());
    }
    let staging_dir = tempfile::Builder::new().prefix("seric-update-").tempdir()
        .map_err(|e| format!("创建临时更新目录失败: {e}"))?;
    let extract_dir = staging_dir.path().join("extracted");
    std::fs::create_dir(&extract_dir).map_err(|e| format!("创建解压目录失败: {e}"))?;

    let archive_path = staging_dir.path().join(if cfg!(target_os = "linux") { "package.tar.gz" } else { "package.zip" });
    on_progress("正在下载更新包...");
    download_file_curl(url, &archive_path, cancel)?;
    if cancel.load(Ordering::SeqCst) {
        return Err("已取消更新".to_string());
    }

    on_progress("正在校验 SHA-256 完整性...");
    let expected_hash = if let Some(sha_url) = info.sha256_url.as_deref() {
        if !sha_url.starts_with("https://") {
            return Err("拒绝下载非 HTTPS 的校验文件".to_string());
        }
        let sha_path = staging_dir.path().join("package.sha256");
        download_file_curl(sha_url, &sha_path, cancel)?;
        let txt = std::fs::read_to_string(&sha_path)
            .map_err(|e| format!("读取 .sha256 校验文件失败: {e}"))?;
        parse_sha256_text(&txt)
            .ok_or_else(|| "下载的 .sha256 校验文件格式无效".to_string())?
    } else if let Some(digest) = info.asset_digest_sha256.clone() {
        digest
    } else {
        return Err("远程发行包未提供 SHA-256 校验值，出于安全已中止自动更新".to_string());
    };

    let actual_hash = updater_crypto::sha256_file(&archive_path)?;
    if actual_hash != expected_hash {
        return Err(format!(
            "安装包 SHA-256 校验不匹配（预期 {}...，实际 {}...）",
            &expected_hash[..12],
            &actual_hash[..12]
        ));
    }
    if cancel.load(Ordering::SeqCst) {
        return Err("已取消更新".to_string());
    }

    on_progress("正在校验并解压更新包...");
    verify_and_extract_archive(&archive_path, &extract_dir)?;
    let staged_root = locate_staged_root(&extract_dir)?;
    Ok((staged_root, staging_dir))
}

//在工作线程中等待下载，取消时立即停止 curl 并回收子进程。
fn download_file_curl(url: &str, dst: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let ua = format!("Seric-Editor/{}", env!("CARGO_PKG_VERSION"));
    let mut cmd = Command::new(curl_binary());
    configure_hidden(&mut cmd);
    let mut child = cmd
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--connect-timeout",
            "15",
            "--max-time",
            "600",
            "-H",
            &format!("User-Agent: {ua}"),
            "-o",
        ])
        .arg(dst)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法执行 curl 下载文件: {e}"))?;
    while child.try_wait().map_err(|e| format!("获取下载进度失败: {e}"))?.is_none() {
        if cancel.load(Ordering::SeqCst) {
            child.kill().map_err(|e| format!("停止下载失败: {e}"))?;
            child.wait().map_err(|e| format!("等待下载进程退出失败: {e}"))?;
            return Err("已取消更新".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let output = child.wait_with_output().map_err(|e| format!("获取下载结果失败: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "文件下载中断或失败".to_string()
        } else {
            format!("下载失败: {stderr}")
        });
    }
    Ok(())
}

fn tar_binary() -> &'static str {
    #[cfg(windows)]
    {
        "tar.exe"
    }
    #[cfg(not(windows))]
    {
        "tar"
    }
}

//从系统归档工具读取文件清单或详细类型，解压前逐项核对。
fn list_archive(archive: &Path, flag: &str) -> Result<String, String> {
    let mut list_cmd = Command::new(tar_binary());
    configure_hidden(&mut list_cmd);
    let list_out = list_cmd
        .arg(flag)
        .arg(archive)
        .output()
        .map_err(|e| format!("无法调用系统 tar 检查归档: {e}"))?;
    if !list_out.status.success() {
        let err = String::from_utf8_lossy(&list_out.stderr).trim().to_string();
        return Err(format!("读取压缩包目录失败: {err}"));
    }
    Ok(String::from_utf8_lossy(&list_out.stdout).into_owned())
}

//发行包只需要普通文件和目录，拒绝跨目录路径或链接条目。
fn verify_and_extract_archive(archive: &Path, extract_dir: &Path) -> Result<(), String> {
    for entry in list_archive(archive, "-tf")?.lines() {
        let line = entry.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('/')
            || line.starts_with('\\')
            || line.contains(':')
            || line.split(['/', '\\']).any(|seg| seg == "..")
        {
            return Err(format!("压缩包含不安全路径条目: {line}"));
        }
    }
    for entry in list_archive(archive, "-tvf")?.lines() {
        if !entry.starts_with(['-', 'd']) {
            return Err(format!("更新包含非常规归档条目: {entry}"));
        }
    }

    let mut ext_cmd = Command::new(tar_binary());
    configure_hidden(&mut ext_cmd);
    let ext_out = ext_cmd
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(extract_dir)
        .output()
        .map_err(|e| format!("无法调用系统 tar 解压更新包: {e}"))?;
    if !ext_out.status.success() {
        let err = String::from_utf8_lossy(&ext_out.stderr).trim().to_string();
        return Err(format!("解压更新包失败: {err}"));
    }
    Ok(())
}

fn locate_staged_root(extract_dir: &Path) -> Result<PathBuf, String> {
    let exe_name = if cfg!(windows) {
        "seric-editor.exe"
    } else {
        "seric-editor"
    };
    if extract_dir.join(exe_name).is_file() {
        return Ok(extract_dir.to_path_buf());
    }
    let entries = std::fs::read_dir(extract_dir)
        .map_err(|e| format!("读取解压目录失败: {e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() && p.join(exe_name).is_file() {
            return Ok(p);
        }
    }
    Err(format!("解压后的更新包中未找到 {exe_name}"))
}

// 启动独立后台替换脚本：等待当前进程退出后覆盖安装目录并重新启动新版编辑器
fn launch_staged_update_and_prepare_exit(
    staged_root: &Path,
    staging_dir: &Path,
) -> Result<(), String> {
    if is_dev_source_build() {
        return Err("当前运行在源码开发构建目录中，无法原地覆盖；请使用发行版安装目录执行自动更新，或从 GitHub 发布页手动获取".to_string());
    }
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "无法解析安装目录".to_string())?;
    let pid = std::process::id().to_string();

    #[cfg(windows)]
    {
        let script_path = staging_dir.join("apply_update.ps1");
        let script = r#"$ErrorActionPreference = 'Stop'
$pidToWait = [int]$env:SERIC_UPDATE_PID
$src = $env:SERIC_UPDATE_SRC
$dst = $env:SERIC_UPDATE_DST
$exe = $env:SERIC_UPDATE_EXE
try {
    for ($i = 0; $i -lt 100; $i++) {
        if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) { break }
        Start-Sleep -Milliseconds 200
    }
    if (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue) { throw 'Editor is still running' }
    Get-ChildItem -LiteralPath $src -Force | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination $dst -Recurse -Force
    }
    Start-Process -FilePath $exe -WorkingDirectory $dst
} finally {
    Remove-Item -LiteralPath $PSScriptRoot -Recurse -Force
}
"#;
        std::fs::write(&script_path, script)
            .map_err(|e| format!("写入更新脚本失败: {e}"))?;
        let mut cmd = Command::new("powershell.exe");
        configure_hidden(&mut cmd);
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script_path)
        .env("SERIC_UPDATE_PID", &pid)
        .env("SERIC_UPDATE_SRC", staged_root)
        .env("SERIC_UPDATE_DST", install_dir)
        .env("SERIC_UPDATE_EXE", &current_exe)
        .spawn()
        .map_err(|e| format!("启动自动更新脚本失败: {e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let script_path = staging_dir.join("apply_update.sh");
        let script = r#"#!/bin/sh
set -e
trap 'rm -rf -- "$SERIC_UPDATE_STAGE"' EXIT
i=0
while [ "$i" -lt 100 ]; do
    kill -0 "$SERIC_UPDATE_PID" 2>/dev/null || break
    sleep 0.2
    i=$((i + 1))
done
if kill -0 "$SERIC_UPDATE_PID" 2>/dev/null; then exit 1; fi
cp -a "$SERIC_UPDATE_SRC/." "$SERIC_UPDATE_DST/"
chmod +x "$SERIC_UPDATE_EXE" 2>/dev/null || true
nohup "$SERIC_UPDATE_EXE" >/dev/null 2>&1 &
"#;
        std::fs::write(&script_path, script)
            .map_err(|e| format!("写入更新脚本失败: {e}"))?;
        Command::new("sh")
            .arg(&script_path)
            .env("SERIC_UPDATE_PID", &pid)
            .env("SERIC_UPDATE_SRC", staged_root)
            .env("SERIC_UPDATE_DST", install_dir)
            .env("SERIC_UPDATE_EXE", &current_exe)
            .env("SERIC_UPDATE_STAGE", staging_dir)
            .spawn()
            .map_err(|e| format!("启动自动更新脚本失败: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_various_github_repo_formats() {
        assert_eq!(
            parse_github_repo("https://github.com/chezhou9413/Seric").unwrap(),
            ("chezhou9413".to_string(), "Seric".to_string())
        );
        assert_eq!(
            parse_github_repo("https://github.com/chezhou9413/Seric.git").unwrap(),
            ("chezhou9413".to_string(), "Seric".to_string())
        );
        assert_eq!(
            parse_github_repo("git@github.com:chezhou9413/Seric.git").unwrap(),
            ("chezhou9413".to_string(), "Seric".to_string())
        );
        assert_eq!(
            parse_github_repo("chezhou9413/Seric/").unwrap(),
            ("chezhou9413".to_string(), "Seric".to_string())
        );
        assert!(parse_github_repo("https://example.com/a/b").is_err());
        assert!(parse_github_repo("").is_err());
    }

    #[test]
    fn compares_semver_tags_accurately() {
        assert!(is_newer_version("0.0.1", "v0.0.2"));
        assert!(is_newer_version("0.0.2", "v0.0.10"));
        assert!(is_newer_version("0.0.9", "0.1.0"));
        assert!(is_newer_version("0.1.0-beta.1", "0.1.0"));
        assert!(!is_newer_version("0.0.1", "v0.0.1"));
        assert!(!is_newer_version("0.1.0", "v0.0.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0-rc.1"));
    }

    #[test]
    fn parses_sha256_file_and_digest() {
        let hex = "7f2434ab410b2f35053f4ee92f3fd94df55e94ea418b33af1ff395e0ff26af74";
        assert_eq!(
            parse_sha256_text(&format!("{hex}  Seric-0.0.1-windows-x64.zip\n")).as_deref(),
            Some(hex)
        );
        assert_eq!(
            parse_sha256_text(&format!("sha256:{}", hex.to_ascii_uppercase())).as_deref(),
            Some(hex)
        );
        assert_eq!(parse_sha256_text("not-a-hash"), None);
    }
}
