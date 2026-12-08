using System.Numerics;

namespace Seric.Runtime;

//把一个或多个角色空间位移场应用到宿主网格的装配顶点。
public sealed class SericMeshBinding
{
    private readonly Vector3[] rest;
    private readonly SericDeformGrid[] fields;
    private readonly SericDeformGrid.SamplePoint[][] samples;
    private readonly ulong[] revisions;
    private Matrix4x4 previous;
    private Vector3 localX, localY;
    private bool initialized;

    //持有装配坐标副本。索引、材质及纹理坐标始终归宿主所有。
    public SericMeshBinding(ReadOnlySpan<Vector3> restPositions, params SericDeformGrid[] fields)
    {
        ArgumentNullException.ThrowIfNull(fields);
        if (fields.Length == 0 || Array.IndexOf(fields, null) >= 0)
            throw new ArgumentException("至少需要一个有效的形变控制网", nameof(fields));
        rest = restPositions.ToArray();
        this.fields = (SericDeformGrid[])fields.Clone();
        samples = new SericDeformGrid.SamplePoint[fields.Length][];
        revisions = new ulong[fields.Length];
        for (int i = 0; i < fields.Length; i++)
            samples[i] = new SericDeformGrid.SamplePoint[rest.Length];
    }

    //将变形后的局部顶点直接写入宿主缓冲；返回 false 时缓冲保持原样。
    public bool Update(Matrix4x4 localToRig, Span<Vector3> positions)
    {
        if (positions.Length != rest.Length)
            throw new ArgumentException($"输出需要 {rest.Length} 个顶点", nameof(positions));
        bool moved = !initialized || localToRig != previous;
        bool changed = moved;
        for (int f = 0; f < fields.Length; f++)
            if (fields[f].Refresh() != revisions[f]) changed = true;
        if (!changed) return false;
        if (moved) BindPositions(localToRig);

        for (int i = 0; i < rest.Length; i++)
        {
            var delta = Vector2.Zero;
            for (int f = 0; f < fields.Length; f++)
                delta += fields[f].Interpolate(samples[f][i]);
            positions[i] = rest[i] + localX * delta.X + localY * delta.Y;
        }
        for (int f = 0; f < fields.Length; f++)
            revisions[f] = fields[f].Revision;
        previous = localToRig;
        initialized = true;
        return true;
    }

    //仅在相对矩阵变化时重算采样权重，逆变换的两个方向均不含平移。
    private void BindPositions(Matrix4x4 localToRig)
    {
        if (localToRig.M14 != 0 || localToRig.M24 != 0 || localToRig.M34 != 0 || localToRig.M44 != 1 ||
            !float.IsFinite(localToRig.GetDeterminant()) || !Matrix4x4.Invert(localToRig, out var inverse))
            throw new ArgumentException("宿主局部到角色空间的变换必须是可逆的有限仿射矩阵", nameof(localToRig));
        localX = Vector3.TransformNormal(Vector3.UnitX, inverse);
        localY = Vector3.TransformNormal(Vector3.UnitY, inverse);
        for (int i = 0; i < rest.Length; i++)
        {
            var p = Vector3.Transform(rest[i], localToRig);
            var xy = new Vector2(p.X, p.Y);
            for (int f = 0; f < fields.Length; f++)
                samples[f][i] = fields[f].Locate(xy);
        }
    }
}
