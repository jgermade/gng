// The language of the page: the one of the program around, or else the one of the browser. The
// texts are written in English where they are used, and that is also their key here.

import { host } from './host.js';

export const SPANISH = {
  // Start page
  "Ghouls'n Ghosts, new engine": "Ghouls'n Ghosts, motor nuevo",
  'This engine contains no game data. Load the': 'Este motor no contiene datos del juego. Carga el set',
  'ROM set, a ZIP file that you own, and it takes graphics and maps from it. The file never leaves this device.':
    'de ROMs, un archivo ZIP que sea tuyo, y de ahí saca los gráficos y los mapas. El archivo nunca sale de este dispositivo.',
  'Choose ROM file': 'Elegir archivo de la ROM',
  'You can also drop the file anywhere on this page.': 'También puedes soltar el archivo en cualquier parte de esta página.',
  'Arrows move, X throws, Z or Space jumps and Enter starts. With the gold armor, hold and release the throw button for magic. Escape opens the menu, where the keys can be changed. A gamepad works too.':
    'Las flechas mueven, X lanza, Z o Espacio salta y Enter empieza. Con la armadura dorada, mantén y suelta el botón de lanzar para usar la magia. Escape abre el menú, donde se pueden cambiar las teclas. También funciona un mando.',
  'Reading the ROM…': 'Leyendo la ROM…',
  'the file is not a readable ZIP archive': 'el archivo no es un ZIP que se pueda leer',
  "file {name} is missing: this is not the 'ghouls' ROM set": 'falta el archivo {name}: este no es el set de ROMs «ghouls»',
  'file {name} has the wrong checksum': 'el archivo {name} no es el correcto: su suma de control no coincide',
  // Over the game
  'Game screen': 'Pantalla del juego',
  'Pause and open the menu': 'Pausar y abrir el menú',
  Up: 'Arriba', Down: 'Abajo', Left: 'Izquierda', Right: 'Derecha', Throw: 'Lanzar', Jump: 'Saltar', Start: 'Start',
  'Size and place of the buttons': 'Tamaño y posición de los botones',
  'Drag each control. The last one takes this size:': 'Arrastra cada control. El último toma este tamaño:',
  Size: 'Tamaño', Default: 'Original', Done: 'Listo',
  // Menu
  Pause: 'Pausa',
  'Go on playing': 'Seguir jugando',
  'Start again': 'Empezar de nuevo',
  'Back to the title. This game is lost.': 'Vuelve al título. Esta partida se pierde.',
  Leave: 'Salir',
  'The game waits where you left it.': 'La partida te espera donde la dejaste.',
  Cancel: 'Cancelar', Change: 'Cambiar', Choose: 'Elegir', Play: 'Jugar', Back: 'Volver',
  'Title screen': 'Pantalla de título',
  'See the picture': 'Ver la imagen',
  // Saved games
  'Saved games': 'Partidas guardadas',
  'Load game': 'Cargar partida',
  'Slot {slot}': 'Ranura {slot}',
  'Stage {stage}': 'Fase {stage}',
  Empty: 'Vacía', Lives: 'Vidas', Points: 'Puntos', Load: 'Cargar', Save: 'Guardar', Delete: 'Borrar', Continue: 'Continuar',
  'Goes on where you left it: stage {stage}, {when}.': 'Sigue donde lo dejaste: fase {stage}, {when}.',
  'Goes back to what you saved in slot {slot}.': 'Vuelve a lo que guardaste en la ranura {slot}.',
  'The current game is lost if it is not saved.': 'La partida actual se pierde si no la has guardado.',
  'Saves the game in slot {slot}.': 'Guarda la partida en la ranura {slot}.',
  'Takes the place of slot {slot}.': 'Sustituye a la de la ranura {slot}.',
  'Deletes slot {slot}.': 'Borra la ranura {slot}.',
  'Delete slot {slot}': 'Borrar la ranura {slot}',
  'Delete slot {slot}?': '¿Borrar la ranura {slot}?',
  'This cannot be undone.': 'No se puede deshacer.',
  'Deleted.': 'Borrada.',
  'Save in slot {slot}?': '¿Guardar en la ranura {slot}?',
  'The game of stage {stage} that is there is lost.': 'Se pierde la partida de la fase {stage} que hay ahí.',
  'Saved in slot {slot}.': 'Guardada en la ranura {slot}.',
  'There is no game to save now.': 'Ahora no hay ninguna partida que guardar.',
  'This game cannot be loaded.': 'Esta partida no se puede cargar.',
  // Picture and sound
  'Picture and sound': 'Imagen y sonido',
  Shape: 'Forma', 'Square pixels': 'Píxeles cuadrados',
  'The original monitor stretched the picture to 4:3.': 'El monitor original estiraba la imagen a 4:3.',
  Widescreen: 'Pantalla ancha', Auto: 'Auto', Off: 'No', On: 'Sí',
  'Shows more of the stage at the sides, as much as the window has. Enemies come from further away.':
    'Muestra más fase a los lados, hasta llenar la ventana. Los enemigos vienen de más lejos.',
  'Soft edges': 'Bordes suaves',
  'Rounds the steps of each outline, without blurring it. Bright does not darken it.':
    'Redondea los escalones de cada contorno, sin desenfocarlo. Luminosos no lo oscurece.',
  Bright: 'Luminosos',
  Pixels: 'Píxeles', Sharp: 'Nítidos', Soft: 'Suaves',
  'How the pixels grow to fill the window.': 'Cómo crecen los píxeles para llenar la ventana.',
  'Full screen': 'Pantalla completa',
  Volume: 'Volumen',
  // Mods
  Mods: 'Mods',
  'Fix original bugs': 'Arreglar fallos del original',
  'Corrects faults of the arcade game: a prize that never appears, insects out of the screen, pots that float, and reapers in front of the graves.':
    'Corrige fallos de la recreativa: un premio que nunca sale, moscas fuera de la pantalla, vasijas que flotan y brujas por delante de las tumbas.',
  // Controls
  Controls: 'Controles',
  'Drag them where you want, and choose their size.': 'Arrástralos donde quieras y elige su tamaño.',
  'Default keys': 'Teclas originales',
  'press a key': 'pulsa una tecla',
  'Press the new key.': 'Pulsa la tecla nueva.',
  'Gamepad: A jumps, X or B throws, Start opens this menu.': 'Mando: A salta, X o B lanza y Start abre este menú.',
  'Left Ctrl': 'Ctrl izq.', 'Right Ctrl': 'Ctrl der.', 'Left Shift': 'Mayús izq.', 'Right Shift': 'Mayús der.',
  Space: 'Espacio', Del: 'Supr',
  // ROM set
  'ROM set': 'Set de ROMs',
  'Choose another file': 'Elegir otro archivo',
  'The ZIP file of the ghouls set.': 'El archivo ZIP del set ghouls.',
  'Remove it from this browser': 'Quitarlo de este navegador',
  'You will have to choose it again to play.': 'Tendrás que elegirlo otra vez para jugar.',
};

