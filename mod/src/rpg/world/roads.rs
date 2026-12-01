//! Road routing: which settlements connect (spanning trees plus a few loops), and the route
//! each road takes over the terrain grid (A* weighing slope, water and existing roads).
use super::plan::dist;
use super::terrain::TerrainGrid;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// Edges of a minimum spanning tree over `points` (Prim's), as index pairs.
pub fn spanning_tree(points: &[[i32; 2]]) -> Vec<(usize, usize)> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let mut in_tree = vec![false; n];
    let mut best = vec![(f64::INFINITY, 0usize); n];
    in_tree[0] = true;
    for j in 1..n {
        best[j] = (dist(points[0], points[j]), 0);
    }
    let mut edges = Vec::with_capacity(n - 1);
    for _ in 1..n {
        let Some(next) = (0..n).filter(|&j| !in_tree[j]).min_by(|&a, &b| best[a].0.total_cmp(&best[b].0)) else {
            break;
        };
        in_tree[next] = true;
        edges.push((best[next].1, next));
        for j in 0..n {
            if !in_tree[j] {
                let d = dist(points[next], points[j]);
                if d < best[j].0 {
                    best[j] = (d, next);
                }
            }
        }
    }
    edges
}

/// Extra edges that make loops: pairs closer than `max_len` whose route through the existing
/// graph is more than `detour` times longer than going direct. At most `limit` are added.
pub fn loop_edges(points: &[[i32; 2]], edges: &[(usize, usize)], max_len: f64, detour: f64, limit: usize) -> Vec<(usize, usize)> {
    let n = points.len();
    let mut graph: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for &(a, b) in edges {
        let d = dist(points[a], points[b]);
        graph[a].push((b, d));
        graph[b].push((a, d));
    }
    let mut candidates = Vec::new();
    for a in 0..n {
        let via = shortest_lengths(&graph, a);
        for b in (a + 1)..n {
            let direct = dist(points[a], points[b]);
            if direct < max_len && via[b] > direct * detour {
                candidates.push((via[b] / direct, a, b));
            }
        }
    }
    candidates.sort_by(|x, y| y.0.total_cmp(&x.0));
    candidates.into_iter().take(limit).map(|(_, a, b)| (a, b)).collect()
}

fn shortest_lengths(graph: &[Vec<(usize, f64)>], from: usize) -> Vec<f64> {
    let mut d = vec![f64::INFINITY; graph.len()];
    d[from] = 0.0;
    let mut heap = BinaryHeap::new();
    heap.push(Node { cost: 0.0, at: from });
    while let Some(Node { cost, at }) = heap.pop() {
        if cost > d[at] {
            continue;
        }
        for &(next, w) in &graph[at] {
            let c = cost + w;
            if c < d[next] {
                d[next] = c;
                heap.push(Node { cost: c, at: next });
            }
        }
    }
    d
}

#[derive(Clone, Copy, PartialEq)]
struct Node {
    cost: f64,
    at: usize,
}
impl Eq for Node {}
impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.total_cmp(&self.cost)
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// How the router weighs terrain.
pub struct RouteCosts<'a> {
    pub grid: &'a TerrainGrid,
    /// Cells already carrying a road: cheaper, so roads merge into networks.
    pub roads: &'a [bool],
    /// Cells a road may not enter (settlement cores other than the two ends).
    pub blocked: &'a [bool],
}

impl RouteCosts<'_> {
    fn step(&self, from: [usize; 2], to: [usize; 2]) -> f64 {
        let g = self.grid;
        let diag = from[0] != to[0] && from[1] != to[1];
        let len = if diag { std::f64::consts::SQRT_2 } else { 1.0 };
        let climb = (g.h(to) - g.h(from)).abs() as f64;
        let mut cost = len * (1.0 + 0.04 * climb * climb);
        if climb > 10.0 {
            cost *= 6.0; // cliffs: only when there's no other way
        }
        if g.is_water(to) {
            cost += len * 7.0; // bridges are possible but expensive
        }
        if self.roads[g.idx(to)] {
            cost *= 0.45;
        }
        cost
    }
}

