// The jitter buffer between the page's frames and the sound card's blocks.
// Rust renders each tick's samples (ldh-player); this only holds them and
// keeps a late frame from clicking: it waits for `prime` samples before it
// starts, and when it runs dry it fades the last sample to zero over `fade`
// samples (and fades back in on the restart) instead of stepping to silence.
// A plain ES module with no dependency, used by the worklet, the
// ScriptProcessor fallback and the Node test.

export class Ring {
  /**
   * @param {number} capacity sample frames (a left and a right) it holds;
   *   what does not fit is dropped, which bounds the latency
   * @param {number} prime sample frames to hold before playing starts
   * @param {number} fade sample frames a fade takes
   */
  constructor(capacity = 16384, prime = 1600, fade = 64) {
    this.left = new Float32Array(capacity);
    this.right = new Float32Array(capacity);
    this.capacity = capacity;
    this.prime = prime;
    this.fade = fade;
    this.read = 0;
    this.count = 0;
    this.playing = false;
    this.ramp = 0;
    this.decay = fade;
    this.lastLeft = 0;
    this.lastRight = 0;
  }

  /** Adds interleaved 16-bit left/right samples; returns how many sample frames were kept. */
  push(pcm) {
    const frames = Math.min(pcm.length >> 1, this.capacity - this.count);
    for (let i = 0; i < frames; i++) {
      const at = (this.read + this.count + i) % this.capacity;
      this.left[at] = pcm[2 * i] / 32768;
      this.right[at] = pcm[2 * i + 1] / 32768;
    }
    this.count += frames;
    return frames;
  }

  /** Fills one output block (two Float32Arrays of the same length). */
  pull(left, right) {
    for (let i = 0; i < left.length; i++) {
      if (!this.playing && this.count >= this.prime) {
        this.playing = true;
        this.ramp = 0;
      }
      if (this.playing && this.count > 0) {
        const gain = this.ramp < this.fade ? this.ramp++ / this.fade : 1;
        this.lastLeft = this.left[this.read] * gain;
        this.lastRight = this.right[this.read] * gain;
        left[i] = this.lastLeft;
        right[i] = this.lastRight;
        this.read = (this.read + 1) % this.capacity;
        this.count--;
        this.decay = 0;
      } else {
        this.playing = false;
        const gain = this.decay < this.fade ? 1 - this.decay++ / this.fade : 0;
        left[i] = this.lastLeft * gain;
        right[i] = this.lastRight * gain;
      }
    }
  }
}
