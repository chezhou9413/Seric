using System;
using System.Collections.Generic;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //从实际提交的网格读取图像、绘制顺序与蒙皮后的三角形。
    internal sealed class SericPartGeometry
    {
        internal readonly List<Vector3> vertices = new List<Vector3>();
        internal readonly List<Vector2> uv = new List<Vector2>();
        internal readonly List<Color> colors = new List<Color>();
        internal readonly List<int> indices = new List<int>();
        private readonly List<int> batch = new List<int>();
        private readonly List<Material> materials = new List<Material>();
        private readonly MaterialPropertyBlock properties = new MaterialPropertyBlock();
        private readonly List<int> ends = new List<int>();
        private readonly List<Texture> pages = new List<Texture>();
        private readonly List<int> ordered = new List<int>();
        private readonly List<Bounds> bounds = new List<Bounds>();
        private Mesh mesh;
        private int revision = -1;
        private int[] ranges;
        private bool[] descendants = Array.Empty<bool>();

        //烘焙首帧只解析一次，播放模式在姿态发生变化后读取对应帧。
        internal bool Read(SericSkeletonRenderer rig)
        {
            var next = rig.DisplayMesh;
            var current = rig.SelectionRanges;
            if (!next || current == null || current.Length == 0) return false;
            if (mesh == next && revision == rig.SelectionRevision && ranges == current) return true;
            mesh = next;
            revision = rig.SelectionRevision;
            ranges = current;
            mesh.GetVertices(vertices);
            mesh.GetUVs(0, uv);
            mesh.GetColors(colors);
            var renderer = rig.DisplayRenderer;
            renderer.GetSharedMaterials(materials);
            ends.Clear();
            pages.Clear();
            indices.Clear();
            for (int i = 0; i < mesh.subMeshCount; i++)
            {
                mesh.GetTriangles(batch, i);
                indices.AddRange(batch);
                ends.Add(indices.Count);
                renderer.GetPropertyBlock(properties, i);
                var page = properties.GetTexture("_MainTex");
                if (!page && i < materials.Count && materials[i]) page = materials[i].mainTexture;
                pages.Add(page ? page : Texture2D.whiteTexture);
            }
            ordered.Clear();
            bounds.Clear();
            for (int slot = 0; slot < ranges.Length / 2; slot++)
            {
                int start = ranges[slot * 2], count = ranges[slot * 2 + 1];
                var box = new Bounds();
                if (count > 0 && start >= 0 && count <= indices.Count - start)
                {
                    box = new Bounds(vertices[indices[start]], Vector3.zero);
                    for (int k = start + 1; k < start + count; k++) box.Encapsulate(vertices[indices[k]]);
                    ordered.Add(slot);
                }
                bounds.Add(box);
            }
            ordered.Sort((a, b) => ranges[2 * b].CompareTo(ranges[2 * a]));
            return true;
        }

        //给定索引只属于一个批次；同一插槽的网格在合批以后仍连续。
        private Texture Page(int start)
        {
            int i = ends.BinarySearch(start + 1);
            return pages[i >= 0 ? i : ~i];
        }

        //从最前面的图像开始检测，透明位置继续寻找后面的插槽。
        internal void Pick(Vector2 point, List<int> hits)
        {
            foreach (int slot in ordered)
            {
                if (!bounds[slot].Contains(new Vector3(point.x, point.y, 0))) continue;
                int start = ranges[2 * slot], end = start + ranges[2 * slot + 1];
                var page = Page(start);
                for (int k = start; k < end; k += 3)
                {
                    int a = indices[k], b = indices[k + 1], c = indices[k + 2];
                    Vector2 u = vertices[b] - vertices[a], v = vertices[c] - vertices[a];
                    Vector2 d = point - (Vector2)vertices[a];
                    float det = Cross(u, v);
                    if (Mathf.Abs(det) < 1e-12f) continue;
                    float y = Cross(d, v) / det, z = Cross(u, d) / det, x = 1 - y - z;
                    if (x < 0 || y < 0 || z < 0) continue;
                    Vector2 tex = x * uv[a] + y * uv[b] + z * uv[c];
                    float alpha = x * colors[a].a + y * colors[b].a + z * colors[c].a;
                    if (alpha * SericPartDrawing.Alpha(page, tex) <= 0.04f) continue;
                    hits.Add(slot);
                    break;
                }
            }
        }

        //计算带符号面积，用于从三角形求点击位置的 UV。
        private static float Cross(Vector2 a, Vector2 b) => a.x * b.y - a.y * b.x;

        //只收集所选插槽或所选骨骼子树在这一帧真正绘制的部分。
        internal bool Select(SericSkeletonInfo info, SericPartKind selected, int id, List<int> slots, out Bounds box)
        {
            box = default;
            slots.Clear();
            if (selected == SericPartKind.Bone)
            {
                if (descendants.Length != info.bones.Length) descendants = new bool[info.bones.Length];
                foreach (int i in info.update_order)
                {
                    int parent = info.bones[i].parentIndex;
                    descendants[i] = i == id || (parent >= 0 && descendants[parent]);
                }
            }
            for (int i = ordered.Count - 1; i >= 0; i--)
            {
                int slot = ordered[i];
                if (selected == SericPartKind.Slot && slot != id) continue;
                if (selected == SericPartKind.Bone && !descendants[info.slots[slot].bone_index]) continue;
                if (slots.Count == 0) box = bounds[slot];
                else box.Encapsulate(bounds[slot]);
                slots.Add(slot);
            }
            return slots.Count > 0;
        }

        //原图预览与场景高亮使用完全相同的索引、UV 和顶点透明度。
        internal void Draw(List<int> slots, bool tint)
        {
            foreach (int slot in slots)
            {
                int start = ranges[2 * slot], end = start + ranges[2 * slot + 1];
                SericPartDrawing.SetPage(Page(start), tint);
                GL.Begin(GL.TRIANGLES);
                for (int k = start; k < end; k++)
                {
                    int v = indices[k];
                    GL.Color(colors[v]);
                    GL.TexCoord2(uv[v].x, uv[v].y);
                    GL.Vertex(vertices[v]);
                }
                GL.End();
            }
        }
    }
}
