//在拓扑变化后将旧顶点上的变形和权重插值到新顶点。
use crate::mesh_ops::blend_bone_weights;
use crate::{MeshAttachment, Vec2};

//每个新顶点对应旧三角形的顶点及重心权重。
pub struct MeshTransfer(Vec<[(usize, f32); 3]>);

impl MeshTransfer {
    //优先沿用原顶点，在原图 UV 上定位新增或合并后的顶点。
    pub fn new(old: &MeshAttachment, new: &MeshAttachment) -> Self {
        let mut lookup = std::collections::HashMap::new();
        for (i, uv) in old.uvs.iter().enumerate() {
            lookup.entry((uv.x.to_bits(), uv.y.to_bits())).or_insert(i);
        }
        let mut transfer = Vec::with_capacity(new.uvs.len());
        for (i, &uv) in new.uvs.iter().enumerate() {
            let exact = if old.uvs.get(i) == Some(&uv) {
                Some(i)
            } else {
                lookup.get(&(uv.x.to_bits(), uv.y.to_bits())).copied()
            };
            if let Some(j) = exact {
                transfer.push([(j, 1.0), (j, 0.0), (j, 0.0)]);
                continue;
            }
            let mut best = [(0, 0.0); 3];
            let mut distance = f32::INFINITY;
            for tri in old.indices.chunks_exact(3) {
                let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
                let [a, b, c] = ids.map(|j| old.uvs[j]);
                if let Some(w) = crate::math::barycentric_2d_strict(
                    uv,
                    a,
                    b,
                    c,
                    f32::EPSILON * f32::EPSILON,
                    0.0,
                ) {
                    distance = 0.0;
                    best = [(ids[0], w[0]), (ids[1], w[1]), (ids[2], w[2])];
                    break;
                }
                let Some([w0, w1, w2]) = crate::math::barycentric_unclamped(
                    uv,
                    a,
                    b,
                    c,
                    f32::EPSILON * f32::EPSILON,
                ) else {
                    continue;
                };
                let w = [w0.max(0.0), w1.max(0.0), w2.max(0.0)];
                let total: f32 = w.iter().sum();
                let w = w.map(|x| x / total);
                let dx = a.x * w[0] + b.x * w[1] + c.x * w[2] - uv.x;
                let dy = a.y * w[0] + b.y * w[1] + c.y * w[2] - uv.y;
                let d = dx * dx + dy * dy;
                if d < distance {
                    distance = d;
                    best = [(ids[0], w[0]), (ids[1], w[1]), (ids[2], w[2])];
                }
            }
            if !distance.is_finite()
                && let Some((j, _)) = old.uvs.iter().enumerate().min_by(|(_, a), (_, b)| {
                    let d = |p: &Vec2| (p.x - uv.x).powi(2) + (p.y - uv.y).powi(2);
                    d(a).total_cmp(&d(b))
                })
            {
                best = [(j, 1.0), (j, 0.0), (j, 0.0)];
            }
            transfer.push(best);
        }
        Self(transfer)
    }

    //将一个变形帧插值到新网格，未写入的偏移等于零。
    pub fn offsets(&self, old: &[Vec2]) -> Vec<Vec2> {
        self.0
            .iter()
            .map(|sources| {
                let mut p = Vec2::ZERO;
                for &(i, w) in sources {
                    if let Some(v) = old.get(i) {
                        p.x += v.x * w;
                        p.y += v.y * w;
                    }
                }
                p
            })
            .collect()
    }

    //为每个新权重找到同一根骨骼上的旧偏移，并按 UV 插值和旧蒙皮权重分配贡献。
    pub fn influence_map(
        &self,
        old: &MeshAttachment,
        new: &MeshAttachment,
    ) -> Vec<Vec<(usize, f32)>> {
        let mut start = old.vertices.len();
        let starts: Vec<_> = old
            .weights
            .iter()
            .map(|row| {
                let offset = start;
                start += row.len();
                offset
            })
            .collect();
        let mut mapping = Vec::new();
        for (sources, row) in self.0.iter().zip(&new.weights) {
            for new_weight in row {
                let mut terms = Vec::new();
                for &(vertex, factor) in sources {
                    if factor == 0.0 {
                        continue;
                    }
                    if let Some(weights) = old.weights.get(vertex) {
                        for (index, weight) in weights
                            .iter()
                            .enumerate()
                            .filter(|(_, w)| w.bone_index == new_weight.bone_index)
                        {
                            terms.push((starts[vertex] + index, factor * weight.weight));
                        }
                    }
                }
                let sum: f32 = terms.iter().map(|(_, w)| w).sum();
                if sum > 0.0 {
                    for (_, weight) in &mut terms {
                        *weight /= sum;
                    }
                }
                mapping.push(terms);
            }
        }
        mapping
    }

    //将逐权重位移按相同骨骼重排，保留编辑器的逐顶点控制量。
    pub fn deform_offsets(
        &self,
        key: &[Vec2],
        vertex_count: usize,
        influences: &[Vec<(usize, f32)>],
    ) -> Vec<Vec2> {
        let mut out = self.offsets(key);
        if key.len() > vertex_count {
            for sources in influences {
                let mut value = Vec2::ZERO;
                for &(i, w) in sources {
                    if let Some(v) = key.get(i) {
                        value.x += v.x * w;
                        value.y += v.y * w;
                    }
                }
                out.push(value);
            }
        }
        out
    }

    //自动适应轮廓时传递旧网格的蒙皮绑定。
    pub fn weights(&self, old: &MeshAttachment, new: &mut MeshAttachment) {
        if old.weights.is_empty() {
            return;
        }
        new.weights = self
            .0
            .iter()
            .map(|v| {
                let inputs =
                    v.map(|(i, w)| (old.weights.get(i).map(Vec::as_slice).unwrap_or(&[]), w));
                blend_bone_weights(&inputs)
            })
            .collect();
    }
}
