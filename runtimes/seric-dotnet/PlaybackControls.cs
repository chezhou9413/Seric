using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Seric.Runtime;

//单次播放的轨道状态。
public sealed record SericTrack(uint Track, ulong Entry, int Animation, float Time, float Start, float End, float Alpha, float Speed, bool Looping, int Queued, float MixTime, float MixDuration);

//未设置的字段保持当前值（speed 支持负数倒放）。
public sealed record SericTrackOptions(
    float? Time = null,
    float? Speed = null,
    float? Alpha = null,
    float? Start = null,
    float? End = null,
    bool? Looping = null,
    bool? HoldPrevious = null,
    float? EventThreshold = null,
    float? AttachmentThreshold = null,
    float? DrawOrderThreshold = null,
    bool? ShortestRotation = null);

//保留关键帧作者输入的名称和三种参数。
public sealed record SericMarker(string Name, float Time, [property: JsonPropertyName("int_value")] int Integer,
    [property: JsonPropertyName("float_value")] float Number, [property: JsonPropertyName("string_value")] string Text);

//同一轨道重复播放同名动作时用 Entry 区分。
public sealed record SericPlaybackEvent(string Kind, uint Track, ulong Entry, int Animation, float Time, SericMarker? Marker);

//一个图块的来源和在骨架中沿用的附件。
public sealed record SericAtlasPart(string Slot, string Attachment, int Width, int Height, float[]? SourceUv=null);

//合图的像素和各区域由宿主上传给自己的渲染设备。
public sealed record SericPackedAtlas(uint Page, int Width, int Height, JsonElement Regions, byte[] Rgba);

public sealed partial class SericPlayer
{
    private static readonly JsonSerializerOptions Json = new() { PropertyNamingPolicy=JsonNamingPolicy.CamelCase };
    public event Action<SericPlaybackEvent>? PlaybackEvent;

    //队列零延迟接在片段末尾，负数提前混合。
    public void QueueAnimation(string animation, uint track=0, bool looping=false, float delay=0, float mix=.2f, float alpha=1) =>
        Command(new { op="queue",track,animation,looping,delay,mix,alpha });

    //返回已排队的动作，即使主条目还在等待延迟启动。
    public JsonElement GetQueue(uint track=0) => Command(new {op="getQueue",track});

    //取消指定轨道上的后续动作。
    public void ClearQueue(uint track=0) => Command(new {op="clearQueue",track});

    //直接采样由游戏外部时间轴驱动的一条轨道。
    public void SampleTrack(uint track, int animation, float seconds, float alpha=1)
    {
        if (!NativeMethods.seric_instance_sample_track(_instance, _skeleton.Handle, track, animation, seconds, alpha))
            throw new ArgumentException(Marshal.PtrToStringUTF8(NativeMethods.seric_last_error()));
        BuildRender();
    }

    //读取当前条目，空轨返回 null。
    public SericTrack? GetTrack(uint track=0) => Command(new {op="getTrack",track}).Deserialize<SericTrack>(Json);

    //修改单轨速度、权重、循环区间或播放位置。
    public void SetTrackOptions(uint track, SericTrackOptions options) =>
        Apply(new {op="setTrackOptions",track,options});

    //读取这一帧的事件快照，订阅回调时也可直接接收。
    public SericPlaybackEvent[] GetPlaybackEvents() => Command(new {op="events"}).Deserialize<SericPlaybackEvent[]>(Json)!;

    //把本帧要修改的姿态参数作为一条原生命令提交，统一求解并更新网格。
    public void ApplyControls(Action<PoseBatch> edit)
    {
        ArgumentNullException.ThrowIfNull(edit);
        var batch = new PoseBatch();
        edit(batch);
        if (batch.Commands.Count > 0) Apply(new { op = "controlBatch", commands = batch.Commands });
    }

    //批量中的修改在回调返回后一起生效。
    public sealed class PoseBatch
    {
        internal readonly List<object> Commands = new();

