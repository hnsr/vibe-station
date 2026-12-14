//! Standard gauge track, traction wiring and the overgrown service strip.

use crate::scene::*;

const TRACK: f32 = -3.30;
const HALF_GAUGE: f32 = (1.435 + 0.073) * 0.5;
const TIE_TOP: f32 = 0.085;
const FOOT: f32 = TIE_TOP + 0.014;
const SPAN: f32 = 40.;
const CONTACT: f32 = 7.65;

pub fn generate(s: &mut Scene, rng: &mut Rng) {
    tracks(s, rng);
    traction(s);
    service_strip(s, rng);
    scrap(s, rng);
    ballast(s, rng);
    weeds(s, rng);
}

// Profile of one side of the rail, from the broad foot up to the running surface.
// Separate facets around the crown catch the narrow light sources at grazing angles.
fn rail(s: &mut Scene, x: f32, from: f32, to: f32) {
    use mat::*;
    let profile = [
        (0.075, 0.000, IRON),
        (0.075, 0.012, RUST),
        (0.019, 0.026, STEEL),
        (0.009, 0.037, RUST),
        (0.009, 0.120, RUST),
        (0.0365, 0.135, IRON),
        (0.0365, 0.161, STEEL),
        (0.034, 0.168, RAIL),
        (0.026, 0.174, RAIL),
        (0.000, 0.176, RAIL),
    ];
    for side in [-1., 1.] {
        let v = |i: usize, z: f32| vec3(x + profile[i].0 * side, FOOT + profile[i].1, z);
        for (i, &(_, _, material)) in profile.iter().enumerate().take(profile.len() - 1) {
            s.quad(v(i, from), v(i + 1, from), v(i + 1, to), v(i, to), material);
            for z in [from, to] {
                let a = v(i, z);
                let b = v(i + 1, z);
                s.quad(a, b, b.with_x(x), a.with_x(x), STEEL);
            }
        }
        let bottom = |z| vec3(x, FOOT, z);
        s.quad(bottom(from), v(0, from), v(0, to), bottom(to), IRON);
    }
}

// Chamfered sleepers have a different worn edge on each side. The narrow
// checks in the end grain continue along the top surface of the wood.
fn sleeper(s: &mut Scene, rng: &mut Rng, a: Vec3, b: Vec3, width: f32, finish: u32) {
    let across = (b - a).normalize().cross(Vec3::Y);
    let lip = across * (width * 0.5);
    let h = Vec3::Y * 0.07;
    let edge = |rng: &mut Rng, p: Vec3| {
        [
            p - lip - h,
            p + lip - h,
            p + lip + h * rng.range(0.42, 0.87),
            p + lip * rng.range(0.73, 0.96) + h,
            p - lip * rng.range(0.73, 0.96) + h,
            p - lip + h * rng.range(0.42, 0.87),
        ]
    };
    let near = edge(rng, a);
    let far = edge(rng, b);
    for i in 0..6 {
        let next = (i + 1) % 6;
        s.quad(near[i], near[next], far[next], far[i], finish);
    }
    for (end, points, along) in [(a, near, b - a), (b, far, a - b)] {
        for i in 1..5 {
            s.tri(points[0], points[i], points[i + 1], finish);
        }
        for _ in 0..3 {
            let split = end + h + lip * rng.range(-0.65, 0.65);
            let side = across * rng.range(0.002, 0.009);
            let tip = split + along * rng.range(0.035, 0.29) + lip * rng.range(-0.1, 0.1);
            let join = split.lerp(tip, 0.42) + lip * rng.range(-0.07, 0.07);
            let lift = Vec3::Y * 0.001;
            s.quad(
                split - side + lift,
                split + side + lift,
                join + side * 0.42 + lift,
                join - side * 0.42 + lift,
                mat::IRON,
            );
            s.tri(
                join - side * 0.42 + lift,
                join + side * 0.42 + lift,
                tip + lift,
                mat::IRON,
            );
            let out = -along.normalize() * 0.001;
            s.tri(
                split - side + out,
                split + side + out,
                split + out - h * rng.range(0.35, 1.66),
                mat::IRON,
            );
        }
    }
}

