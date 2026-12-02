// The page's jitter buffer (web/ring.js) held to what keeps a late frame from
// clicking. Self-asserting; exits non-zero on the first failure.
//
//   node ring.mjs
import assert from "node:assert/strict";
import { Ring } from "../../../../web/ring.js";

const block = (n) => [new Float32Array(n), new Float32Array(n)];
const constant = (frames, value) => Int16Array.from({ length: frames * 2 }, () => value);
const maxStep = (a) => a.reduce((m, v, i) => (i === 0 ? m : Math.max(m, Math.abs(v - a[i - 1]))), 0);

// Before it holds `prime` samples it plays silence, and starts once it does.
{
  const ring = new Ring(4096, 100, 16);
  ring.push(constant(99, 16384));
  let [l, r] = block(64);
  ring.pull(l, r);
  assert.ok(l.every((v) => v === 0), "silent until primed");
  ring.push(constant(1, 16384));
  [l, r] = block(64);
  ring.pull(l, r);
  assert.ok(l[63] > 0, "playing once primed");
}

// What goes in comes out, in order, after the fade-in, and both channels stay apart.
{
  const ring = new Ring(4096, 10, 4);
  const pcm = Int16Array.from({ length: 200 }, (_, i) => (i % 2 === 0 ? 1000 + i : -1000 - i));
  ring.push(pcm);
  const [l, r] = block(100);
  ring.pull(l, r);
  for (let i = 4; i < 100; i++) {
    assert.equal(l[i], pcm[2 * i] / 32768, `left ${i}`);
    assert.equal(r[i], pcm[2 * i + 1] / 32768, `right ${i}`);
  }
}

// A late frame: running dry fades to zero instead of stepping, and the restart fades in.
{
  const ring = new Ring(4096, 10, 32);
  ring.push(constant(200, 20000));
  const out = [];
  const take = (n) => {
    const [l, r] = block(n);
    ring.pull(l, r);
    out.push(...l);
  };
  take(300); // 200 samples, then the buffer runs dry
  take(100);
  ring.push(constant(200, 20000));
  take(300);
  const peak = 20000 / 32768;
  assert.ok(maxStep(out) <= peak / 32 + 1e-9, `no step wider than a fade step: ${maxStep(out)}`);
  assert.equal(out[299], 0, "silent after the fade");
  assert.ok(out[399 + 100] > 0, "playing again after the restart");
}

// More than it can hold is dropped, not wrapped over what is playing.
{
  const ring = new Ring(100, 10, 4);
  assert.equal(ring.push(constant(80, 1)), 80);
  assert.equal(ring.push(constant(80, 2)), 20, "only the room left is kept");
  assert.equal(ring.count, 100);
}

console.log("ok");
