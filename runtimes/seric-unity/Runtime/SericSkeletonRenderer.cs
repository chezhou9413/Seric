using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using UnityEngine;

namespace Seric.Unity
{
    //播放原生骨架并将每批网格、图集和双色染色提交给 Unity。
    [RequireComponent(typeof(MeshFilter), typeof(MeshRenderer))]
    [RequireComponent(typeof(SericAnimation)), DisallowMultipleComponent]
    public partial class SericSkeletonRenderer : MonoBehaviour
    {
        public SericSkeletonAsset skeletonData;
        [Tooltip("手动导入的 SRB .bytes 骨架")]
        public TextAsset srbAsset;
        public int defaultAnimation = 0;
        public bool looping = true;
        public float pixelsPerUnit = 100f;

        //按照骨架纹理表中的页面顺序绑定贴图。
        public Texture2D[] atlasTextures;
        public Material normalMaterial;
        public Material additiveMaterial;
        public Material multiplyMaterial;
        public Material screenMaterial;
        // 按插槽原名覆盖运行时自定义材质（如火焰、溶解、置换 Shader），未配置的插槽继续走默认合批。
        public List<SlotMaterialOverride> customSlotMaterials = new List<SlotMaterialOverride>();

        public event Action<string> OnSericEvent;

        private IntPtr _skeleton;
        private IntPtr _instance;
        private Vector3 previousPhysicsPosition;
        private Mesh _mesh;
        private MeshRenderer _renderer;
        private readonly List<Vector3> _verts = new List<Vector3>(256);
        private readonly List<Vector2> _uvs = new List<Vector2>(256);
        private readonly List<Color> _colors = new List<Color>(256);
        private readonly List<int> _subIndices = new List<int>(512);
        private readonly Dictionary<uint, int> _texturePages = new Dictionary<uint, int>();
        private uint? _missingPage;
        private Material[] _assigned = Array.Empty<Material>();
        private MaterialPropertyBlock _properties;
        private static readonly int MainTexId = Shader.PropertyToID("_MainTex");
        private static readonly int DarkColorId = Shader.PropertyToID("_DarkColor");

        //进入播放时使用本实例的网格，保留导入资产中的静态预览网格。
        private void Awake()
        {
#if UNITY_EDITOR
            if (previewObject) StopControlPreview();
#endif
            InitializePlayer();
            EvaluateAt(0f);
        }

        //给新组件填入可检查的共享材质。
        private void Reset() => AssignDefaultMaterials();

        //为游戏实例或导入器的首帧采样初始化网格和骨架。
        internal void InitializePlayer() => InitializePlayer(GetComponent<MeshFilter>(), GetComponent<MeshRenderer>());

        //编辑模式把临时网格交给预览节点，预制体继续引用导入资源。
        private void InitializePlayer(MeshFilter filter, MeshRenderer output)
        {
            _mesh = new Mesh { name = "SericDynamicMesh" };
            _mesh.MarkDynamic();
            _properties = new MaterialPropertyBlock();
            filter.sharedMesh = _mesh;
            _renderer = output;
            AssignDefaultMaterials();
            LoadSkeleton();
        }

        //从导入资产或旧版 TextAsset 创建骨架，记录实际绘制使用的图集索引。
        private unsafe void LoadSkeleton()
        {
            if (!skeletonData && !srbAsset) return;
            byte[] bytes = skeletonData ? skeletonData.Bytes : srbAsset.bytes;
            fixed (byte* ptr = bytes)
            {
                _skeleton = SericNative.seric_skeleton_load_srb(ptr, (UIntPtr)bytes.Length);
            }

            if (_skeleton != IntPtr.Zero)
            {
                uint count = SericNative.seric_skeleton_texture_count(_skeleton);
                for (uint i = 0; i < count; ++i)
                {
                    if (atlasTextures == null || i >= atlasTextures.Length || atlasTextures[i] == null)
                    {
                        Debug.LogError($"Seric 缺少第 {i + 1} 页图集。请在组件中补全图集和材质。", this);
                        return;
                    }
                    if (SericNative.seric_skeleton_texture_info(_skeleton, i, out uint id, out _, out _, null, UIntPtr.Zero))
                        _texturePages[id] = (int)i;
                }
                _instance = SericNative.seric_instance_create(_skeleton);
                RebasePhysicsPosition();
                SericNative.seric_instance_set_track(_instance, _skeleton, 0, defaultAnimation, looping, 1f, 0f);
                if (TryGetComponent<SericAnimation>(out var driver) && !string.IsNullOrEmpty(driver.initialSkin) && !SetSkin(driver.initialSkin))
                    Debug.LogWarning("Seric 找不到初始皮肤 " + driver.initialSkin, this);
                ApplyConfiguredSlotMaterials();
            }
            else Debug.LogError("无法读取 Seric 骨架：" + Marshal.PtrToStringUTF8(SericNative.seric_last_error()), this);
        }

