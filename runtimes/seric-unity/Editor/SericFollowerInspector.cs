using System;
using UnityEditor;
using UnityEditor.IMGUI.Controls;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //让挂接组件从实际骨架里搜索目标，避免手填骨骼名。
    [CustomEditor(typeof(SericBoneFollower))]
    internal sealed class SericFollowerInspector : UnityEditor.Editor
    {
        //目标来自角色资产的原始名称。
        public override void OnInspectorGUI()
        {
            serializedObject.Update();
            EditorGUILayout.PropertyField(serializedObject.FindProperty("source"), new GUIContent("角色渲染器"));
            var slot = serializedObject.FindProperty("useSlot");
            bool useSlot = EditorGUILayout.Popup("目标类型", slot.boolValue ? 1 : 0, new[] { "骨骼", "插槽" }) == 1;
            var name = serializedObject.FindProperty("targetName");
            if (useSlot != slot.boolValue) { slot.boolValue = useSlot; name.stringValue = ""; }
            serializedObject.ApplyModifiedProperties();
            var follower = (SericBoneFollower)target;
            if (!follower.source || follower.source.Info == null) return;
            var rect = EditorGUILayout.GetControlRect();
            if (!EditorGUI.DropdownButton(rect, new GUIContent(string.IsNullOrEmpty(name.stringValue) ? "选择目标…" : name.stringValue), FocusType.Keyboard)) return;
            var info = follower.source.Info;
            string[] names = useSlot ? Array.ConvertAll(info.slots, s => s.name) : Array.ConvertAll(info.bones, b => b.name);
            new Targets(names, chosen =>
            {
                if (!follower) return;
                serializedObject.Update();
                serializedObject.FindProperty("targetName").stringValue = chosen;
                serializedObject.ApplyModifiedProperties();
                follower.RefreshPose();
                SceneView.RepaintAll();
            }).Show(rect);
        }

        //使用 Unity 原生可搜索下拉框。
        private sealed class Targets : AdvancedDropdown
        {
            private readonly string[] names;
            private readonly Action<string> pick;
            internal Targets(string[] options, Action<string> callback) : base(new AdvancedDropdownState())
            { names = options; pick = callback; minimumSize = new Vector2(230, 310); }
            //只在打开下拉框时构造名称列表。
            protected override AdvancedDropdownItem BuildRoot()
            {
                var root = new AdvancedDropdownItem("选择目标");
                foreach (var name in names) root.AddChild(new AdvancedDropdownItem(name));
                return root;
            }
            //将选择写回真实可序列化的组件字段。
            protected override void ItemSelected(AdvancedDropdownItem item) => pick(item.name);
        }
    }
}
