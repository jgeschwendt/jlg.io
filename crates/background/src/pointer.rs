//! Window-level pointer tracking.
//!
//! The canvas sits under `pointer-events: none`, so winit never sees a cursor on
//! wasm; the position comes from DOM listeners on the window instead.

use bevy::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
mod platform {
    use bevy::prelude::*;

    use super::Pointer;

    #[expect(
        clippy::single_call_fn,
        reason = "the wasm build installs real listeners here"
    )]
    pub const fn listen() {}

    #[expect(clippy::single_call_fn, reason = "registered as a PreUpdate system")]
    pub fn sync(mut moves: MessageReader<'_, '_, CursorMoved>, mut pointer: ResMut<'_, Pointer>) {
        let latest = moves.read().last().map(|event| event.position);

        pointer.active = latest.is_some();
        if let Some(position) = latest {
            pointer.position = position;
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

    use bevy::prelude::*;
    use wasm_bindgen::{JsCast as _, closure::Closure};
    use web_sys::{AddEventListenerOptions, MouseEvent};

    use super::Pointer;

    // wasm is single-threaded, but statics still have to be Sync.
    static DOWN: AtomicBool = AtomicBool::new(false);
    static MOVES: AtomicU32 = AtomicU32::new(0);
    static POINTER_X: AtomicI32 = AtomicI32::new(0);
    static POINTER_Y: AtomicI32 = AtomicI32::new(0);

    #[expect(clippy::single_call_fn, reason = "the native build stubs this out")]
    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };

        let options = AddEventListenerOptions::new();
        // Passive, and no preventDefault anywhere: mobile scrolling must keep working.
        options.set_passive(true);

        let down = Closure::<dyn FnMut(MouseEvent)>::new(|_: MouseEvent| {
            DOWN.store(true, Ordering::Relaxed);
        });
        let moved = Closure::<dyn FnMut(MouseEvent)>::new(|event: MouseEvent| {
            POINTER_X.store(event.client_x(), Ordering::Relaxed);
            POINTER_Y.store(event.client_y(), Ordering::Relaxed);
            MOVES.fetch_add(1, Ordering::Relaxed);
        });
        let up = Closure::<dyn FnMut(MouseEvent)>::new(|_: MouseEvent| {
            DOWN.store(false, Ordering::Relaxed);
        });

        for (event, callback) in [
            ("pointercancel", &up),
            ("pointerdown", &down),
            ("pointermove", &moved),
            ("pointerup", &up),
        ] {
            if let Err(error) = window
                .add_event_listener_with_callback_and_add_event_listener_options(
                    event,
                    callback.as_ref().unchecked_ref(),
                    &options,
                )
            {
                warn!("pointer listener {event} not installed: {error:?}");
            }
        }

        // The listeners outlive this scope; the app owns the canvas for the session.
        down.forget();
        moved.forget();
        up.forget();
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "CSS pixel coordinates are far below 2^24, so the i32 to f32 cast is exact"
    )]
    #[expect(clippy::single_call_fn, reason = "registered as a PreUpdate system")]
    pub fn sync(mut seen: Local<'_, u32>, mut pointer: ResMut<'_, Pointer>) {
        let count = MOVES.load(Ordering::Relaxed);
        let moved = count != *seen;
        *seen = count;

        // Hover alone stirs; a held pointer keeps stirring so touch drags read as motion.
        pointer.active = moved || DOWN.load(Ordering::Relaxed);
        pointer.position = Vec2::new(
            POINTER_X.load(Ordering::Relaxed) as f32,
            POINTER_Y.load(Ordering::Relaxed) as f32,
        );
    }
}

/// Pointer position in logical window pixels, y-down from the top-left.
#[derive(Default, Resource)]
pub struct Pointer {
    pub active: bool,
    pub position: Vec2,
}

pub struct PointerPlugin;

impl Plugin for PointerPlugin {
    fn build(&self, app: &mut App) {
        platform::listen();
        app.init_resource::<Pointer>()
            .add_systems(PreUpdate, platform::sync);
    }
}
