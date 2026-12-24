//! Links the benchmarks with one writable segment. Valgrind 3.22 can miscount two and then not read
//! the program's function names, which leaves nothing to measure.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-link-arg-benches=-Wl,-z,norelro");
}
