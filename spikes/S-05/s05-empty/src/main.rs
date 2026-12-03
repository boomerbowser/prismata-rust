//! Size baseline: a Rust program that reads a file and prints, nothing else.
fn main() {
    let path = std::env::args().nth(1).unwrap_or_default();
    println!("{}", std::fs::read(path).map_or(0, |b| b.len()));
}