fn tracks(s: &mut Scene, rng: &mut Rng) {
    use mat::*;
    let mut wear = Rng(rng.0 ^ 0xb5c461ca);
    // Split the long profile faces into sections to keep BVH bounds local.
    for sign in [-1., 1.] {
        let x = TRACK + sign * HALF_GAUGE;
        for i in -13..11 {
            let from = i as f32 * 10.;
            let to = from + 10.;
            if (-4..4).contains(&i) {
                rail(s, x, from + 0.002, to - 0.002);
                // Bolted fishplates spanning the expansion joints.
                for side in [-1., 1.] {
                    let p = vec3(x + side * 0.025, FOOT + 0.08, from);
                    s.block(p, vec3(0.034, 0.075, 0.63), RUST);
                    for offset in [-0.24, -0.10, 0.10, 0.24] {
                        let head = p + vec3(0.015 * side, 0., offset);
                        s.rod(head, head + side * Vec3::X * 0.02, 0.019, 6, IRON);
                    }
                }
            } else {
                s.cuboid(
                    vec3(x - 0.028, FOOT, from),
                    vec3(x + 0.028, FOOT + 0.14, to),
                    RUST,
                );
                s.cuboid(
                    vec3(x - 0.037, FOOT + 0.14, from),
                    vec3(x + 0.037, FOOT + 0.176, to),
                    RAIL,
                );
            }
            // A second, lightly used freight line beyond the boundary fence.
            s.block(
                vec3(-20. + sign * HALF_GAUGE, 0.158, from + 5.),
                vec3(0.078, 0.174, 10.),
                STEEL,
            );
        }
    }

    for i in -200..169 {
        let z = i as f32 * 0.65 + rng.range(-0.02, 0.02);
        let length = rng.range(2.54, 2.67);
        let x = TRACK + rng.range(-0.04, 0.04);
        let skew = rng.range(-0.025, 0.025);
        let a = vec3(x - length * 0.5, TIE_TOP - 0.07, z - skew);
        let b = vec3(x + length * 0.5, TIE_TOP - 0.07, z + skew);
        let width = rng.range(0.22, 0.26);
        let finish = rng.pick(&[WOOD, WOOD, WOOD, TAR]);
        if (-16.0..18.).contains(&z) {
            sleeper(s, &mut wear, a, b, width, finish);
        } else {
            s.beam(a, b, width, 0.14, finish);
        }
        for sign in [-1., 1.] {
            let p = vec3(TRACK + sign * HALF_GAUGE, FOOT, z + 0.6 * skew * sign);
            s.block(p - 0.007 * Vec3::Y, vec3(0.31, 0.014, 0.19), STEEL);
            if !(-27.0..26.).contains(&z) {
                continue;
            }
            for side in [-1., 1.] {
                let spike = p + vec3(side * 0.109, 0.014, sign * side * 0.027);
                if (-8.0..14.).contains(&z) {
                    // A leaf spring sits under the nut and bends over the rail foot.
                    let crown = spike + Vec3::Y * 0.020;
                    s.rod(
                        spike - Vec3::Y * 0.014,
                        crown + Vec3::Y * 0.016,
                        0.024,
                        6,
                        IRON,
                    );
                    s.beam(
                        crown,
                        spike + vec3(0.034 * side, -0.009, 0.),
                        0.04,
                        0.013,
                        STEEL,
                    );
                    s.beam(crown, spike - side * Vec3::X * 0.052, 0.042, 0.014, RUST);
                } else {
                    s.block(spike, vec3(0.049, 0.029, 0.05), IRON);
                }
            }
        }
    }
    for i in -160..135 {
        s.block(
            vec3(-20., 0.012, i as f32 * 0.81),
            vec3(2.55, 0.12, 0.24),
            WOOD,
        );
    }
}

