struct C { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, m: f64 }
fn enerji(c: &Vec<C>) -> f64 {
    let mut e = 0.0;
    for (i, a) in c.iter().enumerate() {
        e += 0.5 * a.m * (a.vx * a.vx + a.vy * a.vy + a.vz * a.vz);
        for j in i + 1..c.len() { let (dx, dy, dz) = (a.x - c[j].x, a.y - c[j].y, a.z - c[j].z); e -= a.m * c[j].m / (dx * dx + dy * dy + dz * dz).sqrt(); }
    }
    e
}
#[inline(never)]
fn ilerlet(c: &mut Vec<C>, dt: f64) {
    for i in 0..c.len() {
        for j in i + 1..c.len() {
            let (dx, dy, dz) = (c[i].x - c[j].x, c[i].y - c[j].y, c[i].z - c[j].z);
            let u = dx * dx + dy * dy + dz * dz;
            let g = dt / (u * u.sqrt());
            let (mi, mj) = (c[i].m * g, c[j].m * g);
            c[i].vx -= dx * mj; c[i].vy -= dy * mj; c[i].vz -= dz * mj;
            c[j].vx += dx * mi; c[j].vy += dy * mi; c[j].vz += dz * mi;
        }
    }
    for a in c.iter_mut() { a.x += dt * a.vx; a.y += dt * a.vy; a.z += dt * a.vz; }
}
fn main() {
    let f = |a: [f64; 7]| C { x: a[0], y: a[1], z: a[2], vx: a[3], vy: a[4], vz: a[5], m: a[6] };
    let mut c = vec![f([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 39.47]), f([4.84, -1.16, -0.10, 0.6, 2.8, -0.02, 0.037]), f([8.34, 4.12, -0.4, -1.01, 1.82, 0.008, 0.011]), f([12.89, -15.11, -0.22, 1.08, 0.86, -0.01, 0.0017]), f([15.37, -25.9, 0.179, 0.979, 0.594, -0.034, 0.002])];
    println!("{:.9}", enerji(&c));
    for _ in 0..2000000 { ilerlet(&mut c, 0.01) }
    println!("{:.9}", enerji(&c));
}
