// 丝线 Seric 内置 MCP 工具 JSON Schema 清单（供 AI 模型发现与结构化调用）

use serde_json::{Value, json};

// 返回全部 15 个内置 MCP 工具定义
pub fn list_tools_schema() -> Value {
    json!([
        {
            "name": "seric_list_projects",
            "description": "扫描目录，列出所有丝线工程文件 (.seric) 与便携工程包 (.sericproj)",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "root_dir": { "type": "string", "description": "扫描根目录，默认 samples" }
                }
            }
        },
        {
            "name": "seric_inspect_project",
            "description": "读取 .seric 或 .sericproj 工程，返回完整骨骼层级、插槽附件、皮肤、约束、动画列表与贴图信息",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string", "description": ".seric 文件或 .sericproj 目录路径" }
                },
                "required": ["project_path"]
            }
        },
        {
            "name": "seric_create_project",
            "description": "新建空白骨骼工程或内置演示工程，输出为 .seric 或 .sericproj",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "output_path": { "type": "string", "description": "输出 .seric 文件或 .sericproj 目录路径" },
                    "name": { "type": "string", "description": "工程名称" },
                    "template": { "type": "string", "enum": ["blank", "demo"], "description": "模板类型：blank 空白骨架或 demo 内置演示" }
                },
                "required": ["output_path"]
            }
        },
        {
            "name": "seric_edit_bone",
            "description": "对工程中的骨骼进行新增、修改装配姿态或删除（修改后自动保存并同步 .srb）",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string", "description": ".seric 或 .sericproj 路径" },
                    "action": { "type": "string", "enum": ["add", "update", "delete"], "description": "操作类型" },
                    "name": { "type": "string", "description": "目标骨骼名或新建骨骼名" },
                    "parent": { "type": "string", "description": "add 时的父骨骼名，省略则挂在 root" },
                    "length": { "type": "number", "description": "骨骼长度" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "rotation": { "type": "number" },
                    "scale_x": { "type": "number" },
                    "scale_y": { "type": "number" },
                    "shear_x": { "type": "number" },
                    "shear_y": { "type": "number" }
                },
                "required": ["project_path", "action", "name"]
            }
        },
        {
            "name": "seric_edit_animation",
            "description": "创建/删除动画，或为指定骨骼批量写入位移/旋转/缩放关键帧及事件帧",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string", "description": ".seric 或 .sericproj 路径" },
                    "animation": { "type": "string", "description": "动画名称（不存在时自动创建）" },
                    "action": { "type": "string", "enum": ["upsert_keys", "create", "delete"], "description": "操作类型，默认 upsert_keys" },
                    "bone": { "type": "string", "description": "写入关键帧时的目标骨骼名" },
                    "translate": {
                        "type": "array",
                        "description": "位移帧数组 [{time, x, y, curve?}]",
                        "items": { "type": "object" }
                    },
                    "rotate": {
                        "type": "array",
                        "description": "旋转帧数组 [{time, value, curve?}]",
                        "items": { "type": "object" }
                    },
                    "scale": {
                        "type": "array",
                        "description": "缩放帧数组 [{time, x, y, curve?}]",
                        "items": { "type": "object" }
                    },
                    "events": {
                        "type": "array",
                        "description": "事件帧数组 [{time, name, int?, float?, string?}]",
                        "items": { "type": "object" }
                    }
                },
                "required": ["project_path", "animation"]
            }
        },
        {
            "name": "seric_add_constraint",
            "description": "向丝线工程添加 IK、Transform、Physics 或 Slider 约束",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string" },
                    "kind": { "type": "string", "enum": ["ik", "transform", "physics", "slider"] },
                    "name": { "type": "string" },
                    "bones": { "type": "array", "items": { "type": "string" }, "description": "受控骨骼名列表" },
                    "target_bone": { "type": "string", "description": "IK 目标骨或 Transform 源骨" },
                    "mix": { "type": "number", "description": "混合权重 0..1" },
                    "bend_positive": { "type": "boolean" },
                    "animation": { "type": "string", "description": "Slider 驱动的目标动画名" },
                    "gravity": { "type": "number" },
                    "wind": { "type": "number" }
                },
                "required": ["project_path", "kind", "name"]
            }
        },
        {
            "name": "seric_import_spine",
            "description": "导入 Spine 3.8 或 4.0 至 4.3 的 JSON、二进制骨架和图集，输出 .sericproj 工程包。4.x 二进制需要安装 spine-converter。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Spine .json 或 .skel 文件路径" },
                    "output_package": { "type": "string", "description": "输出 .sericproj 目录路径" },
                    "atlas_path": { "type": "string", "description": "可选，显式指定 .atlas 文件路径" },
                    "title": { "type": "string", "description": "可选，工程显示标题" }
                },
                "required": ["input_path", "output_package"]
            }
        },
        {
            "name": "seric_import_live2d",
            "description": "纯 Rust 解析 Live2D Cubism 3/4/5 的 .model3.json + .moc3 + .motion3.json，还原网格、遮罩、旋转变形器骨骼层级、滑块驱动与 FFD 变形帧，输出 .sericproj 工程包",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input_path": { "type": "string", "description": "Live2D .model3.json 或 .moc3 / .moc.bytes 文件路径" },
                    "output_package": { "type": "string", "description": "输出 .sericproj 目录路径" },
                    "title": { "type": "string", "description": "可选，工程显示标题" }
                },
                "required": ["input_path", "output_package"]
            }
        },
        {
            "name": "seric_export_spine",
            "description": "将丝线工程导出为 Spine 4.3 JSON 及配套 .atlas",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string", "description": ".seric 或 .sericproj 路径" },
                    "output_json": { "type": "string", "description": "目标 .json 文件路径" },
                    "fps": { "type": "number", "description": "帧率，默认 24" }
                },
                "required": ["project_path", "output_json"]
            }
        },
        {
            "name": "seric_import_dragonbones",
            "description": "将 DragonBones 5.x 骨架与图集转换为丝线 .sericproj 工程包",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ske_json": { "type": "string" },
                    "tex_json": { "type": "string" },
                    "tex_png": { "type": "string" },
                    "output_package": { "type": "string" },
                    "title": { "type": "string" }
                },
                "required": ["ske_json", "tex_json", "tex_png", "output_package"]
            }
        },
        {
            "name": "seric_import_psd",
            "description": "解析 PSD 可见图层、自动裁剪并生成丝线工程与切图",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "psd_path": { "type": "string" },
                    "output_dir": { "type": "string" }
                },
                "required": ["psd_path", "output_dir"]
            }
        },
        {
            "name": "seric_pack_atlas",
            "description": "对工程中的散图执行 Shelf 装箱打包为单张 PNG 图集并重映射 UV",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string" },
                    "output_dir": { "type": "string" },
                    "padding": { "type": "integer", "description": "图块间距像素，默认 2" }
                },
                "required": ["project_path", "output_dir"]
            }
        },
        {
            "name": "seric_compile_srb",
            "description": "将丝线工程编译为跨引擎 .srb 紧凑二进制运行资产",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string" },
                    "output_srb": { "type": "string" }
                },
                "required": ["project_path", "output_srb"]
            }
        },
        {
            "name": "seric_render_frame",
            "description": "离线光栅化渲染指定动画在某一秒的单帧透明 PNG（自动居中缩放），方便 AI 直接读取图片做视觉验收",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string" },
                    "output_png": { "type": "string" },
                    "animation": { "type": "string", "description": "动画名或索引字符串，省略默认第 0 个动画" },
                    "time": { "type": "number", "description": "采样时间（秒），默认 0.0" },
                    "size": { "type": "integer", "description": "输出正方形分辨率像素，默认 512" }
                },
                "required": ["project_path", "output_png"]
            }
        },
        {
            "name": "seric_export_media",
            "description": "离线导出无限循环 GIF 动图或透明 PNG 序列帧",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_path": { "type": "string" },
                    "format": { "type": "string", "enum": ["gif", "png_sequence"] },
                    "output_path": { "type": "string", "description": "GIF 文件路径或 PNG 序列输出目录" },
                    "animation": { "type": "string", "description": "动画名或索引，默认 0" },
                    "fps": { "type": "integer", "description": "导出帧率，默认 24" },
                    "size": { "type": "integer", "description": "输出分辨率像素，默认 512" }
                },
                "required": ["project_path", "format", "output_path"]
            }
        }
    ])
}
