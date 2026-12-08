using System;
using System.Numerics;

namespace Seric.Runtime;

//以相同的边分段数细分两个共边三角形，模板可在多个四角网格及其顶点通道间共享。
public sealed class SericQuadSubdivision
{
    private readonly int segments, indexCount;
    private readonly Vector4[] weights;
    public int VertexCount => weights.Length;

    //每边分成 n 段时生成 (n+1)² 个顶点，沿 A-C 保留原来的两片三角形。
    public SericQuadSubdivision(int segmentsPerEdge)
    {
        ArgumentOutOfRangeException.ThrowIfLessThan(segmentsPerEdge, 1);
        segments = segmentsPerEdge;
        indexCount = checked(segments * segments * 6);
        int side = segments + 1;
        weights = new Vector4[checked(side * side)];
        for (int row = 0; row < side; row++)
        {
            float v = (float)row / segments;
            for (int col = 0; col < side; col++)
            {
                float u = (float)col / segments;
                weights[row * side + col] = row >= col
                    ? new Vector4(1f - v, v - u, u, 0f)
                    : new Vector4(1f - u, 0f, v, u - v);
            }
        }
    }

    //从实际索引识别 ABC 和 ACD。两面须绕序一致，四个顶点可按任意顺序存放。
    public static bool TryGetCornerOrder(ReadOnlySpan<int> triangles, out (int A, int B, int C, int D) order)
    {
        order = default;
        if (triangles.Length != 6) return false;
        int used = 0;
        foreach (int index in triangles)
        {
            if ((uint)index >= 4) return false;
            used |= 1 << index;
        }
        if (used != 0b1111) return false;

        var second = triangles[3..];
        for (int i = 0; i < 3; i++)
        {
            int a = triangles[i], b = triangles[(i + 1) % 3], c = triangles[(i + 2) % 3];
            int j = second.IndexOf(a);
            if (j >= 0 && second[(j + 1) % 3] == c)
            {
                order = (a, b, c, second[(j + 2) % 3]);
                return true;
            }
        }
        return false;
    }

    //生成宿主可持有的索引数组。相同分段的各层可共享一份，顶点按行排列。
    public int[] CreateIndices()
    {
        int side = segments + 1;
        var indices = new int[indexCount];
        int next = 0;
        for (int row = 0; row < segments; row++)
            for (int col = 0; col < segments; col++)
            {
                int a = row * side + col, b = a + side, c = b + 1, d = a + 1;
                indices[next++] = a;
                indices[next++] = b;
                indices[next++] = c;
                indices[next++] = a;
                indices[next++] = c;
                indices[next++] = d;
            }
        return indices;
    }

    //按源三角形插值二维坐标或 UV。
    public void Interpolate(Vector2 a, Vector2 b, Vector2 c, Vector2 d, Span<Vector2> output)
    {
        CheckLength(output.Length);
        for (int i = 0; i < output.Length; i++)
        {
            var w = weights[i];
            output[i] = a * w.X + b * w.Y + c * w.Z + d * w.W;
        }
    }

    //保留四个原角的完整三维位置，包括局部深度。
    public void Interpolate(Vector3 a, Vector3 b, Vector3 c, Vector3 d, Span<Vector3> output)
    {
        CheckLength(output.Length);
        for (int i = 0; i < output.Length; i++)
        {
            var w = weights[i];
            output[i] = a * w.X + b * w.Y + c * w.Z + d * w.W;
        }
    }

    //插值四分量 UV、RGBA 颜色或切线。
    public void Interpolate(Vector4 a, Vector4 b, Vector4 c, Vector4 d, Span<Vector4> output)
    {
        CheckLength(output.Length);
        for (int i = 0; i < output.Length; i++)
        {
            var w = weights[i];
            output[i] = a * w.X + b * w.Y + c * w.Z + d * w.W;
        }
    }

    //每个通道在相同的顶点下标存放对应的插值结果。
    private void CheckLength(int length)
    {
        if (length != VertexCount)
            throw new ArgumentException($"细分通道需要 {VertexCount} 个输出顶点，实际为 {length}", "output");
    }
}
