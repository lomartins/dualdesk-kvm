//! Benchmarks the in-memory synthetic model only (no I/O delay model):
//! sequential `transition` calls, median and p95 per call.
//! Run: `cargo run --release -p dualdesk-cli --example bench`

use dualdesk_core::model::{transition, Mode, Simulator, Status};
use std::time::Instant;

fn main() {
    let mut desk = Simulator::new();
    let mut samples = Vec::with_capacity(1000);
    for n in 0..1010 {
        let mode = if n % 2 == 0 {
            Mode::AllMac
        } else {
            Mode::AllLinux
        };
        let start = Instant::now();
        let result = transition(&mut desk, mode).expect("transition refused");
        let micros = start.elapsed().as_secs_f64() * 1e6;
        assert!(
            matches!(result.status, Status::SimulatedVerified),
            "unverified sample"
        );
        if n >= 10 {
            samples.push(micros);
        }
    }
    samples.sort_by(f64::total_cmp);
    let median = (samples[499] + samples[500]) / 2.0;
    println!(
        "synthetic sequential; n={}; median={median:.1} us; p95={:.1} us",
        samples.len(),
        samples[949]
    );
}
