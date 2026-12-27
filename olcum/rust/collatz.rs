fn main() {
    let (mut u, mut e) = (0i64, 0i64);
    for i in 1..2000000i64 {
        let (mut n, mut a) = (i, 0i64);
        while n != 1 { if n.rem_euclid(2) == 0 { n = n.div_euclid(2) } else { n = 3 * n + 1 } a += 1; }
        if a > u { u = a; e = i }
    }
    println!("{} {}", e, u);
}
