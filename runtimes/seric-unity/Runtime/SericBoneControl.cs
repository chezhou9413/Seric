using System;
using UnityEngine;

namespace Seric.Unity
{
    //挂在真实骨骼节点或按需生成的骨骼挂点上，用 Transform 驱动游戏姿态。
    [ExecuteAlways, DisallowMultipleComponent, AddComponentMenu("Seric/Seric Bone Control")]
    public sealed class SericBoneControl : MonoBehaviour
    {
        [InspectorName("驱动位置")] public bool position = true;
        [InspectorName("驱动旋转")] public bool rotation = true;
        private SericSkeletonRenderer rig;
        private int index = -1;
#if UNITY_EDITOR
        private Matrix4x4 lastMatrix;
        private int lastChannels = -1;
#endif

        //识别当前节点在导入角色中的骨骼索引。
        private void OnEnable()
        {
            if (TryGetComponent<SericBoneFollower>(out var follower) && !follower.useSlot && follower.source)
            {
                rig = follower.source;
                index = rig.Info?.FindBone(follower.targetName) ?? -1;
            }
            else
            {
                var hierarchy = GetComponentInParent<SericBoneHierarchy>();
                if (hierarchy && hierarchy.bones != null)
                {
                    rig = hierarchy.GetComponent<SericSkeletonRenderer>();
                    index = Array.IndexOf(hierarchy.bones, transform);
                }
            }
            if (rig && index >= 0)
            {
                if (!rig.AddControl(index, this)) { Debug.LogWarning("此骨骼已由另一个控制节点驱动。", this); index = -1; }
            }
            else Debug.LogWarning("请在骨架浏览器选中骨骼，使用「用 Transform 驱动此骨骼」。", this);
        }

        //将场景手柄换算到角色空间，角色根节点可平移、旋转、翻转或缩放。
        internal void Apply()
        {
            var relative = rig.transform.worldToLocalMatrix * transform.localToWorldMatrix;
            rig.SetBoneTarget(index, (Vector3)relative.GetColumn(3),
                Mathf.Atan2(relative.m10, relative.m00) * Mathf.Rad2Deg, position, rotation);
        }

#if UNITY_EDITOR
        //编辑模式仅在场景发生变化时重新采样，正常游戏由动画时钟驱动。
        private void Update()
        {
            if (!rig || index < 0 || Application.IsPlaying(gameObject) || !gameObject.scene.IsValid() || !gameObject.scene.isLoaded) return;
            var matrix = rig.transform.worldToLocalMatrix * transform.localToWorldMatrix;
            int channels = (position ? 1 : 0) | (rotation ? 2 : 0);
            if (lastMatrix == matrix && lastChannels == channels && rig.IsInitialized) return;
            lastMatrix = matrix;
            lastChannels = channels;
            rig.PreviewControls();
        }
#endif
        //关闭组件立即将对应通道归还给动画。
        private void OnDisable()
        {
            if (rig && index >= 0) rig.RemoveControl(index, this);
        }
    }
}
