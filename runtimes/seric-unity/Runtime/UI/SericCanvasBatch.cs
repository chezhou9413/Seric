using System.Collections.Generic;
using UnityEngine;
using UnityEngine.UI;

namespace Seric.Unity
{
    //一个可被 Mask 和 RectMask2D 裁剪的图集批次。
    [AddComponentMenu("")]
    public sealed class SericCanvasBatch : MaskableGraphic
    {
        private SericSkeletonGraphic source;
        private List<int> indices;
        private int first, count;
        private Texture page;
        private Vector4 dark;
        private readonly Dictionary<int, int> used = new Dictionary<int, int>();
        public override Texture mainTexture => page ? page : Texture2D.whiteTexture;

        //保留共享网格索引，等 Canvas 真正重建时才生成 UI 顶点。
        internal void Set(SericSkeletonGraphic owner, List<int> triangles, int offset, int length,
            Texture texture, Color shadow, Material shared)
        {
            source = owner; indices = triangles; first = offset; count = length;
            dark = new Vector4(shadow.r, shadow.g, shadow.b, 0);
            if (page != texture) { page = texture; SetMaterialDirty(); }
            material = shared;
            SetVerticesDirty();
        }

        //同一图块重复引用的顶点只提交一次。
        protected override void OnPopulateMesh(VertexHelper output)
        {
            output.Clear();
            used.Clear();
            if (!source || indices == null) return;
            var vertex = UIVertex.simpleVert;
            vertex.uv1 = dark;
            var tint = source.tint;
            float scale = source.Scale;
            for (int n = first; n < first + count; n += 3)
            {
                int a = Add(indices[n]), b = Add(indices[n+1]), c = Add(indices[n+2]);
                output.AddTriangle(a,b,c);
            }
            //将原网格索引映射为当前 Canvas 子批的索引。
            int Add(int index)
            {
                if (used.TryGetValue(index, out int existing)) return existing;
                int local = output.currentVertCount;
                vertex.position = source.positions[index] * scale;
                vertex.uv0 = source.uvs[index];
                vertex.color = source.colors[index] * tint;
                output.AddVert(vertex);
                used.Add(index, local);
                return local;
            }
        }
    }
}
