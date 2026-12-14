//! A raised suburban interchange. The platform is aligned with -Z and the
//! control room bridges the gap between the lift and the old platform roof.

use crate::scene::*;
use mat::*;

const DECK: f32 = 1.35;
const LANDING: f32 = 6.02;
const SOFFIT: f32 = 7.12;
const ROOF: f32 = 11.84;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

pub fn generate(s: &mut Scene, rng: &mut Rng) {
    platform(s, rng);
    concourse(s, rng);
    canopy(s, rng);
    control_room(s, rng);
    stairs(s);
    entrance(s);
    rooftop(s, rng);
    services(s, rng);
}

// Local horizontal coordinate, elevation and offset *out* of a facade.
// This keeps windows, signs and services usable on all four elevations.
#[derive(Clone, Copy)]
struct Wall {
    origin: Vec3,
    along: Vec3,
    out: Vec3,
}

impl Wall {
    fn front(z: f32) -> Self {
        Self {
            origin: z * Z,
            along: X,
            out: Z,
        }
    }

    fn trackside(x: f32) -> Self {
        Self {
            origin: x * X,
            along: -Z,
            out: -X,
        }
    }

    fn p(self, x: f32, y: f32, depth: f32) -> Vec3 {
        self.origin + self.along * x + Y * y + self.out * depth
    }

    #[allow(clippy::too_many_arguments)]
    fn plate(self, s: &mut Scene, x: f32, y: f32, depth: f32, w: f32, h: f32, t: f32, m: u32) {
        s.block(
            self.p(x, y, depth),
            self.along.abs() * w + Y * h + self.out.abs() * t,
            m,
        );
    }

    // Flush graphics and narrow seams are two triangles rather than thin boxes.
    #[allow(clippy::too_many_arguments)]
    fn decal(self, s: &mut Scene, x: f32, y: f32, depth: f32, w: f32, h: f32, m: u32) {
        let c = self.p(x, y, depth);
        let a = self.along * (0.5 * w);
        let b = Y * (0.5 * h);
        s.quad(c - a - b, c + a - b, c + a + b, c - a + b, m);
    }

    fn vent(self, s: &mut Scene, x: f32, y: f32, width: f32, height: f32) {
        self.plate(s, x, y, 0.07, width, height, 0.155, STEEL);
        self.decal(s, x, y, 0.152, width - 0.09, height - 0.08, RUBBER);
        let n = (height / 0.078) as usize;
        for i in 0..n {
            let v = y + ((i as f32 + 0.5) / n as f32 - 0.5) * (height - 0.06);
            self.plate(s, x, v, 0.18, width - 0.11, 0.024, 0.08, TEAL);
        }
        self.plate(
            s,
            x,
            y + height * 0.5,
            0.14,
            width + 0.08,
            0.04,
            0.30,
            PAINT,
        );
    }

    fn window(self, s: &mut Scene, rng: &mut Rng, x: f32, y: f32, panes: i32) {
        let w = 0.62 * panes as f32;
        self.plate(s, x, y, 0.06, w + 0.14, 1.08, 0.15, IRON);
        for i in 0..panes {
            let u = x - w * 0.5 + 0.31 + i as f32 * 0.62;
            self.decal(s, u, y, 0.14, 0.59, 0.98, GLASS);
            if rng.chance(0.055) {
                self.decal(s, u, y + 0.367, 0.144, 0.55, 0.193, ICE);
            }
            self.plate(s, u - 0.303, y, 0.153, 0.036, 1.02, 0.042, STEEL);
        }
        self.plate(s, x, y + 0.225, 0.154, w, 0.037, 0.051, STEEL);
        self.plate(s, x, y - 0.55, 0.12, w + 0.21, 0.086, 0.31, TEAL);
        self.plate(s, x, y + 0.59, 0.125, w + 0.28, 0.057, 0.35, STEEL);
    }

    fn door(self, s: &mut Scene, x: f32, y: f32, m: u32) {
        self.plate(s, x, y + 1.23, 0.065, 2.24, 2.46, 0.15, IRON);
        for side in [-1., 1.] {
            let u = x + side * 0.508;
            self.plate(s, u, y + 1.15, 0.157, 0.992, 2.28, 0.041, m);
            self.plate(s, u, y + 1.58, 0.186, 0.65, 0.81, 0.03, STEEL);
            self.decal(s, u, y + 1.58, 0.205, 0.585, 0.74, GLASS);
            self.plate(s, u, y + 0.137, 0.185, 0.937, 0.215, 0.016, STEEL);
            self.plate(
                s,
                x + side * 0.11,
                y + 1.10,
                0.229,
                0.035,
                0.345,
                0.084,
                SILVER,
            );
            self.plate(
                s,
                x + side * 1.092,
                y + 1.19,
                0.134,
                0.085,
                2.39,
                0.142,
                STEEL,
            );
        }
        self.plate(s, x, y + 2.42, 0.126, 2.38, 0.118, 0.27, TEAL);
        self.plate(s, x + 1.287, y + 1.32, 0.099, 0.21, 0.39, 0.122, IRON);
        self.decal(s, x + 1.287, y + 1.405, 0.165, 0.125, 0.04, ICE);
        self.decal(s, x + 1.287, y + 1.281, 0.165, 0.095, 0.089, SILVER);
    }

    // Number of this line, stencilled through a cut sheet.
    fn number(self, s: &mut Scene, x: f32, y: f32, d: f32, k: f32) {
        let p = |a, b| self.p(x + a * k, y + b * k, d);
        let mut stroke = |a, b, u, v| self.decal(s, x + a * k, y + b * k, d, u * k, v * k, WHITE);
        for a in [-0.596, -0.17] {
            stroke(a, 0., 0.122, 0.79);
        }
        for b in [-0.445, 0.445] {
            stroke(-0.383, b, 0.38, 0.11);
        }
        stroke(0.314, 0.445, 0.586, 0.11);
        stroke(0.078, 0.313, 0.114, 0.105);
        s.quad(
            p(0.44, 0.365),
            p(0.59, 0.365),
            p(0.292, -0.5),
            p(0.135, -0.5),
            WHITE,
        );
    }
}

