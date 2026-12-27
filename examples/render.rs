//! Runs a file through the saturator.
//!
//! `cargo run --release --example render -- in.f64 out.f64 48000 drive_db=6 even=0.1 order=7`
//!
//! The files are raw mono little-endian `f64`. Prints the latency in samples, the time per
//! sample in nanoseconds, how much of its range the curve was given and the lowest gain of the ceiling in dB.

use polysat::{Config, Order, Params, Saturator};
use std::{env, error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [input, output, rate, settings @ ..] = args.as_slice() else {
        return Err("usage: render <in.f64> <out.f64> <sample_rate> [key=value ...]".into());
    };
    let mut p = Params::default();
    let mut config = Config::new(rate.parse()?);
    for setting in settings {
        let (key, value) = setting.split_once('=').ok_or("settings are key=value")?;
        let v: f64 = value.parse()?;
        match key {
            "order" => {
                config.order = match value {
                    "3" => Order::Three,
                    "7" => Order::Seven,
                    "15" => Order::Fifteen,
                    _ => return Err("order is 3, 7 or 15".into()),
                }
            }
            "drive_db" => p.drive_db = v,
            "odd" => p.odd = v,
            "even" => p.even = v,
            "cutoff_hz" => p.cutoff_hz = v,
            "sat_gain_db" => p.sat_gain_db = v,
            "balance" => p.balance = v,
            "output_db" => p.output_db = v,
            "release_ms" => p.release_ms = v,
            "lookahead_ms" => config.lookahead_ms = v,
            "leveller_db" => config.leveller_db = Some(v),
            _ => return Err(format!("unknown setting {key}").into()),
        }
    }
    let x: Vec<f64> = fs::read(input)?.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    let mut sat = Saturator::new(config, p);
    let start = Instant::now();
    let y: Vec<f64> = x.iter().map(|&v| sat.process(v)).collect();
    let ns = start.elapsed().as_secs_f64() / x.len().max(1) as f64 * 1e9;
    fs::write(output, y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
    println!("{} {ns:.1} {:.6} {:.2}", sat.latency(), sat.peak(), sat.ceiling_db());
    Ok(())
}
