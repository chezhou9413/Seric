using System;
using System.Collections.Generic;
using System.Runtime.CompilerServices;
using UnityEngine;

[assembly: InternalsVisibleTo("Seric.Unity.Editor")]
[assembly: InternalsVisibleTo("Seric.Unity.Timeline")]

namespace Seric.Unity
{
    // 在 Inspector 中按插槽原名绑定自定义材质（火焰/溶解/噪声置换等）
    [Serializable]
    public struct SlotMaterialOverride
    {
        public string slotName;
        public Material material;
    }

    //为游戏逻辑提供动作、挂点、碰撞轮廓和物理控制。
    public partial class SericSkeletonRenderer
    {
        private readonly Dictionary<uint, Material> _customMaterialById = new Dictionary<uint, Material>();
        private readonly Dictionary<Material, uint> _customMaterialIds = new Dictionary<Material, uint>();
        private uint _nextCustomMaterialId = 1;
        private TextAsset _indexedSource;
        private SericSkeletonInfo _legacyInfo;
        private SericSkeletonInfo _runtimeInfo;
        public bool IsInitialized => _instance != IntPtr.Zero;
        public bool Paused { get; set; }
        public float PlaybackSpeed { get; set; } = 1f;
        public event Action PoseUpdated;
#if UNITY_EDITOR
        [SerializeField, HideInInspector] internal int[] previewSlotRanges;
        [NonSerialized] private int[] liveSlotRanges;
        internal int[] SelectionRanges => IsInitialized ? liveSlotRanges : previewSlotRanges;
        internal int SelectionRevision { get; private set; }
#endif

        //直接导入的 SRB 共享索引，旧式 .bytes 在第一次按名称查询时读取。
        public SericSkeletonInfo Info
        {
            get
            {
                if (_runtimeInfo != null) return _runtimeInfo;
                if (skeletonData != null) return skeletonData.Info;
                if (srbAsset == null) return null;
                if (_indexedSource != srbAsset)
                {
                    _legacyInfo = SericSkeletonInfo.Read(srbAsset.bytes);
                    _indexedSource = srbAsset;
                }
                return _legacyInfo;
            }
        }

        //只补全空槽，用户指定的材质继续由当前角色使用。
        public void AssignDefaultMaterials()
        {
            if (!normalMaterial) normalMaterial = LoadMaterial("Normal");
            if (!additiveMaterial) additiveMaterial = LoadMaterial("Additive");
            if (!multiplyMaterial) multiplyMaterial = LoadMaterial("Multiply");
            if (!screenMaterial) screenMaterial = LoadMaterial("Screen");
        }

        //读取运行时包随附的持久材质。
        private static Material LoadMaterial(string name) =>
            Resources.Load<Material>("Seric/" + name) ?? throw new InvalidOperationException("找不到 Seric 材质 " + name);

        //为脚本创建的组件加载骨架和按页排列的纹理，立即更新已初始化实例的画面。
        public void SetSkeleton(SericSkeletonAsset data, Texture2D[] pages)
        {
            if (!data) throw new ArgumentNullException(nameof(data));
            skeletonData = data;
            srbAsset = null;
            atlasTextures = pages;
            if (!_mesh) return;
            ReleaseSkeleton();
            _mesh.Clear();
            LoadSkeleton();
            EvaluateAt(0f);
        }

        //按动作名切换，名称不存在或角色尚未初始化时返回 false。
        public bool PlayAnimation(string name, bool isLoop = true, float mixDuration = 0.2f, uint track = 0, float alpha = 1f)
        {
            int index = Info?.FindAnimation(name) ?? -1;
            if (!IsInitialized || index < 0) return false;
            PlayAnimation(index, isLoop, mixDuration, track, alpha);
            return true;
        }

        //移除单条动画轨。
        public void ClearTrack(uint track) => PlayAnimation(-1, false, 0f, track);

        //按名称应用骨架中的皮肤。
        public bool SetSkin(string name)
        {
            int index = Info?.FindSkin(name) ?? -1;
            if (!IsInitialized || index < 0) return false;
            SetSkin(index);
            return true;
        }

        //依次叠加命名皮肤；任一名称不存在时保留整套当前装扮。
        public bool TrySetSkins(params string[] names)
        {
            if (!IsInitialized || Info == null || names == null) return false;
            var ids = new int[names.Length];
            for (int i = 0; i < ids.Length; i++)
            {
                ids[i] = Info.FindSkin(names[i]);
                if (ids[i] < 0) return false;
            }
            SetSkins(ids);
            return true;
        }