fn railing(s: &mut Scene, a: Vec3, b: Vec3, height: f32, m: u32) {
    let n = (a.distance(b) / 1.44).ceil() as i32;
    for i in 0..=n {
        let v = a.lerp(b, i as f32 / n as f32);
        s.beam(v - Y * 0.075, v + Y * height, 0.039, 0.039, m);
        s.block(v + Y * 0.026, vec3(0.101, 0.056, 0.101), STEEL);
    }
    for (h, w) in [(height, 0.044), (height * 0.54, 0.024)] {
        s.rod(a + Y * h, b + Y * h, 0.5 * w, 6, m);
    }
}

// Parabolic approximation for short spans of slack conduit.
fn flex(s: &mut Scene, a: Vec3, b: Vec3, sag: f32, radius: f32) {
    let mut prev = a;
    for i in 1..=9 {
        let t = i as f32 / 9.;
        let p = a.lerp(b, t) - Y * (4. * sag * t * (1. - t));
        s.beam(prev, p, radius * 2., radius * 2., RUBBER);
        prev = p;
    }
}

fn strip(s: &mut Scene, a: Vec3, b: Vec3, power: f32) {
    let axis = (b - a).normalize();
    s.beam(
        a - axis * 0.085 + Y * 0.113,
        b + axis * 0.085 + Y * 0.113,
        0.224,
        0.123,
        IRON,
    );
    s.beam(a + Y * 0.047, b + Y * 0.047, 0.157, 0.045, PALE);
    s.rod(a, b, 0.041, 8, PINK);
    for p in [a, b] {
        s.beam(p - axis * 0.032, p + axis * 0.032, 0.155, 0.106, TEAL);
    }
    s.light(
        a + axis * 0.05 - Y * 0.105,
        b - axis * 0.05 - Y * 0.105,
        vec3(1., 0.008, 0.225),
        power,
    );
}

fn platform(s: &mut Scene, rng: &mut Rng) {
    s.cuboid(
        vec3(0.245, -0.22, -31.85),
        vec3(10.98, 1.145, -0.18),
        DARK_CONCRETE,
    );
    s.cuboid(vec3(0.04, 1.09, -32.), vec3(11., 1.305, 0.), CONCRETE);
    for i in 0..20 {
        let z = -0.8 - i as f32 * 1.6;
        s.block(vec3(5.63, 1.325, z), vec3(10.73, 0.05, 1.59), CONCRETE);
        s.block(
            vec3(0.104, 1.222, z),
            vec3(0.32, 0.256, 1.59),
            rng.pick(&[PALE, CONCRETE, CONCRETE]),
        );
        s.block(
            vec3(0.377, 1.35, z),
            vec3(0.125, 0.006, 1.584),
            rng.pick(&[PALE, WHITE, YELLOW]),
        );
        s.block(vec3(0.699, 1.35, z), vec3(0.35, 0.01, 1.58), DARK_CONCRETE);
        for j in -2..=2 {
            s.block(
                vec3(0.699 + j as f32 * 0.059, 1.358, z),
                vec3(0.024, 0.009, 1.57),
                CONCRETE,
            );
        }
        if i % 2 == 0 {
            s.block(vec3(0.197, 0.536, z), vec3(0.24, 1.12, 0.39), DARK_CONCRETE);
        }
        for dz in [-0.65, 0.65] {
            s.block(
                vec3(-0.057, 1.218, z + dz),
                vec3(0.017, 0.042, 0.042),
                STEEL,
            );
        }
    }
    for y in [0.83, 0.95] {
        s.rod(vec3(0.143, y, -0.25), vec3(0.143, y, -31.8), 0.047, 6, IRON);
    }
    // Approach from the ballast. The handrails continue over the landing
    // and turn back around the platform lip.
    for i in 0..8 {
        let z = 2.4 - (i as f32 + 0.5) * 0.3;
        let y = (i + 1) as f32 * DECK / 9.;
        s.block(
            vec3(1.675, y - 0.09, z),
            vec3(2.96, 0.18, 0.307),
            DARK_CONCRETE,
        );
        s.block(
            vec3(1.675, y - 0.018, z + 0.145),
            vec3(2.98, 0.042, 0.048),
            STEEL,
        );
        s.block(
            vec3(1.675, y + 0.003, z + 0.1),
            vec3(2.92, 0.007, 0.043),
            SILVER,
        );
    }
    for x in [0.16, 3.19] {
        let a = vec3(x, 0.09, 2.51);
        let b = vec3(x, DECK + 0.07, -0.12);
        s.beam(a - Y * 0.14, b - Y * 0.14, 0.152, 0.39, TEAL);
        s.beam(a + Y * 0.058, b + Y * 0.058, 0.185, 0.031, STEEL);
        railing(s, a, b, 0.885, STEEL);
        s.block(vec3(x, 0.113, 2.35), vec3(0.197, 0.226, 0.278), CONCRETE);
    }
    railing(
        s,
        vec3(0.16, DECK, -0.12),
        vec3(0.16, DECK, -1.62),
        0.955,
        STEEL,
    );
    railing(
        s,
        vec3(3.19, DECK, -0.12),
        vec3(10.99, DECK, -0.12),
        0.955,
        STEEL,
    );
    railing(
        s,
        vec3(10.99, DECK, -0.12),
        vec3(10.99, DECK, -31.95),
        0.955,
        STEEL,
    );
    railing(
        s,
        vec3(0.3, DECK, -31.95),
        vec3(10.99, DECK, -31.95),
        0.955,
        STEEL,
    );
}

