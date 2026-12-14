//! Industry on either bank of the railway. Leave the service road, crane apron,
//! track clearances and transverse pipe easements open for every layout.
use crate::scene::*;
use mat::*;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const CLADDING: &[u32] = &[PAINT, TEAL, PALE, DARK_CONCRETE, CONCRETE];

pub fn generate(s: &mut Scene, rng: &mut Rng) {
    // Keep architectural variations independent of the plot layout stream.
    let mut detail = Rng(rng.0 ^ 0xb9f9e4ca);
    // Thirty-one metre lots, with room between workshops for transverse pipes.
    for side in [-1., 1.] {
        for lot in -3..=3 {
            let z = 8. + 31. * lot as f32;
            match (side > 0., lot) {
                (true, 0) => {
                    crane(s, rng, vec3(50., 0., -19.), 11.6);
                    tank_farm(s, rng, vec3(33., 0., 11.5), 6.);
                }
                (true, -1) => workshop(s, rng, 18., z, 6.7, false),
                (false, 1) => {
                    crane(s, rng, vec3(-31., 0., 31.), 16.);
                    tank_farm(s, rng, vec3(-46., 0., z), 11.);
                }
                (false, -1) | (true, 2) => tank_farm(s, rng, vec3(34. * side, 0., z), 13.),
                _ => {
                    let x = side * rng.range(25.5, 28.);
                    let h = rng.range(7., 13.);
                    workshop(s, rng, x, z, h, true);
                }
            }

            // A second, more distant row. Keep the skyline low behind the jib.
            let low = side > 0. && (-1..=0).contains(&lot);
            let h = if low {
                rng.range(4., 8.)
            } else {
                rng.range(7., 19.)
            };
            let c = vec3(side * rng.range(71., 79.), 0., z);
            let size = vec3(rng.range(18., 31.), h, rng.range(18., 28.));
            s.block(c + Y * (h * 0.5), size, rng.pick(CLADDING));
            s.block(c + Y * h, vec3(size.x + 0.45, 0.4, size.z + 0.45), TAR);
            for dz in [-6., 0., 6.] {
                let height = rng.range(0.7, 2.8);
                s.block(
                    c + vec3(0., h + height * 0.5, dz),
                    vec3(rng.range(4., 13.), height, 4.),
                    STEEL,
                );
            }
            if !low && rng.chance(0.65) {
                chimney(s, c + vec3(7., h, 3.), rng.range(9., 22.));
            }
            plant(s, &mut detail, c, size, low);
        }
    }

    transmission_line(s);
    service_lines(s);
    for z in [-100.5, 54.5] {
        pipe_bridge(s, z);
    }
    for z in [-89., -51., 39., 78.] {
        container_yard(s, rng, z);
    }
    service_yards(s, &mut detail);
}

