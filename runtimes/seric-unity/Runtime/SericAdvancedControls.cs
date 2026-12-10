using System;
using System.Text;
using Newtonsoft.Json.Linq;
using UnityEngine;

namespace Seric.Unity
{
    // 提供轨道骨骼遮罩与叠加混合、平滑瞄准、动态贴图、显隐层级、特效控制、混合盘、状态机与对象池复位。
    public partial class SericSkeletonRenderer
    {
        // 设置指定轨道的骨骼遮罩与混合模式（"override" 或 "additive"），跨动作切换保持生效。
        public void SetTrackMask(uint track, string[] bones = null, bool includeDescendants = true, string blendMode = "override") =>
            ApplyCommand(new JObject
            {
                ["op"] = "trackMask",
                ["track"] = track,
                ["bones"] = bones != null ? new JArray(bones) : null,
                ["includeDescendants"] = includeDescendants,
                ["blendMode"] = blendMode,
            });

        // 清除指定轨道的骨骼遮罩与叠加模式。
        public void ClearTrackMask(uint track) => SetTrackMask(track, null, false, "override");

        // 设置单插槽双色染色暗部颜色，传 null 恢复动画/默认暗部色。
        public void SetSlotDarkColor(string slot, Color? color) =>
            ApplyCommand(new JObject
            {
                ["op"] = "slotDarkColor",
                ["slot"] = slot,
                ["color"] = color is Color c ? new JArray(c.r, c.g, c.b, c.a) : null,
            });

        // 按骨骼（默认连同全部后代）控制部位显隐。
        public void SetBoneVisible(string bone, bool visible, bool includeDescendants = true) =>
            ApplyCommand(new JObject
            {
                ["op"] = "boneVisible",
                ["bone"] = bone,
                ["visible"] = visible,
                ["includeDescendants"] = includeDescendants,
            });

        // 恢复全部骨骼可见。
        public void ClearBoneVisibility() => ApplyCommand(new JObject { ["op"] = "clearBoneVisibility" });

        // 覆盖运行时完整插槽绘制顺序，传 null 恢复动画/默认顺序。
        public void SetDrawOrder(string[] slots) =>
            ApplyCommand(new JObject
            {
                ["op"] = "drawOrder",
                ["slots"] = slots != null ? new JArray(slots) : null,
            });

        // 向指定插槽动态注入自定义尺寸的矩形贴图附件（不依赖模板占位图）；width <= 0 时清除。
        public void SetSlotCustomRegion(string slot, uint textureId, float width, float height,
            Rect? uv = null, Vector2 offset = default, float rotation = 0f, Color? color = null)
        {
            JObject region = null;
            if (width > 0f && height > 0f)
            {
                var u = uv ?? new Rect(0f, 0f, 1f, 1f);
                var c = color ?? Color.white;
                region = new JObject
                {
                    ["textureId"] = textureId,
                    ["width"] = width,
                    ["height"] = height,
                    ["uv"] = new JArray(u.xMin, u.yMin, u.xMax, u.yMax),
                    ["x"] = offset.x,
                    ["y"] = offset.y,
                    ["rotation"] = rotation,
                    ["color"] = new JArray(c.r, c.g, c.b, c.a),
                };
            }
            ApplyCommand(new JObject { ["op"] = "slotCustomRegion", ["slot"] = slot, ["region"] = region });
        }

        // 清除指定插槽的运行时自定义贴图附件。
        public void ClearSlotCustomRegion(string slot) =>
            ApplyCommand(new JObject { ["op"] = "slotCustomRegion", ["slot"] = slot, ["region"] = null });

        // 设置单根骨骼的运行时平滑限位瞄准（target 为 Unity 局部坐标，按 pixelsPerUnit 换算为骨架像素）。
        public void SetBoneAim(string bone, Vector2 targetLocal, float mix = 1f, float? minAngle = null,
            float? maxAngle = null, float angleOffset = 0f, float damping = 0f)
        {
            float ppu = Mathf.Max(1e-4f, pixelsPerUnit);
            ApplyCommand(new JObject
            {
                ["op"] = "boneAim",
                ["bone"] = bone,
                ["target"] = new JArray(targetLocal.x * ppu, targetLocal.y * ppu),
                ["mix"] = mix,
                ["minAngle"] = minAngle,
                ["maxAngle"] = maxAngle,
                ["angleOffset"] = angleOffset,
                ["damping"] = damping,
            });
        }

        // 清除单根骨骼的瞄准控制。
        public void ClearBoneAim(string bone) =>
            ApplyCommand(new JObject { ["op"] = "boneAim", ["bone"] = bone, ["target"] = null });

