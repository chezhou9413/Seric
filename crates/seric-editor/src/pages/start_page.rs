// 开始欢迎页：左侧导航快捷栏 + 右侧可搜索筛选的多列项目网格与紧凑列表中心

use super::start_page_views::{
    show_projects_tab, show_recent_tab, show_templates_tab,
};
use super::templates;
use crate::app::{AppScreen, SericApp};
use crate::config::i18n::Language;
use crate::ui::icons::{self, Icon};
use crate::ui::shared_widgets::{read_package_manifest, scan_sericproj_packages};
use crate::ui::svg_icons::{self, SvgIcon};
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::path::{Path, PathBuf};

// 首页主视图分区标签
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartPageTab {
    #[default]
    Projects,
    Recent,
    Templates,
}

// 首页临时浏览状态（当前分区、搜索词、分类筛选与列表视图模式）
#[derive(Debug, Clone, Default)]
pub struct StartPageState {
    pub tab: StartPageTab,
    pub search: String,
    pub category: String,
    pub compact_list: bool,
}

// 本地工程与案例条目元数据
#[derive(Debug, Clone)]
pub struct CaseItem {
    pub title: String,
    pub path: Option<PathBuf>,
    pub license: String,
    pub bones: usize,
    pub slots: usize,
    pub animations: usize,
    pub textures: usize,
    pub summary: String,
}

// 扫描 samples/ 下全部本地与转换案例工程包
pub fn scan_case_gallery() -> Vec<CaseItem> {
    let mut items = vec![CaseItem {
        title: "丝线灵偶 · 跃起挥斩（官方内置）".to_string(),
        path: None,
        license: "MIT".to_string(),
        bones: 13,
        slots: 22,
        animations: 3,
        textures: 0,
        summary: "演示三段循环动作、叠加发光特效、披风物理飘动、双皮肤换装、事件帧与滑块约束"
            .to_string(),
    }];

    let mut pkg_dirs: Vec<PathBuf> = Vec::new();
    for dir in crate::platform::resource_dirs("samples") {
        pkg_dirs.extend(scan_sericproj_packages(&dir));
    }
    pkg_dirs.sort_by(|a, b| {
        let rank = |p: &Path| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with("dyn_illust") {
                0
            } else if name.starts_with("char_") || name.starts_with("build_char") {
                1
            } else if name.starts_with("enemy_") {
                2
            } else if name.starts_with("token_") {
                3
            } else {
                4
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
    });

    for dir in pkg_dirs {
        let parsed = read_package_manifest(&dir);
        let fallback_name = dir
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "开源案例".to_string());

        let (title, source, license, bones, slots, animations, textures) = match parsed {
            Some(m) => (
                if m.project_name.is_empty() { fallback_name } else { m.project_name },
                if m.source.is_empty() { "本地转换工程".to_string() } else { m.source },
                if m.license.is_empty() { "Spine".to_string() } else { m.license },
                m.bones,
                m.slots,
                m.animations,
                m.textures,
            ),
            None => (
                fallback_name,
                "本地工程包".to_string(),
                "Seric".to_string(),
                0,
                0,
                0,
                0,
            ),
        };

        let summary = format!("含透明贴图图集与预编译 SRB · {source}");
        items.push(CaseItem {
            title,
            path: Some(dir),
            license,
            bones,
            slots,
            animations,
            textures,
            summary,
        });
    }
    items
}

// 根据案例标签返回统一徽章底色
pub(super) fn case_tag_color(license: &str) -> Color32 {
    match license {
        "动态立绘" => Color32::from_rgb(122, 68, 158),
        "六星皮肤" | "基建" => Color32::from_rgb(46, 102, 166),
        "Boss" => Color32::from_rgb(158, 62, 62),
        "召唤物" => Color32::from_rgb(146, 104, 42),
        "Spine" => Color32::from_rgb(156, 76, 98),
        _ => Color32::from_rgb(52, 98, 72),
    }
}

// 统计当前案例库中按首次出现顺序去重后的全部分类及其条目数
pub(super) fn collect_case_categories(cases: &[CaseItem]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for item in cases {
        let key = if item.license.trim().is_empty() {
            "Seric"
        } else {
            item.license.trim()
        };
        if let Some((_, count)) = out.iter_mut().find(|(k, _)| k == key) {
            *count += 1;
        } else {
            out.push((key.to_string(), 1));
        }
    }
    out
}