fn bench(s: &mut Scene, z: f32) {
    for side in [-1., 1.] {
        let v = z + side * 0.815;
        s.block(vec3(3.54, DECK + 0.24, v), vec3(0.13, 0.48, 0.104), STEEL);
        s.block(vec3(3.54, DECK + 0.036, v), vec3(0.525, 0.072, 0.13), STEEL);
        s.block(
            vec3(3.54, DECK + 0.458, v),
            vec3(0.543, 0.065, 0.083),
            STEEL,
        );
        s.block(
            vec3(3.805, DECK + 0.683, v),
            vec3(0.06, 0.467, 0.081),
            STEEL,
        );
    }
    for i in 0..4 {
        let u = i as f32 * 0.129;
        s.block(
            vec3(3.338 + u, DECK + 0.507, z),
            vec3(0.116, 0.039, 2.127),
            WOOD,
        );
        if i < 3 {
            s.block(
                vec3(3.75, DECK + 0.644 + u, z),
                vec3(0.05, 0.114, 2.127),
                WOOD,
            );
        }
    }
}

fn concourse(s: &mut Scene, rng: &mut Rng) {
    // Lift shaft and the stepped service buildings behind the platform.
    s.cuboid(
        vec3(4.41, DECK, -16.3),
        vec3(10.72, SOFFIT + 0.05, -2.62),
        DARK_CONCRETE,
    );
    s.cuboid(vec3(4.43, DECK, -26.91), vec3(9.46, 5.49, -16.28), CONCRETE);
    s.cuboid(vec3(4.38, 5.39, -27.), vec3(9.54, 5.72, -16.29), STEEL);
    s.cuboid(vec3(6.39, DECK, -30.7), vec3(9.91, 4.87, -26.7), TEAL);
    let side = Wall::trackside(4.41);
    for i in 0..9 {
        let x = 4.01 + i as f32 * 2.661;
        let m = rng.pick(&[PAINT, CONCRETE, PAINT, TEAL]);
        side.plate(s, x, 3.396, 0.012, 2.643, 4.09, 0.074, m);
        side.plate(s, x, 1.598, 0.076, 2.64, 0.473, 0.088, STEEL);
        side.plate(s, x - 1.304, 3.39, 0.084, 0.106, 4.08, 0.107, TEAL);
        side.plate(s, x, 4.107, 0.081, 2.68, 0.088, 0.079, STEEL);
        match i {
            1 | 5 | 7 => side.door(s, x, DECK, if i == 5 { PAINT } else { TEAL }),
            2 | 4 => {
                side.window(s, rng, x, 3.115, 3);
                bench(s, -x);
            }
            3 | 8 => {
                // Ribbed steel service shutter.
                side.plate(s, x, 2.608, 0.104, 2.36, 2.51, 0.082, IRON);
                for k in 0..23 {
                    side.plate(
                        s,
                        x,
                        1.41 + k as f32 * 0.107,
                        0.151,
                        2.21,
                        0.098,
                        0.044,
                        STEEL,
                    );
                }
                side.plate(s, x, 3.929, 0.18, 2.38, 0.291, 0.25, TEAL);
            }
            _ => {
                side.vent(s, x, 3.68, 1.742, 0.597);
                side.plate(s, x, 2.35, 0.141, 1.21, 1.42, 0.253, TEAL);
                side.decal(s, x, 2.37, 0.277, 1.08, 1.33, PAINT);
                side.decal(s, x - 0.321, 2.827, 0.286, 0.313, 0.162, YELLOW);
            }
        }
        if i < 5 {
            side.plate(s, x, 5.96, 0.068, 2.638, 1.82, 0.151, m);
            if i % 2 == 0 {
                side.vent(s, x, 5.954, 1.449, 0.764);
            }
        }
    }
    // Drainpipe and raceways, mounted above the old canopy line.
    for y in [4.936, 5.074] {
        s.rod(
            side.p(2.56, y, 0.178),
            side.p(26.89, y, 0.178),
            0.053,
            7,
            STEEL,
        );
    }
    for x in [2.945, 10.69, 18.64, 26.35] {
        s.rod(
            side.p(x, 1.35, 0.184),
            side.p(x, 5.074, 0.184),
            0.097,
            9,
            IRON,
        );
        for y in [1.672, 2.648, 4.121, 4.905] {
            s.rod(
                side.p(x, y, 0.184),
                side.p(x, y + 0.073, 0.184),
                0.117,
                9,
                TEAL,
            );
        }
    }
    let end = Wall::front(-2.62);
    for i in 0..4 {
        let x = 5.196 + i as f32 * 1.574;
        end.plate(
            s,
            x,
            3.667,
            0.035,
            1.542,
            4.617,
            0.088,
            rng.pick(&[PAINT, TEAL, DARK_CONCRETE]),
        );
        end.plate(s, x - 0.74, 3.655, 0.136, 0.108, 4.655, 0.15, STEEL);
    }
    end.vent(s, 5.235, 5.631, 1.109, 0.451);
    end.plate(s, 6.859, 4.95, 0.21, 1.051, 1.176, 0.299, STEEL);
    end.decal(s, 6.859, 4.95, 0.366, 0.939, 1.059, TEAL);
    for x in [4.99, 5.16, 7.88, 8.] {
        s.rod(end.p(x, 1.35, 0.243), end.p(x, 6.98, 0.243), 0.043, 7, IRON);
    }
    flex(
        s,
        end.p(4.55, 6.77, 0.31),
        end.p(7.74, 6.42, 0.26),
        0.67,
        0.019,
    );

    // Low equipment shelters with air handlers behind the lift.
    for i in 0..3 {
        let z = -18.18 - i as f32 * 3.35;
        let h = rng.range(1.05, 1.62);
        s.block(
            vec3(7.51, 5.715 + h * 0.5, z),
            vec3(2.04, h, 2.38),
            rng.pick(&[TEAL, PAINT, STEEL]),
        );
        s.block(vec3(7.51, 5.753 + h, z), vec3(2.115, 0.105, 2.472), STEEL);
        Wall::trackside(6.49).vent(s, -z, 5.715 + h * 0.52, 1.94, h * 0.738);
        s.rod(vec3(8.13, 6., z), vec3(8.13, 6.94 + h, z), 0.158, 9, STEEL);
    }
}

