using System;
using UnityEngine;

namespace Seric.Unity
{
    //按精灵网格还原带透明边缘的源图，不要求源纹理开放 CPU 读取。
    internal static class SericSpritePixels
    {
        //一次 GPU 绘制处理图集方向和裁边，输出行顺序与原生合图器一致。
        internal static byte[] Read(Sprite sprite, int width, int height)
        {
            var shader = Resources.Load<Shader>("SericSpriteExtract");
            if (!shader) throw new InvalidOperationException("找不到 SericSpriteExtract 着色器");
            var material = new Material(shader);
            var mesh = new Mesh();
            var readback = new Texture2D(width, height, TextureFormat.RGBA32, false);
            var target = RenderTexture.GetTemporary(width, height, 0, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB);
            var previous = RenderTexture.active;
            bool write = GL.sRGBWrite;
            GL.PushMatrix();
            try
            {
                Vector2[] source = sprite.vertices;
                var vertices = new Vector3[source.Length];
                for (int i = 0; i < source.Length; ++i)
                    vertices[i] = source[i] * sprite.pixelsPerUnit + sprite.pivot;
                mesh.vertices = vertices;
                mesh.uv = sprite.uv;
                mesh.triangles = Array.ConvertAll(sprite.triangles, index => (int)index);
                material.mainTexture = sprite.texture;
                material.SetFloat("_Split", sprite.associatedAlphaSplitTexture ? 1 : 0);
                material.SetTexture("_AlphaTex", sprite.associatedAlphaSplitTexture);
                RenderTexture.active = target;
                GL.sRGBWrite = QualitySettings.activeColorSpace == ColorSpace.Linear;
                GL.Clear(false, true, Color.clear);
                GL.LoadPixelMatrix(0, width, 0, height);
                if (!material.SetPass(0)) throw new InvalidOperationException("精灵取图着色器不可用");
                Graphics.DrawMeshNow(mesh, Matrix4x4.identity);
                readback.ReadPixels(new Rect(0, 0, width, height), 0, 0, false);
                byte[] pixels = readback.GetRawTextureData();
                SericSkeletonRenderer.FlipRows(pixels, width, height);
                return pixels;
            }
            finally
            {
                GL.PopMatrix();
                GL.sRGBWrite = write;
                RenderTexture.active = previous;
                RenderTexture.ReleaseTemporary(target);
                SericSkeletonRenderer.ReleaseObject(readback);
                SericSkeletonRenderer.ReleaseObject(mesh);
                SericSkeletonRenderer.ReleaseObject(material);
            }
        }
    }
}