        //在指定轨道播放索引对应的动作，可传入混合时间和轨道权重。
        public void PlayAnimation(int animIndex, bool isLoop = true, float mixDuration = 0.2f, uint track = 0, float alpha = 1f)
        {
            if (_instance != IntPtr.Zero)
            {
                SericNative.seric_instance_set_track(_instance, _skeleton, track, animIndex, isLoop, alpha, mixDuration);
            }
        }

        //切换为指定索引的皮肤。
        public void SetSkin(int skinIndex)
        {
            if (_instance != IntPtr.Zero)
            {
                SericNative.seric_instance_set_skin(_instance, _skeleton, skinIndex);
            }
        }

        // 同时叠加多套皮肤（如基础素体 + 护甲 + 武器）
        public unsafe void SetSkins(int[] skinIndices)
        {
            if (_instance == IntPtr.Zero)
            {
                return;
            }
            if (skinIndices == null || skinIndices.Length == 0)
            {
                SericNative.seric_instance_set_skins(_instance, _skeleton, null, 0);
                return;
            }
            fixed (int* ptr = skinIndices)
            {
                SericNative.seric_instance_set_skins(_instance, _skeleton, ptr, (uint)skinIndices.Length);
            }
        }

        // 查询指定插槽的挂点世界坐标与旋转角（度）
        public bool TryGetPointWorld(uint slotIndex, out Vector3 worldPos, out float worldRotationDeg)
        {
            worldPos = Vector3.zero;
            worldRotationDeg = 0f;
            if (_instance == IntPtr.Zero || _skeleton == IntPtr.Zero)
            {
                return false;
            }
            if (!SericNative.seric_instance_point_world(_instance, _skeleton, slotIndex, out float px, out float py, out float rot))
            {
                return false;
            }
            float invPpu = 1f / Mathf.Max(1f, pixelsPerUnit);
            worldPos = transform.TransformPoint(new Vector3(px * invPpu, py * invPpu, 0f));
            float angle = rot * Mathf.Deg2Rad;
            Vector3 axis = transform.TransformVector(new Vector3(Mathf.Cos(angle), Mathf.Sin(angle), 0f));
            worldRotationDeg = Mathf.Atan2(axis.y, axis.x) * Mathf.Rad2Deg;
            return true;
        }

        // 检测 Unity 世界坐标是否命中指定插槽的碰撞框多边形
        public bool HitTestBoundingBox(uint slotIndex, Vector3 worldPos)
        {
            if (_instance == IntPtr.Zero || _skeleton == IntPtr.Zero)
            {
                return false;
            }
            Vector3 local = transform.InverseTransformPoint(worldPos);
            float ppu = Mathf.Max(1f, pixelsPerUnit);
            return SericNative.seric_instance_bounding_box_hit_test(_instance, _skeleton, slotIndex, local.x * ppu, local.y * ppu);
        }

        //推动动画后更新网格和已订阅的骨骼挂点。
        public void Advance(float deltaSeconds)
        {
            if (_instance == IntPtr.Zero) return;
            float dt = Paused ? 0f : Mathf.Max(0f, deltaSeconds) * Mathf.Max(0f, PlaybackSpeed);
            Vector3 position = transform.position;
            Vector3 movement = position - previousPhysicsPosition;
            previousPhysicsPosition = position;
            if (dt > 0f && movement.sqrMagnitude > 0f)
            {
                Vector3 local = transform.InverseTransformVector(movement) * Mathf.Max(1f, pixelsPerUnit);
                TranslatePhysics(local.x, local.y);
            }
            if (Paused && controls.Count == 0) return;

            ApplyBoneControls();
            SericNative.seric_instance_update(_instance, _skeleton, dt);
            var events = SnapshotEvents();
            SubmitPose();
            DispatchEvents(events);
        }


