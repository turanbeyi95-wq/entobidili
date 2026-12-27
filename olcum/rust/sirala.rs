fn hizli(d: &mut Vec<i64>, bas: i64, son: i64) {
    if bas >= son { return }
    let p = d[((bas + son) / 2) as usize];
    let (mut i, mut j) = (bas, son);
    while i <= j {
        while d[i as usize] < p { i += 1 }
        while d[j as usize] > p { j -= 1 }
        if i <= j { let t = d[i as usize]; d[i as usize] = d[j as usize]; d[j as usize] = t; i += 1; j -= 1; }
    }
    hizli(d, bas, j);
    hizli(d, i, son);
}
fn main() {
    let (mut a, mut x) = (Vec::new(), 42i64);
    for _ in 0..3000000 { x = (x * 1103515245 + 12345) % 2147483648; a.push(x); }
    let mut b = a.clone();
    let n = a.len() as i64;
    hizli(&mut a, 0, n - 1);
    b.sort();
    println!("{} {}", a == b, a[1500000]);
}
