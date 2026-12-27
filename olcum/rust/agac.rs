struct D { sol: Option<Box<D>>, sag: Option<Box<D>> }
fn kur(d: i64) -> Option<Box<D>> { Some(Box::new(if d == 0 { D { sol: None, sag: None } } else { D { sol: kur(d - 1), sag: kur(d - 1) } })) }
fn say(a: &Option<Box<D>>) -> i64 { match a { None => 0, Some(a) => 1 + say(&a.sol) + say(&a.sag) } }
fn main() { let mut s = 0; for _ in 0..40 { s += say(&kur(16)) } println!("{}", s); }
