//! Minimal X11 desktop-window host for Linux wallpaper rendering.
//!
//! This backend is intentionally limited to X11 sessions. Wayland desktop wallpaper placement
//! is compositor/desktop-environment specific and is not emulated through XWayland.

use std::ffi::{CString, c_char, c_int, c_long, c_uchar, c_uint, c_ulong, c_void};
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::OnceLock;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle, XlibDisplayHandle, XlibWindowHandle,
};

type Display = c_void;
type Window = c_ulong;
type Atom = c_ulong;
type Visual = c_void;

const PROP_MODE_REPLACE: c_int = 0;
const XA_ATOM: Atom = 4;
const EXPOSURE_MASK: c_long = 1 << 15;
const STRUCTURE_NOTIFY_MASK: c_long = 1 << 17;
const DESTROY_NOTIFY: c_int = 17;

#[repr(C)]
union XEvent {
    type_: c_int,
    pad: [c_long; 24],
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XInitThreads() -> c_int;
    fn XOpenDisplay(display_name: *const c_char) -> *mut Display;
    fn XCloseDisplay(display: *mut Display) -> c_int;
    fn XScreenCount(display: *mut Display) -> c_int;
    fn XScreenOfDisplay(display: *mut Display, screen: c_int) -> *mut c_void;
    fn XRootWindowOfScreen(screen: *mut c_void) -> Window;
    fn XWidthOfScreen(screen: *mut c_void) -> c_int;
    fn XHeightOfScreen(screen: *mut c_void) -> c_int;
    fn XDefaultVisualOfScreen(screen: *mut c_void) -> *mut Visual;
    fn XVisualIDFromVisual(visual: *mut Visual) -> c_ulong;
    fn XCreateSimpleWindow(
        display: *mut Display,
        parent: Window,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> Window;
    fn XStoreName(display: *mut Display, window: Window, name: *const c_char) -> c_int;
    fn XInternAtom(display: *mut Display, name: *const c_char, only_if_exists: c_int) -> Atom;
    fn XChangeProperty(
        display: *mut Display,
        window: Window,
        property: Atom,
        property_type: Atom,
        format: c_int,
        mode: c_int,
        data: *const c_uchar,
        element_count: c_int,
    ) -> c_int;
    fn XSelectInput(display: *mut Display, window: Window, event_mask: c_long) -> c_int;
    fn XMapWindow(display: *mut Display, window: Window) -> c_int;
    fn XLowerWindow(display: *mut Display, window: Window) -> c_int;
    fn XUnmapWindow(display: *mut Display, window: Window) -> c_int;
    fn XFlush(display: *mut Display) -> c_int;
    fn XPending(display: *mut Display) -> c_int;
    fn XNextEvent(display: *mut Display, event: *mut XEvent) -> c_int;
    fn XDestroyWindow(display: *mut Display, window: Window) -> c_int;
}

static X11_THREADS_INITIALIZED: OnceLock<bool> = OnceLock::new();

/// Full virtual X11 screen dimensions in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct X11ScreenSize {
    /// Width of the X11 root screen.
    pub width: u32,
    /// Height of the X11 root screen.
    pub height: u32,
}

/// A single X11 window advertised to the window manager as a desktop wallpaper surface.
///
/// The window spans the X11 root screen and requests EWMH desktop/below/skip-taskbar hints.
/// Actual placement is controlled by the window manager; this is supported on X11 desktop
/// environments that honor `_NET_WM_WINDOW_TYPE_DESKTOP`. It is not a Wayland implementation.
pub struct X11DesktopWindow {
    display: NonNull<Display>,
    window: Window,
    screen: c_int,
    visual_id: c_ulong,
    size: X11ScreenSize,
    raw_window: RawWindowHandle,
    raw_display: RawDisplayHandle,
    visible: bool,
    _not_send_or_sync: PhantomData<Rc<()>>,
}

