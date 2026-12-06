using UnityEngine;

namespace Seric.Unity
{
    //在命名插槽挂接一件外部装备，同时隐藏组成原武器的插槽。
    [AddComponentMenu("Seric/Seric Weapon Slot"), RequireComponent(typeof(SericBoneHierarchy))]
    public sealed class SericWeaponSlot : MonoBehaviour
    {
        [InspectorName("挂接插槽原名")] public string mountSlot;
        [InspectorName("需要隐藏的原武器插槽")] public string[] originalSlots = System.Array.Empty<string>();
        [InspectorName("装备预制体")] public GameObject weaponPrefab;
        private SericSkeletonRenderer rig;
        private GameObject item;
        private string[] hidden = System.Array.Empty<string>();
        private bool started;

        //角色原生实例在 Awake 创建，初始装备在 Start 时绑定。
        private void Start()
        {
            started = true;
            if (weaponPrefab) Equip(weaponPrefab);
        }

        //重新启用时恢复上次配置的装备。
        private void OnEnable() { if (started && weaponPrefab) Equip(weaponPrefab); }

        //先检查挂点及所有原插槽，配置错误时保留已装备物体。
        public bool Equip(GameObject prefab)
        {
            if (!prefab) { Unequip(); return true; }
            rig = GetComponent<SericSkeletonRenderer>();
            var hierarchy = GetComponent<SericBoneHierarchy>();
            if (!rig.IsInitialized || !hierarchy.TryGetSlot(mountSlot, out var mount))
            {
                Debug.LogWarning("Seric 装备挂点无效或角色尚未初始化：" + mountSlot, this);
                return false;
            }
            foreach (string name in originalSlots)
                if (rig.Info.FindSlot(name) < 0)
                {
                    Debug.LogWarning("Seric 找不到原武器插槽：" + name, this);
                    return false;
                }
            var next = Instantiate(prefab, mount, false);
            ClearItem();
            weaponPrefab = prefab;
            item = next;
            hidden = (string[])originalSlots.Clone();
            foreach (var name in hidden) rig.SetSlotAttachment(name, "");
            return true;
        }

        //卸下当前物体，让原插槽恢复动画控制。
        public void Unequip() { weaponPrefab = null; ClearItem(); }

        //禁用时释放当前挂件，保留配置供下次启用。
        private void OnDisable() => ClearItem();

        //恢复原武器各层并在本帧立即隐藏旧装备。
        private void ClearItem()
        {
            if (rig && rig.IsInitialized)
                foreach (string name in hidden) rig.SetSlotAttachment(name, null);
            hidden = System.Array.Empty<string>();
            if (item) { item.SetActive(false); Destroy(item); item = null; }
        }
    }
}