// Short open prisms along Z are sufficient for suspended strands. Adjacent spans
// share exactly the same section at a hanger, including where the slope changes.
fn wire(s: &mut Scene, a: Vec3, b: Vec3, r: f32, material: u32) {
    let v = [Vec3::X * r, Vec3::Y * r, -Vec3::X * r, -Vec3::Y * r];
    for i in 0..4 {
        let (p, q) = (v[i], v[(i + 1) % 4]);
        s.quad(a + p, a + q, b + q, b + p, material);
    }
}

fn traction(s: &mut Scene) {
    use mat::*;
    let mast = TRACK - 3.48;
    let messenger_height = 9.40;
    let arm_height = messenger_height + 0.44;
    for i in -3..=3 {
        let z = -19. + i as f32 * SPAN;
        let x = TRACK + if i % 2 == 0 { 0.18 } else { -0.18 };
        let p = |dx, y| vec3(mast + dx, y, z);
        s.block(p(0., 0.39), vec3(0.52, 0.8, 0.52), DARK_CONCRETE);
        s.block(p(0., 0.81), vec3(0.4, 0.076, 0.4), RUST);
        s.block(
            p(0., arm_height * 0.5),
            vec3(0.024, arm_height, 0.215),
            STEEL,
        );
        for dz in [-0.10, 0.10] {
            s.block(
                p(0., arm_height * 0.5) + dz * Vec3::Z,
                vec3(0.16, arm_height, 0.021),
                STEEL,
            );
        }
        s.beam(
            p(-0.54, arm_height),
            p(5.15, arm_height),
            0.14,
            0.116,
            STEEL,
        );
        s.beam(
            p(0., arm_height - 1.65),
            p(2.12, arm_height),
            0.08,
            0.068,
            STEEL,
        );
        s.beam(
            p(0., CONTACT - 0.26),
            vec3(x, CONTACT + 0.042, z),
            0.052,
            0.056,
            IRON,
        );
        s.beam(
            p(1.34, CONTACT - 0.14),
            p(0., CONTACT + 0.69),
            0.043,
            0.043,
            STEEL,
        );
        for y in [
            CONTACT - 0.23,
            CONTACT + 0.72,
            arm_height - 1.66,
            arm_height - 0.09,
        ] {
            s.block(p(0., y), vec3(0.20, 0.106, 0.252), RUST);
        }
        for cx in [x, mast + 0.96] {
            let foot = vec3(cx, messenger_height, z);
            s.rod(foot, foot + Vec3::Y * 0.44, 0.053, 6, STEEL);
            for j in 0..4 {
                let fin = foot + Vec3::Y * (0.08 + j as f32 * 0.069);
                s.rod(fin, fin + Vec3::Y * 0.034, 0.111, 6, TEAL);
            }
        }
        if i == 3 {
            break;
        }

        // Staggering the contact wire across the track spreads pantograph wear.
        let contact = |t: f32| vec3(x + (TRACK - x) * 2. * t, CONTACT, z + t * SPAN);
        let height = |t: f32| messenger_height - 0.79 * 4. * t * (1. - t);
        let messenger = |t: f32| contact(t).with_y(height(t));
        let feeder = |t: f32| vec3(mast + 0.96, height(t) - t * (1. - t), z + SPAN * t);
        for j in 0..10 {
            let t = j as f32 * 0.1;
            let u = (j + 1) as f32 * 0.1;
            wire(s, contact(t), contact(u), 0.026, IRON);
            wire(s, messenger(t), messenger(u), 0.018, STEEL);
            wire(s, feeder(t), feeder(u), 0.023, IRON);
            s.rod(contact(t), messenger(t), 0.011, 4, IRON);
            if i == 0 || i == -1 {
                s.block(contact(t), vec3(0.066, 0.066, 0.149), STEEL);
                s.block(messenger(t), vec3(0.048, 0.066, 0.098), RUST);
            }
        }
    }
}

