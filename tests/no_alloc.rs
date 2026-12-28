//! The audio path never touches the heap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use polysat::tanh::{TanhConfig, TanhParams, TanhSaturator};
use polysat::{Config, MidSide, Order, Params, Saturator, Stereo};

struct Counting;
thread_local! {
    /// Per thread: the test runner has threads of its own, and they do allocate.
    static CALLS: Cell<u64> = const { Cell::new(0) };
}

// SAFETY: forwards to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.with(|calls| calls.set(calls.get() + 1));
        // SAFETY: the caller's obligations are passed on.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's obligations are passed on.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn processing_setting_and_resetting_do_not_allocate() {
    for order in [Order::Three, Order::Seven, Order::Fifteen] {
        let config = Config { order, ..Config::new(48_000.0) };
        // Clones too: a copy must come with all the memory that it will need.
        let mut mono = Saturator::new(config, Params::default()).clone();
        let mut stereo = Stereo::new(config, Params::default());
        let mut mid_side = MidSide::new(config, Params::default(), Params::default());
        let (mut left, mut right) = ([0.0_f32; 64], [0.0_f32; 64]);
        let before = CALLS.get();
        let mut sum = 0.0;
        for block in 0..200_u16 {
            // From far below the range to far above it.
            let level = 10f32.powi(i32::from(block % 5) - 2);
            for (n, (l, r)) in left.iter_mut().zip(&mut right).enumerate() {
                *l = level * (n as f32 * 0.3).sin();
                *r = level * (n as f32 * 0.011).cos();
            }
            let p = Params {
                drive_db: f64::from(block % 37),
                even: f64::from(block % 11) * 0.05 - 0.25,
                cutoff_hz: f64::from(block % 3) * 100.0,
                auto_level: block % 7 < 4,
                ..Params::default()
            };
            mono.set_params(p);
            stereo.set_params(p);
            mid_side.set_params(p, Params::default());
            sum += mono.process(f64::from(level)) + mono.take_levelling_db() + stereo.make_up_db();
            mono.process_block(&mut left);
            stereo.process_block(&mut left, &mut right);
            mid_side.process_block(&mut left, &mut right);
            if block % 50 == 49 {
                mono.reset();
                stereo.reset();
                mid_side.reset();
            }
            sum += f64::from(left[63] + right[63]);
        }
        assert!(sum.is_finite());
        assert_eq!(CALLS.get(), before, "{order:?}");
    }
    for config in [TanhConfig::new(48_000.0), TanhConfig::bands(48_000.0)] {
        let mut sat = TanhSaturator::new(config, TanhParams::default()).clone();
        let mut block = [0.0_f32; 64];
        let before = CALLS.get();
        for n in 0..200_u16 {
            block.iter_mut().enumerate().for_each(|(i, x)| *x = (i as f32 * 0.3).sin());
            sat.set_params(TanhParams { drive_db: f64::from(n % 37), ..TanhParams::default() });
            sat.process_block(&mut block);
            if n % 50 == 49 {
                sat.reset();
            }
        }
        assert_eq!(CALLS.get(), before, "{config:?}");
    }
}
