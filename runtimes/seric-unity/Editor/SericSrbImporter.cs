using System;
using System.IO;
using UnityEditor;
using UnityEditor.AssetImporters;
using UnityEngine;
using UnityEngine.Rendering;

namespace Seric.Unity.Editor
{
    //把 SRB 导入为可拖入场景的模型预制体，重新导入时沿用同一组子资源标识。
    [ScriptedImporter(4, "srb")]
    public sealed class SericSrbImporter : ScriptedImporter
    {
        [Tooltip("按骨架纹理表的顺序指定改名或移位的贴图。空位置按导出路径查找。")]
        public Texture2D[] atlasOverrides;
        [InspectorName("按需创建挂点"), Tooltip("骨骼和插槽可直接在骨架浏览器中选择。关闭后生成完整 Transform 层级。")]
        public bool compactHierarchy;

        //生成骨架数据、骨骼与插槽，并把第一帧固化为编辑模式可见的网格。
        public override void OnImportAsset(AssetImportContext ctx)
        {
            var data = SericSkeletonAsset.FromBytes(File.ReadAllBytes(ctx.assetPath));
            string stem = Path.GetFileNameWithoutExtension(ctx.assetPath);
            data.name = stem + " Skeleton";
            ctx.AddObjectToAsset("skeleton", data);
            var root = new GameObject(stem);
            var rig = root.AddComponent<SericSkeletonRenderer>();
            rig.skeletonData = data;
            rig.atlasTextures = SericAtlasBinding.Resolve(ctx.assetPath, data.Info, atlasOverrides, ctx);
            string[] modes = { "Normal", "Additive", "Multiply", "Screen" };
            var materials = new Material[modes.Length];
            for (int i = 0; i < modes.Length; i++)
            {
                string path = "Packages/com.seric.runtime/Runtime/Resources/Seric/" + modes[i] + ".mat";
                ctx.DependsOnArtifact(path);
                materials[i] = AssetDatabase.LoadAssetAtPath<Material>(path);
                if (!materials[i]) throw new InvalidDataException("缺少 Seric 材质 " + path);
            }
            rig.normalMaterial = materials[0];
            rig.additiveMaterial = materials[1];
            rig.multiplyMaterial = materials[2];
            rig.screenMaterial = materials[3];
            var renderer = root.GetComponent<MeshRenderer>();
            renderer.shadowCastingMode = ShadowCastingMode.Off;
            renderer.receiveShadows = false;
            var hierarchy = BuildHierarchy(rig, data.Info, compactHierarchy);
            ctx.AddObjectToAsset("prefab", root);
            ctx.SetMainObject(root);
            bool complete = true;
            for (int i = 0; i < rig.atlasTextures.Length; i++)
            {
                if (rig.atlasTextures[i]) continue;
                ctx.LogImportWarning($"找不到第 {i + 1} 页图集 {data.Info.textures[i].path}。请在此 SRB 的 Atlas Overrides 指定贴图后点击 Apply。");
                complete = false;
            }
            if (complete) BakeFirstFrame(ctx, rig, hierarchy, renderer);
        }

        //按拓扑顺序创建骨骼，在对应骨骼下布置插槽，整套角色共用根节点的渲染器。
        private static SericBoneHierarchy BuildHierarchy(SericSkeletonRenderer rig, SericSkeletonInfo info, bool compact)
        {
            var hierarchy = rig.gameObject.AddComponent<SericBoneHierarchy>();
            hierarchy.source = rig.skeletonData;
            if (compact) return hierarchy;
            var holder = new GameObject("Bones").transform;
            holder.SetParent(rig.transform, false);
            hierarchy.bones = new Transform[info.bones.Length];
            hierarchy.slots = new Transform[info.slots.Length];
            foreach (int i in info.update_order)
            {
                var def = info.bones[i];
                var node = new GameObject(def.name).transform;
                node.SetParent(def.parentIndex < 0 ? holder : hierarchy.bones[def.parentIndex], false);
                hierarchy.bones[i] = node;
                node.localPosition = new Vector3(def.setup.x, def.setup.y, 0) / rig.pixelsPerUnit;
                node.localRotation = Quaternion.Euler(0, 0, def.setup.rotation + def.setup.shear_x);
            }
            for (int i = 0; i < info.slots.Length; i++)
            {
                var slot = info.slots[i];
                var node = new GameObject("Slot · " + slot.name).transform;
                node.SetParent(hierarchy.bones[slot.bone_index], false);
                hierarchy.slots[i] = node;
            }
            return hierarchy;
        }

        //将原生首帧的批次贴图和暗色写入预览材质，场景和预制体模式都能直接显示。
        private static void BakeFirstFrame(AssetImportContext ctx, SericSkeletonRenderer rig, SericBoneHierarchy hierarchy, MeshRenderer renderer)
        {
            var filter = rig.GetComponent<MeshFilter>();
            Mesh preview;
            Material[] materials;
            try
            {
                rig.InitializePlayer();
                if (!rig.IsInitialized) throw new InvalidDataException("Seric 原生运行时未能创建骨架。");
                rig.EvaluateAt(0f);
                rig.previewSlotRanges = rig.SelectionRanges;
                var matrices = new Matrix4x4[rig.Info.bones.Length];
                for (int i = 0; i < matrices.Length; i++) rig.TryGetBoneMatrix((uint)i, out matrices[i]);
                rig.skeletonData.previewBones = matrices;
                hierarchy.SyncPose();
                preview = UnityEngine.Object.Instantiate(filter.sharedMesh);
                preview.name = "首帧网格";
                ctx.AddObjectToAsset("first-frame-mesh", preview);
                materials = renderer.sharedMaterials;
                var block = new MaterialPropertyBlock();
                for (int i = 0; i < materials.Length; i++)
                {
                    renderer.GetPropertyBlock(block, i);
                    var material = new Material(materials[i]) { name = $"首帧 {i + 1} · {materials[i].name}" };
                    var page = block.GetTexture("_MainTex");
                    if (page != Texture2D.whiteTexture) material.mainTexture = page;
                    material.SetColor("_DarkColor", block.GetColor("_DarkColor"));
                    ctx.AddObjectToAsset("first-frame-material-" + i, material);
                    materials[i] = material;
                    renderer.SetPropertyBlock(null, i);
                }
            }
            finally { rig.ReleasePlayer(); }
            filter.sharedMesh = preview;
            renderer.sharedMaterials = materials;
        }
    }
}
