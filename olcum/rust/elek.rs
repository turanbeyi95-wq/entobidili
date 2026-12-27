fn elek(n: i64) -> i64 {
    let mut asal = vec![true; (n + 1) as usize];
    let mut i = 2;
    while i * i <= n {
        if asal[i as usize] { let mut j = i * i; while j <= n { asal[j as usize] = false; j += i; } }
        i += 1;
    }
    let mut s = 0;
    for k in 2..=n { if asal[k as usize] { s += 1 } }
    s
}
fn main() { println!("{}", elek(20000000)); }