// Fit one of three production lines to a factory shell. u is measured from
// the rail-facing wall out towards the alleys, t along the frontage.
fn plant(s: &mut Scene, rng: &mut Rng, c: Vec3, size: Vec3, low: bool) {
    let (w, h, d) = (size.x, size.y, size.z);
    let side = c.x.signum();
    let p = |u: f32, v, t| c + vec3(-side * (w * 0.5 + u), v, t);
    let trim = rng.pick(&[STEEL, PAINT, RUST, TEAL]);
    s.block(c + Y * 0.56, vec3(w + 0.19, 1.12, d + 0.19), DARK_CONCRETE);
    let panes = (w / 3.3) as i32;
    for z in [-d * 0.5, d * 0.5] {
        s.block(c + vec3(0., h - 1.6, z), vec3(w - 1.3, 1.52, 0.12), GLASS);
        for i in 0..=panes {
            let x = (w - 1.1) * (i as f32 / panes as f32 - 0.5);
            s.block(c + vec3(x, h * 0.5, z), vec3(0.19, h, 0.42), trim);
        }
    }

    let activity = rng.f();
    if low || activity < 0.36 {
        // Vary the number of dock doors and their shutter positions.
        let count = rng.range(2., (d / 4.5).floor() + 1.) as i32;
        let spacing = (d - 1.) / count as f32;
        let height = (h - 1.05).min(4.6);
        s.block(p(1., 0.35, 0.), vec3(2.1, 0.7, d - 0.8), CONCRETE);
        s.block(p(1., height + 0.78, 0.), vec3(2.21, 0.18, d), trim);
        for i in 0..count {
            let t = (i as f32 - (count - 1) as f32 * 0.5) * spacing;
            let width = spacing.min(5.3) - 0.73;
            let rise = if rng.chance(0.32) {
                rng.range(0.4, height - 0.55)
            } else {
                0.
            };
            s.block(
                p(0.09, 0.7 + height * 0.5, t),
                vec3(0.12, height, width),
                IRON,
            );
            s.block(
                p(0.2, 0.7 + (height + rise) * 0.5, t),
                vec3(0.16, height - rise, width - 0.23),
                trim,
            );
            for j in 1..((height - rise) / 0.28) as i32 {
                let a = p(0.284, 0.7 + rise + j as f32 * 0.28, t - width * 0.5 + 0.12);
                let b = a + Z * (width - 0.24);
                s.quad(a, b, b + Y * 0.043, a + Y * 0.043, STEEL);
            }
            for delta in [-0.5, 0.5] {
                let jamb = t + width * delta;
                s.block(
                    p(0.15, 0.7 + height * 0.5, jamb),
                    vec3(0.4, height, 0.18),
                    STEEL,
                );
                s.block(p(2.1, 0.62, jamb), vec3(0.18, 1.24, 0.19), YELLOW);
            }
            if rng.chance(0.43) {
                s.block(p(1.75, height + 0.637, t), vec3(0.16, 0.11, 1.45), ICE);
            }
        }
    } else if activity < 0.72 {
        // A bank of absorption towers with manifolds and a shared service deck.
        let count = rng.range(2., 5.) as i32;
        let deck = h * 0.61;
        let vessel = rng.pick(&[SILVER, PAINT, PALE]);
        s.block(p(1.1, 0.3, 0.), vec3(2.38, 0.6, d - 1.), DARK_CONCRETE);
        s.block(p(1.1, deck, 0.), vec3(2.4, 0.25, d - 1.), STEEL);
        s.rod(p(1.32, 2., -d * 0.45), p(1.32, 2., d * 0.45), 0.29, 8, IRON);
        for i in 0..count {
            let t = (i as f32 / (count - 1) as f32 - 0.5) * (d - 5.);
            let top = h + rng.range(-1., 6.5);
            let r = rng.range(0.68, 0.89);
            s.rod(p(1.12, 0.6, t), p(1.12, top, t), r, 12, vessel);
            for band in [deck + 1.15, top - 0.18] {
                s.rod(
                    p(1.12, band, t),
                    p(1.12, band + 0.18, t),
                    r + 0.07,
                    12,
                    trim,
                );
            }
            s.rod(p(1.12, top, t), p(1.12, top + 0.71, t), 0.28, 8, STEEL);
            s.rod(
                p(1.12, top + 0.54, t),
                p(1.12, top + 0.54, t + 1.29),
                0.16,
                6,
                SILVER,
            );
            s.rod(
                p(1.12, top + 0.54, t + 1.29),
                p(1.12, 2., t + 1.29),
                0.16,
                6,
                SILVER,
            );
        }
        s.beam(
            p(2.17, deck + 1., -d * 0.46),
            p(2.17, deck + 1., d * 0.46),
            0.06,
            0.06,
            STEEL,
        );
        for i in -4..=4 {
            s.block(
                p(2.17, deck + 0.5, i as f32 * d * 0.115),
                vec3(0.05, 1., 0.05),
                STEEL,
            );
        }
    } else {
        // Boiler house. The rooftop control room fits between the duct runs
        // and the parapet, with flues on the opposite end of the facade.
        let roof = rng.range(2.8, 5.6);
        let t = -d * 0.25;
        s.block(p(-1.22, h + roof * 0.5, t), vec3(2.4, roof, d * 0.44), trim);
        s.block(p(-1.22, h + roof, t), vec3(2.9, 0.24, d * 0.46), TAR);
        s.block(p(0., h + roof - 1.35, t), vec3(0.08, 1.47, d * 0.38), GLASS);
        for i in -2..=2 {
            s.block(
                p(0.07, h + roof - 1.35, t + i as f32 * d * 0.095),
                vec3(0.16, 1.62, 0.11),
                STEEL,
            );
        }
        let count = rng.range(2., 5.) as i32;
        let top = h + rng.range(3.2, 10.6);
        for i in 0..count {
            let t = 2. + 1.53 * i as f32;
            s.rod(p(0.93, 0., t), p(0.93, top, t), 0.57, 10, trim);
            s.rod(
                p(0.93, top - 0.47, t),
                p(0.93, top + 0.14, t),
                0.66,
                10,
                IRON,
            );
            for y in [h * 0.38, h * 0.93] {
                s.block(p(0.84, y, t), vec3(1.72, 0.46, 1.38), STEEL);
            }
        }
        s.block(p(0.78, 1.6, t), vec3(1.72, 3.2, d * 0.42), PALE);
        for n in 0..9 {
            s.block(
                p(1.66, 1. + n as f32 * 0.23, t),
                vec3(0.12, 0.11, d * 0.39),
                IRON,
            );
        }
        for dt in [-1.6, 1.6] {
            s.rod(
                p(1.08, 3.2, t + dt),
                p(1.08, h - 0.82, t + dt),
                0.34,
                8,
                SILVER,
            );
            s.rod(
                p(1.08, h - 0.82, t + dt),
                p(0., h - 0.82, t + dt),
                0.34,
                8,
                SILVER,
            );
        }
    }
}

