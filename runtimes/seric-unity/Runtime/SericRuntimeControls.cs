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

        //只修改传入的参数，时间以秒计。
        public void SetTrackOptions(uint track, float? speed = null, float? alpha = null, float? time = null,
            float? start = null, float? end = null, bool? looping = null)
        {
            var options = new JObject { ["speed"]=speed, ["alpha"]=alpha, ["time"]=time,
                ["start"]=start, ["end"]=end, ["looping"]=looping };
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
