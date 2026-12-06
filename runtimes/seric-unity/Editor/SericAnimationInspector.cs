using System;
using UnityEditor;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //把游戏动作、循环和初始装扮集中在动画组件中。
    [CustomEditor(typeof(SericAnimation))]
    internal sealed class SericAnimationInspector : UnityEditor.Editor
    {
        private SericSkeletonInfo last;
        private string[] clips, skins;

        //沿用已有角色序列化的动作字段，保留预制体变体设置。
        public override void OnInspectorGUI()
        {
            var driver = (SericAnimation)target;
            var rig = driver.Renderer;
            if (!rig || rig.Info == null) { EditorGUILayout.HelpBox("请在同一对象配置 Seric Skeleton Renderer。", MessageType.Info); return; }
            var info = rig.Info;
            if (info != last)
            {
                last = info;
                clips = Array.ConvertAll(info.animations, c => c.name);
                skins = new string[info.skins.Length + 1];
                skins[0] = "默认外观";
                for (int i = 0; i < info.skins.Length; i++) skins[i + 1] = info.skins[i].name;
            }
            using (var data = new SerializedObject(rig))
            {
                var clip = data.FindProperty("defaultAnimation");
                if (clips.Length > 0)
                {
                    EditorGUI.BeginChangeCheck();
                    int selected = EditorGUILayout.Popup("初始动作", clip.intValue, clips);
                    if (EditorGUI.EndChangeCheck()) clip.intValue = selected;
                }
                EditorGUILayout.PropertyField(data.FindProperty("looping"), new GUIContent("循环播放"));
                data.ApplyModifiedProperties();
            }
            serializedObject.Update();
            var skin = serializedObject.FindProperty("initialSkin");
            int current = string.IsNullOrEmpty(skin.stringValue) ? 0 : info.FindSkin(skin.stringValue) + 1;
            if (skins.Length > 1)
            {
                EditorGUI.BeginChangeCheck();
                int selected = EditorGUILayout.Popup("初始皮肤", current, skins);
                if (EditorGUI.EndChangeCheck()) skin.stringValue = selected == 0 ? "" : skins[selected];
            }
            else EditorGUILayout.LabelField("初始皮肤", "角色仅含默认外观");
            serializedObject.ApplyModifiedProperties();
        }
    }
}
