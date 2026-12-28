//! Runs a file through the saturator.
//!
//! `cargo run --release --example render -- in.f64 out.f64 48000 drive_db=6 even=0.1 order=7`
//!
//! The files are raw little-endian `f64`: one channel, or with `channels=2` left and right in turn,
//! which go through a `Stereo`. Prints the latency in samples, the time per frame in nanoseconds,
//! how much of its range the curve was given and the lowest gain of the leveller in dB.

use polysat::{Config, Order, Params, Saturator, Stereo};
use std::{env, error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [input, output, rate, settings @ ..] = args.as_slice() else {
        return Err("usage: render <in.f64> <out.f64> <sample_rate> [key=value ...]".into());
    };
    let mut p = Params::default();
    let mut config = Config::new(rate.parse()?);
    let mut stereo = false;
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
            "channels" => stereo = value == "2",
            "window_ms" => config.window_ms = v,
            "margin_db" => config.margin_db = v,
            _ => return Err(format!("unknown setting {key}").into()),
        }
    }
    let x: Vec<f64> = fs::read(input)?.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    let start = Instant::now();
    let (y, frames, latency, peak, levelling): (Vec<f64>, _, _, _, _) = if stereo {
        let mut sat = Stereo::new(config, p);
        let (frames, _) = x.as_chunks::<2>();
        let y = frames.iter().flat_map(|&frame| sat.process(frame)).collect();
        (y, frames.len(), sat.latency(), sat.peak(), sat.levelling_db())
    } else {
        let mut sat = Saturator::new(config, p);
        let y = x.iter().map(|&v| sat.process(v)).collect();
        (y, x.len(), sat.latency(), sat.peak(), sat.levelling_db())
    };
    let ns = start.elapsed().as_secs_f64() / frames.max(1) as f64 * 1e9;
    fs::write(output, y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
    println!("{latency} {ns:.1} {peak:.6} {levelling:.2}");
    Ok(())
}
