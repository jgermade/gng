// Creates the audio thread (see sound.js) and sends it the sounds of the game.

// The number that stops the song (see gng-web).
const SILENCE = 0xF0;

export async function createAudio(module, zip) {
  const context = new AudioContext();
  await context.audioWorklet.addModule('sound.js');
  const node = new AudioWorkletNode(context, 'gng-sound', {
    numberOfInputs: 0,
    outputChannelCount: [2],
    processorOptions: { module, zip },
  });
  const volume = new GainNode(context, { gain: 1 });
  node.connect(volume).connect(context.destination);

  // Browsers keep sound off until the page is used.
  const wake = () => { if (!suspended) context.resume(); };
  let suspended = false;
  for (const type of ['pointerdown', 'keydown']) addEventListener(type, wake);

  return {
    play(sounds) { if (sounds.length) node.port.postMessage(sounds); },
    /** From 0 to 100. */
    setVolume(percent) { volume.gain.value = percent / 100; },
    silence() { node.port.postMessage([SILENCE]); },
    pause(on) {
      suspended = on;
      if (on) context.suspend(); else context.resume();
    },
  };
}
