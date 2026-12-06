using System.Collections.Generic;
using UnityEditor;
using UnityEditor.IMGUI.Controls;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //用同一棵可搜索的数据树浏览完整层级与轻量角色。
    internal sealed class SericRigBrowser : EditorWindow
    {
        [SerializeField] private TreeViewState treeState;
        private SearchField search;
        private RigTree tree;
        private SericBoneHierarchy owner;

        //从角色 Inspector 打开并选定要浏览的实例。
        internal static void Open(SericBoneHierarchy h)
        {
            if (!SericPartSelection.Read(out var current, out _, out _) || current != h)
                SericPartSelection.Set(h, SericPartKind.Character, -1);
            var window = GetWindow<SericRigBrowser>("Seric 骨架与插槽");
            window.Sync();
            window.Show();
        }

        //同步来自 Scene、Hierarchy 和本窗口的选择。
        private void OnEnable()
        {
            if (treeState == null) treeState = new TreeViewState();
            search = new SearchField();
            Selection.selectionChanged += Sync;
            SericPartSelection.Changed += Sync;
            EditorApplication.projectChanged += ResetTree;
            Sync();
        }

        //关闭窗口时取消订阅。
        private void OnDisable()
        {
            Selection.selectionChanged -= Sync;
            SericPartSelection.Changed -= Sync;
            EditorApplication.projectChanged -= ResetTree;
        }

        //角色重导入后重新读取名称和父子关系。
        private void ResetTree() { tree = null; Sync(); }

        //用数据索引选中行，无需创建任何 Transform。
        private void Sync()
        {
            if (!SericPartSelection.Read(out var h, out var kind, out int id)) { owner = null; tree = null; Repaint(); return; }
            if (owner != h || tree == null)
            {
                owner = h;
                tree = new RigTree(treeState, h);
            }
            int row = kind == SericPartKind.Character ? 1 : kind == SericPartKind.Bone ? 2 + id : 2 + h.source.Info.bones.Length + id;
            tree.SetSelection(new[] { row }, TreeViewSelectionOptions.RevealAndFrame);
            Repaint();
        }

        //搜索、定位与创建挂点均使用当前角色的原始名称。
        private void OnGUI()
        {
            if (!owner || tree == null) { EditorGUILayout.HelpBox("请在场景或预制体模式中选中一个 Seric 角色。", MessageType.Info); return; }
            tree.searchString = search.OnGUI(tree.searchString);
            tree.OnGUI(GUILayoutUtility.GetRect(0, 10000, 0, 10000, GUILayout.ExpandHeight(true)));
            if (!SericPartSelection.Read(out _, out var kind, out int id) || kind == SericPartKind.Character) return;
            bool exists = owner.ExistingMount(kind == SericPartKind.Slot, id);
            if (GUILayout.Button(exists ? "在 Hierarchy 中定位挂点" : "为此目标创建挂点"))
                SericPartSelection.RevealMount(owner, kind, id);
            if (kind == SericPartKind.Bone && GUILayout.Button("用 Transform 驱动此骨骼"))
                DriveSelectedBone();

        }

        //场景层级和虚拟骨架树使用同一个可撤销的驱动入口。
        [MenuItem("GameObject/Seric/用 Transform 驱动此骨骼", false, 22)]
        private static void DriveSelectedBone()
        {
            if (!SericPartSelection.Read(out var h, out var kind, out var id) || kind != SericPartKind.Bone) return;
            SericPartSelection.RevealMount(h, kind, id);
            var node = Selection.activeGameObject;
            if (!node.TryGetComponent<SericBoneControl>(out var control)) Undo.AddComponent<SericBoneControl>(node);
            else { Undo.RecordObject(control, "启用 Seric 骨骼驱动"); control.enabled = true; }
        }

        //只对已选中的角色骨骼显示可执行操作。
        [MenuItem("GameObject/Seric/用 Transform 驱动此骨骼", true)]
        private static bool CanDrive() => SericPartSelection.Read(out _, out var kind, out _) && kind == SericPartKind.Bone;

        //骨骼按原始父子关系排列，插槽显示在所属骨骼下。
        private sealed class RigTree : TreeView
        {
            private readonly SericBoneHierarchy hierarchy;
            internal RigTree(TreeViewState state, SericBoneHierarchy h) : base(state)
            {
                hierarchy = h; showBorder = true; showAlternatingRowBackgrounds = true;
                Reload(); SetExpanded(1, true);
            }

            //按拓扑顺序构造可折叠树，搜索范围包含隐藏和未挂接部件。
            protected override TreeViewItem BuildRoot()
            {
                var root = new TreeViewItem(0, -1, "");
                var actor = new TreeViewItem(1, 0, hierarchy.name);
                root.AddChild(actor);
                var info = hierarchy.source.Info;
                var bones = new TreeViewItem[info.bones.Length];
                foreach (int i in info.update_order)
                {
                    var b = info.bones[i];
                    var parent = b.parentIndex < 0 ? actor : bones[b.parentIndex];
                    bones[i] = new TreeViewItem(i + 2, parent.depth + 1, b.name);
                    parent.AddChild(bones[i]);
                }
                for (int i = 0; i < info.slots.Length; i++)
                {
                    var s = info.slots[i];
                    var parent = bones[s.bone_index];
                    parent.AddChild(new TreeViewItem(2 + bones.Length + i, parent.depth + 1, "Slot · " + s.name));
                }
                return root;
            }

            //列表选区通知场景高亮，Unity Inspector 继续指向角色。
            protected override void SelectionChanged(IList<int> ids)
            {
                if (ids.Count == 0) return;
                int i = ids[0] - 2, n = hierarchy.source.Info.bones.Length;
                SericPartSelection.Set(hierarchy, i < 0 ? SericPartKind.Character : i < n ? SericPartKind.Bone : SericPartKind.Slot,
                    i >= n ? i - n : i);
            }
        }
    }
}