// 判断单条案例是否命中当前分类与关键词筛选
pub(super) fn case_matches_filter(item: &CaseItem, category: &str, query_lower: &str) -> bool {
    if !category.is_empty() {
        let key = if item.license.trim().is_empty() {
            "Seric"
        } else {
            item.license.trim()
        };
        if key != category {
            return false;
        }
    }
    if query_lower.is_empty() {
        return true;
    }
    if item.title.to_lowercase().contains(query_lower)
        || item.license.to_lowercase().contains(query_lower)
        || item.summary.to_lowercase().contains(query_lower)
    {
        return true;
    }
    item.path
        .as_ref()
        .is_some_and(|p| p.to_string_lossy().to_lowercase().contains(query_lower))
}

// 计算响应式卡片网格列数（按可用宽度自动排 1~4 列）
pub(super) fn grid_column_count(avail_width: f32, min_card_width: f32, max_cols: usize) -> usize {
    let raw = ((avail_width + 10.0) / (min_card_width + 10.0)).floor() as usize;
    raw.clamp(1, max_cols.max(1))
}

// 渲染贴合主窗口高度的首页工作台（无整页超长滚动，项目区独立多列/列表滚动）
pub fn show_start_page(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let wide = ui.available_width() >= 780.0;

    if wide {
        egui::SidePanel::left("start_page_sidebar")
            .resizable(false)
            .exact_width(238.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_subpanel)
                    .stroke(Stroke::new(1.0_f32, pal.border_dark))
                    .inner_margin(Margin::symmetric(14, 14)),
            )
            .show_inside(ui, |ui| show_sidebar(app, ui, lang, pal));
    } else {
        egui::TopBottomPanel::top("start_page_narrow_nav")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_subpanel)
                    .stroke(Stroke::new(1.0_f32, pal.border_dark))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show_inside(ui, |ui| show_narrow_header(app, ui, lang, pal));
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(pal.bg_panel)
                .inner_margin(Margin::symmetric(18, 14)),
        )
        .show_inside(ui, |ui| show_main_hub(app, ui, lang, pal));
}

