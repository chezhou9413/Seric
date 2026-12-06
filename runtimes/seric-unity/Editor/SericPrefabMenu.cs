using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //由导入模型建立可编辑的预制体变体，骨架重导入后仍能继承更新。
    public static class SericPrefabMenu
    {
        private const string Command = "Assets/Seric/创建角色预制体";

        //仅对 Seric 的 SRB 模型启用。
        [MenuItem(Command, true)]
        private static bool CanCreate() =>
            AssetImporter.GetAtPath(AssetDatabase.GetAssetPath(Selection.activeObject)) is SericSrbImporter;

        //将生成的角色预制体显示在项目窗口中。
        [MenuItem(Command)]
        private static void CreateSelected()
        {
            string path = AssetDatabase.GetAssetPath(Selection.activeObject);
            Selection.activeObject = GetOrCreateVariant(path);
            EditorGUIUtility.PingObject(Selection.activeObject);
        }

        //重复执行时复用同一模型的已有变体，同名的其他资产不会被覆盖。
        public static GameObject GetOrCreateVariant(string srbPath)
        {
            var model = AssetDatabase.LoadAssetAtPath<GameObject>(srbPath);
            if (!model || !(AssetImporter.GetAtPath(srbPath) is SericSrbImporter))
                throw new InvalidDataException("请选择已经导入成功的 .srb 角色。");
            string dest = Path.ChangeExtension(srbPath, ".prefab").Replace('\\', '/');
            var existing = AssetDatabase.LoadAssetAtPath<GameObject>(dest);
            if (existing)
            {
                if (PrefabUtility.GetCorrespondingObjectFromSource(existing) == model) return existing;
                throw new IOException("同名预制体已经存在：" + dest);
            }
            var scene = EditorSceneManager.NewPreviewScene();
            try
            {
                var instance = (GameObject)PrefabUtility.InstantiatePrefab(model, scene);
                var prefab = PrefabUtility.SaveAsPrefabAsset(instance, dest, out bool saved);
                if (!saved) throw new IOException("无法保存预制体：" + dest);
                return prefab;
            }
            finally { EditorSceneManager.ClosePreviewScene(scene); }
        }
    }
}