// Low equipment and stock along the aisle east of the container stacks.
fn service_yards(s: &mut Scene, rng: &mut Rng) {
    for z in [-85., -54., 39., 70., 101.] {
        let c = vec3(rng.range(17.2, 19.3), 0., z + rng.range(-2., 2.));
        let length = rng.range(10., 16.);
        let r = length * 0.5;
        s.block(c + Y * 0.19, vec3(5.1, 0.38, length + 2.), DARK_CONCRETE);
        let metal = rng.pick(&[SILVER, PAINT, TEAL, RUST]);
        if rng.chance(0.52) {
            for dx in [-1.12, 1.12] {
                let center = c + vec3(dx, 1.79, 0.);
                s.rod(center - Z * r, center + Z * r, 0.93, 16, metal);
                for sign in [-1., 1.] {
                    let saddle = center + Z * (sign * r * 0.67);
                    s.rod(saddle - Z * 0.12, saddle + Z * 0.12, 1., 16, STEEL);
                    s.block(saddle - Y * 0.98, vec3(1.47, 1.13, 0.6), CONCRETE);
                    let cap = center + Z * sign * (r - 1.6) + Y * 0.84;
                    s.rod(cap, cap + Y * 0.39, 0.31, 8, STEEL);
                }
            }
        } else {
            // Band stacks of timbers at each end and leave a forklift aisle.
            for sign in [-1., 1.] {
                let stack = c + Z * sign * (0.5 * r + 0.55);
                let n = rng.range(3., 10.) as i32;
                for i in 0..n {
                    let y = 0.49 + i as f32 * 0.225;
                    for j in -2..=2 {
                        let o = vec3(j as f32 * 0.45, y, rng.range(-0.15, 0.15));
                        s.block(stack + o, vec3(0.43, 0.22, r - 1.), WOOD);
                    }
                }
                for offset in [-1., 1.] {
                    let h = n as f32 * 0.225 + 0.01;
                    s.block(
                        stack + vec3(0., 0.38 + h * 0.5, offset * r * 0.23),
                        vec3(2.27, h, 0.069),
                        IRON,
                    );
                }
            }
        }
    }

    // Weatherproof switching cabinets and cable trunks behind the rail fence.
    for z in [-100., -73., -46., 35., 62., 89.] {
        let c = vec3(-13.65, 0., z);
        let n = rng.range(2., 6.) as i32;
        let len = n as f32 * 0.94 + 0.4;
        let color = rng.pick(&[PAINT, TEAL, PALE]);
        s.block(c + Y * 0.17, vec3(1.51, 0.34, len), DARK_CONCRETE);
        s.block(c + Y * 1.14, vec3(0.94, 1.6, len - 0.21), color);
        s.block(c + Y * 1.97, vec3(1.12, 0.09, len), STEEL);
        for i in 0..n {
            let door = c + vec3(0.48, 1.17, (i as f32 - (n - 1) as f32 * 0.5) * 0.94);
            s.block(door, vec3(0.06, 1.35, 0.9), PAINT);
            s.block(door + vec3(0.057, 0., 0.35), vec3(0.07, 0.18, 0.041), IRON);
            for j in -2..=2 {
                s.block(
                    door + vec3(0.04, 0.41 + j as f32 * 0.055, 0.),
                    vec3(0.044, 0.025, 0.66),
                    STEEL,
                );
            }
        }
        let pole = vec3(-12.15, 0., z);
        for dz in [-0.08, 0.08] {
            let joint = pole + vec3(-0.15, 1.18, dz);
            s.rod(joint, joint - X * 0.89, 0.053, 6, RUBBER);
            s.rod(joint, joint + Y * 5.25, 0.053, 6, RUBBER);
        }
    }
}

