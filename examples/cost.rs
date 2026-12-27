//! Time per sample of every order, with the ceiling and with the leveller: the fastest of 15 runs
//! over a second of noise, which is steadier on a shared machine than a mean.
//!
//! `cargo run --release --example cost`

use polysat::{Config, Order, Params, Saturator};
use std::time::Instant;

fn main() {
    let mut seed = 5_u64;
    let x: Vec<f64> = (0..48_000)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
        })
        .collect();
    println!("order,guard,ns/sample");
    for order in [Order::Three, Order::Seven, Order::Fifteen] {
        for (guard, leveller_db) in [("ceiling", None), ("leveller", Some(3.0))] {
            let config = Config { order, leveller_db, ..Config::new(48_000.0) };
            let mut sat = Saturator::new(config, Params { drive_db: 12.0, ..Params::default() });
            let best = (0..15)
                .map(|_| {
                    let start = Instant::now();
                    let sum: f64 = x.iter().map(|&v| sat.process(v)).sum();
                    std::hint::black_box(sum);
                    start.elapsed().as_secs_f64() / x.len() as f64 * 1e9
                })
                .fold(f64::INFINITY, f64::min);
            println!("{},{guard},{best:.0}", order.n());
        }
    }
}
