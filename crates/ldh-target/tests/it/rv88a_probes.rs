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
/// mix changed is that most. Since Revision 47 the load switches the DAC
/// only while the wave voice is active by the step's account (question
/// 488), so the wave is struck first (its note rings on); from power-on
/// the voice is idle and the same tick is 36 writes.
#[test]
fn rv88a_the_most_the_step_writes_is_38_bytes() {
    let latch = Latch {
        marks: [Mark::Strike; 4],
        fresh: FRESH_SHAPE | FRESH_MIX,
    };
    let mut s = SoundStep::default();
    s.publish(
        Latch {
            marks: [Mark::Idle, Mark::Idle, Mark::Strike, Mark::Idle],
            fresh: 0,
        },
        &image(),
    );
    let w = s.publish(latch, &image());
    assert_eq!(w.len(), 38, "{w:x?}");
}

/// A shape waiting is consumed by one wave strike only: the strike after
/// it does not reload, and a stop in between does not consume it. Since
/// Revision 47 a wave stop is the length stop (question 477 (a)), and the
/// strike finds the voice idle and loads with no DAC switch (question
/// 488): this read one write a stop and 23 at the strike.
#[test]
fn rv88a_a_stop_between_does_not_consume_the_waiting_shape() {
    let stopped = [(0xFF1C, 0), (0xFF1B, 0xFF), (0xFF1E, 0x40)];
    let mut s = SoundStep::default();
    let shape = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Stop, Mark::Idle],
        fresh: FRESH_SHAPE,
    };
    assert_eq!(s.publish(shape, &image()), stopped);
    let stop = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Stop, Mark::Idle],
        fresh: 0,
    };
    assert_eq!(s.publish(stop, &image()), stopped);
    let strike = Latch {
        marks: [Mark::Idle, Mark::Idle, Mark::Strike, Mark::Idle],
        fresh: 0,
    };
    assert_eq!(s.publish(strike, &image()).len(), 16 + 5);
    assert_eq!(s.publish(strike, &image()).len(), 5);
}
