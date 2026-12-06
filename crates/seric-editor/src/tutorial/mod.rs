// 丝线配置化交互教程系统入口（目录热加载 / 沙箱演练 / 焦点聚焦 / 动画示范 / 礼花动效）

mod card;
pub mod confetti;
pub mod demo_stage;
pub mod engine;
pub mod focus;
pub mod goals;
pub mod hub_ui;
pub mod overlay;
mod text;

pub use engine::{TutorialSystem, exit_tutorial, tick_tutorial};
pub use hub_ui::{show_onboarding_modal, show_tutorial_hub_window};
pub use overlay::show_tutorial_overlays;
