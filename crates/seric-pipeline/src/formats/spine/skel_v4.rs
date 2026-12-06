//Spine 4.x 各版二进制布局不同，使用独立转换器与外部运行时交换标准文件。

use serde_json::Value;
use seric_core::SkeletonData;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

//读取大端哈希后的短版本串，不按文件扩展名猜测版本。
pub fn is_skel_4x(bytes: &[u8]) -> bool {
    let Some(&length) = bytes.get(8) else {
        return false;
    };
    length > 3
        && length < 128
        && bytes
            .get(9..8 + usize::from(length))
            .and_then(|text| std::str::from_utf8(text).ok())
            .is_some_and(|v| v.starts_with("4."))
}

//以原小版本解码，避免升级过程中丢掉专属轨道或约束。
pub fn decode_skel_4x_to_json(bytes: &[u8]) -> Result<Value, String> {
    let output = convert(bytes, "skel", "json")?;
    serde_json::from_slice(&output).map_err(|e| format!("转换器生成的 Spine JSON 无效：{e}"))
}

//从标准 4.3 JSON 生成同版本的二进制，编码失败时保留已有文件。
pub fn encode_skeleton_to_spine_skel(skeleton: &SkeletonData, fps: f32) -> Result<Vec<u8>, String> {
    let json = super::export::export_skeleton_to_spine_json(skeleton, fps)?;
    convert(json.as_bytes(), "json", "skel")
}

//在独立工作目录转换数据。只在产生无损结果后读取输出。
pub(super) fn convert(
    bytes: &[u8],
    input_type: &str,
    output_type: &str,
) -> Result<Vec<u8>, String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let serial = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "seric-spine-{}-{stamp}-{serial}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).map_err(|e| format!("创建格式转换工作目录失败：{e}"))?;
    let result = convert_in(&dir, bytes, input_type, output_type);
    let cleanup = std::fs::remove_dir_all(&dir);
    match (result, cleanup) {
        (Err(e), _) => Err(e),
        (Ok(_), Err(e)) => Err(format!("清理转换目录 {} 失败：{e}", dir.display())),
        (Ok(data), Ok(())) => Ok(data),
    }
}

//支持按绝对路径指定工具，也支持系统 PATH 中安装的 spine-converter。
fn convert_in(
    dir: &Path,
    bytes: &[u8],
    input_type: &str,
    output_type: &str,
) -> Result<Vec<u8>, String> {
    let input = dir.join(format!("skeleton.{input_type}"));
    let output = dir.join(format!("skeleton.{output_type}"));
    std::fs::write(&input, bytes).map_err(|e| format!("暂存骨架数据失败：{e}"))?;
    let executable = std::env::var_os("SERIC_SPINE_CONVERTER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("spine-converter"));
    let mut command = Command::new(&executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let result = command.arg("convert").arg(&input).arg(&output).arg(if output_type == "json" { "--json" } else { "--binary" })
        .arg("--fail-on-loss").output().map_err(|e| format!("启动 Spine 4.x 二进制转换器失败（{}）：{e}。请安装 spine-converter，或将 SERIC_SPINE_CONVERTER 指向其可执行文件。", executable.display()))?;
    if !result.status.success() {
        return Err(format!(
            "转换器拒绝输出（{}）：{}{}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim(),
            String::from_utf8_lossy(&result.stdout).trim()
        ));
    }
    std::fs::read(&output).map_err(|e| format!("读取转换结果失败：{e}"))
}

#[cfg(test)]
mod tests {
    use seric_core::{Attachment, BlendMode};
    use seric_core::{
        BoundingBoxAttachment, ClippingAttachment, Color, LinkedMeshRef, MeshAttachment,
        PointAttachment, RegionAttachment, SlotData, Vec2, compile_skeleton, region_to_mesh,
    };

    //检查 JSON 中的附件、约束与皮肤引用。
    #[test]
    fn spine_43_json_roundtrip() {
        let mut skel = seric_core::demo::create_demo_skeleton();
        let src_region = RegionAttachment {
            name: "cloth_base".into(),
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            width: 32.0,
            height: 32.0,
            color: Color::WHITE,
            texture_id: 0,
            uv: [0.0, 0.0, 1.0, 1.0],
            sequence: None,
        };
        let src_mesh = region_to_mesh(&src_region, 1, 1);
        let src_slot = skel.slots.len();
        skel.slots.push(SlotData {
            name: "s_mesh".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(src_mesh.clone())),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "s_linked".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Mesh(MeshAttachment {
                name: "cloth_alt".into(),
                parent_mesh: Some(LinkedMeshRef {
                    skin: None,
                    slot_index: src_slot,
                    attachment_name: "cloth_base".into(),
                    inherit_deform: true,
                }),
                ..src_mesh
            })),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "s_bbox".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::BoundingBox(BoundingBoxAttachment {
                name: "hit".into(),
                polygon: vec![
                    Vec2::new(0.0, 0.0),
                    Vec2::new(10.0, 0.0),
                    Vec2::new(10.0, 10.0),
                ],
                weights: Vec::new(),
                color: Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "s_pt".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Point(PointAttachment {
                name: "socket".into(),
                x: 12.0,
                y: -6.0,
                rotation: 30.0,
                color: Color::WHITE,
            })),
            extra_attachments: Vec::new(),
        });
        skel.slots.push(SlotData {
            name: "s_clip".into(),
            bone_index: 0,
            color: Color::WHITE,
            dark_color: Color::BLACK_ZERO,
            blend_mode: BlendMode::Normal,
            visible: true,
            attachment: Some(Attachment::Clipping(ClippingAttachment {
                name: "inv_mask".into(),
                polygon: vec![
                    Vec2::new(-5.0, -5.0),
                    Vec2::new(5.0, -5.0),
                    Vec2::new(0.0, 5.0),
                ],
                end_slot: None,
                weights: Vec::new(),
                inverted: true,
            })),
            extra_attachments: Vec::new(),
        });
        skel.skins[1].bones.push(1);
        skel.skins[1].constraints.push(0);
        compile_skeleton(&mut skel).unwrap();

        let tmp = std::env::temp_dir().join(format!("seric_spine43_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        //从文件入口导出和重新导入。
        let json_path = tmp.join("hero.json");
        super::super::export::export_spine_with_options(
            &skel,
            &json_path,
            &super::super::export::SpineExportOptions {
                export_atlas: false,
                export_skel_binary: false,
                ..Default::default()
            },
        )
        .unwrap();
        let (rep_json, _) =
            super::super::import::import_spine_json_to_skeleton(&json_path, None).unwrap();
        let official: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&json_path).unwrap()).unwrap();
        assert!(official["constraints"].is_array());
        assert_eq!(
            official["skins"][0]["attachments"]["s_clip"]["inv_mask"]["inverse"],
            true
        );
        assert_eq!(
            official["skins"][0]["attachments"]["s_linked"]["cloth_alt"]["source"],
            "cloth_base"
        );
        assert_eq!(rep_json.bone_count, skel.bones.len());
        assert!(
            rep_json
                .skeleton
                .attachments()
                .any(|a| matches!(a, Attachment::Mesh(m) if m.parent_mesh.is_some()))
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