impl std::fmt::Debug for X11DesktopWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("X11DesktopWindow")
            .field("window", &self.window)
            .field("screen", &self.screen)
            .field("size", &self.size)
            .field("visible", &self.visible)
            .finish()
    }
}

impl X11DesktopWindow {
    /// Opens the current X11 display and creates a hidden desktop-type window spanning its root.
    ///
    /// The caller should create a `wgpu::Surface` from this object before calling `show()`.
    /// Wayland sessions are rejected explicitly instead of creating a normal XWayland window
    /// that would not reliably sit behind the desktop icons.
    pub fn new() -> Result<Self, String> {
        if std::env::var("XDG_SESSION_TYPE")
            .is_ok_and(|session| session.eq_ignore_ascii_case("wayland"))
        {
            return Err(
                "Framefork's Linux desktop host currently supports X11 sessions only; Wayland desktop wallpaper integration is not implemented yet"
                    .to_string(),
            );
        }

        let threads_ready = *X11_THREADS_INITIALIZED.get_or_init(|| {
            // SAFETY: XInitThreads is called once before this module opens an X11 display.
            unsafe { XInitThreads() != 0 }
        });
        if !threads_ready {
            return Err(
                "XInitThreads failed; cannot safely initialize the X11 desktop host".into(),
            );
        }

        // SAFETY: A null display name asks Xlib to use the current DISPLAY environment variable.
        let display = NonNull::new(unsafe { XOpenDisplay(std::ptr::null()) })
            .ok_or_else(|| "could not connect to the X11 display (is DISPLAY set?)".to_string())?;

        // XDefaultScreen is a macro in Xlib's headers rather than an exported function.
        // DISPLAY's optional ".screen" suffix identifies the selected screen; X11 defaults to zero.
        let screen = std::env::var("DISPLAY")
            .ok()
            .and_then(|value| {
                value
                    .rsplit_once('.')
                    .and_then(|(_, suffix)| suffix.parse::<c_int>().ok())
            })
            .unwrap_or(0);
        // SAFETY: XScreenCount and XScreenOfDisplay query the live display connection.
        let screen_count = unsafe { XScreenCount(display.as_ptr()) };
        if screen < 0 || screen >= screen_count {
            // SAFETY: display is owned by this constructor and no window exists yet.
            unsafe { XCloseDisplay(display.as_ptr()) };
            return Err("DISPLAY selects an unavailable X11 screen".into());
        }
        // SAFETY: screen lies in the range reported by XScreenCount for this display.
        let screen_ptr = unsafe { XScreenOfDisplay(display.as_ptr(), screen) };
        if screen_ptr.is_null() {
            // SAFETY: display is owned by this constructor and no window exists yet.
            unsafe { XCloseDisplay(display.as_ptr()) };
            return Err("XScreenOfDisplay returned a null screen".into());
        }
        // SAFETY: These queries use the valid Xlib screen returned above.
        let root = unsafe { XRootWindowOfScreen(screen_ptr) };
        // SAFETY: These queries use the valid Xlib screen returned above.
        let width = unsafe { XWidthOfScreen(screen_ptr) };
        // SAFETY: These queries use the valid Xlib screen returned above.
        let height = unsafe { XHeightOfScreen(screen_ptr) };
        if width <= 0 || height <= 0 {
            // SAFETY: display is owned by this constructor and no window has been created.
            unsafe { XCloseDisplay(display.as_ptr()) };
            return Err("X11 reported an invalid root-screen size".into());
        }

        // SAFETY: XDefaultVisualOfScreen returns the default visual for this valid Xlib screen.
        let visual = unsafe { XDefaultVisualOfScreen(screen_ptr) };
        if visual.is_null() {
            // SAFETY: display is owned by this constructor and no window has been created.
            unsafe { XCloseDisplay(display.as_ptr()) };
            return Err("X11 did not provide a default visual".into());
        }
        // SAFETY: visual is the valid default visual returned above.
        let visual_id = unsafe { XVisualIDFromVisual(visual) };

        // Create the window unmapped so EWMH desktop properties can be installed before it appears.
        // SAFETY: root belongs to display; dimensions are positive and fit in c_uint.
        let window = unsafe {
            XCreateSimpleWindow(
                display.as_ptr(),
                root,
                0,
                0,
                width as c_uint,
                height as c_uint,
                0,
                0,
                0,
            )
        };
        if window == 0 {
            // SAFETY: display is owned by this constructor; XCreateSimpleWindow returned no window.
            unsafe { XCloseDisplay(display.as_ptr()) };
            return Err("XCreateSimpleWindow failed".into());
        }

        let title = CString::new("Framefork Wallpaper").expect("static title contains no NUL");
        // SAFETY: title is a valid NUL-terminated string and window belongs to display.
        unsafe { XStoreName(display.as_ptr(), window, title.as_ptr()) };

        if let Err(err) = install_desktop_hints(display.as_ptr(), window) {
            // SAFETY: window and display were created by this constructor and are not yet exposed.
            unsafe {
                XDestroyWindow(display.as_ptr(), window);
                XCloseDisplay(display.as_ptr());
            }
            return Err(err);
        }

        // SAFETY: The event mask is a valid combination for the newly created window.
        unsafe {
            XSelectInput(
                display.as_ptr(),
                window,
                EXPOSURE_MASK | STRUCTURE_NOTIFY_MASK,
            );
            XFlush(display.as_ptr());
        }

        let xlib_display = XlibDisplayHandle::new(Some(display), screen);
        let mut xlib_window = XlibWindowHandle::new(window);
        xlib_window.visual_id = visual_id;

        Ok(Self {
            display,
            window,
            screen,
            visual_id,
            size: X11ScreenSize {
                width: width as u32,
                height: height as u32,
            },
            raw_window: RawWindowHandle::Xlib(xlib_window),
            raw_display: RawDisplayHandle::Xlib(xlib_display),
            visible: false,
            _not_send_or_sync: PhantomData,
        })
    }

