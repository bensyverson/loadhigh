// The page's sound output: Web Audio, started by a user gesture (browsers
// block it otherwise). Rust renders the samples at `rate` (the device's);
// this plays them through an AudioWorklet, or, if the worklet cannot load
// (an old browser, or a page not served over http), a ScriptProcessorNode
// reading the same Ring on the main thread. It decides nothing about the
// sound itself.
import { Ring } from "./ring.js";

export class SoundOut {
  constructor() {
    this.ctx = null;
    this.gain = null;
    this.port = null; // the worklet's message port, when it loaded
    this.ring = null; // the fallback's buffer, when the worklet did not
    this.muted = false;
    this.how = "";
  }

  /** The device's sample rate, once enabled. */
  get rate() {
    return this.ctx ? this.ctx.sampleRate : 0;
  }

  /** Must be called from a click or key press. */
  async enable() {
    const Context = window.AudioContext || window.webkitAudioContext;
    if (!Context) throw new Error("this browser has no Web Audio");
    this.ctx = new Context({ latencyHint: "interactive" });
    this.gain = this.ctx.createGain();
    this.gain.connect(this.ctx.destination);
    try {
      await this.ctx.audioWorklet.addModule("audio-worklet.js");
      const node = new AudioWorkletNode(this.ctx, "ldh-sound", { outputChannelCount: [2] });
      node.connect(this.gain);
      this.port = node.port;
      this.how = "AudioWorklet";
    } catch (e) {
      this.ring = new Ring();
      const node = this.ctx.createScriptProcessor(2048, 0, 2);
      node.onaudioprocess = (event) =>
        this.ring.pull(event.outputBuffer.getChannelData(0), event.outputBuffer.getChannelData(1));
      node.connect(this.gain);
      this.how = "ScriptProcessor";
    }
    await this.ctx.resume();
  }

  /** Interleaved 16-bit left/right samples from one update. */
  push(pcm) {
    if (this.port) this.port.postMessage(pcm, [pcm.buffer]);
    else if (this.ring) this.ring.push(pcm);
  }

  toggleMute() {
    this.muted = !this.muted;
    this.gain.gain.setTargetAtTime(this.muted ? 0 : 1, this.ctx.currentTime, 0.01);
    return this.muted;
  }
}