// 左侧导航与创建导入快捷栏
fn show_sidebar(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    // 顶部品牌区
    ui.horizontal(|ui| {
        icons::icon_inline(ui, Icon::SericLogo, 30.0, pal.accent_warm);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new(lang.text("丝线 · Seric 2D", "Seric 2D Studio"))
                    .size(15.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new(format!(
                    "v{} · {}",
                    env!("CARGO_PKG_VERSION"),
                    lang.text("2D 骨骼动效", "2D Animation")
                ))
                .size(10.5)
                .color(pal.text_muted),
            );
        });
    });

    ui.add_space(12.0);
    let full_w = ui.available_width();
    if ui
        .add_sized(
            [full_w, 30.0],
            egui::Button::new(
                RichText::new(lang.text("进入编辑器", "Open Editor"))
                    .strong()
                    .size(12.5)
                    .color(Color32::WHITE),
            )
            .fill(pal.accent_primary)
            .corner_radius(CornerRadius::same(6)),
        )
        .clicked()
    {
        app.panels.screen = AppScreen::Editor;
    }

    ui.add_space(6.0);
    let tut_total = app.tutorial.catalog.len();
    let tut_done = app
        .tutorial
        .catalog
        .iter()
        .filter(|c| app.config.completed_tutorials.contains(&c.chapter.id))
        .count();
    let tut_lbl = if tut_total > 0 {
        format!("{} ({tut_done}/{tut_total})", lang.text("互动教程", "Tutorials"))
    } else {
        lang.text("互动教程", "Tutorials").to_string()
    };
    let tut_fg = if pal.is_light {
        Color32::WHITE
    } else {
        Color32::from_rgb(20, 22, 28)
    };
    if ui
        .add_sized(
            [full_w, 27.0],
            egui::Button::new(RichText::new(tut_lbl).strong().size(12.0).color(tut_fg))
                .fill(pal.accent_warm)
                .corner_radius(CornerRadius::same(6)),
        )
        .clicked()
    {
        app.tutorial.show_hub = true;
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);

    // 底部工具入口留出固定空间，中间导航与快捷操作支持矮窗口滚动
    let scroll_h = (ui.available_height() - 44.0).max(120.0);
    egui::ScrollArea::vertical()
        .id_salt("start_sidebar_scroll")
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            sidebar_section_label(ui, lang.text("工作区浏览", "WORKSPACE"), pal);
            ui.add_space(4.0);
            nav_tab_row(
                ui,
                SvgIcon::Projects,
                lang.text("项目与案例", "Projects & Cases"),
                app.cases.len(),
                app.panels.start_page.tab == StartPageTab::Projects,
                pal,
                || app.panels.start_page.tab = StartPageTab::Projects,
            );
            nav_tab_row(
                ui,
                SvgIcon::Home,
                lang.text("最近工程", "Recent Projects"),
                app.config.recent_projects.len(),
                app.panels.start_page.tab == StartPageTab::Recent,
                pal,
                || app.panels.start_page.tab = StartPageTab::Recent,
            );
            nav_tab_row(
                ui,
                SvgIcon::Layout,
                lang.text("内置模版", "Starter Templates"),
                templates::STARTER_TEMPLATES.len(),
                app.panels.start_page.tab == StartPageTab::Templates,
                pal,
                || app.panels.start_page.tab = StartPageTab::Templates,
            );

            ui.add_space(12.0);
            sidebar_section_label(ui, lang.text("新建与导入", "CREATE & IMPORT"), pal);
            ui.add_space(4.0);
            if sidebar_action_row(ui, SvgIcon::Plus, lang.text("新建空白工程", "New Project"), pal.accent_warm, pal).clicked() {
                app.create_blank_project(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::FolderOpen, lang.text("打开 .seric 工程", "Open .seric"), pal.accent_primary, pal).clicked() {
                app.open_seric_dialog(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::PackageIn, lang.text("导入工程包 (.sericproj)", "Import Package"), Color32::from_rgb(92, 184, 108), pal).clicked() {
                app.import_project_package_dialog(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::Layers, lang.text("导入 PSD 图层", "Import PSD"), Color32::from_rgb(104, 174, 245), pal).clicked() {
                app.import_psd_dialog(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::Spine, lang.text("导入 Spine (.json/.skel)", "Import Spine"), Color32::from_rgb(218, 114, 134), pal).clicked() {
                app.import_spine_dialog(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::Dragon, lang.text("导入 DragonBones", "Import DragonBones"), Color32::from_rgb(232, 148, 84), pal).clicked() {
                app.import_dragonbones_dialog(ui.ctx());
            }
            if sidebar_action_row(ui, SvgIcon::Layers, lang.text("导入 Live2D (.model3)", "Import Live2D"), Color32::from_rgb(112, 214, 255), pal).clicked() {
                app.import_live2d_dialog(ui.ctx());
            }
        });

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.horizontal(|ui| {
            let half = ((ui.available_width() - 6.0) * 0.5).max(80.0);
            if compact_util_btn(ui, half, SvgIcon::FolderOpen, lang.text("工程管理", "Manage"), pal).clicked() {
                app.open_projects_window();
            }
            if compact_util_btn(ui, half, SvgIcon::Settings, lang.text("偏好设置", "Settings"), pal).clicked() {
                app.open_preferences_window(None);
            }
        });
        ui.add_space(6.0);
        ui.separator();
    });
}

// 窄窗口回退顶栏，避免侧栏挤压右侧卡片
fn show_narrow_header(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        icons::icon_inline(ui, Icon::SericLogo, 22.0, pal.accent_warm);
        ui.strong(RichText::new(lang.text("丝线 · Seric", "Seric 2D")).size(14.0).color(pal.text_primary));
        ui.separator();
        for (tab, label) in [
            (StartPageTab::Projects, lang.text("项目与案例", "Projects")),
            (StartPageTab::Recent, lang.text("最近", "Recent")),
            (StartPageTab::Templates, lang.text("模版", "Templates")),
        ] {
            let active = app.panels.start_page.tab == tab;
            if ui.selectable_label(active, label).clicked() {
                app.panels.start_page.tab = tab;
            }
        }
        ui.separator();
        if ui.small_button(lang.text("新建", "New")).clicked() {
            app.create_blank_project(ui.ctx());
        }
        if ui.small_button(lang.text("打开", "Open")).clicked() {
            app.open_seric_dialog(ui.ctx());
        }
        if ui.small_button(lang.text("进入编辑器", "Editor")).clicked() {
            app.panels.screen = AppScreen::Editor;
        }
    });
}