// Long factory frontage oriented towards the railway. The entrance, glazing,
// rainwater pipes and roof profile all follow the actual dimensions of the lot.
fn workshop(s: &mut Scene, rng: &mut Rng, x: f32, z: f32, h: f32, tall: bool) {
    let dir = x.signum();
    let w = if tall { rng.range(15., 22.) } else { 14. };
    let d = rng.range(18., 24.);
    let p = |u: f32, v, t| vec3(x + dir * u, v, z + t);
    let skin = rng.pick(CLADDING);
    let r = d * 0.5;
    s.cuboid(
        p(-0.09, 0., -r - 0.09),
        p(w + 0.09, 1.2, r + 0.09),
        DARK_CONCRETE,
    );
    s.cuboid(p(0., 1.2, -r), p(w, h, r), skin);
    s.block(p(w * 0.5, h, 0.), vec3(w + 0.44, 0.25, d + 0.44), STEEL);
    let eave = h + 0.125;
    if tall && rng.chance(0.52) {
        // North lights: repeating sloping sheets and steep glazed faces.
        let span = w / 3.;
        for bay in 0..3 {
            let u = span * bay as f32;
            let peak = u + span * 0.8;
            let top = eave + 2.35;
            for t in [-r, r] {
                s.tri(p(u, eave, t), p(peak, top, t), p(u + span, eave, t), skin);
            }
            s.quad(
                p(u, eave, -r),
                p(peak, top, -r),
                p(peak, top, r),
                p(u, eave, r),
                TAR,
            );
            s.quad(
                p(peak, top, -r),
                p(u + span, eave, -r),
                p(u + span, eave, r),
                p(peak, top, r),
                GLASS,
            );
            for n in 0..=8 {
                let t = -r + n as f32 * d / 8.;
                s.beam(p(peak, top, t), p(u + span, eave, t), 0.09, 0.13, STEEL);
            }
        }
    } else {
        for t in [-5., 0., 5.] {
            let v = eave + rng.range(0.5, 1.65);
            s.cuboid(p(4., eave, t - 1.), p(7., v, t + 1.), PALE);
            s.rod(p(5., v, t), p(5., v + 0.24, t), 0.62, 10, STEEL);
            for i in 0..4 {
                s.block(
                    p(4., v - 0.1 * (i + 1) as f32, t),
                    vec3(0.08, 0.06, 1.6),
                    IRON,
                );
            }
        }
        if tall {
            chimney(s, p(w - 3., eave, -r + 3.), rng.range(6., 16.));
        }
    }

    for t in [-r, r] {
        s.block(p(w * 0.5, h - 1.4, t), vec3(w - 1.1, 1.45, 0.09), GLASS);
        for n in 0..=6 {
            let u = 0.45 + n as f32 * (w - 0.9) / 6.;
            s.block(p(u, h * 0.5, t), vec3(0.18, h, 0.33), STEEL);
        }
        s.rod(p(-0.14, 0.07, t), p(-0.14, h, t), 0.092, 6, SILVER);
    }
    let lit = rng.chance(0.35);
    for bay in 0..8 {
        let t = (bay as f32 - 3.5) * d / 8.;
        let glass = if lit && rng.chance(0.7) {
            WINDOW
        } else {
            GLASS
        };
        s.block(p(0., h - 1.33, t), vec3(0.12, 1.36, d / 8. - 0.19), glass);
        s.block(p(-0.08, h - 1.33, t), vec3(0.10, 1.42, 0.07), STEEL);
        s.block(p(-0.08, h - 2., t), vec3(0.32, 0.11, d / 8.), STEEL);
    }
    for t in [-r * 0.65, 0., r * 0.65] {
        s.block(p(-0.12, 2., t), vec3(0.16, 4., 4.4), TEAL);
        for dt in [-2.2, 2.2] {
            s.block(p(-0.22, 2., t + dt), vec3(0.25, 4., 0.2), STEEL);
            s.block(p(-1., 0.39, t + dt), vec3(0.14, 0.78, 0.14), YELLOW);
            s.beam(p(-0.2, 3.1, t + dt), p(-1.6, 4., t + dt), 0.1, 0.15, STEEL);
        }
        for i in 1..13 {
            let a = p(-0.209, i as f32 * 0.3, t - 2.115);
            let b = a + Z * 4.23;
            let lip = Y * 0.048 - X * (0.025 * dir);
            s.quad(a, b, b + lip, a + lip, STEEL);
        }
        s.block(p(-1., 4.08, t), vec3(2., 0.16, 5.), STEEL);
        if t == 0. && lit {
            s.block(p(-1.82, 3.96, t), vec3(0.12, 0.08, 1.15), AMBER);
        }
    }
}

