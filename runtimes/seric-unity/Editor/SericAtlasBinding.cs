using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.AssetImporters;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //按骨架中的页序绑定贴图，只在当前角色的目录内查找。
    internal static class SericAtlasBinding
    {
        //保留手动指定的页面，再按导出路径、同目录原名和单页同名约定查找。
        internal static Texture2D[] Resolve(string source, SericSkeletonInfo info, Texture2D[] assigned, AssetImportContext ctx = null)
        {
            var result = new Texture2D[info.textures.Length];
            string dir = Path.GetDirectoryName(source);
            for (int i = 0; i < result.Length; i++)
            {
                if (assigned != null && i < assigned.Length && assigned[i] != null)
                {
                    result[i] = assigned[i];
                    ctx?.DependsOnArtifact(AssetDatabase.GetAssetPath(assigned[i]));
                    continue;
                }
                var page = info.textures[i];
                string file = Path.GetFileName((string.IsNullOrWhiteSpace(page.path) ? page.name : page.path).Replace('\\', '/'));
                if (string.IsNullOrEmpty(file)) continue;
                var candidates = new List<string>();
                if (!string.IsNullOrEmpty(page.path) && !Path.IsPathRooted(page.path))
                {
                    candidates.Add(Path.Combine(dir, page.path));
                    if (Path.GetFileName(dir) == "runtime")
                        candidates.Add(Path.Combine(Path.GetDirectoryName(dir), page.path));
                }
                candidates.Add(Path.Combine(dir, file));
                if (result.Length == 1)
                    candidates.Add(Path.ChangeExtension(source, Path.GetExtension(file)));
                foreach (string candidate in candidates)
                {
                    string path = FileUtil.GetProjectRelativePath(Path.GetFullPath(candidate).Replace('\\', '/'));
                    if (!path.StartsWith("Assets/", StringComparison.Ordinal) && !path.StartsWith("Packages/", StringComparison.Ordinal)) continue;
                    ctx?.DependsOnArtifact(path);
                    result[i] = AssetDatabase.LoadAssetAtPath<Texture2D>(path);
                    if (result[i]) break;
                }
            }
            return result;
        }
    }
}
