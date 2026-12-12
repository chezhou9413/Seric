using System;
using System.Runtime.InteropServices;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using UnityEngine;
using UnityEngine.Scripting;

namespace Seric.Unity
{
    //轨道状态对应一次具体播放，重复播放同名动作也有独立条目编号。
    [Serializable, Preserve]
    public sealed class SericTrackState
    {
        public uint track;
        public ulong entry;
        public int animation, queued;
        public float time, start, end, speed, alpha, mixTime, mixDuration;
        public bool looping;
    }

    //保留作者设置的整型、浮点和文本参数。
    [Serializable, Preserve]
    public sealed class SericMarker
    {
        public string name, string_value;
        public int int_value;
        public float time, float_value;
    }

    //生命周期和关键帧事件共享轨道、条目、动作和时间。
    [Serializable, Preserve]
    public sealed class SericPlaybackEvent
    {
        public string kind;
        public uint track;
        public ulong entry;
        public int animation;
        public float time;
        public SericMarker marker;
    }

    //将 Rust 实例控制和轨道事件接入 Unity 生命周期。
    public partial class SericSkeletonRenderer
    {
        public event Action<SericPlaybackEvent> OnPlaybackEvent;

        //追加动作，负延迟从前一动作尾部提前混入。
        public void QueueAnimation(string animation, uint track = 0, bool loop = false, float delay = 0, float mix = .2f, float alpha = 1)
        {
            Command(new JObject { ["op"]="queue", ["track"]=track, ["animation"]=animation, ["looping"]=loop,
                ["delay"]=delay, ["mix"]=mix, ["alpha"]=alpha });
        }

        //列出已排队的动作，空轨道也能有延迟条目。
        public JArray GetQueue(uint track = 0) => (JArray)Command(new JObject { ["op"]="getQueue", ["track"]=track });

        //只取消接播，当前条目继续。
        public void ClearQueue(uint track = 0) => Command(new JObject { ["op"]="clearQueue", ["track"]=track });

        //空轨道返回 null。
        public SericTrackState GetTrack(uint track = 0) =>
            Command(new JObject { ["op"]="getTrack", ["track"]=track }).ToObject<SericTrackState>();

        //只修改传入的参数，时间以秒计，speed 支持负数倒放。
        public void SetTrackOptions(uint track, float? speed = null, float? alpha = null, float? time = null,
            float? start = null, float? end = null, bool? looping = null, bool? holdPrevious = null,
            float? eventThreshold = null, float? attachmentThreshold = null, float? drawOrderThreshold = null,
            bool? shortestRotation = null)
        {
            var options = new JObject
            {
                ["speed"] = speed, ["alpha"] = alpha, ["time"] = time,
                ["start"] = start, ["end"] = end, ["looping"] = looping,
                ["holdPrevious"] = holdPrevious, ["eventThreshold"] = eventThreshold,
                ["attachmentThreshold"] = attachmentThreshold, ["drawOrderThreshold"] = drawOrderThreshold,
                ["shortestRotation"] = shortestRotation,
            };
            ApplyCommand(new JObject { ["op"]="setTrackOptions", ["track"]=track, ["options"]=options });
        }

        //用绝对时间采样外部驱动的轨道，供 Timeline 拖动和交叉混合使用。
        public void SampleTrack(uint track, int animation, float seconds, float alpha = 1)
        {
            if (!SericNative.seric_instance_sample_track(_instance, _skeleton, track, animation, seconds, alpha))
                throw new ArgumentException(Marshal.PtrToStringUTF8(SericNative.seric_last_error()));
            SubmitPose();
        }

        //整帧复制后可在回调中立即切换动作。
        public SericPlaybackEvent[] GetPlaybackEvents() =>
            SericNative.seric_playback_event_count(_instance) == UIntPtr.Zero ? Array.Empty<SericPlaybackEvent>()
            : Command(new JObject { ["op"]="events" }).ToObject<SericPlaybackEvent[]>();

        //没有监听者时省去托管对象分配。
        private SericPlaybackEvent[] SnapshotEvents() =>
            OnPlaybackEvent == null && OnSericEvent == null ? Array.Empty<SericPlaybackEvent>() : GetPlaybackEvents();

