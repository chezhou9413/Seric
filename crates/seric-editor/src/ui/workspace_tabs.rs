//工作区标签支持直接关闭、拖放插入和右键移动。
use super::{svg_icons::{self, SvgIcon}, theme};
use crate::app::{AppScreen, SericApp};
use eframe::egui;

//专用的拖放数据使其他面板的拖动不触发页签排序。
struct DraggedTab(usize);

//收集本帧操作后再更新页面列表，避免删除或移动使后续标签索引失效。
pub(super) fn show(app: &mut SericApp, ui: &mut egui::Ui) {
    let lang = app.config.language;
    let pal = theme::palette();
    let count = app.config.pages.len();
    let (mut select, mut remove, mut reorder) = (None, None, None);
    for (idx, page) in app.config.pages.iter().enumerate() {
        let active = app.panels.screen == AppScreen::Editor && idx == app.config.active_page;
        let tab = theme::workspace_tab(ui, &page.name, active)
            .on_hover_text(lang.text("拖动排序，右键管理页面", "Drag to reorder, right-click for page options"));
        if tab.clicked() { select = Some(idx); }
        tab.dnd_set_drag_payload(DraggedTab(idx));
        if let Some(source) = tab.dnd_hover_payload::<DraggedTab>()
            && let Some(pointer) = ui.ctx().pointer_interact_pos()
        {
            let right = pointer.x >= tab.rect.center().x;
            let slot = idx + usize::from(right);
            let to = slot - usize::from(source.0 < slot);
            if to != source.0 {
                let x = if right { tab.rect.right() } else { tab.rect.left() };
                ui.painter().vline(x, tab.rect.y_range(), egui::Stroke::new(2.0_f32, pal.accent_primary));
            }
            if tab.dnd_release_payload::<DraggedTab>().is_some() { reorder = Some((source.0, to)); }
        }
        tab.context_menu(|ui| {
            if ui.add_enabled(idx > 0, egui::Button::new(lang.text("向左移动", "Move left"))).clicked() {
                reorder = Some((idx, idx - 1)); ui.close_menu();
            }
            if ui.add_enabled(idx + 1 < count, egui::Button::new(lang.text("向右移动", "Move right"))).clicked() {
                reorder = Some((idx, idx + 1)); ui.close_menu();
            }
            if ui.add_enabled(count > 1, egui::Button::new(lang.text("删除页面", "Delete page"))).clicked() {
                remove = Some(idx); ui.close_menu();
            }
        });
        if active && count > 1 && svg_icons::svg_icon_btn(
            ui, SvgIcon::Close, 12.5, pal.text_muted, lang.text("删除当前页面", "Delete current page"),
        ).clicked() { remove = Some(idx); }
    }
    if let Some(idx) = remove { app.remove_workspace_page(idx); }
    else if let Some((from, to)) = reorder { app.move_workspace_page(from, to); }
    else if let Some(idx) = select {
        app.switch_page(idx);
        let mode = app.active_page().mode;
        app.switch_editor_mode(mode);
        app.panels.screen = AppScreen::Editor;
    }
}
