//! WebAssembly boundary. A handful of C-style functions over linear memory, so that no
//! binding generator is needed; `web/engine.js` is the only caller.
//!
//! The module is single threaded and each function borrows the state only while it runs.

use gng_core::{Game, Input};
use gng_render::Frame;
use gng_rom::Rom;
use std::cell::RefCell;

#[derive(Default)]
struct State {
    /// Scratch buffer that JavaScript fills with the ZIP file.
    upload: Vec<u8>,
    message: String,
    events: Vec<u8>,
    game: Option<Game>,
    frame: Frame,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}

/// Reserves `size` bytes for the ZIP file and returns their address.
#[no_mangle]
pub extern "C" fn upload_buffer(size: usize) -> *mut u8 {
    with(|s| {
        s.upload = vec![0; size];
        s.upload.as_mut_ptr()
    })
}

/// Starts a game with the uploaded ZIP. Returns 1, or 0 leaving a message.
#[no_mangle]
pub extern "C" fn load() -> u32 {
    with(|s| {
        let upload = std::mem::take(&mut s.upload);
        match Rom::from_zip(&upload) {
            Ok(rom) => {
                s.game = Some(Game::new(rom));
                1
            }
            Err(e) => {
                s.message = e.to_string();
                0
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn message_ptr() -> *const u8 {
    with(|s| s.message.as_ptr())
}

#[no_mangle]
pub extern "C" fn message_len() -> usize {
    with(|s| s.message.len())
}

/// Advances one frame with the given buttons (see `gng_core::Input`).
/// Returns how many events happened.
#[no_mangle]
pub extern "C" fn step(buttons: u32) -> usize {
    with(|s| {
        let Some(game) = &mut s.game else { return 0 };
        game.step(Input(buttons as u8));
        s.events.clear();
        s.events.extend(game.events().iter().map(|e| *e as u8));
        s.events.len()
    })
}

#[no_mangle]
pub extern "C" fn events_ptr() -> *const u8 {
    with(|s| s.events.as_ptr())
}

/// Draws the current state and returns the address of the RGBA pixels.
#[no_mangle]
pub extern "C" fn draw() -> *const u8 {
    with(|s| {
        if let Some(game) = &s.game {
            s.frame.draw(game);
        }
        s.frame.pixels.as_ptr()
    })
}
