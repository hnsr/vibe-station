//! Binary BVH with binned surface-area heuristic. Children are adjacent, and
//! leaves reference contiguous ranges in the reordered GPU triangle buffer.
use crate::scene::{Triangle, Vec3};
use bytemuck::{Pod, Zeroable};

const BINS: usize = 16;
const MAX_DEPTH: usize = 44; // shader traversal has 48 entries

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Node {
    lo: [f32; 3],
    first: u32,
    hi: [f32; 3],
    count: u32,
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    lo: Vec3,
    hi: Vec3,
}

impl Bounds {
    const EMPTY: Self = Self {
        lo: Vec3::splat(f32::INFINITY),
        hi: Vec3::splat(f32::NEG_INFINITY),
    };
    fn include(&mut self, b: Self) {
        self.lo = self.lo.min(b.lo);
        self.hi = self.hi.max(b.hi);
    }
    fn area(self) -> f32 {
        let d = (self.hi - self.lo).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
    fn from_tri(t: &Triangle) -> Self {
        let a = Vec3::from(t.a);
        let b = a + Vec3::from(t.e1);
        let c = a + Vec3::from(t.e2);
        Self {
            lo: a.min(b).min(c),
            hi: a.max(b).max(c),
        }
    }
}

struct Primitive {
    center: Vec3,
    bounds: Bounds,
    index: usize,
}

pub fn build(triangles: &mut Vec<Triangle>) -> Vec<Node> {
    let mut prims: Vec<_> = triangles
        .iter()
        .enumerate()
        .map(|(index, t)| {
            let bounds = Bounds::from_tri(t);
            Primitive {
                center: (bounds.lo + bounds.hi) * 0.5,
                bounds,
                index,
            }
        })
        .collect();
    let mut nodes = vec![Node::zeroed()];
    partition(&mut nodes, 0, &mut prims, 0, 0);
    *triangles = prims.iter().map(|p| triangles[p.index]).collect();
    nodes
}

fn partition(
    nodes: &mut Vec<Node>,
    at: usize,
    prims: &mut [Primitive],
    start: usize,
    depth: usize,
) {
    let mut bounds = Bounds::EMPTY;
    let mut centers = Bounds::EMPTY;
    for p in prims.iter() {
        bounds.include(p.bounds);
        centers.include(Bounds {
            lo: p.center,
            hi: p.center,
        });
    }
    // A little padding keeps grazing rays on flat geometry inside the box.
    nodes[at] = Node {
        lo: (bounds.lo - 0.0001).into(),
        hi: (bounds.hi + 0.0001).into(),
        first: start as u32,
        count: prims.len() as u32,
    };
    if prims.len() <= 3 || depth >= MAX_DEPTH {
        return;
    }
    let mut best = (bounds.area() * (prims.len() as f32 - 1.), 0, 0);
    let extent = centers.hi - centers.lo;
    let bin = |p: &Primitive, k: usize| {
        (((p.center[k] - centers.lo[k]) * (BINS as f32 / extent[k])) as usize).min(BINS - 1)
    };
    for k in 0..3 {
        if extent[k] < 1e-6 {
            continue;
        }
        let mut bins = [(Bounds::EMPTY, 0); BINS];
        for p in prims.iter() {
            let b = &mut bins[bin(p, k)];
            b.0.include(p.bounds);
            b.1 += 1;
        }
        let mut right_cost = [0.; BINS];
        let (mut right, mut nr) = (Bounds::EMPTY, 0);
        for i in (1..BINS).rev() {
            right.include(bins[i].0);
            nr += bins[i].1;
            right_cost[i] = right.area() * nr as f32;
        }
        let (mut left, mut nl) = (Bounds::EMPTY, 0);
        for i in 1..BINS {
            left.include(bins[i - 1].0);
            nl += bins[i - 1].1;
            let cost = left.area() * nl as f32 + right_cost[i];
            if cost < best.0 && nl > 0 && nl < prims.len() {
                best = (cost, k, i);
            }
        }
    }
    if best.2 == 0 {
        return;
    }
    let mut split = 0;
    for i in 0..prims.len() {
        if bin(&prims[i], best.1) < best.2 {
            prims.swap(i, split);
            split += 1;
        }
    }
    let child = nodes.len();
    nodes[at].first = child as u32;
    nodes[at].count = 0;
    nodes.extend([Node::zeroed(); 2]);
    let (a, b) = prims.split_at_mut(split);
    partition(nodes, child, a, start, depth + 1);
    partition(nodes, child + 1, b, start + split, depth + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    #[test]
    fn seeded_world_is_stable_and_covered_by_bvh() {
        let mut a = Scene::new(623);
        let b = Scene::new(623);
        assert!(a.triangles.len() > 10_000 && !a.lights.is_empty());
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&a.triangles),
            bytemuck::cast_slice::<_, u8>(&b.triangles)
        );
        let nodes = build(&mut a.triangles);
        let mut covered = vec![false; a.triangles.len()];
        for n in &nodes {
            let lo = Vec3::from(n.lo);
            let hi = Vec3::from(n.hi);
            let first = n.first as usize;
            assert!(lo.is_finite() && hi.is_finite() && lo.cmple(hi).all());
            if n.count == 0 {
                for c in &nodes[first..first + 2] {
                    assert!(lo.cmple(c.lo.into()).all() && hi.cmpge(c.hi.into()).all());
                }
            } else {
                for (i, present) in covered
                    .iter_mut()
                    .enumerate()
                    .skip(first)
                    .take(n.count as usize)
                {
                    let bbox = Bounds::from_tri(&a.triangles[i]);
                    assert!(lo.cmple(bbox.lo).all() && hi.cmpge(bbox.hi).all());
                    assert!(!std::mem::replace(present, true));
                }
            }
        }
        assert!(covered.iter().all(|v| *v));
    }
}
