fn main() {
    let mut s = 0i64;
    for py in 0..800i64 { for px in 0..800i64 {
        let (a, b) = (px as f64 / 400.0 - 1.5, py as f64 / 400.0 - 1.0);
        let (mut x, mut y, mut k) = (0.0f64, 0.0f64, 0i64);
        while k < 200 && x * x + y * y <= 4.0 { let t = x * x - y * y + a; y = 2.0 * x * y + b; x = t; k += 1; }
        s += k;
    } }
    println!("{}", s);
}
