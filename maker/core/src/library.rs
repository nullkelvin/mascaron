//! The head that every face is fitted to: how faces differ, how they move, and teeth. See the notice in the readme.

use crate::math::V3;
use std::sync::OnceLock;

pub struct Library {
    pub shape_names: Vec<String>,
    /// the average head: 468 landmarks
    pub head: Vec<V3>,
    /// how people differ from it, most important first
    pub identities: Vec<Vec<V3>>,
    /// how each expression moves it
    pub shapes: Vec<Vec<V3>>,
    /// place, direction, colour, 1 for the upper teeth, 1 for gums
    pub teeth: Vec<[f64; 11]>,
    pub teeth_edges: [f64; 2],
    pub eyeballs: [[f64; 4]; 2],
    pub jaw_points: [V3; 3],
    pub jaw_moves: [V3; 3],
    pub lip_middle: V3,
    pub mouth_width: f64,
    pub triangles: Vec<[usize; 3]>,
    /// the outline of the face
    pub oval: Vec<usize>,
    /// for each landmark the one at the same place on the other side of the face
    pub twins: Vec<usize>,
}

impl Library {
    pub fn shape(&self, name: &str) -> &[V3] {
        &self.shapes[self.shape_names.iter().position(|n| n == name).unwrap()]
    }
}

pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| read(&crate::unpack(include_bytes!("../data/library.z"))))
}

fn read(mut d: &[u8]) -> Library {
    fn take<'a>(d: &mut &'a [u8], n: usize) -> &'a [u8] {
        let (a, b) = d.split_at(n);
        *d = b;
        a
    }
    let long = |d: &mut &[u8]| u32::from_le_bytes(take(d, 4).try_into().unwrap());
    fn rows<const N: usize>(d: &mut &[u8]) -> Vec<[f64; N]> {
        let n = u32::from_le_bytes(take(d, 4).try_into().unwrap()) as usize;
        assert_eq!(u32::from_le_bytes(take(d, 4).try_into().unwrap()) as usize, N);
        let mut scale = [0.0; N];
        scale.iter_mut().for_each(|s| *s = f32::from_le_bytes(take(d, 4).try_into().unwrap()) as f64);
        let raw = take(d, n * N * 2);
        raw.chunks_exact(N * 2).map(|r| std::array::from_fn(|i| i16::from_le_bytes([r[2 * i], r[2 * i + 1]]) as f64 * scale[i])).collect()
    }
    let shape_names: Vec<String> = (0..long(&mut d))
        .map(|_| {
            let n = take(&mut d, 1)[0] as usize;
            String::from_utf8(take(&mut d, n).to_vec()).unwrap()
        })
        .collect();
    let head = rows::<3>(&mut d);
    let split = |v: Vec<V3>| v.chunks_exact(468).map(|c| c.to_vec()).collect::<Vec<_>>();
    let (identities, shapes) = (split(rows::<3>(&mut d)), split(rows::<3>(&mut d)));
    let teeth = rows::<11>(&mut d);
    let n = long(&mut d);
    let x: Vec<f64> = (0..n).map(|_| f32::from_bits(long(&mut d)) as f64).collect();
    let v3 = |i: usize| [x[i], x[i + 1], x[i + 2]];
    let v4 = |i: usize| [x[i], x[i + 1], x[i + 2], x[i + 3]];
    let mut ids = || -> Vec<usize> {
        let n = long(&mut d) as usize;
        take(&mut d, n * 2).chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).collect()
    };
    let (triangles, oval) = (ids(), ids());
    let tree = crate::tree::Tree::new(&head);
    let twins = head.iter().map(|&v| tree.closest(crate::math::mirror(v)).1).collect();
    Library {
        shape_names,
        identities,
        shapes,
        teeth,
        teeth_edges: [x[0], x[1]],
        eyeballs: [v4(2), v4(6)],
        jaw_points: [v3(10), v3(13), v3(16)],
        jaw_moves: [v3(19), v3(22), v3(25)],
        lip_middle: v3(28),
        mouth_width: x[31],
        triangles: triangles.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
        oval,
        twins,
        head,
    }
}
