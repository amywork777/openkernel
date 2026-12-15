//! Single-thread elapsed time, excluding the verification and destruction of outputs.
pub mod panel;
use std::hint::black_box;
use std::time::Instant;

#[derive(Default)]
pub struct Samples(Vec<f64>);

impl Samples {
    pub fn time<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = black_box(work());
        self.0.push(start.elapsed().as_secs_f64());
        result
    }
    pub fn report(&mut self, task: &str, units: f64, label: &str) {
        self.0.sort_by(f64::total_cmp);
        let n = self.0.len();
        assert!(n >= 5);
        let median = (self.0[n / 2] + self.0[(n - 1) / 2]) / 2.;
        println!(
            "{task} n={n} median {:.3} ms range {:.3}..{:.3} ms rate {:.3} {label}/s",
            median * 1000.,
            self.0[0] * 1000.,
            self.0[n - 1] * 1000.,
            units / median
        );
    }
}