/** Of all that are wanted, in order, the first one that there is. */
export const language = (host?.language ? [host.language] : navigator.languages ?? [])
  .map((name) => name?.slice(0, 2).toLowerCase()).find((name) => name === 'es' || name === 'en') ?? 'en';

/** A text in the language of the page, with the values of its `{names}`. */
export function t(text, values = {}) {
  const found = language === 'es' ? SPANISH[text] ?? text : text;
  return found.replace(/\{(\w+)\}/g, (all, name) => values[name] ?? all);
}

const NAMED = [
  [/^file (.+) is missing: this is not the 'ghouls' ROM set$/, "file {name} is missing: this is not the 'ghouls' ROM set"],
  [/^file (.+) has the wrong checksum$/, 'file {name} has the wrong checksum'],
];

/** What the engine says about a file, that comes in English and with its values. */
export function translateError(message) {
  for (const [form, text] of NAMED) {
    const name = form.exec(message)?.[1];
    if (name) return t(text, { name });
  }
  return t(message);
}

/** Calls `change` with each text that a person reads or hears in a document, to take what it returns. */
export function eachText(page, change) {
  const walker = page.createTreeWalker(page.documentElement, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    const text = node.data.trim().replace(/\s+/g, ' ');
    // Signs, numbers and names of files are the same in all of them.
    if (!/[a-z]{2}/i.test(text) || node.parentElement.closest('style, script, code')) continue;
    const [before, after] = [/^\s*/.exec(node.data)[0], /\s*$/.exec(node.data)[0]];
    node.data = (before && ' ') + change(text) + (after && ' ');
  }
  for (const name of ['aria-label', 'data-note', 'data-title']) {
    for (const element of page.querySelectorAll(`[${name}]`)) {
      const text = element.getAttribute(name);
      if (text) element.setAttribute(name, change(text));
    }
  }
}

export function translatePage() {
  document.documentElement.lang = language;
  eachText(document, (text) => t(text));
}
