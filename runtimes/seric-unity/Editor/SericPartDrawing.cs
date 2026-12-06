using System.Collections.Generic;
using UnityEditor;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //场景高亮与独立图像预览共用图集，读取透明度不要求修改纹理导入设置。
    internal static class SericPartDrawing
    {
        private static readonly Dictionary<Texture, Texture2D> readable = new Dictionary<Texture, Texture2D>();
        private static Material material;
        private static RenderTexture thumb;
        internal static readonly Color Accent = new Color(1f, 0.68f, 0.12f);

        //在第一次实际拾取图集时读取 GPU 中的透明度。
        internal static float Alpha(Texture page, Vector2 uv)
        {
            if (page == Texture2D.whiteTexture) return 1f;
            if (!readable.TryGetValue(page, out var copy))
            {
                var old = RenderTexture.active;
                var temp = RenderTexture.GetTemporary(page.width, page.height, 0, RenderTextureFormat.ARGB32);
                try
                {
                    Graphics.Blit(page, temp);
                    RenderTexture.active = temp;
                    copy = new Texture2D(page.width, page.height, TextureFormat.RGBA32, false)
                        { hideFlags = HideFlags.HideAndDontSave, wrapMode = page.wrapMode };
                    copy.ReadPixels(new Rect(0, 0, page.width, page.height), 0, 0, false);
                    readable.Add(page, copy);
                }
                finally { RenderTexture.active = old; RenderTexture.ReleaseTemporary(temp); }
            }
            return copy.GetPixelBilinear(uv.x, uv.y).a;
        }

        //以源图或琥珀色遮罩绘制，透明像素沿用图集的镂空。
        internal static void SetPage(Texture page, bool tint)
        {
            if (!material) material = new Material(Shader.Find("Hidden/Seric/PartPreview")) { hideFlags = HideFlags.HideAndDontSave };
            material.mainTexture = page;
            material.SetFloat("_Highlight", tint ? 1f : 0f);
            material.SetPass(0);
        }

        //让当前选中图块铺满棋盘背景上的预览窗口，保留宽高比。
        internal static void Thumbnail(Rect rect, Bounds box, SericPartGeometry geo, List<int> slots)
        {
            if (!thumb)
            {
                thumb = new RenderTexture(256, 256, 0, RenderTextureFormat.ARGB32) { hideFlags = HideFlags.HideAndDontSave };
                thumb.Create();
            }
            var old = RenderTexture.active;
            float radius = Mathf.Max(0.0001f, Mathf.Max(box.extents.x, box.extents.y) * 1.08f);
            RenderTexture.active = thumb;
            GL.PushMatrix();
            try
            {
                GL.Clear(false, true, Color.clear);
                GL.LoadPixelMatrix(box.center.x - radius, box.center.x + radius, box.center.y - radius, box.center.y + radius);
                geo.Draw(slots, false);
            }
            finally { GL.PopMatrix(); RenderTexture.active = old; }
            EditorGUI.DrawTextureTransparent(rect, thumb, ScaleMode.ScaleToFit);
        }

        //图集重导入和程序集重载时释放编辑器专用资源。
        internal static void Clear()
        {
            foreach (var copy in readable.Values) Object.DestroyImmediate(copy);
            readable.Clear();
            if (thumb) Object.DestroyImmediate(thumb);
            if (material) Object.DestroyImmediate(material);
        }
    }
}
