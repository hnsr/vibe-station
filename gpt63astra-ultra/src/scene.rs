//! Geometry is in metres. Facets are two-sided, with winding resolved at intersection.
use bytemuck::{Pod, Zeroable};
pub use glam::{vec3, Vec3};

pub mod mat {
    pub const CONCRETE: u32 = 0;
    pub const DARK_CONCRETE: u32 = 1;
    pub const PAINT: u32 = 2;
    pub const PALE: u32 = 3;
    pub const TEAL: u32 = 4;
    pub const STEEL: u32 = 5;
    pub const IRON: u32 = 6;
    pub const RUST: u32 = 7;
    pub const SILVER: u32 = 8;
    pub const RAIL: u32 = 9;
    pub const WOOD: u32 = 10;
    pub const RUBBER: u32 = 11;
    pub const GLASS: u32 = 12;
    pub const YELLOW: u32 = 13;
    pub const RED: u32 = 14;
    pub const MOSS: u32 = 15;
    pub const GRASS: u32 = 16;
    pub const STONE: u32 = 17;
    pub const TAR: u32 = 18;
    pub const WHITE: u32 = 19;
    pub const PINK: u32 = 20;
    pub const CYAN: u32 = 21;
    pub const AMBER: u32 = 22;
    pub const WINDOW: u32 = 23;
    pub const ICE: u32 = 24;
    pub const SIGNAL: u32 = 25;
}

/// SplitMix64 keeps world generation stable across platforms and crate versions.
pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) >> 40) as f32 * (1.0 / 16777216.0)
    }
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + self.f() * (max - min)
    }
    pub fn chance(&mut self, probability: f32) -> bool {
        self.f() < probability
    }
    pub fn pick(&mut self, options: &[u32]) -> u32 {
        options[(self.f() * options.len() as f32) as usize]
    }
}

#[derive(Clone, Copy, Pod, Zeroable, Debug)]
#[repr(C)]
pub struct Triangle {
    pub a: [f32; 3],
    pub mat: u32,
    pub e1: [f32; 3],
    _pad: f32,
    pub e2: [f32; 3],
    _pad2: f32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Light {
    a: [f32; 3],
    intensity: f32,
    b: [f32; 3],
    _pad: f32,
    color: [f32; 3],
    _pad2: f32,
}

#[derive(Default)]
pub struct Scene {
    pub triangles: Vec<Triangle>,
    pub lights: Vec<Light>,
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        let mut scene = Self::default();
        crate::station::generate(&mut scene, &mut Rng(seed));
        crate::rail::generate(&mut scene, &mut Rng(seed ^ 0x592f615c));
        crate::district::generate(&mut scene, &mut Rng(seed ^ 0x352abcda));
        // Ground is handled analytically so its bounds don't pollute the hierarchy.
        scene
    }

    pub fn light(&mut self, a: Vec3, b: Vec3, color: Vec3, intensity: f32) {
        self.lights.push(Light {
            a: a.into(),
            b: b.into(),
            color: color.into(),
            intensity,
            _pad: 0.,
            _pad2: 0.,
        });
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, mat: u32) {
        let (e1, e2) = (b - a, c - a);
        if e1.cross(e2).length_squared() < 1e-16 {
            return;
        }
        self.triangles.push(Triangle {
            a: a.into(),
            e1: e1.into(),
            e2: e2.into(),
            mat,
            _pad: 0.,
            _pad2: 0.,
        });
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, mat: u32) {
        self.tri(a, b, c, mat);
        self.tri(a, c, d, mat);
    }

    pub fn block(&mut self, center: Vec3, size: Vec3, mat: u32) {
        let d = size * 0.5;
        self.cuboid(center - d, center + d, mat);
    }

    pub fn cuboid(&mut self, min: Vec3, max: Vec3, mat: u32) {
        let extent = max - min;
        self.prism(
            min,
            Vec3::X * extent.x,
            Vec3::Y * extent.y,
            Vec3::Z * extent.z,
            mat,
        );
    }

    fn prism(&mut self, a: Vec3, x: Vec3, y: Vec3, z: Vec3, mat: u32) {
        let b = a + x + y + z;
        self.quad(a, a + y, a + y + x, a + x, mat);
        self.quad(b, b - y, b - y - x, b - x, mat);
        self.quad(a, a + x, a + x + z, a + z, mat);
        self.quad(b, b - x, b - x - z, b - z, mat);
        self.quad(a, a + z, a + z + y, a + y, mat);
        self.quad(b, b - z, b - z - y, b - y, mat);
    }

    fn basis(axis: Vec3) -> (Vec3, Vec3) {
        let n = axis.normalize_or_zero();
        let x = if n.x == 0. && n.z == 0. {
            Vec3::X
        } else {
            n.cross(Vec3::Y).normalize()
        };
        (x, x.cross(n))
    }

    pub fn beam(&mut self, start: Vec3, end: Vec3, width: f32, height: f32, mat: u32) {
        let (x, y) = Self::basis(end - start);
        let (x, y) = (x * width, y * height);
        self.prism(start - (x + y) * 0.5, x, y, end - start, mat);
    }

    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, sides: usize, mat: u32) {
        let (x, y) = Self::basis(b - a);
        let radial = |i: usize| {
            let (s, c) = (std::f32::consts::TAU * (i % sides) as f32 / sides as f32).sin_cos();
            (x * c + y * s) * radius
        };
        let root = radial(0);
        for i in 0..sides {
            let (p, q) = (radial(i), radial(i + 1));
            self.quad(a + p, b + p, b + q, a + q, mat);
            if i > 0 && i + 1 < sides {
                self.tri(a + root, a + p, a + q, mat);
                self.tri(b + root, b + q, b + p, mat);
            }
        }
    }
}