        //立即采样主轨至指定秒数并提交画面，跳转时不重发经过的事件。
        public void EvaluateAt(float seconds)
        {
            if (!IsInitialized) return;
            RebasePhysicsPosition();
            ApplyBoneControls();
            SericNative.seric_instance_evaluate(_instance, _skeleton, Mathf.Max(0f, seconds));
            SubmitPose();
        }

        //让网格与挂点观察到同一次原生求解。
        private unsafe void SubmitPose()
        {
#if UNITY_EDITOR
            int count = Info?.slots.Length ?? 0;
            if (count > 0)
            {
                if (liveSlotRanges == null || liveSlotRanges.Length != count * 2) liveSlotRanges = new int[count * 2];
                fixed (int* p = liveSlotRanges) SericNative.seric_instance_render_slot_ranges(_instance, _skeleton, p, (uint)count);
            }
            else SericNative.seric_instance_build_render(_instance, _skeleton);
            ++SelectionRevision;
#else
            SericNative.seric_instance_build_render(_instance, _skeleton);
#endif
            RebuildMesh();
            PoseUpdated?.Invoke();
        }

        //Canvas 使用同一次求解生成的子网格、纹理和染色。
        public Mesh CurrentMesh => _mesh;

        //按子网格索引读取真正提交到 MeshRenderer 的参数。
        public unsafe bool GetBatchAppearance(int index, out Texture texture, out Color dark, out uint blend)
        {
            texture = null; dark = Color.black; blend = 0;
            if (!IsInitialized || !_mesh || index < 0 || index >= _mesh.subMeshCount) return false;
            var commands = SericNative.seric_instance_commands(_instance, out var count);
            if (index >= count) return false;
            blend = commands[index].blendMode;
            _renderer.GetPropertyBlock(_properties, index);
            texture = _properties.GetTexture(MainTexId);
            dark = _properties.GetColor(DarkColorId);
            return true;
        }

        //按插槽原名替换为自定义材质，传 null 恢复默认合批材质；同一材质复用于相邻插槽时自动合批。
        public bool SetSlotMaterial(string slotName, Material material)
        {
            int index = string.IsNullOrEmpty(slotName) ? -1 : (Info?.FindSlot(slotName) ?? -1);
            return IsInitialized && index >= 0 && SetSlotMaterial((uint)index, material);
        }

        //按插槽编号替换为自定义材质，传 null 恢复默认合批材质。
        public bool SetSlotMaterial(uint slotIndex, Material material)
        {
            if (!IsInitialized) return false;
            uint matId = RegisterCustomMaterial(material);
            if (!SericNative.seric_instance_set_slot_material(_instance, slotIndex, matId)) return false;
            SubmitPose();
            return true;
        }

        //清除单个插槽的自定义材质覆盖并恢复默认合批。
        public bool ClearSlotMaterial(string slotName) => SetSlotMaterial(slotName, null);

        //清除全部插槽的自定义材质覆盖并恢复默认合批。
        public void ClearSlotMaterials()
        {
            ResetCustomSlotMaterialTable();
            if (!IsInitialized) return;
            SericNative.seric_instance_clear_slot_materials(_instance);
            SubmitPose();
        }

        //读取指定批次对应的自定义材质；未覆盖时返回 null，由调用方使用默认混合材质。
        public Material GetBatchCustomMaterial(int index)
        {
            if (!IsInitialized || index < 0) return null;
            uint matId = SericNative.seric_instance_command_material(_instance, (uint)index);
            return matId != 0 && _customMaterialById.TryGetValue(matId, out var custom) && custom ? custom : null;
        }

        //将 Inspector 配置的插槽材质覆盖应用到刚创建的原生实例。
        private void ApplyConfiguredSlotMaterials()
        {
            ResetCustomSlotMaterialTable();
            if (!IsInitialized || customSlotMaterials == null || customSlotMaterials.Count == 0 || Info == null) return;
            foreach (var entry in customSlotMaterials)
            {
                if (string.IsNullOrEmpty(entry.slotName) || !entry.material) continue;
                int index = Info.FindSlot(entry.slotName);
                if (index < 0)
                {
                    Debug.LogWarning($"Seric 自定义材质找不到插槽 {entry.slotName}", this);
                    continue;
                }
                SericNative.seric_instance_set_slot_material(_instance, (uint)index, RegisterCustomMaterial(entry.material));
            }
        }