        // 触发指定粒子插槽爆发。
        public void TriggerParticleBurst(string slot, uint count) =>
            ApplyCommand(new JObject { ["op"] = "particleBurst", ["slot"] = slot, ["count"] = count });

        // 覆盖指定插槽粒子发射倍率，传 null 恢复。
        public void SetSlotParticleRate(string slot, float? rateScale) =>
            ApplyCommand(new JObject { ["op"] = "slotParticleRate", ["slot"] = slot, ["rateScale"] = rateScale });

        // 覆盖指定插槽动态拖尾开关，传 null 恢复动画/默认。
        public void SetSlotTrailActive(string slot, bool? active) =>
            ApplyCommand(new JObject { ["op"] = "slotTrailActive", ["slot"] = slot, ["active"] = active });

        // 清空世界空间粒子与动态拖尾残影。
        public void ClearVfx(bool particles = true, bool trails = true)
        {
            if (particles && trails)
            {
                if (_instance != IntPtr.Zero) SericNative.seric_instance_clear_vfx(_instance);
                SubmitPose();
            }
            else
            {
                ApplyCommand(new JObject { ["op"] = "clearVfx", ["particles"] = particles, ["trails"] = trails });
            }
        }

        // 设置物理模拟的 2D 风向角度（度）。
        public void SetPhysicsWindAngle(float angleDeg)
        {
            if (_instance != IntPtr.Zero) SericNative.seric_instance_set_physics_wind_angle(_instance, angleDeg);
        }

        // 按名称设置 2.5D 姿态混合盘坐标（-1..1）。
        public void SetBlendPad(string pad, Vector2 xy) =>
            ApplyCommand(new JObject { ["op"] = "blendPad", ["pad"] = pad, ["xy"] = new JArray(xy.x, xy.y) });

        // 按名称归还 2.5D 混合盘给动画轨道。
        public void ClearBlendPad(string pad) =>
            ApplyCommand(new JObject { ["op"] = "blendPad", ["pad"] = pad, ["xy"] = null });

        // 设置内置状态机浮点参数。
        public bool SetStateMachineFloat(string param, float value) =>
            _instance != IntPtr.Zero && SericNative.seric_instance_sm_set_float(_instance, param, value);

        // 设置内置状态机布尔参数。
        public bool SetStateMachineBool(string param, bool value) =>
            _instance != IntPtr.Zero && SericNative.seric_instance_sm_set_bool(_instance, param, value);

        // 触发内置状态机命名 Trigger。
        public bool FireStateMachineTrigger(string trigger) =>
            _instance != IntPtr.Zero && SericNative.seric_instance_sm_fire_trigger(_instance, trigger);

        // 设置状态机水平朝向（<0 朝左、>0 朝右、0 取消覆盖）。
        public void SetStateMachineFacing(int facingX)
        {
            if (_instance != IntPtr.Zero) SericNative.seric_instance_sm_set_facing(_instance, facingX);
        }

        // 重置状态机至入口默认状态。
        public bool ResetStateMachine() =>
            _instance != IntPtr.Zero && _skeleton != IntPtr.Zero && SericNative.seric_instance_sm_reset(_instance, _skeleton);

        // 推进状态机一帧（应在使用同一 dt 推进动画前调用）。
        public bool StepStateMachine(float dt) =>
            _instance != IntPtr.Zero && _skeleton != IntPtr.Zero && SericNative.seric_instance_sm_step(_instance, _skeleton, dt);

        // 查询状态机当前激活状态名。
        public unsafe string GetStateMachineActiveState()
        {
            if (_instance == IntPtr.Zero || _skeleton == IntPtr.Zero) return null;
            ulong len = SericNative.seric_instance_sm_active_state(_instance, _skeleton, null, UIntPtr.Zero).ToUInt64();
            if (len == 0) return null;
            var buf = new byte[checked((int)len + 1)];
            fixed (byte* ptr = buf) SericNative.seric_instance_sm_active_state(_instance, _skeleton, ptr, (UIntPtr)buf.Length);
            return Encoding.UTF8.GetString(buf, 0, checked((int)len));
        }

        // 查询当前帧所有可见顶点在 Unity 局部空间中的包围盒。
        public bool TryGetRenderBounds(out Bounds bounds)
        {
            if (_instance != IntPtr.Zero && SericNative.seric_instance_bounds(_instance, out float minX, out float minY, out float maxX, out float maxY))
            {
                float inv = 1f / Mathf.Max(1e-4f, pixelsPerUnit);
                var min = new Vector3(minX * inv, minY * inv, 0f);
                var max = new Vector3(maxX * inv, maxY * inv, 0f);
                bounds = new Bounds((min + max) * 0.5f, max - min);
                return true;
            }
            bounds = default;
            return false;
        }

