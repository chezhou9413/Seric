using System.Collections.Generic;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace Seric.Unity.Editor
{
    //把场景里的图集像素对应到预制体的真实插槽节点，并显示所选部件。
    [InitializeOnLoad]
    internal static class SericSceneSelection
    {
        private static readonly Dictionary<SericBoneHierarchy, SericPartGeometry> cache = new Dictionary<SericBoneHierarchy, SericPartGeometry>();
        private static readonly List<int> hits = new List<int>(), slots = new List<int>();
        private static SericBoneHierarchy[] actors;
        private static Vector2 pressed;
        private static SceneView pressedView, panelView;
        private static Rect panelArea;
        private static SericBoneHierarchy pressedOwner;
        private static int pressedSlot;
        private static bool pressedInside;
        private static bool expanded = true;
        private static bool largeImage;

        //场景与预制体模式使用同一套点选，编辑器关闭时释放图集缓存。
        static SericSceneSelection()
        {
            SceneView.duringSceneGui += OnScene;
            SceneView.beforeSceneGui += ObserveClick;
            Selection.selectionChanged += SceneView.RepaintAll;
            EditorApplication.hierarchyChanged += ResetActors;
            EditorApplication.projectChanged += ResetAssets;
            AssemblyReloadEvents.beforeAssemblyReload += SericPartDrawing.Clear;
        }

        //新实例加入场景后重新建立可选角色列表。
        private static void ResetActors() { actors = null; cache.Clear(); }
        //重新导入的纹理可能已修改透明像素。
        private static void ResetAssets() { ResetActors(); SericPartDrawing.Clear(); SceneView.RepaintAll(); }

        //通过层级组件复用同一个角色的几何缓存。
        private static SericPartGeometry Geometry(SericBoneHierarchy hierarchy)
        {
            if (!cache.TryGetValue(hierarchy, out var geometry)) cache.Add(hierarchy, geometry = new SericPartGeometry());
            return geometry;
        }

        //在工具获得热控件以前记录点下的位置，让矩形、移动工具和拖动照常工作。
        private static void ObserveClick(SceneView scene)
        {
            var e = Event.current;
            if (e.type == EventType.MouseDown && e.button == 0)
            {
                pressedOwner = null;
                if (e.alt || e.shift || e.control || e.command || GUIUtility.hotControl != 0 || (panelView == scene && panelArea.Contains(e.mousePosition))) return;
                if (!Pick(scene, e.mousePosition, out var h)) return;
                var other = HandleUtility.PickGameObject(e.mousePosition, false);
                if (other && other.GetComponentInParent<SericBoneHierarchy>() != h) return;
                pressed = e.mousePosition;
                pressedView = scene;
                pressedOwner = h;
                pressedSlot = hits[0];
                pressedInside = Selection.activeTransform && Selection.activeTransform.GetComponentInParent<SericBoneHierarchy>() == h;
                return;
            }
            if (!pressedOwner || pressedView != scene) return;
            if (e.alt || e.shift || e.control || e.command || (e.rawType == EventType.MouseDrag && (e.mousePosition - pressed).sqrMagnitude >= 16f)
                || e.type == EventType.MouseLeaveWindow || e.type == EventType.Ignore)
            { pressedOwner = null; return; }
            if (e.rawType != EventType.MouseUp || e.button != 0) return;
            var actor = pressedOwner;
            var kind = pressedInside ? SericPartKind.Slot : SericPartKind.Character;
            int slot = pressedInside ? pressedSlot : -1;
            pressedOwner = null;
            //让 Unity 先完成自己的点选与手柄释放，再同步虚拟选区。
            EditorApplication.delayCall += () => { if (actor) SericPartSelection.Set(actor, kind, slot); };
        }

        //右键菜单只列出鼠标下当前帧实际可见的图像。
        private static void OnScene(SceneView scene)
        {
            var e = Event.current;
            if (Overlay(scene, e) || !e.shift || e.alt || e.control || e.command || e.button != 1 || e.type != EventType.MouseDown) return;
            if (Pick(scene, e.mousePosition, out var hierarchy))
            {
                var popup = new GenericMenu();
                var bones = new HashSet<int>();
                var info = hierarchy.source.Info;
                foreach (int slot in hits)
                {
                    int index = slot;
                    var s = info.slots[index];
                    popup.AddItem(new GUIContent("插槽/" + s.name.Replace("/", "∕")), false,
                        () => SericPartSelection.Set(hierarchy, SericPartKind.Slot, index));
                    int b = s.bone_index;
                    if (bones.Add(b)) popup.AddItem(new GUIContent("所属骨骼/" + info.bones[b].name.Replace("/", "∕")), false,
                        () => SericPartSelection.Set(hierarchy, SericPartKind.Bone, b));
                }
                popup.ShowAsContext();
                e.Use();
            }
        }

        //命中结果按角色的排序层、层内顺序、相机距离及插槽绘制顺序排列。
        private static bool Pick(SceneView scene, Vector2 mouse, out SericBoneHierarchy winner)
        {
            winner = null;
            hits.Clear();
            var ray = HandleUtility.GUIPointToWorldRay(mouse);
            var stage = StageUtility.GetCurrentStageHandle();
            int bestLayer = int.MinValue, bestOrder = int.MinValue;
            float bestDistance = float.PositiveInfinity;
            if (actors == null) actors = Resources.FindObjectsOfTypeAll<SericBoneHierarchy>();
            foreach (var h in actors)
            {
                if (!h || !h.isActiveAndEnabled || EditorUtility.IsPersistent(h) || !stage.Contains(h.gameObject)) continue;
                var vis = SceneVisibilityManager.instance;
                if (vis.IsHidden(h.gameObject) || vis.IsPickingDisabled(h.gameObject)) continue;
                if ((scene.camera.cullingMask & (1 << h.gameObject.layer)) == 0) continue;
                var renderer = h.GetComponent<MeshRenderer>();
                if (!renderer.enabled || !renderer.bounds.IntersectRay(ray)) continue;
                Vector3 normal = Vector3.Cross(h.transform.TransformVector(Vector3.right), h.transform.TransformVector(Vector3.up));
                if (normal.sqrMagnitude == 0 || !new Plane(normal, h.transform.position).Raycast(ray, out float distance)) continue;
                int layer = SortingLayer.GetLayerValueFromID(renderer.sortingLayerID), order = renderer.sortingOrder;
                if (layer < bestLayer || (layer == bestLayer && (order < bestOrder || (order == bestOrder && distance >= bestDistance)))) continue;
                var geo = Geometry(h);
                if (!geo.Read(h.GetComponent<SericSkeletonRenderer>())) continue;
                slots.Clear();
                geo.Pick(h.transform.InverseTransformPoint(ray.GetPoint(distance)), slots);
                if (slots.Count == 0) continue;
                hits.Clear();
                hits.AddRange(slots);
                winner = h;
                bestLayer = layer; bestOrder = order; bestDistance = distance;
            }
            return winner;
        }

        //显示原图缩略图，用实际绘制范围响应 F 键定位。
        private static bool Overlay(SceneView scene, Event e)
        {
            if (panelView == scene) panelArea = default;
            if (!SericPartSelection.Read(out var h, out var kind, out int index) || !StageUtility.GetCurrentStageHandle().Contains(h.gameObject)) return false;
            var geo = Geometry(h);
            var rig = h.GetComponent<SericSkeletonRenderer>();
            if (!geo.Read(rig)) return false;
            var info = rig.Info;
            bool visible = geo.Select(info, kind, index, slots, out Bounds box);
            bool hasBone = kind == SericPartKind.Bone;
            Matrix4x4 bone = Matrix4x4.identity;
            hasBone = hasBone && rig.TryGetDisplayBoneMatrix(index, out bone);
            Vector3 head = bone.GetColumn(3), tip = head;
            if (hasBone) tip = bone.MultiplyPoint3x4(Vector3.right * (info.bones[index].length / Mathf.Max(1, rig.pixelsPerUnit)));
            if (!visible && hasBone) { box = new Bounds(head, Vector3.zero); box.Encapsulate(tip); }
            float size = Mathf.Min(largeImage ? 320f : 150f, Mathf.Max(80f, Mathf.Min(scene.position.width - 50f, scene.position.height - 140f)));
            var panel = new Rect(52, 44, Mathf.Max(200, size + 16), expanded ? (visible ? size + 52 : 65) : 26);
            panelArea = panel;
            panelView = scene;
            if (e.type == EventType.KeyDown && e.keyCode == KeyCode.F && (visible || hasBone) && !e.alt && !e.control && !e.command)
            {
                var world = new Bounds(h.transform.TransformPoint(box.center), Vector3.zero);
                for (int i = 0; i < 4; i++)
                    world.Encapsulate(h.transform.TransformPoint(new Vector3((i & 1) == 0 ? box.min.x : box.max.x, (i & 2) == 0 ? box.min.y : box.max.y, 0)));
                world.Expand(Mathf.Max(world.size.x, world.size.y) * .12f);
                scene.Frame(world, false);
                e.Use();
                return true;
            }
            if (e.type == EventType.Repaint && visible && kind != SericPartKind.Character)
            {
                GL.PushMatrix();
                try { GL.MultMatrix(h.transform.localToWorldMatrix); geo.Draw(slots, true); }
                finally { GL.PopMatrix(); }
                using (new Handles.DrawingScope(SericPartDrawing.Accent, h.transform.localToWorldMatrix))
                    Handles.DrawWireCube(box.center, box.size);
            }
            if (hasBone && e.type == EventType.Repaint)
            {
                var origin = rig.transform.TransformPoint(head);
                using (new Handles.DrawingScope(Color.cyan))
                {
                    Handles.DrawAAPolyLine(4f, origin, rig.transform.TransformPoint(tip));
                    Handles.DrawSolidDisc(origin, scene.camera.transform.forward, HandleUtility.GetHandleSize(origin) * .035f);
                    Handles.Label(rig.transform.TransformPoint(tip), info.bones[index].name, EditorStyles.helpBox);
                }
            }
            Handles.BeginGUI();
            EditorGUI.DrawRect(panel, EditorGUIUtility.isProSkin ? new Color(.14f, .15f, .17f) : new Color(.78f, .79f, .80f));
            GUI.Box(panel, GUIContent.none, EditorStyles.helpBox);
            var title = new Rect(panel.x + 10, panel.y + 4, panel.width - 16, 18);
            string name = kind == SericPartKind.Character ? h.name : kind == SericPartKind.Slot ? "插槽 · " + info.slots[index].name : "骨骼 · " + info.bones[index].name;
            expanded = EditorGUI.Foldout(title, expanded, name, true);
            if (expanded && visible)
            {
                var image = new Rect(panel.center.x - size / 2f, panel.y + 26, size, size);
                if (e.type == EventType.Repaint) SericPartDrawing.Thumbnail(image, box, geo, slots);
                if (GUI.Button(new Rect(panel.x + 6, image.yMax + 2, panel.width - 12, 20), largeImage ? "缩小原图" : "放大原图"))
                {
                    largeImage = !largeImage;
                    scene.Repaint();
                }
            }
            if (expanded && !visible) GUI.Label(new Rect(panel.x + 8, panel.y + 28, panel.width - 16, 26), "当前帧没有可见图像");
            Handles.EndGUI();
            return panel.Contains(e.mousePosition);
        }
    }
}
