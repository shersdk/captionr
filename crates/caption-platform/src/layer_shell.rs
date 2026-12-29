//! Minimal, version-independent bindings to `libgtk-layer-shell`.
//!
//! Tauri 2.13 uses gtk-rs 0.19, while the currently published gtk-layer-shell
//! wrapper still targets gtk-rs 0.18. We intentionally call the small stable C
//! ABI with raw `GtkWindow*` pointers so the overlay can use Tauri's own GTK
//! window without duplicating the GTK stack.

use std::ffi::{c_int, c_void};

/// `GtkLayerShellLayer` values from `gtk-layer-shell.h`.
pub const LAYER_BACKGROUND: c_int = 0;
pub const LAYER_BOTTOM: c_int = 1;
pub const LAYER_TOP: c_int = 2;
pub const LAYER_OVERLAY: c_int = 3;

/// `GtkLayerShellEdge` values from `gtk-layer-shell.h`.
pub const EDGE_LEFT: c_int = 0;
pub const EDGE_RIGHT: c_int = 1;
pub const EDGE_TOP: c_int = 2;
pub const EDGE_BOTTOM: c_int = 3;

/// `GtkLayerShellKeyboardMode` values from `gtk-layer-shell.h`.
pub const KEYBOARD_NONE: c_int = 0;
pub const KEYBOARD_EXCLUSIVE: c_int = 1;
pub const KEYBOARD_ON_DEMAND: c_int = 2;

#[link(name = "gtk-layer-shell")]
unsafe extern "C" {
    fn gtk_layer_is_supported() -> c_int;
    fn gtk_layer_init_for_window(window: *mut c_void);
    fn gtk_layer_set_layer(window: *mut c_void, layer: c_int);
    fn gtk_layer_set_anchor(window: *mut c_void, edge: c_int, anchor_to_edge: c_int);
    fn gtk_layer_set_margin(window: *mut c_void, edge: c_int, margin: c_int);
    fn gtk_layer_set_exclusive_zone(window: *mut c_void, exclusive_zone: c_int);
    fn gtk_layer_set_keyboard_mode(window: *mut c_void, mode: c_int);
    fn gtk_layer_set_monitor(window: *mut c_void, monitor: *mut c_void);
}

/// True when the compositor implements `zwlr_layer_shell_v1`.
///
/// The C call can do one Wayland roundtrip the first time it runs. Call it on
/// the GTK main thread after the display is connected.
pub fn is_supported() -> bool {
    // SAFETY: no pointers cross the boundary; the function only probes the
    // current Wayland display.
    unsafe { gtk_layer_is_supported() != 0 }
}

/// Convert an existing GTK window into a layer-shell surface.
///
/// Must be called before the GTK window is realized/mapped. Calling it after
/// realization is a no-op in libgtk-layer-shell and leaves a normal toplevel.
///
/// # Safety
/// `window` must be a live `GtkWindow*` on the GTK main thread.
pub unsafe fn init_for_window(window: *mut c_void) {
    unsafe { gtk_layer_init_for_window(window) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*`.
pub unsafe fn set_layer(window: *mut c_void, layer: c_int) {
    unsafe { gtk_layer_set_layer(window, layer) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*`.
pub unsafe fn set_anchor(window: *mut c_void, edge: c_int, anchor: bool) {
    unsafe { gtk_layer_set_anchor(window, edge, c_int::from(anchor)) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*`.
pub unsafe fn set_margin(window: *mut c_void, edge: c_int, margin: i32) {
    unsafe { gtk_layer_set_margin(window, edge, margin) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*`.
pub unsafe fn set_exclusive_zone(window: *mut c_void, zone: i32) {
    unsafe { gtk_layer_set_exclusive_zone(window, zone) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*`.
pub unsafe fn set_keyboard_mode(window: *mut c_void, mode: c_int) {
    unsafe { gtk_layer_set_keyboard_mode(window, mode) }
}

/// # Safety
/// `window` must be a valid layer-shell `GtkWindow*` and `monitor` a live
/// `GdkMonitor*` on the same display.
pub unsafe fn set_monitor(window: *mut c_void, monitor: *mut c_void) {
    unsafe { gtk_layer_set_monitor(window, monitor) }
}
