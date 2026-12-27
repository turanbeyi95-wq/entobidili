fn yelpaze(n: usize) -> i64 {
    let mut p: Vec<i64> = (0..n as i64).collect();
    let mut say = vec![0i64; n];
    let (mut c, mut r) = (0i64, n);
    loop {
        while r != 1 { say[r - 1] = r as i64; r -= 1; }
        let mut q = p.clone();
        let mut f = 0;
        while q[0] != 0 { let (mut i, mut j) = (0i64, q[0]); while i < j { q.swap(i as usize, j as usize); i += 1; j -= 1; } f += 1; }
        c = c.max(f);
        loop {
            if r == n { return c }
            let ilk = p[0];
            for i in 0..r { p[i] = p[i + 1] }
            p[r] = ilk;
            say[r] -= 1;
            if say[r] > 0 { break }
            r += 1;
        }
    }
}
fn main() { println!("{}", yelpaze(10)); }