fn chimney(s: &mut Scene, base: Vec3, height: f32) {
    let top = base + height * Y;
    s.rod(base, top, 0.76, 12, DARK_CONCRETE);
    for i in 0..3 {
        let band = top - Y * (0.25 + 1.85 * i as f32);
        s.rod(band - 0.8 * Y, band, 0.77, 12, RED);
    }
    s.rod(top, top + 0.22 * Y, 0.92, 12, IRON);
    s.block(top + vec3(0., 0.32, 0.72), vec3(0.16, 0.2, 0.16), SIGNAL);
}

fn tank_farm(s: &mut Scene, rng: &mut Rng, center: Vec3, scale: f32) {
    let color = rng.pick(&[PAINT, PALE, SILVER]);
    for dx in [-3.6, 3.6] {
        let radius = rng.range(2.4, 3.12);
        let h = scale * rng.range(0.8, 1.1);
        for dz in [-7.2, 0., 7.2] {
            let b = center + vec3(dx, 0., dz);
            let top = b + h * Y;
            s.rod(b, b + Y * 0.53, radius + 0.19, 16, DARK_CONCRETE);
            s.rod(b + Y * 0.53, top, radius, 16, color);
            for fraction in [0.26, 0.5, 0.74, 1.] {
                let ring = b + Y * h * fraction;
                s.rod(ring - 0.11 * Y, ring, radius + 0.08, 16, STEEL);
            }
            let apex = top + Y * 0.67;
            let edge = |i| {
                let (sin, cos) = (std::f32::consts::TAU * i as f32 / 16.).sin_cos();
                top + radius * (X * cos + Z * sin)
            };
            for i in 0..16 {
                s.tri(edge(i), edge(i + 1), apex, SILVER);
            }
            s.rod(apex - 0.18 * Y, apex + 0.38 * Y, 0.35, 10, STEEL);
            let pipe = center + vec3(dx.signum() * 0.27, h + 1., dz);
            s.rod(pipe - Y * h, pipe, 0.12, 6, SILVER);
            s.rod(pipe, apex + 0.33 * Y, 0.12, 6, SILVER);
        }
        s.rod(
            center + vec3(dx.signum() * 0.27, 1., -8.),
            center + vec3(dx.signum() * 0.27, 1., 8.),
            0.22,
            8,
            IRON,
        );
    }

    // Cross between the tanks at their narrowest gap, then carry the feed
    // over the service aisle to the valve house on the track-facing edge.
    let p = |u: f32, v, t| center + vec3(-center.x.signum() * u, v, t);
    s.block(p(9.43, 0.21, 6.35), vec3(3.21, 0.42, 7.53), DARK_CONCRETE);
    s.block(p(9.43, 1.89, 7.6), vec3(2.94, 3.04, 4.81), color);
    s.block(p(9.43, 3.47, 7.6), vec3(3.27, 0.21, 5.21), STEEL);
    s.block(p(10.92, 1.59, 6.35), vec3(0.16, 2.4, 1.14), TEAL);
    s.block(p(11., 1.62, 6.), vec3(0.16, 0.055, 0.32), SILVER);
    s.block(p(10.93, 2.02, 8.48), vec3(0.12, 1.35, 2.26), IRON);
    for i in -4..=4 {
        s.block(
            p(11., 2.02 + i as f32 * 0.141, 8.48),
            vec3(0.18, 0.053, 2.28),
            STEEL,
        );
    }
    for sign in [-1., 1.] {
        let joint = p(9.21 + sign * 0.63, 1., 3.6 + sign * 0.17);
        s.rod(p(0.27, 1., 3.6 + sign * 0.17), joint, 0.125, 8, SILVER);
        let elbow = joint + Y * (1.55 + 0.33 * sign);
        s.rod(joint, elbow, 0.13, 8, SILVER);
        s.rod(elbow, elbow + Z * 2., 0.13, 8, STEEL);
        for t in [0.27, 0.92] {
            s.rod(joint + Y * t, joint + Y * (t + 0.08), 0.23, 10, RUST);
        }
        s.block(joint + Y * 0.65, vec3(0.44, 0.42, 0.42), PAINT);
        s.rod(
            joint + Y * 0.65,
            joint + vec3(0., 0.65, -0.41),
            0.057,
            6,
            STEEL,
        );
        s.rod(
            joint + vec3(0., 0.65, -0.38),
            joint + vec3(0., 0.65, -0.45),
            0.21,
            10,
            RED,
        );
    }
    for u in [2., 5., 7.53] {
        s.block(p(u, 0.45, 3.6), vec3(0.31, 0.9, 0.91), DARK_CONCRETE);
    }
}

