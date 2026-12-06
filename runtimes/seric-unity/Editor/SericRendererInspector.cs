using System;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //显示动作名称、预期的图集页以及共享材质的实际引用。
    [CustomEditor(typeof(SericSkeletonRenderer))]
    public sealed class SericRendererInspector : UnityEditor.Editor
    {
        //骨架输入变化时从该资源所在目录补全引用，保留已手动指定的页面。
        public override void OnInspectorGUI()
        {
            var rig = (SericSkeletonRenderer)target;
            serializedObject.Update();
            EditorGUI.BeginChangeCheck();
            Field("skeletonData", "导入的 SRB 骨架");
            if (serializedObject.FindProperty("skeletonData").objectReferenceValue == null)
                Field("srbAsset", "SRB 字节资源");
            bool sourceChanged = EditorGUI.EndChangeCheck();
            serializedObject.ApplyModifiedProperties();
            SericSkeletonInfo info;
            try { info = rig.Info; }
            catch (Exception ex) when (ex is IOException || ex is Newtonsoft.Json.JsonException)
            {
                EditorGUILayout.HelpBox(ex.Message, MessageType.Error);
                return;
            }
            if (sourceChanged && info != null) Bind(rig, info, true);
            serializedObject.Update();
            Field("pixelsPerUnit", "每单位像素数");
            Field("atlasTextures", "Atlas Textures");
            Field("normalMaterial", "Normal Material");
            Field("additiveMaterial", "Additive Material");
            Field("multiplyMaterial", "Multiply Material");
            Field("screenMaterial", "Screen Material");
            serializedObject.ApplyModifiedProperties();
            if (info == null) return;
            EditorGUILayout.LabelField($"{info.bones.Length} 根骨骼 · {info.slots.Length} 个插槽 · {info.animations.Length} 个动作");
            EditorGUILayout.HelpBox("先点选角色，再点图像选择插槽。Shift + 右键选择重叠图像及其骨骼，F 聚焦。", MessageType.Info);
            if (!EditorUtility.IsPersistent(rig) && rig.TryGetComponent<SericBoneHierarchy>(out var h) && GUILayout.Button("浏览骨架与插槽"))
                SericRigBrowser.Open(h);
            if (GUILayout.Button("打开换装与动画指南"))
                Application.OpenURL(new Uri(Path.GetFullPath(Path.Combine(
                    UnityEditor.PackageManager.PackageInfo.FindForAssembly(typeof(SericRendererInspector).Assembly).resolvedPath,
                    "Documentation~/角色操作.md"))).AbsoluteUri);
            for (int i = 0; i < info.textures.Length; i++)
                if (rig.atlasTextures == null || i >= rig.atlasTextures.Length || !rig.atlasTextures[i])
                    EditorGUILayout.HelpBox($"缺少第 {i + 1} 页：{info.textures[i].path}", MessageType.Warning);
            using (new EditorGUI.DisabledScope(EditorApplication.isPlaying))
                if (GUILayout.Button("补全图集和材质")) Bind(rig, info, false);
        }

        //使用 Unity 的序列化属性保留撤销和预制体覆盖。
        private void Field(string property, string label) =>
            EditorGUILayout.PropertyField(serializedObject.FindProperty(property), new GUIContent(label), true);

        //切换角色时按新骨架重新配页，手动修复时只补空位。
        private static void Bind(SericSkeletonRenderer rig, SericSkeletonInfo info, bool newSource)
        {
            var source = rig.skeletonData != null ? (UnityEngine.Object)rig.skeletonData : rig.srbAsset;
            Undo.RecordObject(rig, "绑定 Seric 角色资源");
            var assigned = newSource ? null : rig.atlasTextures;
            string path = AssetDatabase.GetAssetPath(source);
            if (newSource && rig.skeletonData && AssetDatabase.LoadAssetAtPath<GameObject>(path) is GameObject model)
                assigned = model.GetComponent<SericSkeletonRenderer>().atlasTextures;
            rig.atlasTextures = SericAtlasBinding.Resolve(path, info, assigned);
            rig.AssignDefaultMaterials();
            PrefabUtility.RecordPrefabInstancePropertyModifications(rig);
            EditorUtility.SetDirty(rig);
        }
    }
}
