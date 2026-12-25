//! Find the closest of many points quickly.

pub struct Tree<const N: usize> {
    points: Vec<([f64; N], u32)>,
}

const LEAF: usize = 12;

impl<const N: usize> Tree<N> {
    pub fn new(points: &[[f64; N]]) -> Self {
        let mut points: Vec<_> = points.iter().enumerate().map(|(i, &p)| (p, i as u32)).collect();
        Self::sort(&mut points, 0);
        Tree { points }
    }

    /// The middle one splits the rest: smaller ones before it, larger ones after, each half sorted by the next axis.
    fn sort(p: &mut [([f64; N], u32)], axis: usize) {
        if p.len() <= LEAF {
            return;
        }
        let mid = p.len() / 2;
        p.select_nth_unstable_by(mid, |a, b| a.0[axis].total_cmp(&b.0[axis]).then(a.1.cmp(&b.1)));
        let (low, high) = p.split_at_mut(mid);
        Self::sort(low, (axis + 1) % N);
        Self::sort(&mut high[1..], (axis + 1) % N);
    }

    /// Distances and numbers of the `k` closest points, the closest first; of equally close ones, the first in the list.
    pub fn close(&self, p: [f64; N], k: usize) -> Vec<(f64, usize)> {
        let mut best: Vec<(f64, u32)> = Vec::with_capacity(k + 1);
        Self::search(&self.points, 0, &p, k, &mut best);
        best.into_iter().map(|(d, i)| (d.sqrt(), i as usize)).collect()
    }

    /// Endlessly far away if there are no points at all.
    pub fn closest(&self, p: [f64; N]) -> (f64, usize) {
        if self.points.is_empty() {
            return (f64::INFINITY, 0);
        }
        let mut best = Vec::with_capacity(2);
        Self::search(&self.points, 0, &p, 1, &mut best);
        (best[0].0.sqrt(), best[0].1 as usize)
    }

    fn try_one(q: &([f64; N], u32), p: &[f64; N], k: usize, best: &mut Vec<(f64, u32)>) {
        let mut d = 0.0;
        for i in 0..N {
            d += (q.0[i] - p[i]) * (q.0[i] - p[i]);
        }
        let new = (d, q.1);
        if best.len() == k && new >= best[k - 1] {
            return;
        }
        let at = best.iter().position(|b| new < *b).unwrap_or(best.len());
        best.insert(at, new);
        best.truncate(k);
    }

    fn search(part: &[([f64; N], u32)], axis: usize, p: &[f64; N], k: usize, best: &mut Vec<(f64, u32)>) {
        if part.len() <= LEAF {
            part.iter().for_each(|q| Self::try_one(q, p, k, best));
            return;
        }
        let mid = part.len() / 2;
        let off = p[axis] - part[mid].0[axis];
        let (low, high) = (&part[..mid], &part[mid + 1..]);
        let (near, far) = if off < 0.0 { (low, high) } else { (high, low) };
        Self::search(near, (axis + 1) % N, p, k, best);
        Self::try_one(&part[mid], p, k, best);
        if best.len() < k || off * off <= best[best.len() - 1].0 {
            Self::search(far, (axis + 1) % N, p, k, best);
        }
    }
}

/// Numbers of the points that keep their radius from every earlier one that was kept.
pub fn spread_out<const N: usize>(points: &[[f64; N]], radius: &[f64]) -> Vec<usize> {
    let cell = radius.iter().copied().fold(1e-9, f64::max);
    let low: [f64; N] = std::array::from_fn(|k| points.iter().fold(f64::INFINITY, |m, p| m.min(p[k])));
    let high: [f64; N] = std::array::from_fn(|k| points.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p[k])));
    // only the first two axes get cells: these are sheets, not clouds
    let at = |p: &[f64; N], k: usize| ((p[k] - low[k]) / cell) as usize + 1;
    let wide = ((high[0] - low[0]) / cell) as usize + 3;
    let tall = ((high[1] - low[1]) / cell) as usize + 3;
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); if points.is_empty() { 0 } else { wide * tall }];
    let mut kept = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let (x, y) = (at(p, 0), at(p, 1));
        let r = radius[i] * radius[i];
        let free = (y - 1..=y + 1).all(|y| {
            (x - 1..=x + 1).all(|x| {
                cells[y * wide + x].iter().all(|&j| {
                    let q = &points[j as usize];
                    (0..N).map(|k| (p[k] - q[k]) * (p[k] - q[k])).sum::<f64>() > r
                })
            })
        });
        if free {
            cells[y * wide + x].push(i as u32);
            kept.push(i);
        }
    }
    kept
}