    /// The X11 window resource ID, useful for diagnostics and desktop-manager integration.
    #[must_use]
    pub const fn window_id(&self) -> u64 {
        self.window as u64
    }

    /// Root-screen size covered by this wallpaper window.
    #[must_use]
    pub const fn size(&self) -> X11ScreenSize {
        self.size
    }

    /// Makes the desktop window visible and lowers it beneath normal application windows.
    pub fn show(&mut self) {
        if self.visible {
            return;
        }
        // SAFETY: self owns a live X11 display connection and window.
        unsafe {
            XMapWindow(self.display.as_ptr(), self.window);
            XLowerWindow(self.display.as_ptr(), self.window);
            XFlush(self.display.as_ptr());
        }
        self.visible = true;
    }

    /// Hides the desktop window without destroying its GPU-compatible native handle.
    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        // SAFETY: self owns a live X11 display connection and window.
        unsafe {
            XUnmapWindow(self.display.as_ptr(), self.window);
            XFlush(self.display.as_ptr());
        }
        self.visible = false;
    }

    /// Drains pending X11 events and returns `true` if the server destroyed this window.
    pub fn poll_events(&mut self) -> bool {
        let mut destroyed = false;
        loop {
            // SAFETY: display is a live connection owned by self; XPending is non-blocking.
            if unsafe { XPending(self.display.as_ptr()) } <= 0 {
                break;
            }
            let mut event = XEvent { pad: [0; 24] };
            // SAFETY: event has the Xlib-required storage size/alignment and display is live.
            unsafe { XNextEvent(self.display.as_ptr(), &mut event) };
            // SAFETY: All XEvent variants begin with the event type as their first c_int field.
            if unsafe { event.type_ } == DESTROY_NOTIFY {
                destroyed = true;
            }
        }
        destroyed
    }

    /// Whether the X11 desktop surface is currently mapped.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// X11 screen index associated with this native window.
    #[must_use]
    pub const fn screen(&self) -> i32 {
        self.screen
    }

    /// X11 visual identifier used to construct the raw window handle.
    #[must_use]
    pub const fn visual_id(&self) -> u64 {
        self.visual_id as u64
    }
}