fn canopy(s: &mut Scene, rng: &mut Rng) {
    // Corrugated platform roof: a box girder along each edge, and a
    // folded sheet skin with its flutes running toward the tracks.
    s.cuboid(vec3(-0.49, 4.56, -31.67), vec3(5.05, 4.644, -2.31), STEEL);
    for i in 0..141 {
        let z = -2.332 - i as f32 * 0.209;
        let x = rng.range(-0.56, -0.47);
        s.beam(vec3(x, 4.654, z), vec3(5.04, 4.654, z), 0.061, 0.05, TEAL);
    }
    for x in [-0.42, 1.09, 2.63, 4.268] {
        s.block(vec3(x, 4.511, -16.984), vec3(0.079, 0.148, 29.348), IRON);
        s.block(vec3(x, 4.438, -16.984), vec3(0.17, 0.024, 29.348), STEEL);
    }
    s.rod(
        vec3(-0.438, 4.493, -31.66),
        vec3(-0.438, 4.493, -2.32),
        0.071,
        7,
        STEEL,
    );
    for i in 0..6 {
        let z = -2.695 - i as f32 * 5.564;
        let p = vec3(1.085, DECK, z);
        let head = vec3(p.x, 4.409, z);
        s.block(p + Y * 0.347, vec3(0.356, 0.706, 0.348), DARK_CONCRETE);
        s.block(p + Y * 0.714, vec3(0.374, 0.066, 0.37), TEAL);
        s.beam(p, head, 0.15, 0.19, STEEL);
        for d in [-1., 1.] {
            s.beam(p + X * 0.083 * d, head + X * 0.083 * d, 0.035, 0.248, IRON);
            s.beam(head - Y * 0.734, head + X * 1.257 * d, 0.114, 0.11, STEEL);
            if i > 0 && i < 5 {
                s.beam(head - Y * 0.693, head + Z * 1.373 * d, 0.117, 0.11, IRON);
            }
        }
        for y in [0.049, 0.232, 0.826, 2.109, 2.187, 2.414, 2.472, 2.924] {
            s.block(
                p + Y * y,
                vec3(0.228, 0.021, 0.263),
                if y < 2.1 { STEEL } else { TEAL },
            );
        }
        s.beam(head - X * 1.598, head + X * 3.94, 0.148, 0.162, IRON);
        s.beam(
            head - X * 1.598 - Y * 0.08,
            head + X * 3.94 - Y * 0.08,
            0.188,
            0.028,
            STEEL,
        );
        let pipe = p + Z * 0.157;
        s.rod(pipe, pipe + Y * 3.185, 0.025, 6, STEEL);
        s.block(pipe + Y * 1.051, vec3(0.202, 0.298, 0.097), TEAL);
        s.block(
            pipe + Y * 1.092 + Z * 0.052,
            vec3(0.139, 0.066, 0.013),
            PALE,
        );
        if i == 0 || i == 5 {
            s.beam(
                head - X * 1.483,
                head - X * 0.04 - Y * 0.52,
                0.071,
                0.075,
                IRON,
            );
        }
    }
    for i in 0..5 {
        let z = -2.695 - i as f32 * 5.564;
        let p = vec3(1.238, 4.4, z);
        flex(s, p, p - Z * 5.564, rng.range(0.14, 0.53), 0.019);
        if rng.chance(0.58) {
            flex(
                s,
                p + X * 0.074,
                p + X * 0.074 - Z * 5.564,
                rng.range(0.17, 0.42),
                0.014,
            );
        }
    }
    // A mix of single and paired fixtures built into the bays.
    for z in [-3.23, -6.14, -7.167, -13.02, -20.56, -24.29, -28.65] {
        let a = vec3(1.482, 4.226, z);
        let b = vec3(3.886, 4.226, z);
        strip(s, a, b, if z > -8. { 6.1 } else { 5.4 });
        for p in [a + X * 0.216, b - X * 0.216] {
            s.beam(p + Y * 0.076, p + Y * 0.35, 0.051, 0.071, STEEL);
        }
    }
    // Enamel destination board suspended on threaded steel rods.
    let z = -17.12;
    let sign = Wall::front(z);
    for x in [1.648, 3.803] {
        s.rod(vec3(x, 3.908, z), vec3(x, 4.562, z), 0.021, 6, IRON);
    }
    sign.plate(s, 2.73, 3.667, 0., 2.55, 0.61, 0.211, IRON);
    sign.plate(s, 2.73, 3.667, 0.106, 2.427, 0.493, 0.032, TEAL);
    sign.number(s, 1.961, 3.667, 0.128, 0.369);
    sign.decal(s, 3.074, 3.748, 0.127, 1.407, 0.068, CYAN);
    for i in 0..4 {
        sign.decal(s, 2.504 + i as f32 * 0.34, 3.593, 0.127, 0.272, 0.066, ICE);
    }
    s.light(
        sign.p(2.4, 3.677, 0.202),
        sign.p(3.768, 3.677, 0.202),
        vec3(0.028, 0.857, 1.),
        2.3,
    );
}

