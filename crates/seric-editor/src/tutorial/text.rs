//教程文字与键帽使用用户当前绑定的快捷键。
use crate::config::i18n::localized;
use crate::config::keymap::{KeymapConfig, ShortcutAction};
use std::borrow::Cow;

//将官方教程引用的动作和默认键帽映射到设置中的同一项。
fn action(name: &str) -> Option<ShortcutAction> {
    use ShortcutAction::*;
    Some(match name {
        "Ctrl+," | "OpenPreferences" => OpenPreferences,
        "Ctrl+Z" | "Undo" => Undo,
        "Ctrl+D" | "SubdivideMesh" => SubdivideMesh,
        "Ctrl+Alt+D" | "AutoFitMesh" => AutoFitMesh,
        "E" | "ExtrudeBone" => ExtrudeBone,
        "Shift+A" | "AddChildBone" => AddChildBone,
        "Alt+2" | "SwitchProjectsPage" => SwitchProjectsPage,
        "Shift+M" | "ToggleMeshWireframe" => ToggleMeshWireframe,
        "Shift+G" | "ToggleGrid" => ToggleGrid,
        "Shift+I" | "KeyAllChannels" => KeyAllChannels,
        "Tab" | "ToggleMode" => ToggleMode,
        "Home" | "ResetCamera" => ResetCamera,
        "G" | "ToolMove" => ToolMove,
        "R" | "ToolRotate" => ToolRotate,
        "S" | "ToolScale" => ToolScale,
        "I" | "InsertKeyframe" => InsertKeyframe,
        "Space" | "PlayPause" => PlayPause,
        "O" | "ToggleOnionSkin" => ToggleOnionSkin,
        "F" | "ToggleGraphEditor" => ToggleGraphEditor,
        "M" | "ToggleMeshEdit" => ToggleMeshEdit,
        "W" | "ToggleWeightPaint" => ToggleWeightPaint,
        "F2" | "OpenImagePanel" => OpenImagePanel,
        "F3" | "OpenIkPanel" => OpenIkPanel,
        "F4" | "OpenPhysicsPanel" => OpenPhysicsPanel,
        _ => return None,
    })
}

//未绑定动作仍能在界面中操作，键帽明确显示其状态。
fn key_label(keymap: &KeymapConfig, action: ShortcutAction) -> String {
    keymap
        .get(action)
        .map(|binding| binding.display())
        .unwrap_or_else(|| localized("未绑定").to_owned())
}

//只替换译者标记的动作，保留作者原文中的普通字母和花括号。
pub(super) fn lesson_text<'a>(keymap: &KeymapConfig, source: &'a str) -> Cow<'a, str> {
    let text = localized(source);
    if !text.contains('{') {
        return Cow::Borrowed(text);
    }
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((prefix, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        result.push_str(prefix);
        if let Some(action) = action(name) {
            result.push_str(&key_label(keymap, action));
        } else {
            result.push('{');
            result.push_str(name);
            result.push('}');
        }
        rest = tail;
    }
    result.push_str(rest);
    Cow::Owned(result)
}

//直接键帽和含有鼠标操作的组合说明共用同一份配置。
pub(super) fn shortcut<'a>(keymap: &KeymapConfig, source: &'a str) -> Cow<'a, str> {
    match action(source) {
        Some(action) => Cow::Owned(key_label(keymap, action)),
        None => lesson_text(keymap, source),
    }
}
