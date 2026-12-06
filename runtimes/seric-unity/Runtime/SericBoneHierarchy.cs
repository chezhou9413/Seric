using UnityEngine;

namespace Seric.Unity
{
    //将原生骨骼的位置和朝向同步到预制体中的挂接节点。
    [ExecuteAlways, DisallowMultipleComponent, RequireComponent(typeof(SericSkeletonRenderer))]
    public sealed class SericBoneHierarchy : MonoBehaviour
    {
        [SerializeField, HideInInspector] internal Transform[] bones;
        [SerializeField, HideInInspector] internal Transform[] slots;
        [SerializeField, HideInInspector] internal SericSkeletonAsset source;
        private SericSkeletonRenderer _renderer;
        private Vector2[] _positions;
        private float[] _angles;

        //通过原始骨骼索引取得可挂接物体的节点。
        public Transform GetBoneTransform(int index) => Mount(false, index);
        //通过原始插槽索引取得所属骨骼下的节点。
        public Transform GetSlotTransform(int index) => Mount(true, index);

        //按导出名称找到插槽挂点，角色没有对应插槽时返回 false。
        public bool TryGetSlot(string name, out Transform node)
        {
            int index = source ? source.Info.FindSlot(name) : -1;
            node = index >= 0 ? GetSlotTransform(index) : null;
            return node != null;
        }

        //查询已生成的挂点，不因编辑器浏览或拾取而创建对象。
        internal Transform ExistingMount(bool slot, int index)
        {
            var nodes = slot ? slots : bones;
            if (nodes != null && index >= 0 && index < nodes.Length && nodes[index]) return nodes[index];
            if (!source) return null;
            string name = slot ? source.Info.slots[index].name : source.Info.bones[index].name;
            foreach (var follower in GetComponentsInChildren<SericBoneFollower>(true))
                if (follower.source == GetComponent<SericSkeletonRenderer>() && follower.useSlot == slot && follower.targetName == name)
                    return follower.transform;
            return null;
        }

        //轻量角色仅为脚本实际请求的目标建立跟随节点。
        private Transform Mount(bool slot, int index)
        {
            var existing = ExistingMount(slot, index);
            if (existing) return existing;
            string name = slot ? source.Info.slots[index].name : source.Info.bones[index].name;
            var node = new GameObject((slot ? "Slot · " : "Bone · ") + name);
            node.transform.SetParent(transform, false);
            var follower = node.AddComponent<SericBoneFollower>();
            follower.source = GetComponent<SericSkeletonRenderer>();
            follower.targetName = name;
            follower.useSlot = slot;
            follower.RefreshPose();
            return node.transform;
        }

        //在网格完成本帧姿态更新后同步挂接点。
        private void OnEnable()
        {
            _renderer = GetComponent<SericSkeletonRenderer>();
            _renderer.PoseUpdated += SyncPose;
        }

        //在角色停用时取消挂接点同步。
        private void OnDisable() => _renderer.PoseUpdated -= SyncPose;

#if UNITY_EDITOR
        //退出驱动预览后按导入首帧恢复骨骼节点。
        internal void RestorePreviewBones() => SyncPose();
#endif
        //根据父骨骼的真实方向还原局部位置，避免镜像和非等比缩放导致挂点漂移。
        internal void SyncPose()
        {
            var rig = _renderer != null ? _renderer : GetComponent<SericSkeletonRenderer>();
            if (bones == null || bones.Length == 0 || source != rig.skeletonData) return;
            if (_positions == null || _positions.Length != bones.Length)
            {
                _positions = new Vector2[bones.Length];
                _angles = new float[bones.Length];
            }
            var defs = rig.Info.bones;
            foreach (int i in rig.Info.update_order)
            {
                if (!rig.TryGetDisplayBoneMatrix(i, out var m)) return;
                _positions[i] = new Vector2(m.m03, m.m13);
                _angles[i] = Mathf.Atan2(m.m10, m.m00);
                int parent = defs[i].parentIndex;
                var offset = _positions[i];
                float angle = _angles[i];
                if (parent >= 0)
                {
                    var delta = offset - _positions[parent];
                    float cos = Mathf.Cos(_angles[parent]), sin = Mathf.Sin(_angles[parent]);
                    offset = new Vector2(cos * delta.x + sin * delta.y, -sin * delta.x + cos * delta.y);
                    angle -= _angles[parent];
                }
                rig.TryGetControl(i, out var driver);
                bool driven = driver && driver.transform == bones[i];
                if (!driven || !driver.position) bones[i].localPosition = offset;
                if (!driven || !driver.rotation) bones[i].localRotation = Quaternion.Euler(0f, 0f, angle * Mathf.Rad2Deg);
            }
        }
    }
}