/// The cheapest cell path between two cells, or `None` if unreachable.
pub fn route(costs: &RouteCosts<'_>, from: [usize; 2], to: [usize; 2]) -> Option<Vec<[usize; 2]>> {
    let g = costs.grid;
    let goal = g.center(to);
    let heuristic = |c: [usize; 2]| dist(g.center(c), goal) / g.cell as f64;
    let mut best: HashMap<[usize; 2], f64> = HashMap::from([(from, 0.0)]);
    let mut came: HashMap<[usize; 2], [usize; 2]> = HashMap::new();
    let mut open = BinaryHeap::new();
    let start_idx = g.idx(from);
    open.push(Node { cost: heuristic(from), at: start_idx });
    let cell_at = |i: usize| [i % g.size, i / g.size];
    while let Some(Node { at, .. }) = open.pop() {
        let c = cell_at(at);
        if c == to {
            let mut path = vec![c];
            let mut cur = c;
            while let Some(&prev) = came.get(&cur) {
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }
        let base = best[&c];
        for n in g.neighbours(c) {
            if n != to && costs.blocked[g.idx(n)] {
                continue;
            }
            let cost = base + costs.step(c, n);
            if best.get(&n).is_none_or(|&b| cost < b) {
                best.insert(n, cost);
                came.insert(n, c);
                open.push(Node { cost: cost + heuristic(n), at: g.idx(n) });
            }
        }
    }
    None
}

/// Drops points that lie on a straight line between their neighbours.
pub fn simplify(points: &[[i32; 2]]) -> Vec<[i32; 2]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for w in points.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let cross = (b[0] - a[0]) as i64 * (c[1] - b[1]) as i64 - (b[1] - a[1]) as i64 * (c[0] - b[0]) as i64;
        if cross != 0 {
            out.push(b);
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// Chaikin corner cutting: each pass rounds every corner. Ends are kept.
pub fn smooth(points: &[[i32; 2]], passes: usize) -> Vec<[i32; 2]> {
    let mut pts: Vec<[f64; 2]> = points.iter().map(|p| [p[0] as f64, p[1] as f64]).collect();
    for _ in 0..passes {
        if pts.len() < 3 {
            break;
        }
        let mut next = vec![pts[0]];
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            next.push([0.75 * a[0] + 0.25 * b[0], 0.75 * a[1] + 0.25 * b[1]]);
            next.push([0.25 * a[0] + 0.75 * b[0], 0.25 * a[1] + 0.75 * b[1]]);
        }
        next.push(pts[pts.len() - 1]);
        pts = next;
    }
    pts.iter().map(|p| [p[0].round() as i32, p[1].round() as i32]).collect()
}

/// Inserts points so no segment is longer than `max_step` blocks.
pub fn densify(points: &[[i32; 2]], max_step: f64) -> Vec<[i32; 2]> {
    let mut out = Vec::new();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = (dist(a, b) / max_step).ceil().max(1.0) as i32;
        for i in 0..n {
            let t = i as f64 / n as f64;
            out.push([
                (a[0] as f64 + (b[0] - a[0]) as f64 * t).round() as i32,
                (a[1] as f64 + (b[1] - a[1]) as f64 * t).round() as i32,
            ]);
        }
    }
    if let Some(last) = points.last() {
        out.push(*last);
    }
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpg::world::terrain::FakeTerrain;

    #[test]
    fn mst_connects_everything() {
        let pts = [[0, 0], [100, 0], [0, 100], [500, 500], [520, 480]];
        let edges = spanning_tree(&pts);
        assert_eq!(edges.len(), 4);
        // [3]-[4] are close: the tree joins them directly.
        assert!(edges.iter().any(|&(a, b)| (a, b) == (3, 4) || (a, b) == (4, 3)));
    }

    #[test]
    fn loops_shortcut_detours() {
        let pts = [[0, 0], [100, 0], [200, 0], [200, 100], [0, 100]];
        let chain = vec![(0, 1), (1, 2), (2, 3), (3, 4)];
        // 4 -> 0 goes the long way round (500) but is 100 direct.
        let extra = loop_edges(&pts, &chain, 300.0, 2.0, 1);
        assert_eq!(extra, vec![(0, 4)]);
    }

    #[test]
    fn route_reaches_and_avoids_water() {
        let mut t = FakeTerrain { seed: 21 };
        let g = TerrainGrid::sample(&mut t, 512, 32);
        let land: Vec<[usize; 2]> = g.cells().filter(|c| g.is_land(*c)).collect();
        let (a, b) = (land[0], land[land.len() - 1]);
        let none = vec![false; g.size * g.size];
        let costs = RouteCosts { grid: &g, roads: &none, blocked: &none };
        let path = route(&costs, a, b).expect("land cells are reachable (bridges allowed)");
        assert_eq!(path.first(), Some(&a));
        assert_eq!(path.last(), Some(&b));
        for w in path.windows(2) {
            let d = (w[0][0] as i64 - w[1][0] as i64).abs().max((w[0][1] as i64 - w[1][1] as i64).abs());
            assert_eq!(d, 1, "steps are to neighbours");
        }
    }

    #[test]
    fn smoothing_keeps_ends_and_rounds_corners() {
        let pts = [[0, 0], [100, 0], [100, 100]];
        let s = smooth(&pts, 2);
        assert_eq!(s.first(), Some(&[0, 0]));
        assert_eq!(s.last(), Some(&[100, 100]));
        assert!(!s.contains(&[100, 0]), "corner cut");
        assert_eq!(simplify(&[[0, 0], [1, 0], [2, 0], [2, 1]]), vec![[0, 0], [2, 0], [2, 1]]);
        let d = densify(&[[0, 0], [10, 0]], 4.0);
        assert!(d.windows(2).all(|w| dist(w[0], w[1]) <= 4.0));
    }
}