fn control_room(s: &mut Scene, rng: &mut Rng) {
    // Primary concrete shell, laminated apron, and a stepped metal parapet.
    s.cuboid(
        vec3(0., SOFFIT, -16.3),
        vec3(11.04, ROOF, -2.7),
        DARK_CONCRETE,
    );
    s.cuboid(
        vec3(-0.109, SOFFIT - 0.108, -16.43),
        vec3(11.12, SOFFIT + 0.244, -2.569),
        TEAL,
    );
    s.cuboid(
        vec3(-0.187, ROOF - 0.237, -16.496),
        vec3(11.23, ROOF, -2.49),
        STEEL,
    );
    s.cuboid(
        vec3(-0.221, ROOF - 0.061, -16.533),
        vec3(11.27, ROOF + 0.039, -2.452),
        PAINT,
    );
    s.cuboid(
        vec3(0.083, ROOF + 0.018, -16.274),
        vec3(11.01, ROOF + 0.057, -2.732),
        TAR,
    );

    let front = Wall::front(-2.70);
    let side = Wall::trackside(0.);
    let back = Wall {
        origin: -16.3 * Z,
        along: X,
        out: -Z,
    };
    let far = Wall {
        origin: 11.04 * X,
        along: -Z,
        out: X,
    };
    for (wall, start, len, n) in [
        (front, 0., 11.04, 8),
        (side, 2.7, 13.6, 10),
        (back, 0., 11.04, 8),
        (far, 2.7, 13.6, 10),
    ] {
        let span = len / n as f32;
        for i in 0..n {
            let at = start + (i as f32 + 0.5) * span;
            let m = if rng.chance(0.15) { TEAL } else { PAINT };
            wall.plate(s, at, 7.939, 0.008, span - 0.016, 1.187, 0.14, m);
            wall.plate(s, at, 10.119, 0.014, span - 0.021, 3.126, 0.166, m);
            wall.plate(s, at - span * 0.5, 9.573, 0.102, 0.041, 4.074, 0.078, TEAL);
            if i % 3 == 1 {
                wall.plate(s, at - span * 0.48, 10.28, 0.125, 0.137, 2.831, 0.062, TEAL);
            }
            for y in [7.54, 8.314, 8.812, 10.604, 11.347] {
                for offset in [-0.565, 0.565] {
                    wall.decal(s, at + offset, y, 0.107, 0.036, 0.033, STEEL);
                }
            }
        }
        let mid = start + 0.5 * len;
        for y in [8.52, 10.976, 11.278] {
            wall.plate(s, mid, y, 0.105, len + 0.206, 0.042, 0.065, TEAL);
        }
        wall.plate(s, mid, 8.558, 0.15, len + 0.274, 0.084, 0.124, STEEL);
        wall.plate(s, mid, 11.533, 0.139, len + 0.225, 0.124, 0.136, TEAL);
        railing(
            s,
            wall.p(start, ROOF + 0.059, 0.),
            wall.p(start + len, ROOF + 0.059, 0.),
            0.693,
            STEEL,
        );
    }
    for (wall, at) in [
        (front, 3.26),
        (front, 5.75),
        (back, 4.03),
        (back, 8.12),
        (side, 7.25),
        (side, 12.74),
        (far, 8.55),
    ] {
        wall.window(s, rng, at, 9.54, 3);
    }
    side.vent(s, 4.83, 9.345, 1.259, 1.21);
    front.vent(s, 7.831, 9.688, 1.146, 1.086);
    far.vent(s, 4.739, 9.406, 2.491, 1.349);
    front.number(s, 0.781, 9.984, 0.119, 0.806);
    for (wall, x) in [(front, 6.892), (side, 10.64), (far, 14.2), (back, 1.33)] {
        for off in [0., 0.185] {
            let p = wall.p(x + off, SOFFIT - 0.085, 0.292);
            let d = wall.p(x + off, ROOF + 0.015, 0.292);
            s.rod(p, d, 0.062, 7, STEEL);
            for y in [7.442, 8.82, 10.309, 11.411] {
                wall.plate(s, x + off, y, 0.203, 0.153, 0.068, 0.34, IRON);
            }
            s.rod(d, d - wall.out * 0.745, 0.061, 7, TEAL);
        }
    }

    // Cantilever maintenance walk with a ladder into the roof.
    for (wall, start, end) in [(side, 1.912, 16.357), (front, -0.788, 7.181)] {
        let mid = (start + end) * 0.5;
        let width = end - start;
        wall.plate(s, mid, 8.503, 0.432, width, 0.111, 0.789, STEEL);
        wall.plate(s, mid, 8.501, 0.808, width, 0.156, 0.077, TEAL);
        railing(
            s,
            wall.p(start, 8.539, 0.788),
            wall.p(end, 8.539, 0.788),
            0.849,
            STEEL,
        );
        for i in 0..(width / 1.94) as usize {
            let at = start + 0.935 + i as f32 * 1.94;
            s.beam(
                wall.p(at, 8.025, 0.025),
                wall.p(at, 8.478, 0.737),
                0.058,
                0.074,
                IRON,
            );
        }
    }
    for x in [9.283, 9.83] {
        s.beam(
            side.p(x, 8.55, 0.51),
            side.p(x, ROOF + 0.992, 0.51),
            0.043,
            0.042,
            STEEL,
        );
        for y in [8.98, 10.605, 11.87] {
            s.beam(side.p(x, y, 0.), side.p(x, y, 0.51), 0.041, 0.044, STEEL);
        }
    }
    for i in 0..13 {
        let y = 8.728 + i as f32 * 0.3;
        s.rod(
            side.p(9.282, y, 0.513),
            side.p(9.83, y, 0.513),
            0.018,
            6,
            STEEL,
        );
    }

    // Service ducts on the recessed underside and the dominant neon bank.
    for i in 0..6 {
        let z = -2.849 - i as f32 * 2.589;
        s.block(vec3(2.229, 6.964, z), vec3(4.391, 0.108, 0.113), STEEL);
        if i > 0 {
            flex(
                s,
                vec3(3.24, 6.934, z),
                vec3(3.24, 6.934, z + 2.589),
                rng.range(0.19, 0.81),
                0.015,
            );
        }
    }
    for x in [3.328, 3.476] {
        s.block(vec3(x, 6.93, -9.491), vec3(0.109, 0.166, 13.54), STEEL);
    }
    // The larger outer lamps share a channel. Its back lip screens the
    // polished service pipes from the row of tubes.
    s.block(vec3(0.076, 6.972, -6.037), vec3(0.36, 0.158, 6.537), IRON);
    s.block(vec3(0.263, 6.854, -6.037), vec3(0.045, 0.336, 6.537), TEAL);
    for i in 0..3 {
        let a = vec3(0.074, 6.827, -2.943 - i as f32 * 2.163);
        let b = a - Z * 1.849;
        s.rod(a, b, 0.071, 10, PINK);
        for p in [a, b] {
            s.block(p + Y * 0.033, vec3(0.234, 0.231, 0.092), STEEL);
            s.block(p + Y * 0.115, vec3(0.389, 0.074, 0.118), TEAL);
        }
        s.light(
            a - Z * 0.056 - Y * 0.126,
            b + Z * 0.056 - Y * 0.126,
            vec3(1., 0.008, 0.225),
            7.9,
        );
    }
    for x in [2.361, 2.573] {
        s.rod(
            vec3(x, 6.915, -3.436),
            vec3(x, 6.915, -16.336),
            0.081,
            9,
            TAR,
        );
    }
    // Deep rear support trusses leave the nose of the slab unobstructed.
    for z in [-10.641, -15.615] {
        s.block(vec3(3.948, 5.584, z), vec3(0.469, 2.84, 0.458), STEEL);
        s.beam(
            vec3(3.936, 4.778, z),
            vec3(1.51, 7.017, z),
            0.28,
            0.33,
            TEAL,
        );
        s.block(
            vec3(3.842, 6.855, z),
            vec3(6.89, 0.347, 0.506),
            DARK_CONCRETE,
        );
    }
}

