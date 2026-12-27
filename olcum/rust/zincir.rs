fn main() {
    let mut s = 0i64;
    let d = vec![3i64; 1000];
    for i in 0..20000i64 {
        let e: Vec<i64> = d.iter().map(|x| (x * i).rem_euclid(7)).collect();
        let f: Vec<i64> = e.into_iter().filter(|x| *x > 2).collect();
        s += f.iter().fold(0, |t, x| t + x);
    }
    println!("{}", s);
}
