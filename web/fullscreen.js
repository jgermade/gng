// On a device used with fingers, the game fills the screen while it is held sideways.

const root = document.documentElement;
const fingers = matchMedia('(pointer: coarse)');
const sideways = matchMedia('(orientation: landscape)');

/** Whether the page left the full screen by itself, because the device was turned upright. */
let turned = false;
/** The player left it: it does not come back until the device is turned again. */
let refused = false;

/** `isWanted()` tells whether there is a game to show. */
export function followOrientation(isWanted) {
  if (!document.fullscreenEnabled) return;
  const enter = () => {
    if (!fingers.matches || !sideways.matches || refused || document.fullscreenElement || !isWanted()) return;
    // Browsers that do not take a turn as a reason will do it with the next touch.
    root.requestFullscreen({ navigationUI: 'hide' }).catch(() => {});
  };
  const turn = () => {
    refused = false;
    if (sideways.matches) enter();
    else if (fingers.matches && document.fullscreenElement) {
      turned = true;
      document.exitFullscreen().catch(() => { turned = false; });
    }
  };
  sideways.addEventListener('change', turn);
  screen.orientation?.addEventListener('change', enter);
  addEventListener('pointerup', enter);
  addEventListener('click', enter);
}

/** To call when the full screen ends. Returns whether it was the player who left it. */
export function leftByPlayer() {
  const byPlayer = !turned;
  turned = false;
  refused = byPlayer;
  return byPlayer;
}