fn stairs(s: &mut Scene) {
    // Two equal flights joined by a rest. Rise is measured between the
    // finished surfaces, so both rails follow the actual tread nosings.
    let rise = (LANDING - DECK) / 26.;
    let going = 0.277;
    let rest = 1.09;
    let start = 1.653;
    let center = -1.279;
    let width = 1.686;
    for flight in 0..2 {
        let x = start + flight as f32 * (12. * going + rest);
        let y = DECK + flight as f32 * 13. * rise;
        for i in 0..12 {
            let nose = vec3(x + i as f32 * going, y + (i + 1) as f32 * rise, center);
            s.block(
                nose + X * going * 0.5 - Y * 0.036,
                vec3(going + 0.025, 0.07, width),
                STEEL,
            );
            s.block(
                nose + X * 0.052 - Y * rise * 0.52,
                vec3(0.04, rise + 0.015, width),
                IRON,
            );
            s.block(
                nose + X * 0.019 - Y * 0.009,
                vec3(0.088, 0.023, width + 0.018),
                SILVER,
            );
            for side in [-1., 1.] {
                s.block(
                    nose + X * 0.02 + Z * side * 0.729 + Y * 0.005,
                    vec3(0.078, 0.011, 0.142),
                    YELLOW,
                );
            }
        }
        let mid = x + 12. * going;
        let top = y + 13. * rise;
        if flight == 0 {
            s.block(
                vec3(mid + 0.5 * rest, top - 0.113, center),
                vec3(rest, 0.226, width),
                TEAL,
            );
            s.block(
                vec3(mid + 0.5 * rest, top - 0.022, center),
                vec3(rest + 0.013, 0.05, width + 0.017),
                STEEL,
            );
            for dx in [0.072, rest - 0.072] {
                s.block(
                    vec3(mid + dx, top + 0.006, center),
                    vec3(0.083, 0.008, width - 0.065),
                    YELLOW,
                );
            }
            for i in 0..7 {
                s.block(
                    vec3(mid + 0.208 + i as f32 * 0.111, top + 0.005, center),
                    vec3(0.032, 0.011, width - 0.069),
                    SILVER,
                );
            }
        }
        for z in [center - width * 0.5, center + width * 0.5] {
            let a = vec3(x, y + 0.086, z);
            let b = vec3(mid, top - 0.087, z);
            let d = (b - a).normalize();
            s.beam(
                a - Y * 0.146 - d * 0.147,
                b - Y * 0.146 + d * 0.133,
                0.137,
                0.33,
                TEAL,
            );
            s.beam(
                a - Y * 0.32 - d * 0.149,
                b - Y * 0.32 + d * 0.133,
                0.181,
                0.028,
                STEEL,
            );
            s.beam(
                a + Y * 0.071 - d * 0.136,
                b + Y * 0.071 + d * 0.134,
                0.17,
                0.045,
                STEEL,
            );
            railing(s, a - d * 0.129, b + d * 0.141, 1.014, TEAL);
            s.rod(
                a - d * 0.129 + Y * 1.041,
                b + d * 0.141 + Y * 1.041,
                0.021,
                7,
                SILVER,
            );
            if flight == 0 {
                let v = vec3(mid + 0.114, top, z);
                let u = vec3(mid + rest - 0.114, top, z);
                s.beam(
                    v - Y * 0.122 - X * 0.1,
                    u - Y * 0.122 + X * 0.1,
                    0.135,
                    0.311,
                    TEAL,
                );
                railing(s, v, u, 1.014, STEEL);
                s.rod(v + Y * 1.041, u + Y * 1.041, 0.021, 7, SILVER);
                // Splice plates over the stringer joints, with exposed bolts.
                let out = Z * (z - center).signum();
                for p in [v, u] {
                    let plate = p - Y * 0.127 + out * 0.077;
                    s.block(plate, vec3(0.236, 0.268, 0.027), PAINT);
                    for dx in [-0.078, 0.078] {
                        for dy in [-0.091, 0.091] {
                            let bolt = plate + X * dx + Y * dy;
                            s.rod(bolt, bolt + out * 0.035, 0.021, 6, RUST);
                        }
                    }
                }
                s.beam(v - Y * 0.071, vec3(v.x, DECK, z), 0.185, 0.169, STEEL);
                s.beam(v - Y * 1.035, v + X * 0.924 - Y * 0.212, 0.093, 0.103, IRON);
            }
        }
    }
}