fn service_strip(s: &mut Scene, rng: &mut Rng) {
    use mat::*;
    // Pipe guardrail alongside an old cable duct. A missing section opens
    // onto the access path to the station.
    for i in -26..18 {
        let z = i as f32 * 3.;
        let base = vec3(-11.6, 0., z);
        s.block(base, vec3(0.28, 0.34, 3.), DARK_CONCRETE);
        if (2..=4).contains(&i) {
            continue;
        }
        s.rod(base, base + Vec3::Y * 1.24, 0.045, 5, STEEL);
        if i != 1 && i != 17 {
            for y in [0.62, 1.18] {
                wire(s, base + Vec3::Y * y, base + vec3(0., y, 3.), 0.044, RUST);
            }
            if (-10..5).contains(&i) {
                for j in 1..6 {
                    let a = base + j as f32 * Vec3::Z * 0.5;
                    s.beam(a + Vec3::Y * 0.18, a + Vec3::Y * 1.18, 0.017, 0.017, STEEL);
                }
            }
        }
    }
    let pole = |i: i32| vec3(-12.15, 0., i as f32 * 27. - 19.);
    for i in -3..=4 {
        let top = pole(i) + Vec3::Y * 7.05;
        s.rod(pole(i), top, 0.117, 6, WOOD);
        s.beam(
            top - vec3(0.75, 0.31, 0.),
            top + vec3(0.75, -0.31, 0.),
            0.093,
            0.107,
            STEEL,
        );
        for dx in [-0.59, 0.59] {
            s.block(top + vec3(dx, -0.20, 0.), vec3(0.086, 0.21, 0.086), TEAL);
            if i == 4 {
                continue;
            }
            let sag = rng.range(0.65, 1.43);
            let f = |t: f32| top + vec3(dx, -0.13 - 4. * sag * t * (1. - t), 27. * t);
            for j in 0..8 {
                wire(s, f(j as f32 / 8.), f((j + 1) as f32 / 8.), 0.018, RUBBER);
            }
        }
    }
}

