using System.Collections.Generic;
using UnityEngine;

namespace Seric.Unity
{
    //将手动骨骼和插槽换装作用于当前实例。
    public partial class SericSkeletonRenderer
    {
        private readonly Dictionary<int, SericBoneControl> controls = new Dictionary<int, SericBoneControl>();

        //位置使用角色局部 Unity 单位，角度围绕角色 Z 轴，两个开关均关闭时恢复动画。
        public bool SetBoneTarget(int boneIndex, Vector2 target, float angle, bool position = true, bool rotation = true)
        {
            if (!IsInitialized || boneIndex < 0) return false;
            float ppu = Mathf.Max(1f, pixelsPerUnit);
            uint flags = (position ? 1u : 0u) | (rotation ? 2u : 0u);
            return SericNative.seric_instance_set_bone_target(_instance, (uint)boneIndex, flags, target.x * ppu, target.y * ppu, angle);
        }

        //按插槽和附件的原名切换，空串隐藏，null 恢复工程的动画与皮肤。
        public bool SetSlotAttachment(string slotName, string attachment)
        {
            int slot = Info?.FindSlot(slotName) ?? -1;
            if (slot < 0 || !IsInitialized || !SericNative.seric_instance_set_slot_attachment(_instance, _skeleton, (uint)slot, attachment)) return false;
            RefreshControlledPose();
            return true;
        }

        //注册可在 Inspector 禁用的骨骼控制节点。
        internal bool AddControl(int index, SericBoneControl control)
        {
            if (controls.ContainsKey(index)) return false;
            controls.Add(index, control);
            return true;
        }

        //供真实层级与跟随节点判断哪些轴由用户写入。
        internal bool TryGetControl(int index, out SericBoneControl control) => controls.TryGetValue(index, out control);

        //释放当前注册的节点并重新显示动画姿态。
        internal void RemoveControl(int index, SericBoneControl control)
        {
            if (!controls.TryGetValue(index, out var current) || current != control) return;
            controls.Remove(index);
            SetBoneTarget(index, Vector2.zero, 0f, false, false);
#if UNITY_EDITOR
            if (previewObject && controls.Count == 0 && timelinePreviews == 0) { StopControlPreview(); return; }
#endif
            if (IsInitialized) RefreshControlledPose();
        }

        //采样发生在原生世界矩阵、约束和蒙皮求解之前。
        private void ApplyBoneControls()
        {
            foreach (var control in controls.Values) control.Apply();
        }

        //保留轨道时钟与过渡状态，仅重新求解当前帧。
        private void RefreshControlledPose()
        {
            ApplyBoneControls();
            SericNative.seric_instance_refresh(_instance, _skeleton);
            SubmitPose();
        }

#if UNITY_EDITOR
        private GameObject previewObject;
        private bool previousForceOff;
        private int timelinePreviews;

        //多个 Timeline 轨道共享一个编辑器预览实例。
        internal void BeginTimelinePreview()
        {
            ++timelinePreviews;
            if (!IsInitialized) PreviewControls();
        }

        //最后一个预览使用者离开后才归还编辑器临时网格。
        internal void EndTimelinePreview()
        {
            timelinePreviews = Mathf.Max(0, timelinePreviews - 1);
            if (previewObject && timelinePreviews == 0 && controls.Count == 0) StopControlPreview();
        }
        internal Mesh DisplayMesh => _mesh ? _mesh : GetComponent<MeshFilter>().sharedMesh;
        internal MeshRenderer DisplayRenderer => _mesh ? _renderer : GetComponent<MeshRenderer>();

        //通过非持久节点预览蒙皮；编辑场景和 Prefab Mode 共用导入的网格、材质与图集。
        internal void PreviewControls()
        {
            if (!isActiveAndEnabled || !skeletonData) return;
            if (!previewObject)
            {
                previewObject = new GameObject("Seric 骨骼预览") { hideFlags = HideFlags.HideAndDontSave };
                previewObject.transform.SetParent(transform, false);
                var original = GetComponent<MeshRenderer>();
                previousForceOff = original.forceRenderingOff;
                var output = previewObject.AddComponent<MeshRenderer>();
                output.sortingLayerID = original.sortingLayerID;
                output.sortingOrder = original.sortingOrder;
                InitializePlayer(previewObject.AddComponent<MeshFilter>(), output);
                if (!IsInitialized) { StopControlPreview(); return; }
                original.forceRenderingOff = true;
            }
            RefreshControlledPose();
        }

        //关闭预览时恢复原网格的可见性，释放编辑器临时资源。
        private void StopControlPreview()
        {
            GetComponent<MeshRenderer>().forceRenderingOff = previousForceOff;
            ReleasePlayer();
            DestroyImmediate(previewObject);
            previewObject = null;
            if (TryGetComponent<SericBoneHierarchy>(out var hierarchy)) hierarchy.RestorePreviewBones();
        }
#endif
    }
}
