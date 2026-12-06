using UnityEngine;

namespace Seric.Unity
{
    //让装备、特效或摄像机目标跟随命名骨骼或插槽，无需生成整套层级。
    [ExecuteAlways, DisallowMultipleComponent, DefaultExecutionOrder(100)]
    public sealed class SericBoneFollower : MonoBehaviour
    {
        public SericSkeletonRenderer source;
        public bool useSlot;
        public string targetName;
        private SericSkeletonInfo cached;
        private string cachedName;
        private bool cachedSlot;
        private int bone = -1;

        //缓存名称查找结果，角色或目标改变时才重算。
        internal void RefreshPose()
        {
            if (!source || source.transform == transform || source.transform.IsChildOf(transform)) return;
            var info = source.Info;
            if (info == null) return;
            if (cached != info || cachedName != targetName || cachedSlot != useSlot)
            {
                cached = info; cachedName = targetName; cachedSlot = useSlot;
                int i = useSlot ? info.FindSlot(targetName) : info.FindBone(targetName);
                bone = i >= 0 && useSlot ? info.slots[i].bone_index : i;
            }
            if (bone < 0 || !source.TryGetDisplayBoneMatrix(bone, out var pose)) return;
            var world = source.transform.localToWorldMatrix * pose;
            Vector3 right = world.GetColumn(0);
            Vector3 up = Vector3.Cross(source.transform.forward, right);
            source.TryGetControl(bone, out var driver);
            bool driven = driver && driver.transform == transform;
            if (!driven || !driver.position) transform.position = world.GetColumn(3);
            if ((!driven || !driver.rotation) && up.sqrMagnitude > 0f) transform.rotation = Quaternion.LookRotation(source.transform.forward, up);
        }

        //动作求解后更新挂点，编辑模式显示导入时的静态姿态。
        private void LateUpdate() => RefreshPose();
    }
}