fn scrap(s: &mut Scene, rng: &mut Rng) {
    use mat::*;
    const SIDES: i32 = 32;
    // Discarded sections of hollow pipe, including the cut rim and inner wall.
    for (x, z) in [(-9.33, 0.4), (-9.74, -7.5)] {
        let r = rng.range(0.185, 0.261);
        let axis = vec3(rng.range(-0.29, 0.045), 0., 1.).normalize();
        let u = axis.cross(Vec3::Y);
        let pile = vec3(x, r - 0.044, z);
        let radial = |k: i32| {
            let (sin, cos) = ((k % SIDES) as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
            u * sin + Vec3::Y * cos
        };
        // The second layer nests in the gaps between the bottom three.
        let stack = if z > 0. {
            [(-2., 0.), (0., 0.), (2., 0.), (-1., 1.732), (1., 1.732)]
        } else {
            [(-2., 0.), (0., 0.), (2., 0.), (-4.2, 0.), (-6.9, 0.)]
        };
        for (across, up) in stack {
            let p = pile + r * (across * u + up * Vec3::Y) - axis * rng.range(1.7, 3.2);
            let end = rng.range(1.1, 3.5);
            let q = pile
                + r * (across * u + up * Vec3::Y)
                + axis * if across == -1. { 3.59 } else { end };
            let finish = rng.pick(&[RUST, TEAL, STEEL, IRON]);
            for k in 0..SIDES {
                let a = radial(k);
                let b = radial(k + 1);
                let ia = a * (r - 0.018);
                let ib = b * (r - 0.018);
                let oa = a * r;
                let ob = b * r;
                let shoulder = q - axis * 0.009;
                let lip = q - axis * 0.004;
                s.quad(p + oa, p + ob, shoulder + ob, shoulder + oa, finish);
                s.quad(p + ia, p + ib, q + ib, q + ia, IRON);
                s.quad(p + ia, p + ib, p + ob, p + oa, RUST);
                let la = lip + (r - 0.004) * a;
                let lb = lip + (r - 0.004) * b;
                s.quad(shoulder + oa, shoulder + ob, lb, la, STEEL);
                s.quad(la, lb, q + ib, q + ia, RUST);
                // A few sections retain a welded steel coupling at the mouth.
                if across == -1. || across == -6.9 {
                    let collar = q + axis * 0.014;
                    let back = q - axis * 0.028;
                    let fa = a * (r + 0.045);
                    let fb = b * (r + 0.045);
                    s.quad(back + oa, back + ob, back + fb, back + fa, RUST);
                    s.quad(back + fa, back + fb, collar + fb, collar + fa, STEEL);
                    s.quad(collar + fa, collar + fb, collar + ib, collar + ia, STEEL);
                    s.quad(q + ia, q + ib, collar + ib, collar + ia, IRON);
                    if k % 4 == 0 {
                        let bolt = collar + a * (r + 0.019);
                        s.rod(bolt, bolt + axis * 0.023, 0.017, 6, RUST);
                    }
                }
            }
        }
    }
    for &(x, z) in &[(-8.1, 2.7), (-8.8, -23.6), (7.2, 4.5), (-6.83, 16.)] {
        let center = vec3(x, 0., z);
        for _ in 0..12 {
            let a = center + vec3(rng.range(-0.6, 0.6), 0.021, rng.range(-0.7, 0.7));
            let b = a + vec3(
                rng.range(-0.9, 0.7),
                rng.range(-0.04, 0.09),
                rng.range(0.61, 2.4),
            );
            s.beam(
                a,
                b,
                rng.range(0.12, 0.24),
                0.065,
                rng.pick(&[WOOD, RUST, STEEL]),
            );
        }
    }
}

// Fractured gravel. A tilted, offset table on each stone gives the top
// several broad faces. Larger stones also get a chipped shoulder.
fn stone(s: &mut Scene, rng: &mut Rng, center: Vec3, radius: f32, height: f32) {
    use mat::*;
    let (sn, cs) = (rng.f() * std::f32::consts::TAU).sin_cos();
    let long = vec3(cs, 0., sn) * radius;
    let short = vec3(-sn, 0., cs) * radius * rng.range(0.39, 1.05);
    let tilt = rng.range(-0.49, 0.49);
    let skew = long * rng.range(-0.14, 0.14) + short * rng.range(-0.16, 0.16);
    let table = center + skew + Vec3::Y * height;
    let detail = radius > 0.072;
    let count = if detail { 7 } else { 5 };
    let mut rim = [[Vec3::ZERO; 3]; 7];
    for (i, edge) in rim.iter_mut().enumerate().take(count) {
        let angle = (i as f32 + rng.range(-0.29, 0.29)) * std::f32::consts::TAU / count as f32;
        let (sin, cos) = angle.sin_cos();
        let outward = (long * cos + short * sin) * rng.range(0.71, 1.24);
        let width = rng.range(0.42, 0.86);
        edge[0] = center + outward - Vec3::Y * 0.006;
        edge[1] =
            center + outward * rng.range(0.86, 1.08) + Vec3::Y * height * rng.range(0.28, 0.72);
        edge[2] = table
            + outward * width
            + Vec3::Y * height * (cos * tilt * width - rng.range(0.01, 0.19));
    }
    let finish = rng.pick(&[STONE, STONE, STONE, DARK_CONCRETE, TAR, TAR, IRON]);
    for i in 0..count {
        let a = rim[i];
        let b = rim[(i + 1) % count];
        if detail {
            s.quad(a[0], b[0], b[1], a[1], finish);
            s.quad(a[1], b[1], b[2], a[2], finish);
        } else {
            s.quad(a[0], b[0], b[2], a[2], finish);
        }
        s.tri(a[2], b[2], table, finish);
    }
}

fn ballast(s: &mut Scene, rng: &mut Rng) {
    // Beds of crushed stone extend along either shoulder of the track. Washout
    // and isolated patches off the line leave the intervening puddles open.
    for i in 0..200 {
        let edge = if rng.chance(0.5) { -1. } else { 1. };
        let near_track = i < 142;
        let x = if near_track {
            TRACK + edge * rng.range(1.13, 1.57)
        } else {
            rng.range(-11.5, 7.)
        };
        let z = if rng.chance(0.78) {
            rng.range(-7., 13.)
        } else {
            rng.range(-30., 29.)
        };
        let scale = if near_track {
            rng.range(0.064, 0.132)
        } else {
            rng.range(0.038, 0.102)
        };
        let drift = rng.range(0.25, 1.24);
        for j in 0..9 {
            let dx = rng.range(-0.23, 0.28);
            let dz = rng.range(-drift, drift);
            let r = if j == 0 {
                scale
            } else {
                scale * rng.range(0.17, 0.84)
            };
            let h = r * rng.range(0.21, 0.77);
            stone(s, rng, vec3(x + dx, 0., z + dz), r, h);
        }
    }
    // Shallow chunks of broken pavement and smaller chips on the service strip.
    for _ in 0..40 {
        let p = vec3(rng.range(-10.8, -5.56), 0., rng.range(-6.5, 7.8));
        let r = rng.range(0.12, 0.52);
        let h = rng.range(0.012, 0.051);
        stone(s, rng, p, r, h);
        for _ in 0..3 {
            let chip = p + vec3(rng.range(-r, r), 0., rng.range(-r, r));
            let size = r * rng.range(0.08, 0.25);
            stone(s, rng, chip, size, size * 0.32);
        }
    }
}

fn weeds(s: &mut Scene, rng: &mut Rng) {
    use mat::*;
    // Tufts favour the edges of the ballast and the sheltered wall of the platform.
    // Bent, tapered leaf ribbons give the stems a silhouette from either side.
    for _ in 0..164 {
        let (x, z) = match rng.f() {
            n if n < 0.28 => (rng.range(-11., -5.15), rng.range(-22., 14.)),
            n if n < 0.48 => (rng.range(-1.85, -0.13), rng.range(-32., 16.)),
            n if n < 0.68 => (rng.range(3.5, 14.), rng.range(0.3, 10.)),
            _ => (rng.range(-10., -4.7), rng.range(-10., 35.)),
        };
        let size = rng.range(0.15, if x < 0. && z > 1. { 0.36 } else { 0.62 });
        let wind = vec3(0.12, 0., -0.18) * rng.range(0.27, 1.56);
        for _ in 0..rng.range(10., 26.) as usize {
            let (sin, cos) = (rng.f() * std::f32::consts::TAU).sin_cos();
            let dir = vec3(sin, 0., cos);
            let anchor = vec3(x, -0.009, z) + dir * (size * rng.range(0.02, 0.48));
            let height = size * rng.range(0.38, 1.17);
            let lean = rng.range(0.12, 1.23);
            let reach = dir * lean + wind;
            let span = dir.cross(Vec3::Y) * rng.range(0.004, 0.013);
            let mid = anchor + (Vec3::Y * 0.48 + reach * 0.12) * height;
            let shoulder = anchor + (Vec3::Y * (0.85 - 0.22 * lean) + reach * 0.49) * height;
            let tip = anchor + (Vec3::Y * (1.14 - 0.64 * lean * lean) + reach) * height;
            let finish = rng.pick(&[GRASS, GRASS, MOSS, WOOD]);
            s.quad(
                anchor - span,
                anchor + span,
                mid + span * 0.78,
                mid - span * 0.78,
                finish,
            );
            s.quad(
                mid - span * 0.78,
                mid + span * 0.78,
                shoulder + span * 0.46,
                shoulder - span * 0.46,
                finish,
            );
            s.tri(shoulder - span * 0.46, shoulder + span * 0.46, tip, finish);
            if lean < 0.44 && rng.chance(0.23) {
                s.tri(
                    tip - span * 0.65,
                    tip + span * 0.65,
                    tip + (Vec3::Y + reach * 1.6) * height * 0.23,
                    WOOD,
                );
            }
        }
    }
}
