//绘制可拖动的步骤卡。长教程在卡片内滚动，尺寸始终限制在当前视口内。
use crate::config::i18n::localized;
use crate::ui::theme;
use eframe::egui::{self, Color32, CornerRadius, Id, Margin, Order, Pos2, Stroke, Vec2};

//返回窗口的实际响应，供聚光层管理绘制顺序和连接线。
pub(super) fn show(
    ctx: &egui::Context,
    completed: bool,
    content: impl FnOnce(&mut egui::Ui),
) -> Option<egui::Response> {
    let pal = theme::palette();
    let screen = ctx.screen_rect();
    let width = 316.0_f32.min((screen.width() - 40.0).max(1.0));
    let height = (screen.height() - 38.0).max(1.0);
    let position = Pos2::new(screen.left() + 70.0, screen.bottom() - 8.0);
    let border = if completed {
        Color32::from_rgb(76, 198, 142)
    } else {
        pal.accent_warm
    };
    let frame = egui::Frame::new()
        .fill(pal.bg_subpanel)
        .stroke(Stroke::new(1.4_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(if pal.is_light { 45 } else { 130 }),
        });
    egui::Window::new(localized("教程引导"))
        .id(Id::new("seric_tutorial_step_card"))
        .order(Order::Foreground)
        .fade_in(false)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .default_pos(position)
        .default_size(Vec2::new(width, height.min(420.0)))
        .min_width(width)
        .max_width(width)
        .constrain_to(screen)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .max_height(height)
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
                    card = show(ctx, false, |ui| {
                        ui.allocate_exact_size(Vec2::new(150.0, 425.0), egui::Sense::hover());
                    })
                    .unwrap()
                    .rect;
                });
            }
            assert!(card.height() >= size.y.min(400.0) - 20.0, "{card:?}");
            assert!(
                screen.expand(1.0).contains_rect(card),
                "{screen:?} {card:?}"
            );
        }
    }
}
