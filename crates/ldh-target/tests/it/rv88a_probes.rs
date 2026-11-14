//! Review rv88a's probes of the sound step's model (commit 3c072bba).

use ldh_target::sound::{FRESH_MIX, FRESH_SHAPE, Image, Latch, Mark, SoundStep};

fn image() -> Image {
    Image {
        regs: [0; 18],
        cells: [0; 16],
        master: 0x77,
        pan: 0xFF,
    }
}

/// 05 ▸ Timing and the oracle's cost table: the most the sound step writes
/// is 38 register bytes: pulse 5 + 4, wave 1 + 16 + 1 + 5 (question 466
/// (a)), noise 4, mix 2. Every voice struck with a shape waiting and the
/// mix changed is that most.
#[test]
fn rv88a_the_most_the_step_writes_is_38_bytes() {
    let latch = Latch {
        marks: [Mark::Strike; 4],
        fresh: FRESH_SHAPE | FRESH_MIX,
    };
    let w = SoundStep::default().publish(latch, &image());
    assert_eq!(w.len(), 38, "{w:x?}");
}

/// A shape waiting is consumed by one wave strike only: the strike after
/// it does not reload, and a stop in between does not consume it.
#[test]
fn rv88a_a_stop_between_does_not_consume_the_waiting_shape() {
    let mut s = SoundStep::default();
    let shape = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Stop, Mark::Idle],
        fresh: FRESH_SHAPE,
    };
    assert_eq!(s.publish(shape, &image()), [(0xFF1C, 0)]);
    let stop = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Stop, Mark::Idle],
        fresh: 0,
    };
    assert_eq!(s.publish(stop, &image()), [(0xFF1C, 0)]);
    let strike = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Strike, Mark::Idle],
        fresh: 0,
    };
    assert_eq!(s.publish(strike, &image()).len(), 23);
    assert_eq!(s.publish(strike, &image()).len(), 5);
}