fn entrance(s: &mut Scene) {
    s.cuboid(
        vec3(9.391, LANDING - 0.354, -4.535),
        vec3(12.427, LANDING - 0.108, -0.194),
        TEAL,
    );
    s.cuboid(
        vec3(9.367, LANDING - 0.112, -4.537),
        vec3(12.449, LANDING, -0.177),
        STEEL,
    );
    s.cuboid(
        vec3(9.762, DECK, -3.86),
        vec3(10.726, LANDING - 0.298, -0.665),
        DARK_CONCRETE,
    );
    for (a, b) in [
        (vec3(9.464, LANDING, -0.271), vec3(12.347, LANDING, -0.271)),
        (vec3(12.347, LANDING, -0.271), vec3(12.347, LANDING, -4.438)),
        (vec3(12.347, LANDING, -4.438), vec3(11.061, LANDING, -4.438)),
    ] {
        railing(s, a, b, 1.082, STEEL);
    }
    for z in [-0.633, -3.88] {
        s.beam(
            vec3(10.349, 4.37, z),
            vec3(12.216, 5.739, z),
            0.208,
            0.246,
            STEEL,
        );
    }
    s.cuboid(
        vec3(7.823, LANDING - 0.38, -2.789),
        vec3(11.081, 9.012, -2.306),
        PAINT,
    );
    let door = Wall::front(-2.306);
    door.door(s, 9.736, LANDING, PALE);
    door.plate(s, 8.17, 7.292, 0.035, 0.724, 2.476, 0.095, CONCRETE);
    door.vent(s, 8.173, 7.906, 0.614, 0.73);
    door.plate(s, 8.173, 6.927, 0.167, 0.393, 0.574, 0.214, TEAL);
    door.decal(s, 8.173, 7.037, 0.283, 0.234, 0.107, WHITE);
    door.plate(s, 9.461, 8.859, 0.932, 3.913, 0.175, 2.398, TEAL);
    door.plate(s, 9.461, 8.806, 2.086, 4.013, 0.111, 0.134, STEEL);
    for x in [7.703, 11.289] {
        let p = door.p(x, 8.744, 1.875);
        s.beam(
            p,
            door.p(x, if x < 8. { 4.908 } else { LANDING }, 1.875),
            0.115,
            0.116,
            STEEL,
        );
        s.beam(p - Y * 0.582, p - Z * 0.699, 0.073, 0.075, IRON);
    }
    strip(
        s,
        vec3(8.012, 8.583, -1.024),
        vec3(10.211, 8.583, -1.024),
        11.6,
    );
    strip(
        s,
        vec3(5.849, 6.912, -1.879),
        vec3(7.512, 6.912, -1.879),
        6.4,
    );
    door.plate(s, 6.68, 7.11, 0.123, 1.921, 0.139, 0.927, STEEL);
    for x in [5.829, 7.546] {
        s.beam(
            door.p(x, 7.07, 0.548),
            door.p(x, 7.683, -0.312),
            0.047,
            0.065,
            STEEL,
        );
    }
    door.plate(s, 9.514, 9.153, 1.992, 0.996, 0.424, 0.237, STEEL);
    door.decal(s, 9.514, 9.153, 2.119, 0.871, 0.279, CYAN);
    s.light(
        door.p(9.124, 9.158, 2.213),
        door.p(9.876, 9.158, 2.213),
        vec3(0.091, 0.919, 1.),
        2.349,
    );
    flex(
        s,
        door.p(11.283, 8.764, 1.835),
        door.p(11.279, 7.21, 0.012),
        0.826,
        0.021,
    );
}

fn rooftop(s: &mut Scene, rng: &mut Rng) {
    s.cuboid(vec3(7.39, ROOF, -9.43), vec3(10.82, 13.226, -4.661), TEAL);
    s.cuboid(
        vec3(7.334, 13.216, -9.478),
        vec3(10.863, 13.355, -4.629),
        STEEL,
    );
    Wall::front(-4.661).vent(s, 9.103, 12.617, 2.369, 0.664);
    for i in 0..7 {
        let x = 1.43 + i as f32 * 1.378;
        let z = if i % 2 == 0 { -3.283 } else { -14.734 };
        let p = vec3(x, ROOF, z);
        let h = rng.range(1.071, 2.521);
        s.rod(p, p + Y * 0.82, 0.068, 7, STEEL);
        s.rod(p + Y * 0.819, p + Y * h, 0.021, 6, IRON);
        s.rod(p + Y * h, p + Y * (h + 0.56), 0.009, 5, STEEL);
    }
}

// A warm-up loop passes over the loading balcony to the rooftop plant.
// Straight pipe lengths and the elbow rings all share a single centreline.
fn riser(s: &mut Scene, x: f32, z: f32, top: f32, radius: f32) {
    let curve = radius * 3.35;
    let base = vec3(x, 0., z);
    let tangent = base + Y * (top - curve);
    let turn = tangent - X * curve;
    s.rod(base, tangent, radius, 12, TEAL);
    let mut prev = tangent;
    for i in 1..=7 {
        let angle = std::f32::consts::FRAC_PI_2 * i as f32 / 7.;
        let end = turn + curve * (X * angle.cos() + Y * angle.sin());
        let overlap = (end - prev).normalize() * radius * 0.115;
        s.rod(prev - overlap, end + overlap, radius, 12, TEAL);
        prev = end;
    }
    s.rod(prev, vec3(11.04, top, z), radius, 12, TEAL);
    // Flanged connections and the stirrup brackets that tie into the wall.
    for y in [0.26, 3.54, 5.63, 7.64, top - curve - 0.18] {
        let c = base + Y * y;
        s.rod(c - Y * 0.073, c + Y * 0.073, radius * 1.35, 12, STEEL);
        s.rod(c - Y * 0.015, c + Y * 0.015, radius * 1.39, 12, IRON);
    }
    for y in [3.54, 5.63, 7.64] {
        let c = base + Y * y;
        let left = vec3(10.646, y, z);
        s.beam(left, c, 0.12, 0.12, STEEL);
        s.beam(left - Y * 0.918, c - X * 0.22, 0.071, 0.087, STEEL);
    }
    s.block(base + Y * 0.129, vec3(0.65, 0.38, 0.65), DARK_CONCRETE);
}

