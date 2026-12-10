using System;
using System.IO;
using System.IO.Compression;
using System.Text;
using Newtonsoft.Json;
using UnityEngine;
using UnityEngine.Scripting;

namespace Seric.Unity
{
    //保留原始 SRB，所有角色实例共享导入时提取的名称和层级。
    public sealed class SericSkeletonAsset : ScriptableObject
    {
        [SerializeField, HideInInspector] private byte[] bytes;
        [SerializeField, HideInInspector] private SericSkeletonInfo info;
#if UNITY_EDITOR
        [SerializeField, HideInInspector] internal Matrix4x4[] previewBones;
#endif
        internal byte[] Bytes => bytes;
        public SericSkeletonInfo Info => info;

        //由导入器创建独立于场景的骨架数据。
        public static SericSkeletonAsset FromBytes(byte[] source)
        {
            var metadata = SericSkeletonInfo.Read(source);
            var asset = CreateInstance<SericSkeletonAsset>();
            asset.bytes = source;
            asset.info = metadata;
            return asset;
        }
    }

    //只读取索引所需的字段，网格和关键帧交给原生运行时解码。
    [Serializable, JsonObject(MemberSerialization.OptIn)]
    public sealed class SericSkeletonInfo
    {
        [Serializable] public class Named { public string name; }
        [Serializable] public sealed class Clip : Named { public float duration; }
        [Serializable] public sealed class Slot : Named { public int bone_index; }
        [Serializable] public sealed class Page : Named { public string path; }
        [Serializable] public sealed class ConstraintInfo : Named { public string kind; }
        [Serializable] public sealed class StateParamInfo : Named { public string kind; }
        [Serializable] public sealed class StateMachineInfo : Named
        {
            public int default_state;
            public string[] states = Array.Empty<string>();
            public StateParamInfo[] parameters = Array.Empty<StateParamInfo>();
        }
        [Serializable] public sealed class Pose { public float x, y, rotation, shear_x; }
        [Serializable] public sealed class Bone : Named
        {
            public float length;
            public Pose setup;
            [JsonIgnore] public int parentIndex = -1;
            [Preserve, JsonProperty("parent")] private int? Parent { set => parentIndex = value ?? -1; }
        }

        [JsonProperty] public Bone[] bones = Array.Empty<Bone>();
        [JsonProperty] public Slot[] slots = Array.Empty<Slot>();
        [JsonProperty] public Clip[] animations = Array.Empty<Clip>();
        [JsonProperty] public Named[] skins = Array.Empty<Named>();
        [JsonProperty] public Page[] textures = Array.Empty<Page>();
        [JsonProperty] public ConstraintInfo[] constraints = Array.Empty<ConstraintInfo>();
        [JsonProperty] public Named[] blend_pads = Array.Empty<Named>();
        [JsonProperty] public StateMachineInfo state_machine;
        [JsonProperty] public int[] update_order = Array.Empty<int>();

        //按导出名称查询骨骼，未命中时返回 -1。
        public int FindBone(string name) => Array.FindIndex(bones, b => b.name == name);
        //按导出名称查询插槽。
        public int FindSlot(string name) => Array.FindIndex(slots, s => s.name == name);
        //按导出名称查询动作。
        public int FindAnimation(string name) => Array.FindIndex(animations, a => a.name == name);
        //按导出名称查询皮肤。
        public int FindSkin(string name) => Array.FindIndex(skins, s => s.name == name);
        //按导出名称查询约束。
        public int FindConstraint(string name) => Array.FindIndex(constraints, c => c.name == name);
        //按导出名称查询 2.5D 混合盘。
        public int FindBlendPad(string name) => Array.FindIndex(blend_pads, p => p.name == name);

        //校验 SRB 文件头、载荷长度和校验和，解压索引所需的轻量元数据。
        public static SericSkeletonInfo Read(byte[] bytes)
        {
            const int header = 20;
            if (bytes == null || bytes.Length < header || bytes[0] != 'S' || bytes[1] != 'R' ||
                bytes[2] != 'B' || bytes[3] != 0)
                throw new InvalidDataException("需要 Seric 导出的 SRB 骨架。");
            uint metaLen = ReadUInt32(bytes, 4);
            uint bodyLen = ReadUInt32(bytes, 16);
            long total = (long)metaLen + bodyLen;
            if (total > bytes.Length - header) throw new InvalidDataException("SRB 载荷已截断。");
            if (Fnv1a32(bytes, header, (int)total) != ReadUInt32(bytes, 8))
                throw new InvalidDataException("SRB 校验和不匹配。");
            if (metaLen < 6 || (bytes[header] & 0x0F) != 8 || (bytes[header + 1] & 0x20) != 0 ||
                (((bytes[header] << 8) | bytes[header + 1]) % 31) != 0)
                throw new InvalidDataException("SRB 元数据 Zlib 头无效。");
            using var raw = new MemoryStream(bytes, header + 2, (int)metaLen - 6, false);
            using var deflate = new DeflateStream(raw, CompressionMode.Decompress);
            using var text = new StreamReader(deflate, Encoding.UTF8);
            using var reader = new JsonTextReader(text) { DateParseHandling = DateParseHandling.None };
            return new JsonSerializer().Deserialize<SericSkeletonInfo>(reader)
                ?? throw new InvalidDataException("SRB 缺少骨架数据。");
        }

        //计算与 Rust 侧一致的 32 位 FNV-1a 校验和。
        private static uint Fnv1a32(byte[] bytes, int offset, int count)
        {
            uint hash = 2166136261u;
            for (int i = offset; i < offset + count; i++)
                hash = unchecked((hash ^ bytes[i]) * 16777619u);
            return hash;
        }

        //按照 SRB 的小端格式读取长度与校验和。
        private static uint ReadUInt32(byte[] bytes, int i) =>
            (uint)(bytes[i] | bytes[i + 1] << 8 | bytes[i + 2] << 16 | bytes[i + 3] << 24);
    }
}