impl HasWindowHandle for X11DesktopWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: raw_window refers to this owned live X11 window and is stored in self.
        // SAFETY: The raw X11 window is owned by self and remains live for this borrow.
        Ok(unsafe { WindowHandle::borrow_raw(self.raw_window) })
    }
}

impl HasDisplayHandle for X11DesktopWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: raw_display refers to this owned live X11 display connection and is stored in self.
        // SAFETY: The raw X11 display connection is owned by self and remains live for this borrow.
        Ok(unsafe { DisplayHandle::borrow_raw(self.raw_display) })
    }
}

impl Drop for X11DesktopWindow {
    fn drop(&mut self) {
        // SAFETY: The window and display are each owned by self and are destroyed exactly once.
        unsafe {
            XDestroyWindow(self.display.as_ptr(), self.window);
            XFlush(self.display.as_ptr());
            XCloseDisplay(self.display.as_ptr());
        }
    }
}

fn install_desktop_hints(display: *mut Display, window: Window) -> Result<(), String> {
    let desktop_type = intern_atom(display, "_NET_WM_WINDOW_TYPE_DESKTOP")?;
    let window_type = intern_atom(display, "_NET_WM_WINDOW_TYPE")?;
    let state_below = intern_atom(display, "_NET_WM_STATE_BELOW")?;
    let state_skip_taskbar = intern_atom(display, "_NET_WM_STATE_SKIP_TASKBAR")?;
    let state_skip_pager = intern_atom(display, "_NET_WM_STATE_SKIP_PAGER")?;
    let state_property = intern_atom(display, "_NET_WM_STATE")?;

    change_atom_property(display, window, window_type, &[desktop_type])?;
    change_atom_property(
        display,
        window,
        state_property,
        &[state_below, state_skip_taskbar, state_skip_pager],
    )
}

fn intern_atom(display: *mut Display, name: &str) -> Result<Atom, String> {
    let name =
        CString::new(name).map_err(|_| "X11 atom name contains an interior NUL".to_string())?;
    // SAFETY: name is NUL-terminated and display is a live X11 connection.
    let atom = unsafe { XInternAtom(display, name.as_ptr(), 0) };
    if atom == 0 {
        Err("XInternAtom returned an invalid atom".into())
    } else {
        Ok(atom)
    }
}

fn change_atom_property(
    display: *mut Display,
    window: Window,
    property: Atom,
    atoms: &[Atom],
) -> Result<(), String> {
    // Xlib's format-32 property API consumes an array of native unsigned longs.
    // SAFETY: atoms is a live, correctly aligned Atom array for the duration of this call.
    let status = unsafe {
        XChangeProperty(
            display,
            window,
            property,
            XA_ATOM,
            32,
            PROP_MODE_REPLACE,
            atoms.as_ptr().cast::<c_uchar>(),
            atoms.len() as c_int,
        )
    };
    if status == 0 {
        Err("XChangeProperty failed while setting desktop window hints".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_x11_desktop_surface_and_raw_handles() {
        let mut window =
            X11DesktopWindow::new().expect("X11 display should be available in Xvfb CI");
        assert!(window.size().width > 0);
        assert!(window.size().height > 0);
        assert!(matches!(
            window.window_handle().unwrap().as_raw(),
            RawWindowHandle::Xlib(_)
        ));
        assert!(matches!(
            window.display_handle().unwrap().as_raw(),
            RawDisplayHandle::Xlib(_)
        ));

        window.show();
        assert!(window.is_visible());
        assert!(!window.poll_events());
        window.hide();
        assert!(!window.is_visible());
    }
}