// Cable runs, vents, spares and weather protection. These are kept separate
// from the structural geometry so the blank elevations can also be dressed.
fn services(s: &mut Scene, rng: &mut Rng) {
    let front = Wall::front(-0.665);
    let side = Wall::trackside(9.762);
    for (wall, x, w) in [(front, 10.249, 0.946), (side, 1.646, 1.935)] {
        wall.plate(s, x, 3.458, 0.028, w, 3.991, 0.08, TEAL);
        wall.plate(s, x, 1.595, 0.082, w + 0.026, 0.317, 0.102, STEEL);
        wall.plate(s, x, 5.367, 0.088, w + 0.062, 0.116, 0.113, STEEL);
        wall.vent(s, x, 3.829, w - 0.193, 1.429);
        wall.plate(s, x, 2.411, 0.097, w - 0.238, 1.105, 0.114, STEEL);
        wall.decal(s, x, 2.398, 0.16, w - 0.297, 1.003, PAINT);
        wall.decal(s, x, 2.611, 0.171, 0.248, 0.133, YELLOW);
        wall.decal(s, x, 2.611, 0.175, 0.044, 0.102, IRON);
    }
    for x in [9.754, 10.718] {
        s.rod(
            front.p(x, DECK, 0.113),
            front.p(x, 5.738, 0.113),
            0.065,
            8,
            STEEL,
        );
        for y in [1.777, 3.012, 4.657, 5.397] {
            front.plate(s, x, y, 0.097, 0.167, 0.051, 0.23, IRON);
        }
    }
    for i in 0..4 {
        let y = 1.697 + i as f32 * 0.276;
        s.rod(
            vec3(5.382, y, -2.083),
            vec3(9.658, y, -2.083),
            0.114,
            8,
            TEAL,
        );
        for x in [5.43, 7.445, 9.578] {
            s.rod(
                vec3(x - 0.055, y, -2.083),
                vec3(x + 0.055, y, -2.083),
                0.149,
                8,
                STEEL,
            );
        }
    }
    for x in [5.422, 7.445, 9.579] {
        s.block(vec3(x, 1.982, -1.89), vec3(0.095, 1.263, 0.111), STEEL);
        s.block(
            vec3(x, 1.438, -2.0),
            vec3(0.293, 0.193, 0.585),
            DARK_CONCRETE,
        );
    }
    for o in [0., 0.081] {
        flex(
            s,
            vec3(7.7, 8.885, -1.826 - o),
            vec3(6.875, 8.584, -1.955 - o),
            rng.range(0.44, 0.831),
            0.018,
        );
        flex(
            s,
            vec3(11.247, 8.733, -0.647 - o),
            vec3(12.37, 7.052, -0.437 - o),
            rng.range(0.295, 0.701),
            0.016,
        );
    }
    riser(s, 12.803, -3.851, 11.115, 0.152);
    riser(s, 12.892, -4.615, 10.744, 0.089);

    let far = Wall {
        origin: 10.72 * X,
        along: -Z,
        out: X,
    };
    for i in 0..4 {
        let z = 5.823 + i as f32 * 2.983;
        far.plate(
            s,
            z,
            4.155,
            0.015,
            2.892,
            5.454,
            0.114,
            rng.pick(&[PAINT, CONCRETE, TEAL]),
        );
        if i % 2 == 0 {
            far.vent(s, z, 3.647, 2.127, 1.749);
        } else {
            far.window(s, rng, z, 3.395, 3);
        }
        far.plate(s, z, 5.277, 0.077, 2.995, 0.284, 0.237, STEEL);
    }
    let rear = Wall {
        origin: -30.70 * Z,
        along: X,
        out: -Z,
    };
    rear.door(s, 8.086, DECK, PAINT);
    rear.plate(s, 8.086, 3.958, 0.322, 2.891, 0.111, 0.861, STEEL);
    rear.plate(s, 8.086, 3.876, 0.492, 0.641, 0.092, 0.109, ICE);

    // Equipment on the roof deck, set back from the rail and service aisle.
    for j in 0..2 {
        let x = 2.197 + j as f32 * 2.11;
        for i in 0..3 {
            let z = -6.109 - i as f32 * 3.243;
            let h = rng.range(0.54, 0.978);
            s.block(
                vec3(x, ROOF + h * 0.5, z),
                vec3(1.719, h, 2.606),
                rng.pick(&[TEAL, PAINT, STEEL]),
            );
            s.block(vec3(x, ROOF + h, z), vec3(1.774, 0.091, 2.694), STEEL);
            for dz in [-0.624, 0.624] {
                let v = vec3(x, ROOF + h, z + dz);
                s.rod(v, v + Y * 0.128, 0.511, 14, IRON);
                s.rod(v, v + Y * 0.147, 0.118, 10, STEEL);
                for spoke in 0..6 {
                    let theta = spoke as f32 * std::f32::consts::PI / 6.;
                    let d = 0.514 * (X * theta.cos() + Z * theta.sin());
                    s.beam(v - d + Y * 0.138, v + d + Y * 0.138, 0.021, 0.018, TEAL);
                }
            }
        }
        let pipe = vec3(x + 1.013, ROOF + 0.198, -5.144);
        s.rod(pipe, pipe - Z * 8.59, 0.116, 9, STEEL);
        s.rod(pipe, pipe + X * (7.51 - pipe.x), 0.116, 9, STEEL);
    }
}