// 右侧主工作区：顶部固定搜索与视图切换条 + 分类筛选条 + 独立滚动内容区
fn show_main_hub(
    app: &mut SericApp,
    ui: &mut egui::Ui,
    lang: Language,
    pal: theme::LivePalette,
) {
    let tab = app.panels.start_page.tab;
    let categories = if tab == StartPageTab::Projects {
        collect_case_categories(&app.cases)
    } else {
        Vec::new()
    };
    if !app.panels.start_page.category.is_empty()
        && !categories.iter().any(|(c, _)| c == &app.panels.start_page.category)
    {
        app.panels.start_page.category.clear();
    }

    // 顶部标题、搜索框、网格/列表切换与刷新
    ui.horizontal(|ui| {
        let (title, total) = match tab {
            StartPageTab::Projects => (lang.text("项目与案例库", "Projects & Cases"), app.cases.len()),
            StartPageTab::Recent => (
                lang.text("最近打开的工程", "Recent Projects"),
                app.config.recent_projects.len(),
            ),
            StartPageTab::Templates => (
                lang.text("开箱即用模版工程", "Starter Templates"),
                templates::STARTER_TEMPLATES.len(),
            ),
        };
        ui.label(RichText::new(title).size(16.5).strong().color(pal.text_primary));
        egui::Frame::new()
            .fill(pal.bg_subpanel)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(8, 2))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("{total}")).size(11.0).color(pal.text_muted));
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if tab == StartPageTab::Projects
                && svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Reload,
                    13.5,
                    pal.text_primary,
                    lang.text("重新扫描本地项目与案例", "Rescan local projects & cases"),
                )
                .clicked()
            {
                app.cases = scan_case_gallery();
            }

            if tab != StartPageTab::Templates {
                let compact = app.panels.start_page.compact_list;
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::ListAll,
                    Vec2::new(26.0, 24.0),
                    13.5,
                    compact,
                    pal.accent_primary,
                    pal.text_muted,
                    lang.text("紧凑列表视图（单屏可浏览更多项目）", "Compact list view"),
                )
                .clicked()
                {
                    app.panels.start_page.compact_list = true;
                }
                if svg_icons::svg_toggle_btn(
                    ui,
                    SvgIcon::Grid,
                    Vec2::new(26.0, 24.0),
                    13.5,
                    !compact,
                    pal.accent_primary,
                    pal.text_muted,
                    lang.text("多列卡片网格视图", "Multi-column card grid"),
                )
                .clicked()
                {
                    app.panels.start_page.compact_list = false;
                }
            }

            if !app.panels.start_page.search.is_empty()
                && svg_icons::svg_icon_btn(
                    ui,
                    SvgIcon::Close,
                    11.5,
                    pal.text_muted,
                    lang.text("清空搜索关键词", "Clear search"),
                )
                .clicked()
            {
                app.panels.start_page.search.clear();
            }
            let search_w = (ui.available_width() - 8.0).clamp(110.0, 220.0);
            ui.add_sized(
                [search_w, 24.0],
                egui::TextEdit::singleline(&mut app.panels.start_page.search)
                    .hint_text(lang.text("搜索项目名称 / 标签 / 路径...", "Search projects, tags, paths...")),
            );
        });
    });

    // 分类筛选胶囊条（仅项目库存在多个分类时展示）
    if tab == StartPageTab::Projects && categories.len() > 1 {
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            let all_active = app.panels.start_page.category.is_empty();
            if filter_pill(
                ui,
                &format!("{} ({})", lang.text("全部", "All"), app.cases.len()),
                all_active,
                pal.accent_primary,
                pal,
            )
            .clicked()
            {
                app.panels.start_page.category.clear();
            }
            for (cat, count) in &categories {
                let active = app.panels.start_page.category == *cat;
                if filter_pill(
                    ui,
                    &format!("{cat} ({count})"),
                    active,
                    case_tag_color(cat),
                    pal,
                )
                .clicked()
                {
                    if active {
                        app.panels.start_page.category.clear();
                    } else {
                        app.panels.start_page.category = cat.clone();
                    }
                }
            }
        });
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(10.0);

    // 主内容独立滚动区（顶部标题与搜索筛选始终固定可见）
    egui::ScrollArea::vertical()
        .id_salt(("start_page_main_scroll", tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match tab {
            StartPageTab::Projects => show_projects_tab(app, ui, lang, pal),
            StartPageTab::Recent => show_recent_tab(app, ui, lang, pal),
            StartPageTab::Templates => show_templates_tab(app, ui, lang, pal),
        });
}

fn sidebar_section_label(ui: &mut egui::Ui, label: &str, pal: theme::LivePalette) {
    ui.label(
        RichText::new(label)
            .size(10.0)
            .strong()
            .color(pal.text_muted),
    );
}