        // 一键完全复位实例状态（适合对象池零残留复用）。
        public void ResetInstance()
        {
            if (_instance == IntPtr.Zero || _skeleton == IntPtr.Zero) return;
            SericNative.seric_instance_reset(_instance, _skeleton);
            ApplyConfiguredSlotMaterials();
            SubmitPose();
        }

        // 在 mixDuration 秒内平滑淡出清空指定轨道（负值走默认混合表）。
        public void SetEmptyTrack(uint track, float mixDuration = -1f) =>
            ApplyCommand(new JObject { ["op"] = "setEmptyTrack", ["track"] = track, ["mix"] = mixDuration });

        // 在当前轨道动作结束后平滑淡出清空该轨道。
        public void QueueEmptyTrack(uint track, float mixDuration = -1f, float delay = 0f) =>
            Command(new JObject { ["op"] = "queueEmpty", ["track"] = track, ["mix"] = mixDuration, ["delay"] = delay });

        // 设置实例默认动作过渡混合时长（秒）。
        public void SetDefaultMix(float duration) => Command(new JObject { ["op"] = "defaultMix", ["duration"] = duration });

        // 设置特定「源动作 -> 目标动作」的默认过渡时长（传 null 移除）。
        public void SetMixDuration(string fromAnimation, string toAnimation, float? duration) =>
            Command(new JObject { ["op"] = "mixDuration", ["from"] = fromAnimation, ["to"] = toAnimation, ["duration"] = duration });

        // 设置实例全局时间缩放倍率（0 为顿帧/冻结）。
        public void SetTimeScale(float scale) => Command(new JObject { ["op"] = "timeScale", ["scale"] = scale });

        // 设置整骨架全局乘色与透明度，传 null 恢复纯白不透明。
        public void SetSkeletonColor(Color? color) =>
            ApplyCommand(new JObject
            {
                ["op"] = "skeletonColor",
                ["color"] = color is Color c ? new JArray(c.r, c.g, c.b, c.a) : null,
            });

        // 切换顶点颜色是否输出预乘 Alpha（PMA）。
        public void SetPremultipliedAlpha(bool enabled)
        {
            if (_instance == IntPtr.Zero) return;
            SericNative.seric_instance_set_premultiplied_alpha(_instance, enabled);
            SubmitPose();
        }

        // 设置独立的整骨架水平/垂直翻转开关。
        public void SetFlip(bool flipX, bool flipY = false) =>
            ApplyCommand(new JObject { ["op"] = "flip", ["x"] = flipX, ["y"] = flipY });

        // 运行时直接驱动指定 Slider 滑块约束进度（0..1，传 null 恢复默认或骨骼驱动）。
        public void SetSliderValue(string constraint, float? value) =>
            ApplyCommand(new JObject { ["op"] = "sliderValue", ["constraint"] = constraint, ["value"] = value });

        // 向物理模拟注入绕指定 Unity 局部原点的旋转惯性（度）。
        public bool RotatePhysics(Vector2 originLocal, float degrees)
        {
            if (_instance == IntPtr.Zero) return false;
            float ppu = Mathf.Max(1e-4f, pixelsPerUnit);
            return SericNative.seric_instance_rotate_physics(_instance, originLocal.x * ppu, originLocal.y * ppu, degrees);
        }

        // 从任意皮肤借用单槽附件（skin 传 null 恢复）。
        public void SetSlotAttachmentFromSkin(string slot, string skin, string attachment = null) =>
            ApplyCommand(new JObject { ["op"] = "slotAttachmentFromSkin", ["slot"] = slot, ["skin"] = skin, ["attachment"] = attachment });

        // 锁定指定插槽上序列帧附件的显示帧号（传 null 恢复自动轮播）。
        public void SetSlotSequenceFrame(string slot, uint? frame) =>
            ApplyCommand(new JObject { ["op"] = "slotSequenceFrame", ["slot"] = slot, ["frame"] = frame });

        // 设置插槽分段拆层点（传 null 清除拆层）。
        public void SetRenderSeparators(string[] slots) =>
            ApplyCommand(new JObject { ["op"] = "renderSeparators", ["slots"] = slots != null ? new JArray(slots) : null });

        // 查询指定绘制批次所属的插槽拆层编号（从 0 开始）。
        public uint GetCommandPart(uint commandIndex) =>
            _instance == IntPtr.Zero ? 0u : SericNative.seric_instance_command_part(_instance, commandIndex);
    }
}
