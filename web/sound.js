// Runs in the audio thread with its own instance of the engine, so that a slow frame of the
// game never interrupts the sound.

const BLOCK = 128;

class Sound extends AudioWorkletProcessor {
  constructor({ processorOptions: { module, zip } }) {
    super();
    const instance = new WebAssembly.Instance(module, {});
    this.wasm = instance.exports;
    const at = this.wasm.upload_buffer(zip.length);
    new Uint8Array(this.wasm.memory.buffer, at, zip.length).set(zip);
    this.wasm.audio_load(sampleRate);
    this.port.onmessage = ({ data }) => data.forEach((sound) => this.wasm.audio_play(sound));
  }

  process(_, [[left, right]]) {
    const count = left?.length ?? BLOCK;
    const at = this.wasm.audio_render(count);
    const samples = new Float32Array(this.wasm.memory.buffer, at, count * 2);
    left?.set(samples.subarray(0, count));
    right?.set(samples.subarray(count));
    return true;
  }
}

registerProcessor('gng-sound', Sound);
