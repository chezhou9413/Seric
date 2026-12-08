using System.Numerics;

namespace Seric.Runtime;

//将播放器的当前插槽几何提供给外部网格。
public sealed partial class SericPlayer
{
    private uint[]? slotRanges;
    private ulong geometryRevision;

    //绑定一个规则控制网。minimum、maximum 是装配时左下和右上的角色空间坐标。
    public SericDeformGrid BindDeformGrid(string slot, int columns, int rows, Vector2 minimum, Vector2 maximum)
    {
        ObjectDisposedException.ThrowIf(_instance == 0, this);
        int index = _skeleton.FindSlot(slot);
        if (index < 0) throw new ArgumentException($"骨架中没有插槽“{slot}”", nameof(slot));
        var field = new SericDeformGrid(this, index, slot, columns, rows, minimum, maximum);
        if (slotRanges == null)
        {
            slotRanges = new uint[checked(_skeleton.SlotNames.Count * 2)];
            BuildRender();
        }
        return field;
    }

    //所有会重建几何的入口共用这一版本号，包括跳帧、换肤和换附件。
    private unsafe void BuildRender()
    {
        if (slotRanges == null)
            NativeMethods.seric_instance_build_render(_instance, _skeleton.Handle);
        else
            fixed (uint* ranges = slotRanges)
                NativeMethods.seric_instance_render_slot_ranges(_instance, _skeleton.Handle, ranges, _skeleton.SlotCount);
        geometryRevision++;
    }

    //控制网仅在当前姿态首次被采样时读取原生顶点。
    internal ulong GeometryRevision
    {
        get
        {
            ObjectDisposedException.ThrowIf(_instance == 0, this);
            return geometryRevision;
        }
    }

    //相邻插槽即便共用一个材质和绘制批次，仍各有自己的索引区间。
    internal ReadOnlySpan<uint> GetDeformIndices(int slot)
    {
        var ranges = slotRanges!;
        return GetIndices().Slice(checked((int)ranges[2 * slot]), checked((int)ranges[2 * slot + 1]));
    }
}
