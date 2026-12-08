using System.Numerics;

namespace Seric.Runtime;

//从一个插槽的规则网格读取角色空间位移，供多个外部网格共用。
public sealed class SericDeformGrid
{
    internal readonly record struct SamplePoint(int Cell, float X, float Y);

    private readonly SericPlayer player;
    private readonly int slot, columns, rows, indexCount;
    private readonly string name;
    private readonly Vector2 minimum, maximum, extent;
    private readonly Vector2[] rest, offsets, boundUv;
    private readonly int[] corners;
    private bool bound;
    private ulong revision;
    internal ulong Revision => revision;

    //装配 UV 的左上角是 (0,0)，角色空间的 Y 轴向上。
    internal SericDeformGrid(SericPlayer player, int slot, string name, int columns, int rows, Vector2 minimum, Vector2 maximum)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(columns, 2);
        ArgumentOutOfRangeException.ThrowIfLessThan(rows, 2);
        extent = maximum - minimum;
        if (!float.IsFinite(extent.X) || !float.IsFinite(extent.Y) || extent.X <= 0 || extent.Y <= 0)
            throw new ArgumentException("控制网需要有限且为正的宽和高", nameof(maximum));

        this.player = player;
        this.slot = slot;
        this.name = name;
        this.columns = columns;
        this.rows = rows;
        this.minimum = minimum;
        this.maximum = maximum;
        indexCount = checked((columns - 1) * (rows - 1) * 6);
        int count = checked(columns * rows);
        rest = new Vector2[count];
        offsets = new Vector2[count];
        boundUv = new Vector2[count];
        corners = new int[count];
        for (int row = 0; row < rows; row++)
            for (int col = 0; col < columns; col++)
                rest[row * columns + col] = minimum + extent * new Vector2(col / (columns - 1f), row / (rows - 1f));
    }

    //采样装配位置在当前姿态的位移，边界取边缘格点，范围外返回零。
    public Vector2 Sample(Vector2 position)
    {
        Refresh();
        return Interpolate(Locate(position));
    }

    //每份姿态只读取一次；隐藏的插槽对绑定的网格贡献零位移。
    internal ulong Refresh()
    {
        ulong current = player.GeometryRevision;
        if (revision == current) return revision;
        var indices = player.GetDeformIndices(slot);
        if (indices.IsEmpty)
            Array.Clear(offsets);
        else
        {
            if (indices.Length != indexCount)
                throw new InvalidDataException($"插槽“{name}”需要完整的 {columns} × {rows} 控制网，当前索引数为 {indices.Length}");
            var vertices = player.GetVertices();
            if (!bound || !ReadOffsets(vertices, indices))
                BindCorners(vertices, indices);
        }
        revision = current;
        return revision;
    }

    //缓存角点在插槽索引流中的位置，换绘制顺序只会改变顶点的全局下标。
    private void BindCorners(ReadOnlySpan<SericVertex> vertices, ReadOnlySpan<uint> indices)
    {
        bound = false;
        Array.Fill(corners, -1);
        int found = 0;
        for (int corner = 0; corner < indices.Length; corner++)
        {
            uint vertex = indices[corner];
            ref readonly var v = ref vertices[checked((int)vertex)];
            float x = v.U * (columns - 1), y = (1f - v.V) * (rows - 1);
            int col = (int)MathF.Round(x), row = (int)MathF.Round(y);
            if (!float.IsFinite(x) || !float.IsFinite(y) || (uint)col >= columns || (uint)row >= rows ||
                MathF.Abs(x - col) > 0.001f || MathF.Abs(y - row) > 0.001f)
                throw new InvalidDataException($"插槽“{name}”的 UV ({v.U}, {v.V}) 没有落在装配格点上");
            int cell = row * columns + col;
            if (corners[cell] >= 0)
            {
                if (indices[corners[cell]] != vertex)
                    throw new InvalidDataException($"插槽“{name}”的格点 ({col}, {row}) 对应多个顶点");
                continue;
            }
            corners[cell] = corner;
            boundUv[cell] = new Vector2(v.U, v.V);
            offsets[cell] = new Vector2(v.X, v.Y) - rest[cell];
            found++;
        }
        if (found != corners.Length)
            throw new InvalidDataException($"插槽“{name}”的控制网缺少 {corners.Length - found} 个装配点");
        bound = true;
    }

    //连续帧只访问每个格点一次，换成不同顶点顺序的附件时重建对应关系。
    private bool ReadOffsets(ReadOnlySpan<SericVertex> vertices, ReadOnlySpan<uint> indices)
    {
        for (int cell = 0; cell < corners.Length; cell++)
        {
            ref readonly var v = ref vertices[checked((int)indices[corners[cell]])];
            if (v.U != boundUv[cell].X || v.V != boundUv[cell].Y) return false;
            offsets[cell] = new Vector2(v.X, v.Y) - rest[cell];
        }
        return true;
    }

    //记录双线性插值所用的左下角及权重，可在装配坐标不变时跨帧复用。
    internal SamplePoint Locate(Vector2 position)
    {
        if (!(position.X >= minimum.X && position.X <= maximum.X && position.Y >= minimum.Y && position.Y <= maximum.Y))
            return new SamplePoint(-1, 0, 0);
        var p = (position - minimum) / extent * new Vector2(columns - 1, rows - 1);
        int col = Math.Min((int)p.X, columns - 2), row = Math.Min((int)p.Y, rows - 2);
        return new SamplePoint(row * columns + col, p.X - col, p.Y - row);
    }

    //将控制点位移插值为角色 XY 平面内的向量。
    internal Vector2 Interpolate(SamplePoint sample)
    {
        int i = sample.Cell;
        if (i < 0) return Vector2.Zero;
        var low = Vector2.Lerp(offsets[i], offsets[i + 1], sample.X);
        var high = Vector2.Lerp(offsets[i + columns], offsets[i + columns + 1], sample.X);
        return Vector2.Lerp(low, high, sample.Y);
    }
}
