using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Seric.Unity
{
    //将角色绘制到 Canvas，子图元继承父级遮罩和 CanvasGroup。
    [DisallowMultipleComponent, RequireComponent(typeof(RectTransform), typeof(SericSkeletonRenderer))]
    [AddComponentMenu("Seric/Seric Skeleton Graphic")]
    public sealed class SericSkeletonGraphic : MonoBehaviour
    {
        [Min(0)] public float canvasUnitsPerSkeletonPixel = 1f;
        public Color tint = Color.white;
        internal readonly List<Vector3> positions = new List<Vector3>();
        internal readonly List<Vector2> uvs = new List<Vector2>();
        internal readonly List<Color> colors = new List<Color>();
        internal float Scale => canvasUnitsPerSkeletonPixel * Mathf.Max(1, rig.pixelsPerUnit);
        private readonly List<List<int>> indices = new List<List<int>>();
        private readonly List<SericCanvasBatch> batches = new List<SericCanvasBatch>();
        private readonly Material[] materials = new Material[4];
        private SericSkeletonRenderer rig;
        private MeshRenderer worldRenderer;
        private bool previousForceOff;

        //隐藏同一实例的世界网格，所有位姿来自角色自身的时钟。
        private void OnEnable()
        {
            rig = GetComponent<SericSkeletonRenderer>();
            worldRenderer = GetComponent<MeshRenderer>();
            previousForceOff = worldRenderer.forceRenderingOff;
            worldRenderer.forceRenderingOff = true;
            rig.PoseUpdated += Refresh;
            Refresh();
        }

        //根据原生绘制顺序更新各批。在极大网格上拆分以满足 uGUI 的顶点上限。
        public void Refresh()
        {
            var mesh = rig ? rig.CurrentMesh : null;
            var canvas = GetComponentInParent<Canvas>();
            if (canvas) canvas.additionalShaderChannels |= AdditionalCanvasShaderChannels.TexCoord1;
            int used = 0;
            if (mesh)
            {
                mesh.GetVertices(positions);
                mesh.GetUVs(0, uvs);
                mesh.GetColors(colors);
                for (int section = 0; section < mesh.subMeshCount; ++section)
                {
                    if (!rig.GetBatchAppearance(section, out var texture, out var dark, out uint blend)) continue;
                    while (indices.Count <= section) indices.Add(new List<int>());
                    var triangles = indices[section];
                    mesh.GetTriangles(triangles, section);
                    for (int first = 0; first < triangles.Count; first += 60000)
                    {
                        if (used == batches.Count) batches.Add(CreateBatch());
                        var batch = batches[used++];
                        batch.gameObject.SetActive(true);
                        batch.Set(this, triangles, first, Mathf.Min(60000, triangles.Count - first),
                            texture, dark, rig.GetBatchCustomMaterial(section) ?? MaterialFor(blend));
                    }
                }
            }
            for (int i = used; i < batches.Count; ++i) batches[i].gameObject.SetActive(false);
        }

        //CanvasRenderer 需要按图集页与混合状态独立提交图元。
        private SericCanvasBatch CreateBatch()
        {
            var go = new GameObject("Seric UI Batch", typeof(RectTransform), typeof(CanvasRenderer));
            go.hideFlags = HideFlags.DontSave;
            go.layer = gameObject.layer;
            var rect = (RectTransform)go.transform;
            rect.SetParent(transform, false);
            rect.anchorMin = Vector2.zero;
            rect.anchorMax = Vector2.one;
            rect.pivot = ((RectTransform)transform).pivot;
            rect.offsetMin = rect.offsetMax = Vector2.zero;
            var batch = go.AddComponent<SericCanvasBatch>();
            batch.raycastTarget = false;
            return batch;
        }

        //暗部颜色来自第二套顶点 UV，遮罩派生材质可长期复用。
        private Material MaterialFor(uint mode)
        {
            if (materials[mode]) return materials[mode];
            var shader = Resources.Load<Shader>("SericCanvas");
            var mat = new Material(shader) { hideFlags = HideFlags.HideAndDontSave };
            mat.SetInt("_SrcBlend", (int)(mode == 2 ? BlendMode.DstColor : BlendMode.One));
            mat.SetInt("_DstBlend", (int)(mode == 1 ? BlendMode.One : mode == 3 ? BlendMode.OneMinusSrcColor : BlendMode.OneMinusSrcAlpha));
            mat.SetInt("_SrcAlpha", (int)(mode == 0 ? BlendMode.One : BlendMode.Zero));
            mat.SetInt("_DstAlpha", (int)(mode == 0 ? BlendMode.OneMinusSrcAlpha : BlendMode.One));
            return materials[mode] = mat;
        }

        //重新启用世界渲染时保留原有可见性。
        private void OnDisable()
        {
            if (rig) rig.PoseUpdated -= Refresh;
            if (worldRenderer) worldRenderer.forceRenderingOff = previousForceOff;
            foreach (var batch in batches) if (batch) batch.gameObject.SetActive(false);
        }

        //移除组件时一并清理其创建的图元和材质。
        private void OnDestroy()
        {
            foreach (var batch in batches) if (batch) Destroy(batch.gameObject);
            foreach (var mat in materials) if (mat) Destroy(mat);
        }
    }
}
