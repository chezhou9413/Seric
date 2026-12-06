using System;
using UnityEditor;
using UnityEngine;

namespace Seric.Unity.Editor
{
    internal enum SericPartKind { Character, Bone, Slot }

    //角色内的选择独立于 Unity GameObject 选择，可浏览没有实体节点的骨骼与插槽。
    [InitializeOnLoad]
    internal static class SericPartSelection
    {
        internal static event Action Changed;
        private static SericBoneHierarchy owner;
        private static SericPartKind kind;
        private static int index = -1;
        private static Renderer hiddenOutline;

        //离开角色或重载脚本时，把选择轮廓交还给 Unity。
        static SericPartSelection()
        {
            Selection.selectionChanged += SyncOutline;
            AssemblyReloadEvents.beforeAssemblyReload += RestoreOutline;
        }

        //部件选区只描出该部件，整角色选区使用 Scene 的标准轮廓。
        private static void SyncOutline()
        {
            Renderer next = owner && Selection.activeGameObject == owner.gameObject && kind != SericPartKind.Character
                ? owner.GetComponent<MeshRenderer>() : null;
            if (next == hiddenOutline) return;
            RestoreOutline();
            hiddenOutline = next;
            if (next) EditorUtility.SetSelectedRenderState(next, EditorSelectedRenderState.Hidden);
        }

        //恢复当前渲染器对 Unity 轮廓与线框设置的响应。
        private static void RestoreOutline()
        {
            if (hiddenOutline) EditorUtility.SetSelectedRenderState(hiddenOutline, EditorSelectedRenderState.Wireframe | EditorSelectedRenderState.Highlight);
            hiddenOutline = null;
        }

        //Inspector 始终可以继续操作角色，选区由 Scene 和骨架浏览器共享。
        internal static void Set(SericBoneHierarchy h, SericPartKind part, int id)
        {
            owner = h; kind = part; index = id;
            Selection.activeGameObject = h.gameObject;
            SyncOutline();
            Changed?.Invoke();
            SceneView.RepaintAll();
        }

        //从真实层级或虚拟列表还原当前选区。
        internal static bool Read(out SericBoneHierarchy h, out SericPartKind part, out int id)
        {
            var selected = Selection.activeTransform;
            h = selected ? selected.GetComponentInParent<SericBoneHierarchy>() : null;
            part = SericPartKind.Character; id = -1;
            if (!h || EditorUtility.IsPersistent(h) || !h.source) return false;
            if (selected == h.transform)
            {
                if (owner == h) { part = kind; id = index; }
                int count = part == SericPartKind.Slot ? h.source.Info.slots.Length : h.source.Info.bones.Length;
                if (id < 0 || id >= count) { part = SericPartKind.Character; id = -1; }
                return true;
            }
            if (selected.TryGetComponent<SericBoneFollower>(out var follower) && follower.source == h.GetComponent<SericSkeletonRenderer>())
            {
                part = follower.useSlot ? SericPartKind.Slot : SericPartKind.Bone;
                id = follower.useSlot ? h.source.Info.FindSlot(follower.targetName) : h.source.Info.FindBone(follower.targetName);
                return id >= 0;
            }
            id = h.slots == null ? -1 : Array.IndexOf(h.slots, selected);
            if (id >= 0) { part = SericPartKind.Slot; return true; }
            id = h.bones == null ? -1 : Array.IndexOf(h.bones, selected);
            if (id >= 0) { part = SericPartKind.Bone; return true; }
            return false;
        }

        //按用户操作定位已有挂点，轻量角色则显式创建一个可撤销的跟随节点。
        internal static void RevealMount(SericBoneHierarchy h, SericPartKind part, int id)
        {
            bool slot = part == SericPartKind.Slot;
            Transform t = h.ExistingMount(slot, id);
            if (!t)
            {
                t = slot ? h.GetSlotTransform(id) : h.GetBoneTransform(id);
                Undo.RegisterCreatedObjectUndo(t.gameObject, "创建 Seric 挂点");
            }
            Selection.activeGameObject = t.gameObject;
            EditorGUIUtility.PingObject(t.gameObject);
        }
    }
}