        //保留原有名称事件，同时提供生命周期和完整标记。
        private void DispatchEvents(SericPlaybackEvent[] events)
        {
            foreach (var item in events)
            {
                OnPlaybackEvent?.Invoke(item);
                if (item.marker != null) OnSericEvent?.Invoke(item.marker.name);
            }
        }

        //回调返回后一次求解并提交网格，回调内不改变正在显示的姿态。
        public void ApplyControls(Action<PoseBatch> edit)
        {
            if (edit == null) throw new ArgumentNullException(nameof(edit));
            var batch = new PoseBatch();
            edit(batch);
            if (batch.Commands.Count > 0)
                ApplyCommand(new JObject { ["op"] = "controlBatch", ["commands"] = batch.Commands });
        }

        //一组随当前帧同时生效的姿态参数。
        public sealed class PoseBatch
        {
            internal readonly JArray Commands = new JArray();

            //指定局部缩放和斜切。
            public void SetBoneChannels(string bone, Vector2? scale = null, Vector2? shear = null) =>
                Commands.Add(new JObject { ["op"]="boneChannels", ["bone"]=bone,
                    ["scale"]=Pair(scale), ["shear"]=Pair(shear) });

            //指定角色空间的位置和朝向。
            public void SetBoneTarget(string bone, Vector2? position, float? rotation) =>
                Commands.Add(new JObject { ["op"]="boneTarget", ["bone"]=bone,
                    ["position"]=Pair(position), ["rotation"]=rotation });

            //指定约束混合量。
            public void SetConstraintMix(string constraint, float? mix) =>
                Commands.Add(new JObject { ["op"]="constraintMix", ["constraint"]=constraint, ["mix"]=mix });

            //设置插槽乘色。
            public void SetSlotTint(string slot, Color? color) =>
                Commands.Add(new JObject { ["op"]="slotTint", ["slot"]=slot,
                    ["color"]=color is Color c ? new JArray(c.r,c.g,c.b,c.a) : null });

            //选择插槽附件。
            public void SetSlotAttachment(string slot, string attachment) =>
                Commands.Add(new JObject { ["op"]="slotAttachment", ["slot"]=slot, ["attachment"]=attachment });
        }

        //手工覆盖局部缩放和斜切，空值恢复对应动画通道。
        public void SetBoneChannels(string bone, Vector2? scale = null, Vector2? shear = null) =>
            ApplyCommand(new JObject { ["op"]="boneChannels", ["bone"]=bone,
                ["scale"]=Pair(scale), ["shear"]=Pair(shear) });

        //调整指定 IK、路径、变换、物理或滑块约束的混合量。
        public void SetConstraintMix(string constraint, float? mix) =>
            ApplyCommand(new JObject { ["op"]="constraintMix", ["constraint"]=constraint, ["mix"]=mix });

        //传入空值恢复动画自身的插槽乘色。
        public void SetSlotTint(string slot, Color? color) =>
            ApplyCommand(new JObject { ["op"]="slotTint", ["slot"]=slot,
                ["color"]=color is Color c ? new JArray(c.r,c.g,c.b,c.a) : null });

        //设置实例整体缩放，传 null 恢复 [1, 1]。
        public void SetRigScale(Vector2? scale) =>
            ApplyCommand(new JObject { ["op"]="rigScale", ["scale"]=Pair(scale) });

        //按名称微调单根骨骼的位移偏移、旋转偏移、局部缩放、有效骨长和动画位移幅度；全为空时清除。
        public void SetBoneProportion(string bone, Vector2? offset = null, float? rotation = null,
            Vector2? scale = null, float? lengthScale = null, Vector2? motionScale = null) =>
            ApplyCommand(new JObject
            {
                ["op"] = "boneProportion",
                ["bone"] = bone,
                ["offset"] = Pair(offset),
                ["rotation"] = rotation,
                ["scale"] = Pair(scale),
                ["lengthScale"] = lengthScale,
                ["motionScale"] = Pair(motionScale),
            });

        //按名称设置单个插槽的局部附件偏移、旋转和缩放（不影响骨骼层级）；全为空时清除。
        public void SetSlotTransform(string slot, Vector2? offset = null, float? rotation = null, Vector2? scale = null) =>
            ApplyCommand(new JObject
            {
                ["op"] = "slotTransform",
                ["slot"] = slot,
                ["offset"] = Pair(offset),
                ["rotation"] = rotation,
                ["scale"] = Pair(scale),
            });

