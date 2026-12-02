// The AudioWorklet half of the page's sound: the main thread posts Int16Array
// blocks of interleaved samples, and each render quantum pulls from a Ring.
import { Ring } from "./ring.js";

class LdhSound extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ring = new Ring();
    this.port.onmessage = (event) => this.ring.push(event.data);
  }

  process(_inputs, outputs) {
    const [left, right = left] = outputs[0];
    this.ring.pull(left, right);
    return true;
  }
}

registerProcessor("ldh-sound", LdhSound);
