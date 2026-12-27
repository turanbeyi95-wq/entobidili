use std::collections::HashMap;
fn main() {
    let mut p = Vec::new();
    let mut x = 42i64;
    for _ in 0..1000000 { x = (x * 1103515245 + 12345) % 2147483648; p.push(format!("söz{}", x / 65536 % 50000)); }
    let y = p.join(" ");
    let mut h: HashMap<String, i64> = HashMap::new();
    for s in y.split(' ') { *h.entry(s.to_string()).or_insert(0) += 1; }
    println!("{} {} {}", h.len(), h.values().max().unwrap(), y.chars().count());
}