        //指定局部缩放和斜切。
        public void SetBoneChannels(string bone, float[]? scale, float[]? shear) =>
            Commands.Add(new { op = "boneChannels", bone, scale, shear });

        //指定角色空间的位置和朝向。
        public void SetBoneTarget(string bone, float[]? position, float? rotation) =>
            Commands.Add(new { op = "boneTarget", bone, position, rotation });

        //设置约束混合量。
        public void SetConstraintMix(string constraint, float? mix) =>
            Commands.Add(new { op = "constraintMix", constraint, mix });

        //设置插槽乘色。
        public void SetSlotTint(string slot, float[]? color) =>
            Commands.Add(new { op = "slotTint", slot, color });

        //选择插槽附件。
        public void SetSlotAttachment(string slot, string? attachment) =>
            Commands.Add(new { op = "slotAttachment", slot, attachment });
    }

    //按角色局部像素和角度驱动骨骼，取消的通道恢复动画。
    public void SetBoneTarget(string bone,float[]? position,float? rotation) => Apply(new {op="boneTarget",bone,position,rotation});

    //设置一根骨骼的局部缩放和斜切。
    public void SetBoneChannels(string bone,float[]? scale,float[]? shear) => Apply(new {op="boneChannels",bone,scale,shear});

    //调整一条约束，传 null 恢复动画控制。
    public void SetConstraintMix(string constraint,float? mix) => Apply(new {op="constraintMix",constraint,mix});

    //设置可清除的插槽乘色。
    public void SetSlotTint(string slot,float[]? color) => Apply(new {op="slotTint",slot,color});

    //切换指定插槽的现有附件。
    public void SetSlotAttachment(string slot,string? attachment) => Apply(new {op="slotAttachment",slot,attachment});

    //使用新图块替换原图，保留蒙皮和变形。
    public void RemapAttachment(string slot,string attachment,uint? page,float[]? uv=null,float[]? sourceUv=null) =>
        Apply(new {op="remap",slot,attachment,page,uv,sourceUv});

    //按零起始左上顺序传入连续 RGBA8，成功后该实例使用新页。
    public SericPackedAtlas PackAtlas(uint page,SericAtlasPart[] parts,ReadOnlySpan<byte> rgba,int maxSize=2048,int padding=1)
    {
        var info=Command(new {op="packAtlas",page,parts,maxSize,padding},rgba,out var bytes);
        BuildRender();
        return new(page,info.GetProperty("width").GetInt32(),info.GetProperty("height").GetInt32(),info.GetProperty("regions"),bytes);
    }

    //发布新网格，供同一帧的渲染调用读取。
    private void Apply(object request)
    {
        Command(request);
        BuildRender();
    }

    //传递不含像素的请求。
    private JsonElement Command(object request) => Command(request,default,out _);

    //跨原生边界复制结果，释放前不向事件监听者暴露指针。
    private unsafe JsonElement Command(object request,ReadOnlySpan<byte> rgba,out byte[] pixels)
    {
        ObjectDisposedException.ThrowIf(_instance==0,this);
        nint reply;
        fixed (byte* src=rgba) reply=NativeMethods.seric_runtime_command(_instance,_skeleton.Handle,JsonSerializer.Serialize(request,Json),src,(nuint)rgba.Length);
        if(reply==0) throw new ArgumentException(Marshal.PtrToStringUTF8(NativeMethods.seric_last_error()));
        try
        {
            var raw=NativeMethods.seric_reply_pixels(reply,out var size);
            pixels=size==0 ? Array.Empty<byte>() : new ReadOnlySpan<byte>((void*)raw,checked((int)size)).ToArray();
            return JsonSerializer.Deserialize<JsonElement>(Marshal.PtrToStringUTF8(NativeMethods.seric_reply_json(reply))!);
        }
        finally { NativeMethods.seric_reply_free(reply); }
    }
}
