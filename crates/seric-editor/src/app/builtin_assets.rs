// 内置教程与默认模版工程的透明 PNG 贴图嵌入、缓存落盘与缩略图预览加载

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use seric_core::TextureAsset;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

//每个模板拆件的显示名、缓存文件名和内嵌资源来自同一个名称。
macro_rules! builtin_sprites {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum BuiltinSprite { $($variant),+ }

        impl BuiltinSprite {
            //返回资源在工程中的显示名。
            pub const fn display_name(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }

            //返回导出和磁盘缓存使用的文件名。
            pub const fn file_name(self) -> &'static str {
                match self { $(Self::$variant => concat!($name, ".png")),+ }
            }

            //从编辑器二进制读取打包的原图。
            pub const fn png_bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".png"))),+
                }
            }
        }
    };
}

builtin_sprites! {
    DemoHead => "demo_head",
    DemoTorso => "demo_torso",
    DemoPelvis => "demo_pelvis",
    DemoCape => "demo_cape",
    DemoThigh => "demo_thigh",
    DemoBlink => "demo_blink",
    DemoPlume => "demo_plume",
    DemoTassel => "demo_tassel",
    DemoCapeCrimson => "demo_cape_crimson",
    DemoHand => "demo_hand",
    DemoBoot => "demo_boot",
    DemoShin => "demo_shin",
    IkHead => "ik_head",
    IkTorso => "ik_torso",
    IkScarfTail => "ik_scarf_tail",
    IkBlink => "ik_blink",
    IkBag => "ik_bag",
    IkPlane => "ik_plane",
    IkFeather => "ik_feather",
    IkHand => "ik_hand",
    IkShoe => "ik_shoe",
    ProCrownHat => "pro_crown_hat",
    ProOrrery => "pro_orrery",
    SoftRibbon => "soft_ribbon",
    BlankMascot => "blank_mascot",
    BlankBody => "blank_body",
    BlankHead => "blank_head",
    PortraitKoi => "portrait_koi",
    ProStar => "pro_star",
    DemoArmUp => "demo_arm_up",
    DemoArmLo => "demo_arm_lo",
    DemoFarArm => "demo_far_arm",
    DemoFarThigh => "demo_far_thigh",
    IkLegL => "ik_leg_l",
    IkLegR => "ik_leg_r",
    IkSleeveL => "ik_sleeve_l",
    IkSleeveR => "ik_sleeve_r",
    IkPelvis => "ik_pelvis",
    PortraitArt => "portrait_art",
    PortraitHead => "portrait_head",
    PortraitBlink => "portrait_blink",
    ProArt => "pro_art",
    ProHead => "pro_head",
    ProBlink => "pro_blink",
    ProCrimson => "pro_crimson",
    DemoHalo => "demo_halo",
    DemoSword => "demo_sword",
    DemoSwordCrimson => "demo_sword_crimson",
    DemoSlashArc => "demo_slash_arc",
    TrailSlashTex => "trail_slash_tex",
}

impl BuiltinSprite {
    //PNG 的 IHDR 头直接给出像素宽高，读取尺寸无需解码图像。
    pub fn dimensions(self) -> (u32, u32) {
        let bytes = self.png_bytes();
        (u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
         u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]))
    }
}

//首次使用时核对缓存内容，写入成功后复用同一资源路径。
fn cached_sprite_path(sprite: BuiltinSprite) -> String {
    static WRITTEN: OnceLock<Mutex<HashMap<BuiltinSprite, String>>> = OnceLock::new();
    let mut written = WRITTEN.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(path) = written.get(&sprite) && Path::new(path).is_file() {
        return path.clone();
    }
    let dir = std::env::temp_dir().join("seric_builtin_characters_v1");
    let dst = dir.join(sprite.file_name());
    let path = dst.to_string_lossy().into_owned();
    let bytes = sprite.png_bytes();
    let result = match fs::read(&dst) {
        Ok(old) if old == bytes => Ok(()),
        Ok(_) => seric_pipeline::write_file_atomic(&dst, bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&dir).and_then(|()| seric_pipeline::write_file_atomic(&dst, bytes))
        }
        Err(err) => Err(err),
    };
    match result {
        Ok(()) => { written.insert(sprite, path.clone()); }
        Err(err) => eprintln!("无法缓存模板贴图 {}：{err}", dst.display()),
    }
    path
}

//创建视口、工程导出与打包共用的贴图记录。
pub fn ensure_texture_asset(id: u32, sprite: BuiltinSprite) -> TextureAsset {
    let (width, height) = sprite.dimensions();
    TextureAsset {
        pick_alpha_edges: None,
        id,
        name: sprite.display_name().to_string(),
        path: cached_sprite_path(sprite),
        width,
        height,
    }
}

// 为起始页模版卡片按需加载并缓存 egui 缩略图纹理句柄
pub fn preview_texture_handle(ctx: &egui::Context, sprite: BuiltinSprite) -> Option<TextureHandle> {
    let key = egui::Id::new(("seric_builtin_preview_tex", sprite.file_name()));
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        return Some(handle);
    }
    let decoded = image::load_from_memory(sprite.png_bytes()).ok()?.to_rgba8();
    let (w, h) = decoded.dimensions();
    let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], decoded.as_raw());
    let handle = ctx.load_texture(
        format!("seric_tpl_preview_{}", sprite.display_name()),
        img,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, handle.clone()));
    Some(handle)
}