        //批量应用整体缩放、骨骼比例和插槽局部变换（可传 JSON 对象）。
        public void SetProportions(JObject proportions)
        {
            var req = proportions != null ? (JObject)proportions.DeepClone() : new JObject();
            req["op"] = "setProportions";
            ApplyCommand(req);
        }

        //清除实例上全部比例微调与插槽局部变换。
        public void ClearProportions() => ApplyCommand(new JObject { ["op"]="clearProportions" });

        //在运行时将外部 SRB 源骨架中的动画重定向合并到当前实例使用的骨架副本中。
        public unsafe void RetargetAnimationsFrom(SericSkeletonAsset source, string optionsJson = null)
        {
            if (source == null || source.Bytes == null || source.Bytes.Length == 0)
                throw new ArgumentNullException(nameof(source));
            if (_skeleton == IntPtr.Zero)
                throw new InvalidOperationException("当前渲染器尚未加载目标骨架");
            IntPtr src = IntPtr.Zero;
            IntPtr merged = IntPtr.Zero;
            try
            {
                fixed (byte* ptr = source.Bytes)
                    src = SericNative.seric_skeleton_load_srb(ptr, (UIntPtr)source.Bytes.Length);
                if (src == IntPtr.Zero)
                    throw new InvalidOperationException(Marshal.PtrToStringUTF8(SericNative.seric_last_error()));
                merged = SericNative.seric_skeleton_retarget_animations(src, _skeleton, optionsJson);
                if (merged == IntPtr.Zero)
                    throw new InvalidOperationException(Marshal.PtrToStringUTF8(SericNative.seric_last_error()));
                IntPtr nextInst = SericNative.seric_instance_create(merged);
                if (nextInst == IntPtr.Zero)
                    throw new InvalidOperationException(Marshal.PtrToStringUTF8(SericNative.seric_last_error()));
                if (_instance != IntPtr.Zero) SericNative.seric_instance_free(_instance);
                SericNative.seric_skeleton_free(_skeleton);
                _skeleton = merged;
                _instance = nextInst;
                merged = IntPtr.Zero;
                ulong metaBytes = SericNative.seric_skeleton_meta_json(_skeleton, null, UIntPtr.Zero).ToUInt64();
                if (metaBytes > 0)
                {
                    var buf = new byte[checked((int)metaBytes + 1)];
                    fixed (byte* mp = buf)
                        SericNative.seric_skeleton_meta_json(_skeleton, mp, (UIntPtr)buf.Length);
                    _runtimeInfo = JsonConvert.DeserializeObject<SericSkeletonInfo>(
                        System.Text.Encoding.UTF8.GetString(buf, 0, checked((int)metaBytes)));
                }
                ApplyConfiguredSlotMaterials();
                EvaluateAt(0f);
            }
            finally
            {
                if (merged != IntPtr.Zero) SericNative.seric_skeleton_free(merged);
                if (src != IntPtr.Zero) SericNative.seric_skeleton_free(src);
            }
        }

        //保持缩放和角度的双通道顺序。
        private static JArray Pair(Vector2? value) => value is Vector2 v ? new JArray(v.x,v.y) : null;

        //向 Unity 的网格和附件挂点提交本次修改。
        private void ApplyCommand(JObject request) { Command(request); SubmitPose(); }

        //读取没有像素数据的返回值。
        private JToken Command(JObject request) => Command(request, null, out _);

        //像素由原生返回值持有，复制后立即归还。
        private unsafe JToken Command(JObject request, byte[] input, out byte[] pixels)
        {
            IntPtr reply;
            fixed (byte* ptr = input)
                reply = SericNative.seric_runtime_command(_instance, _skeleton, request.ToString(Formatting.None), ptr,
                    (UIntPtr)(input?.Length ?? 0));
            if (reply == IntPtr.Zero) throw new InvalidOperationException(Marshal.PtrToStringUTF8(SericNative.seric_last_error()));
            try
            {
                var data = SericNative.seric_reply_pixels(reply, out var size);
                pixels = size == UIntPtr.Zero ? Array.Empty<byte>() : new byte[checked((int)size.ToUInt64())];
                if (pixels.Length > 0) Marshal.Copy(data, pixels, 0, pixels.Length);
                return JToken.Parse(Marshal.PtrToStringUTF8(SericNative.seric_reply_json(reply)));
            }
            finally { SericNative.seric_reply_free(reply); }
        }
    }
}
