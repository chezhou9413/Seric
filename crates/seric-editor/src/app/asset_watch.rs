//按修改时间监听当前工程外部贴图，手动刷新和自动刷新共用加载入口。
use super::{AppScreen, SericApp};
use eframe::egui;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

const POLL_INTERVAL: Duration = Duration::from_millis(1200);

//记录上次检查时间，区分尚未检查和已发现缺失的贴图。
#[derive(Default)]
pub struct AssetWatchState {
    last_poll: Option<Instant>,
    mtimes: HashMap<u32, Option<SystemTime>>,
}

impl AssetWatchState {
    //切换工程时丢弃旧贴图的时间戳。
    pub fn reset(&mut self) {
        self.mtimes.clear();
        self.last_poll = None;
    }
}

//即使编辑器空闲也按轮询周期唤醒，其他重绘无需重复访问磁盘。
pub(crate) fn tick_texture_hot_reload(app: &mut SericApp, ctx: &egui::Context) {
    if app.panels.screen != AppScreen::Editor || !app.config.auto_reload_textures
        || app.document.skeleton.textures.is_empty()
    {
        return;
    }
    let elapsed = app.asset_watch.last_poll.map_or(POLL_INTERVAL, |last| last.elapsed());
    if elapsed >= POLL_INTERVAL {
        reload_external_textures(app, false);
        ctx.request_repaint_after(POLL_INTERVAL);
    } else {
        ctx.request_repaint_after(POLL_INTERVAL - elapsed);
    }
}

//按需刷新每个外部文件，只有实际重载或出现新错误时更新状态栏。
fn reload_external_textures(app: &mut SericApp, force: bool) {
    let mut reloaded = 0;
    let mut errors = Vec::new();
    let doc = &mut app.document;
    for tex in &mut doc.skeleton.textures {
        if tex.path.trim().is_empty() {
            continue;
        }
        let stamp = std::fs::metadata(&tex.path).and_then(|meta| meta.modified());
        let mtime = stamp.as_ref().ok().copied();
        let previous = app.asset_watch.mtimes.insert(tex.id, mtime);
        if let Err(err) = stamp {
            if force || previous.is_some_and(|old| old.is_some()) {
                errors.push(format!("{}：{err}", tex.path));
            }
            continue;
        }
        let changed = previous.map_or_else(|| doc.textures.get_pixels(tex.id).is_none(), |old| old != mtime);
        if !force && !changed {
            continue;
        }
        match doc.textures.load_png(tex.id, &tex.path) {
            Ok((w, h)) => {
                tex.width = w;
                tex.height = h;
                reloaded += 1;
            }
            Err(err) => errors.push(err),
        }
    }
    app.asset_watch.last_poll = Some(Instant::now());
    if let Some(first) = errors.first() {
        app.status_message = format!("已刷新 {reloaded} 张外部贴图，{} 张失败：{first}", errors.len());
    } else if reloaded > 0 || force {
        app.status_message = format!("已刷新 {reloaded} 张外部贴图");
    }
}

//用户主动刷新时也重新读取时间戳相同的贴图。
pub(crate) fn reload_all_external_textures(app: &mut SericApp) {
    reload_external_textures(app, true);
}