// A square lattice column, optionally tapering, with alternating diagonal stays.
fn lattice(
    s: &mut Scene,
    base: Vec3,
    height: f32,
    radii: [f32; 2],
    levels: usize,
    gauge: f32,
    metal: u32,
) {
    let corners = [X + Z, -X + Z, -X - Z, X - Z];
    let node = |i: usize, j: usize| {
        let t = i as f32 / levels as f32;
        base + Y * (height * t) + corners[j % 4] * (radii[0] + (radii[1] - radii[0]) * t)
    };
    for j in 0..4 {
        s.beam(node(0, j), node(levels, j), gauge, gauge, metal);
        for i in 0..levels {
            let from = (i + j) % 2;
            s.beam(
                node(i, j + from),
                node(i + 1, j + 1 - from),
                0.47 * gauge,
                0.47 * gauge,
                metal,
            );
            s.beam(
                node(i + 1, j),
                node(i + 1, j + 1),
                0.6 * gauge,
                0.6 * gauge,
                metal,
            );
        }
    }
}

fn crane(s: &mut Scene, rng: &mut Rng, base: Vec3, h: f32) {
    let metal = rng.pick(&[RUST, TEAL, STEEL]);
    s.block(base + Y * 0.45, vec3(5., 0.9, 5.), DARK_CONCRETE);
    lattice(s, base + Y * 0.9, h - 1.4, [0.82, 0.82], 8, 0.16, metal);
    let pivot = base + Y * h;
    s.rod(pivot - Y * 0.5, pivot + Y * 0.1, 1.65, 12, IRON);
    s.block(pivot - Z * 3.8, vec3(2.4, 0.41, 10.1), metal);
    for i in 0..4 {
        let weight = pivot - Z * (6.88 + i as f32 * 0.54);
        s.block(weight, vec3(2.37, 2.45, 0.51), CONCRETE);
        s.block(weight + Y * 1.27, vec3(1., 0.09, 0.16), IRON);
    }
    s.block(pivot + vec3(0., 0.88, -4.8), vec3(2., 1.5, 2.7), TEAL);
    let cab = pivot + vec3(-1.48, 0., 0.24);
    s.block(cab, vec3(1.34, 2.1, 2.45), PALE);
    s.block(cab + 0.24 * Y, vec3(1.38, 1.21, 2.49), GLASS);
    s.block(cab + Y, vec3(1.48, 0.2, 2.57), STEEL);

    // Triangular jib, running trolley and double hoist.
    let length = rng.range(24., 30.);
    let span = Z * length;
    let peak = pivot + vec3(0., 4.25, -0.5);
    for side in [-1., 1.] {
        let root = pivot + X * side * 0.71;
        s.beam(root, root + span, 0.14, 0.14, metal);
        s.beam(root, peak, 0.18, 0.18, metal);
        s.beam(peak, root - Z * 7.9, 0.078, 0.078, STEEL);
        s.beam(peak, root + span * 0.78, 0.054, 0.054, STEEL);
        for n in 0..15 {
            let a = root + span * (n as f32 / 15.);
            let b = root + span * ((n + 1) as f32 / 15.);
            let ridge = pivot + span * ((n as f32 + 0.5) / 15.) + Y * 1.12;
            s.beam(a, ridge, 0.07, 0.07, metal);
            s.beam(b, ridge, 0.07, 0.07, metal);
        }
    }
    s.beam(pivot + Y * 1.12, pivot + span + Y * 1.12, 0.15, 0.15, metal);
    s.block(peak + Y * 0.09, vec3(0.13, 0.18, 0.13), SIGNAL);
    let carriage = pivot + Z * rng.range(4.5, 6.5) - Y * 0.21;
    let hook = carriage - Y * rng.range(3., 6.);
    s.block(carriage, vec3(1.65, 0.41, 1.67), STEEL);
    s.block(hook, vec3(0.45, 0.57, 0.85), YELLOW);
    for sign in [-1., 1.] {
        s.beam(
            carriage + Z * sign * 0.57,
            hook + Z * sign * 0.31,
            0.043,
            0.043,
            IRON,
        );
    }
    s.rod(hook - Y * 0.24, hook - Y * 0.71, 0.084, 6, IRON);
}