        //按材质对象分配稳定非零 ID，相同材质复用同一 ID 以保留相邻插槽合批。
        private uint RegisterCustomMaterial(Material material)
        {
            if (!material) return 0;
            if (_customMaterialIds.TryGetValue(material, out uint existing)) return existing;
            uint id = _nextCustomMaterialId++;
            _customMaterialIds[material] = id;
            _customMaterialById[id] = material;
            return id;
        }

        private Material ResolveCommandMaterial(uint materialId, uint blendMode) =>
            materialId != 0 && _customMaterialById.TryGetValue(materialId, out var custom) && custom
                ? custom
                : ResolveMaterial(blendMode);

        private void ResetCustomSlotMaterialTable()
        {
            _customMaterialById.Clear();
            _customMaterialIds.Clear();
            _nextCustomMaterialId = 1;
        }

        //读取以角色为坐标系的骨骼仿射矩阵，平移已换算为 Unity 单位。
        internal bool TryGetBoneMatrix(uint boneIndex, out Matrix4x4 matrix)
        {
            matrix = Matrix4x4.identity;
            if (!IsInitialized || !SericNative.seric_instance_bone_world(_instance, boneIndex, out var b)) return false;
            float ppu = Mathf.Max(1f, pixelsPerUnit);
            matrix.m00 = b.a; matrix.m01 = b.b; matrix.m03 = b.tx / ppu;
            matrix.m10 = b.c; matrix.m11 = b.d; matrix.m13 = b.ty / ppu;
            return true;
        }

        //返回含翻转和斜切的精确世界矩阵，挂接物体可按需使用两个基向量。
        public bool TryGetBoneWorldMatrix(uint boneIndex, out Matrix4x4 matrix)
        {
            if (!TryGetBoneMatrix(boneIndex, out matrix)) return false;
            matrix = transform.localToWorldMatrix * matrix;
            return true;
        }

        //游戏使用当前姿态，编辑器可直接查看已烘焙的首帧。
        internal bool TryGetDisplayBoneMatrix(int index, out Matrix4x4 matrix)
        {
            if (IsInitialized) return TryGetBoneMatrix((uint)index, out matrix);
#if UNITY_EDITOR
            if (skeletonData && skeletonData.previewBones != null && index >= 0 && index < skeletonData.previewBones.Length)
            {
                matrix = skeletonData.previewBones[index];
                return true;
            }
#endif
            matrix = Matrix4x4.identity;
            return false;
        }

        //把当前插槽的碰撞多边形写入可重复使用的列表，坐标已经转换到 Unity 世界空间。
        public unsafe int GetBoundingBoxVertices(uint slotIndex, List<Vector3> points)
        {
            points.Clear();
            if (!IsInitialized) return 0;
            uint count = SericNative.seric_instance_bounding_box_vertices(_instance, _skeleton, slotIndex, null, 0);
            if (count == 0) return 0;
            int length = checked((int)count * 2);
            if (_boxCoordinates.Length < length) Array.Resize(ref _boxCoordinates, length);
            fixed (float* xy = _boxCoordinates)
                count = SericNative.seric_instance_bounding_box_vertices(_instance, _skeleton, slotIndex, xy, count);
            float ppu = Mathf.Max(1f, pixelsPerUnit);
            for (int i = 0; i < count; i++)
                points.Add(transform.TransformPoint(new Vector3(_boxCoordinates[2 * i] / ppu, _boxCoordinates[2 * i + 1] / ppu)));
            return points.Count;
        }
        private float[] _boxCoordinates = Array.Empty<float>();

        //记录当前世界位置作为下一帧的位移起点。
        internal void RebasePhysicsPosition() => previousPhysicsPosition = transform.position;

        //提交游戏额外提供的骨架像素位移，右和上为正。
        public bool TranslatePhysics(float dx, float dy) => IsInitialized && SericNative.seric_instance_translate_physics(_instance, dx, dy);

        //瞬移后从当前位置重新开始物理积分。
        public void ResetPhysics()
        {
            RebasePhysicsPosition();
            if (IsInitialized) SericNative.seric_instance_reset_physics(_instance);
        }

        //设置骨架物理约束的启用状态、风力偏移和重力比例。
        public void SetPhysicsParameters(bool enabled, float windOffset, float gravityScale)
        {
            if (IsInitialized) SericNative.seric_instance_set_physics_params(_instance, enabled, windOffset, gravityScale);
        }
    }
}