        //保留用户为每种混合模式选择的材质，图集和暗色由每批绘制单独设置。
        private Material ResolveMaterial(uint mode)
        {
            return mode switch { 1 => additiveMaterial, 2 => multiplyMaterial, 3 => screenMaterial, _ => normalMaterial };
        }

        //按原生绘制顺序重建各子网格及其材质属性。
        private unsafe void RebuildMesh()
        {
            SericNative.Vertex* vPtr = SericNative.seric_instance_vertices(_instance, out uint vCount);
            uint* iPtr = SericNative.seric_instance_indices(_instance, out uint _);
            SericNative.Command* cPtr = SericNative.seric_instance_commands(_instance, out uint cCount);

            _verts.Clear();
            _uvs.Clear();
            _colors.Clear();
            float invPpu = 1f / Mathf.Max(1f, pixelsPerUnit);
            for (int i = 0; i < vCount; i++)
            {
                SericNative.Vertex v = vPtr[i];
                _verts.Add(new Vector3(v.x * invPpu, v.y * invPpu, 0f));
                _uvs.Add(new Vector2(v.u, 1f - v.v));
                _colors.Add(new Color(v.r, v.g, v.b, v.a));
            }

            _mesh.Clear();
            _mesh.indexFormat = vCount > 65535 ? UnityEngine.Rendering.IndexFormat.UInt32 : UnityEngine.Rendering.IndexFormat.UInt16;
            _mesh.SetVertices(_verts);
            _mesh.SetUVs(0, _uvs);
            _mesh.SetColors(_colors);
            _mesh.subMeshCount = (int)cCount;

            bool changed = _assigned.Length != (int)cCount;
            if (changed) _assigned = new Material[cCount];
            for (int c = 0; c < cCount; c++)
            {
                SericNative.Command cmd = cPtr[c];
                _subIndices.Clear();
                for (uint k = 0; k < cmd.indexCount; k++)
                {
                    _subIndices.Add((int)iPtr[cmd.indexOffset + k]);
                }
                _mesh.SetTriangles(_subIndices, c, false);
                uint matId = SericNative.seric_instance_command_material(_instance, (uint)c);
                Material material = ResolveCommandMaterial(matId, cmd.blendMode);
                if (_assigned[c] != material) { _assigned[c] = material; changed = true; }
            }
            _mesh.RecalculateBounds();
            if (changed) _renderer.sharedMaterials = _assigned;
            for (int c = 0; c < cCount; c++)
            {
                SericNative.Command cmd = cPtr[c];
                Texture2D page = Texture2D.whiteTexture;
                if (_runtimePages.TryGetValue(cmd.textureId, out var runtimePage)) page = runtimePage;
                else if (cmd.textureId != 0)
                {
                    if (!_texturePages.TryGetValue(cmd.textureId, out int i) || atlasTextures == null ||
                        i >= atlasTextures.Length || !atlasTextures[i])
                    {
                        _mesh.Clear();
                        if (_missingPage != cmd.textureId) Debug.LogError($"Seric 绘制缺少图集 ID {cmd.textureId}。", this);
                        _missingPage = cmd.textureId;
                        return;
                    }
                    page = atlasTextures[i];
                }
                SericNative.seric_instance_command_dark_color(_instance, (uint)c, out float dr, out float dg, out float db);
                _properties.Clear();
                _properties.SetTexture(MainTexId, page);
                _properties.SetColor(DarkColorId, new Color(dr, dg, db, 1f));
                _renderer.SetPropertyBlock(_properties, c);
            }
            _missingPage = null;
        }

        //随角色释放自己的原生实例和动态网格。
        private void OnDestroy() => ReleasePlayer();

        //导入器采样完成后也使用此入口归还临时资源。
        internal void ReleasePlayer()
        {
            ReleaseSkeleton();
            if (_mesh != null)
            {
                if (Application.isPlaying) Destroy(_mesh);
                else DestroyImmediate(_mesh);
                _mesh = null;
            }
        }

        //释放原生句柄和页表，切换骨架时复用 Unity 网格。
        private void ReleaseSkeleton()
        {
            if (_instance != IntPtr.Zero) SericNative.seric_instance_free(_instance);
            if (_skeleton != IntPtr.Zero) SericNative.seric_skeleton_free(_skeleton);
            _instance = _skeleton = IntPtr.Zero;
            ReleaseRuntimePages();
            ResetCustomSlotMaterialTable();
            _texturePages.Clear();
            _missingPage = null;
        }
    }

}