fn cable(s: &mut Scene, a: Vec3, b: Vec3, sag: f32) {
    let point = |i| {
        let t = i as f32 / 12.;
        a.lerp(b, t) - Y * (4. * sag * t * (1. - t))
    };
    for i in 0..12 {
        s.beam(point(i), point(i + 1), 0.027, 0.027, IRON);
    }
}

fn transmission_line(s: &mut Scene) {
    const LINE_X: f32 = -16.93;
    const SPANS: [f32; 4] = [-109., -57., 47., 113.];
    const ARMS: [(f32, f32); 2] = [(15.65, 2.59), (18.49, 2.12)];
    for z in SPANS {
        let base = vec3(LINE_X, 0., z);
        lattice(s, base, 13.65, [1.32, 0.54], 8, 0.115, STEEL);
        lattice(s, base + Y * 13.65, 4.9, [0.54, 0.31], 4, 0.095, STEEL);
        for (h, width) in ARMS {
            let hub = base + Y * h;
            s.beam(hub - X * width, hub + X * width, 0.22, 0.19, STEEL);
            for side in [-1., 1.] {
                let edge = hub + X * (width * side);
                s.beam(hub - Y * 1.6, edge, 0.082, 0.082, STEEL);
                s.rod(edge, edge - Y * 0.64, 0.092, 6, IRON);
            }
        }
    }
    // At full sag the lowest cable still clears the 12.7 m pipe bridges.
    for pair in SPANS.windows(2) {
        for (height, half_width) in ARMS {
            for sign in [-1., 1.] {
                let anchor = |z| vec3(LINE_X + sign * half_width, height - 0.64, z);
                cable(s, anchor(pair[0]), anchor(pair[1]), 1.5);
            }
        }
    }
}

// Smaller overhead feed to the tank farm along the service road.
fn service_lines(s: &mut Scene) {
    const RISE: f32 = 4.1;
    for (z, rise) in [(-9., 0.), (20., RISE)] {
        let p = vec3(21.3, 0., z);
        s.rod(p, p + Y * (6.6 + rise), 0.12, 8, DARK_CONCRETE);
        s.block(p + Y * (5.95 + rise), vec3(1.9, 0.16, 0.17), STEEL);
        for x in [-0.8, 0.8] {
            s.block(p + vec3(x, 6.07 + rise, 0.), vec3(0.13, 0.25, 0.13), STEEL);
        }
    }
    for (x, height, rise, sag) in [
        (-0.8, 6.19, RISE, 0.49),
        (0., 6.56, RISE, 0.72),
        (0.8, 6.19, RISE, 0.56),
        (0., 4.1, 0.9, 0.27),
    ] {
        let a = vec3(21.3 + x, height, -9.);
        cable(s, a, a + vec3(0., rise, 29.), sag);
    }
}

