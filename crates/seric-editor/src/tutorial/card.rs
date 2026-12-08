//绘制可拖动的步骤卡。默认停靠视口顶部安全区并自动避开当前高亮目标、底部时间轴与工具栏。
use crate::config::i18n::localized;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Id, Margin, Order, Pos2, Rect, Stroke, Vec2};

//根据当前画布与高亮目标计算不遮挡按钮的停靠左上角（优先视口左上，冲突时自动让位至右上）
pub(super) fn compute_safe_card_pos(
    screen: Rect,
    viewport: Option<Rect>,
    avoid_target: Option<Rect>,
    card_width: f32,
    est_height: f32,
) -> Pos2 {
    let vp = viewport
        .map(|r| r.intersect(screen))
        .filter(|r| r.width() > 260.0 && r.height() > 180.0)
        .unwrap_or_else(|| {
            Rect::from_min_max(
                Pos2::new(screen.left() + 8.0, screen.top() + 36.0),
                Pos2::new(screen.right() - 8.0, screen.bottom() - 8.0),
            )
        });

    let pad_x = 58.0; // 避开左侧浮动 T-Panel 工具条
    let pad_top = 48.0; // 避开视口顶部悬浮叠加栏
    let max_x = (vp.right() - card_width - 12.0).max(screen.left() + 8.0);
    let max_y = (vp.bottom() - est_height - 12.0).max(screen.top() + 36.0);

    let left_x = (vp.left() + pad_x).min(max_x);
    let right_x = (vp.right() - card_width - 14.0).max(screen.left() + 8.0);
    let top_y = (vp.top() + pad_top).clamp(screen.top() + 36.0, max_y);

    let candidates = [
        Pos2::new(left_x, top_y),
        Pos2::new(right_x, top_y),
    ];

    if let Some(target) = avoid_target {
        let guarded = target.expand(16.0);
        // 若目标占据几乎整个画布（如 viewport_canvas），仍优先停靠左上角不干扰中央角色
        let is_whole_canvas = target.width() > vp.width() * 0.7 && target.height() > vp.height() * 0.7;
        if !is_whole_canvas {
            for pos in candidates {
                let cand_rect = Rect::from_min_size(pos, Vec2::new(card_width, est_height));
                if !cand_rect.intersects(guarded) {
                    return pos;
                }
            }
            // 两角均与目标相交时，选重叠面积更小的那一侧
            let overlap_area = |pos: Pos2| {
                let inter = Rect::from_min_size(pos, Vec2::new(card_width, est_height))
                    .intersect(guarded);
                if inter.is_positive() {
                    inter.width() * inter.height()
                } else {
                    0.0
                }
            };
            return if overlap_area(candidates[1]) < overlap_area(candidates[0]) {
                candidates[1]
            } else {
                candidates[0]
            };
        }
    }

    candidates[0]
}

//返回窗口的实际响应，供聚光层管理绘制顺序和连接线。
pub(super) fn show(
    ctx: &egui::Context,
    completed: bool,
    viewport: Option<Rect>,
    avoid_target: Option<Rect>,
    collapsed: bool,
    content: impl FnOnce(&mut egui::Ui),
) -> Option<egui::Response> {
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    let width = if collapsed {
        228.0_f32.min((screen.width() - 24.0).max(1.0))
    } else {
        296.0_f32.min((screen.width() - 40.0).max(1.0))
    };
    let max_h = (screen.height() - 46.0).max(1.0);
    let est_h = if collapsed { 40.0 } else { max_h.min(280.0) };
    let default_pos = compute_safe_card_pos(screen, viewport, avoid_target, width, est_h);
    let border = if completed {
        Color32::from_rgb(76, 198, 142)
    } else {
        pal.accent_warm
    };
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.4_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, if collapsed { 7 } else { 10 }))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(if pal.is_light { 42 } else { 124 }),
        });

    let win_id = Id::new("seric_tutorial_step_card");
    // 若当前停靠位置与高亮按钮重叠且用户未正在拖动卡片，自动挪到对侧安全角，避免挡住可点按钮
    let mut win = egui::Window::new(localized("教程引导"))
        .id(win_id)
        .order(Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .default_pos(default_pos)
        .default_size(Vec2::new(width, max_h.min(360.0)))
        .min_width(width)
        .max_width(width)
        .constrain_to(screen)
        .frame(frame);

    if let Some(target) = avoid_target {
        let is_dragging = ctx.is_being_dragged(win_id);
        let vp_w = viewport.map_or(screen.width(), |r| r.width());
        let vp_h = viewport.map_or(screen.height(), |r| r.height());
        let is_whole_canvas = target.width() > vp_w * 0.7 && target.height() > vp_h * 0.7;
        if !is_dragging
            && !is_whole_canvas
            && let Some(cur_rect) = ctx.memory(|m| m.area_rect(win_id))
            && cur_rect.intersects(target.expand(12.0))
        {
            win = win.current_pos(default_pos);
        }
    }

    win.show(ctx, |ui| {
        ui.set_width(width);
        egui::ScrollArea::vertical()
            .max_height(max_h)
            .auto_shrink([false, true])
            .show(ui, content);
    })
    .map(|inner| inner.response)
}

#[cfg(test)]
mod tests {
    use super::*;

    //在实际窗口上检查完整内容的高度以及高缩放小屏的滚动边界。
    #[test]
    fn step_card_fits_short_viewports_and_opens_at_readable_height() {
        for size in [Vec2::new(1280.0, 800.0), Vec2::new(560.0, 346.0)] {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(Pos2::ZERO, size);
            let mut card = egui::Rect::NOTHING;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    card = show(ctx, false, None, None, false, |ui| {
                        ui.allocate_exact_size(Vec2::new(150.0, 425.0), egui::Sense::hover());
                    })
                    .unwrap()
                    .rect;
                });
            }
            assert!(card.height() >= size.y.min(340.0) - 40.0, "{card:?}");
            assert!(
                screen.expand(1.0).contains_rect(card),
                "{screen:?} {card:?}"
            );
        }
    }

    #[test]
    fn step_card_auto_dodges_left_target_to_right_corner() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));
        let vp = Rect::from_min_max(Pos2::new(0.0, 36.0), Pos2::new(1080.0, 680.0));
        let left_tool = Rect::from_min_size(Pos2::new(12.0, 90.0), Vec2::new(120.0, 180.0));
        let pos = compute_safe_card_pos(screen, Some(vp), Some(left_tool), 296.0, 260.0);
        let placed = Rect::from_min_size(pos, Vec2::new(296.0, 260.0));
        assert!(!placed.intersects(left_tool.expand(12.0)));
        assert!(placed.bottom() <= vp.bottom());
    }
}