fn nav_tab_row(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    label: &str,
    count: usize,
    active: bool,
    pal: theme::LivePalette,
    on_click: impl FnOnce(),
) {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), egui::Sense::click());
    let hovered = resp.hovered();
    let fill = if active {
        pal.bg_elevated
    } else if hovered {
        pal.bg_panel
    } else {
        Color32::TRANSPARENT
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), fill);
    if active {
        let bar = egui::Rect::from_min_max(
            egui::Pos2::new(rect.left() + 2.0, rect.top() + 6.0),
            egui::Pos2::new(rect.left() + 5.0, rect.bottom() - 6.0),
        );
        p.rect_filled(bar, CornerRadius::same(2), pal.accent_primary);
    }
    let tint = if active { pal.accent_primary } else { pal.text_muted };
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + 19.0, rect.center().y),
        Vec2::splat(14.0),
    );
    svg_icons::paint_svg(p, icon_rect, icon, tint);
    p.text(
        egui::Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.2),
        if active { pal.text_primary } else { pal.text_muted },
    );
    p.text(
        egui::Pos2::new(rect.right() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        count.to_string(),
        egui::FontId::proportional(10.8),
        if active { pal.accent_warm } else { pal.text_muted },
    );
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        on_click();
    }
}

fn sidebar_action_row(
    ui: &mut egui::Ui,
    icon: SvgIcon,
    label: &str,
    tint: Color32,
    pal: theme::LivePalette,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(5), pal.bg_panel);
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(13.0),
    );
    svg_icons::paint_svg(ui.painter(), icon_rect, icon, tint);
    let galley = theme::fitted_text(
        ui,
        label,
        egui::FontId::proportional(11.8),
        pal.text_primary,
        (w - 34.0).max(40.0),
        1,
    );
    ui.painter().with_clip_rect(rect).galley(
        egui::Pos2::new(rect.left() + 28.0, rect.center().y - galley.size().y * 0.5),
        galley,
        pal.text_primary,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn compact_util_btn(
    ui: &mut egui::Ui,
    width: f32,
    icon: SvgIcon,
    label: &str,
    pal: theme::LivePalette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), egui::Sense::click());
    let fill = if resp.hovered() { pal.bg_elevated } else { pal.bg_panel };
    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, pal.border_subtle),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(12.5),
    );
    svg_icons::paint_svg(ui.painter(), icon_rect, icon, pal.text_muted);
    ui.painter().text(
        egui::Pos2::new(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.2),
        pal.text_primary,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn filter_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    accent: Color32,
    pal: theme::LivePalette,
) -> egui::Response {
    let fill = if active {
        accent
    } else {
        pal.bg_subpanel
    };
    let text_col = if active { Color32::WHITE } else { pal.text_muted };
    let stroke = if active {
        Stroke::new(1.0_f32, accent)
    } else {
        Stroke::new(1.0_f32, pal.border_subtle)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.0).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(12))
            .min_size(Vec2::new(0.0, 22.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_case(title: &str, license: &str) -> CaseItem {
        CaseItem {
            title: title.to_string(),
            path: Some(PathBuf::from(format!("samples/{title}.sericproj"))),
            license: license.to_string(),
            bones: 12,
            slots: 18,
            animations: 4,
            textures: 1,
            summary: "演示项目".to_string(),
        }
    }

    #[test]
    fn start_page_categories_filter_and_grid_columns_work() {
        let items = vec![
            dummy_case("阿米娅", "基建"),
            dummy_case("霜星", "Boss"),
            dummy_case("爱国者", "Boss"),
            dummy_case("无标签项目", ""),
        ];
        let cats = collect_case_categories(&items);
        assert_eq!(
            cats,
            vec![
                ("基建".to_string(), 1),
                ("Boss".to_string(), 2),
                ("Seric".to_string(), 1),
            ]
        );

        assert!(case_matches_filter(&items[1], "Boss", "霜"));
        assert!(!case_matches_filter(&items[0], "Boss", ""));
        assert!(case_matches_filter(&items[3], "Seric", ""));
        assert!(case_matches_filter(&items[2], "", "sericproj"));

        assert_eq!(grid_column_count(240.0, 250.0, 4), 1);
        assert_eq!(grid_column_count(560.0, 250.0, 4), 2);
        assert_eq!(grid_column_count(860.0, 250.0, 4), 3);
        assert_eq!(grid_column_count(1200.0, 250.0, 4), 4);
    }
}