fn pipe_bridge(s: &mut Scene, z: f32) {
    let c = vec3(0., 10.87, z);
    for x in [-24., 0., 24.] {
        let foot = vec3(x, 0., z);
        s.block(foot + Y * 0.7, vec3(1.58, 1.4, 3.1), DARK_CONCRETE);
        for sign in [-1., 1.] {
            s.block(
                foot + vec3(0., 6., sign * 1.1),
                vec3(0.65, 10., 0.54),
                STEEL,
            );
            s.beam(
                foot + Y * 7.,
                foot + vec3(sign * 4., 10.9, 0.),
                0.41,
                0.56,
                STEEL,
            );
        }
        s.block(foot + Y * 7., vec3(0.53, 0.73, 2.25), STEEL);
    }
    s.block(c, vec3(57., 0.41, 2.71), TEAL);
    for sign in [-1., 1.] {
        let a = c + Z * sign * 1.27;
        s.beam(
            a - X * 28.5 + Y * 1.7,
            a + X * 28.5 + Y * 1.7,
            0.18,
            0.21,
            STEEL,
        );
        for i in -12_i32..12 {
            let v = Y * (1.7 * i.rem_euclid(2) as f32);
            s.beam(
                a + X * (i as f32 * 2.375) + v,
                a + X * ((i + 1) as f32 * 2.375) + Y * 1.7 - v,
                0.14,
                0.17,
                STEEL,
            );
        }
        let pipe = c + Y * 0.75 + Z * sign * 0.57;
        s.rod(pipe - X * 28., pipe + X * 28., 0.51, 10, SILVER);
        for x in [-28., 28.] {
            let bend = pipe + X * x;
            s.rod(bend + Y * 0.47, bend - Y * 11.62, 0.51, 10, SILVER);
        }
        let lamp = c + vec3(21. * sign, -0.26, 0.);
        s.block(lamp, vec3(1.1, 0.12, 0.35), AMBER);
        s.light(
            lamp - 0.21 * Y - 0.4 * X,
            lamp - 0.21 * Y + 0.4 * X,
            vec3(1., 0.43, 0.12),
            3.,
        );
    }
}

fn container_yard(s: &mut Scene, rng: &mut Rng, z: f32) {
    for x in [3., 5.65, 8.3, 10.95] {
        let n = 1 + (rng.f() * 3.) as i32;
        let dz = rng.range(-2., 2.);
        for tier in 0..n {
            let c = vec3(x, 1.3 + tier as f32 * 2.6, z + dz);
            let metal = rng.pick(&[TEAL, RED, PALE, PAINT, RUST, STEEL]);
            s.block(c, vec3(2.39, 2.53, 12.12), metal);
            for sign in [-1., 1.] {
                s.block(c + Y * sign * 1.225, vec3(2.44, 0.15, 12.2), STEEL);
                let doors = c + Z * sign * 6.085;
                s.block(doors, vec3(2.41, 2.35, 0.1), metal);
                for dx in [-0.88, -0.26, 0.26, 0.88] {
                    s.block(
                        doors + X * dx + Z * sign * 0.064,
                        vec3(0.056, 2.44, 0.064),
                        SILVER,
                    );
                }
                // Folded sheet between the top and bottom rails. Both edges
                // tuck into the smooth hull and the rails close the ends.
                for i in -9..=9 {
                    let a = c + vec3(sign * 1.19, -1.16, i as f32 * 0.625);
                    let b = a + sign * X * 0.037;
                    let profile = [a - Z * 0.14, b - Z * 0.09, b + Z * 0.09, a + Z * 0.14];
                    for pair in profile.windows(2) {
                        let [a, b] = [pair[0], pair[1]];
                        s.quad(a, b, b + Y * 2.32, a + Y * 2.32, metal);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn district_leaves_station_and_train_paths_clear() {
        for seed in [0, 1, 21, 107, u64::MAX] {
            let mut s = Scene::default();
            generate(&mut s, &mut Rng(seed));
            for face in s.triangles {
                let a = Vec3::from(face.a);
                let b = a + Vec3::from(face.e1);
                let c = a + Vec3::from(face.e2);
                let lo = a.min(b).min(c);
                let hi = a.max(b).max(c);

                // Reserve the entire platform and staircase footprint.
                assert!(hi.x <= -0.5 || lo.x >= 12. || hi.z <= -34. || lo.z >= 5.);
                // The pipe trestles can span both lines above the loading gauge.
                if lo.y < 6.5 {
                    for track in [-20., -3.3] {
                        assert!(hi.x <= track - 1.6 || lo.x >= track + 1.6);
                    }
                }
            }
        }
    }
}
