//! Opening a downloaded file needs a launch result to offer Reveal on failure.
use std::path::Path;

#[cfg(target_os = "windows")]
pub fn open_file(path: &Path) -> bool {
    use windows::{
        Win32::{
            System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWDEFAULT},
        },
        core::{HSTRING, w},
    };
    // Called on a background worker. Shell extensions can require COM; balance
    // only our successful initialization, preserving any existing apartment.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWDEFAULT,
        );
        if initialized {
            CoUninitialize();
        }
        result.0 as isize > 32
    }
}

#[cfg(not(target_os = "windows"))]
pub fn open_file(path: &Path) -> bool {
    std::process::Command::new("open")
        .arg(path)
        .status()
        .is_ok_and(|status| status.success())
}

/// Shifts a native window horizontally so a pane can expand on screen.
///
/// `dx` is in logical pixels and positive moves right. Returns whether the
/// platform applied the move; callers keep the window inside its display when
/// it cannot.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
pub fn move_window_by_x(window: &gpui_kit::Window, dx: f32) -> bool {
    use cocoa::{
        appkit::NSWindow,
        base::{YES, id},
    };
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    if dx.abs() < 0.5 {
        return true;
    }
    let Ok(handle) = <gpui_kit::Window as HasWindowHandle>::window_handle(window) else {
        return false;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return false;
    };
    // SAFETY: The handle came from a live GPUI window. Resolve the NSWindow and
    // retain it for the deferred block.
    let ns_window = unsafe {
        let view = appkit.ns_view.as_ptr() as id;
        let ns_window: id = msg_send![view, window];
        if ns_window.is_null() {
            return false;
        }
        let _: id = msg_send![ns_window, retain];
        ns_window as usize
    };
    // AppKit reports the resulting move synchronously. GPUI holds a mutable App
    // borrow while running frame callbacks, so move after this callback returns
    // to avoid re-entering the app.
    dispatch::Queue::main().exec_async(move || {
        // SAFETY: The window was retained for this block and AppKit calls are on
        // the main thread.
        unsafe {
            let ns_window = ns_window as id;
            let mut frame = NSWindow::frame(ns_window);
            frame.origin.x += f64::from(dx);
            NSWindow::setFrame_display_(ns_window, frame, YES);
            let _: () = msg_send![ns_window, release];
        }
    });
    true
}

#[cfg(not(target_os = "macos"))]
pub fn move_window_by_x(_window: &gpui_kit::Window, _dx: f32) -> bool {
    false
}

/// Takes a window off screen without closing it or hiding the app, so zBase's
/// other windows (the menu bar panel) can still appear on their own.
/// Activating the window shows it again.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
pub fn hide_window(window: &gpui_kit::Window) {
    use cocoa::base::{id, nil};
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = <gpui_kit::Window as HasWindowHandle>::window_handle(window) else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    // SAFETY: The handle came from a live GPUI window. Resolve the NSWindow and
    // retain it for the deferred block.
    let ns_window = unsafe {
        let view = appkit.ns_view.as_ptr() as id;
        let ns_window: id = msg_send![view, window];
        if ns_window.is_null() {
            return;
        }
        let _: id = msg_send![ns_window, retain];
        ns_window as usize
    };
    // Ordering out reports focus changes synchronously; do it after this
    // callback returns so they don't re-enter GPUI's App borrow.
    dispatch::Queue::main().exec_async(move || {
        // SAFETY: The window was retained for this block and AppKit calls are on
        // the main thread.
        unsafe {
            let ns_window = ns_window as id;
            let _: () = msg_send![ns_window, orderOut: nil];
            let _: () = msg_send![ns_window, release];
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn hide_window(_window: &gpui_kit::Window) {}

/// What the main window's list should show behind its tint: nothing (the
/// window is solid), or macOS's own sidebar material in light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMaterial {
    Off,
    Sidebar { dark: bool },
}

impl ListMaterial {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn code(self) -> u8 {
        match self {
            ListMaterial::Off => 0,
            ListMaterial::Sidebar { dark: false } => 1,
            ListMaterial::Sidebar { dark: true } => 2,
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn from_code(code: u8) -> Self {
        match code {
            1 => ListMaterial::Sidebar { dark: false },
            2 => ListMaterial::Sidebar { dark: true },
            _ => ListMaterial::Off,
        }
    }

    /// The identifier the material's view carries, so each window's own view
    /// says what it shows.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn identifier(self) -> Option<&'static str> {
        match self {
            ListMaterial::Off => None,
            ListMaterial::Sidebar { dark: false } => Some("slackbase.list-material.light"),
            ListMaterial::Sidebar { dark: true } => Some("slackbase.list-material.dark"),
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LIST_MATERIAL_PREFIX: &str = "slackbase.list-material.";

/// The material the app last asked for. Theme and Reduce transparency are
/// app-wide, so every main window asks for the same one; a deferred change
/// applies this latest request, not the one that queued it, so a request
/// reversed before it ran cannot leave a stale material behind.
#[cfg(target_os = "macos")]
static LIST_MATERIAL_REQUESTED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The window's material views (normally none or one) and their identifiers.
///
/// # Safety
/// `content` is a live NSView; call on the main thread.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
unsafe fn find_list_material(content: cocoa::base::id) -> Vec<(cocoa::base::id, String)> {
    use cocoa::base::id;
    use objc::{msg_send, sel, sel_impl};
    let mut found = Vec::new();
    unsafe {
        let subviews: id = msg_send![content, subviews];
        if subviews.is_null() {
            return found;
        }
        let count: usize = msg_send![subviews, count];
        for index in 0..count {
            let view: id = msg_send![subviews, objectAtIndex: index];
            let identifier: id = msg_send![view, identifier];
            if identifier.is_null() {
                continue;
            }
            let utf8: *const std::os::raw::c_char = msg_send![identifier, UTF8String];
            if utf8.is_null() {
                continue;
            }
            let text = std::ffi::CStr::from_ptr(utf8).to_string_lossy();
            if text.starts_with(LIST_MATERIAL_PREFIX) {
                found.push((view, text.into_owned()));
            }
        }
    }
    found
}

/// The window's content view, which GPUI draws into.
///
/// # Safety
/// Call on the main thread with a live GPUI window.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
unsafe fn ns_window_of(window: &gpui_kit::Window) -> Option<cocoa::base::id> {
    use cocoa::base::id;
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = <gpui_kit::Window as HasWindowHandle>::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    unsafe {
        let view = appkit.ns_view.as_ptr() as id;
        let ns_window: id = msg_send![view, window];
        (!ns_window.is_null()).then_some(ns_window)
    }
}

/// Slackbase (owner, 8 December 2026): the see-through list shows macOS's own
/// sidebar material (the vibrancy Finder and Mail use), not a plain blur.
/// Puts an NSVisualEffectView with the Sidebar material behind this window's
/// content, in the app's own light or dark (which may differ from the Mac's),
/// or takes it away. The view belongs to the window (it goes when the window
/// goes) and its identifier records what it shows, so a reopened or second
/// window gets its own, and a failed attempt is retried on the next frame.
/// Cheap to call on every frame: it changes the window only when the material
/// differs. The window must be transparent for it to show.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
pub fn set_list_material(window: &gpui_kit::Window, material: ListMaterial) {
    use cocoa::base::id;
    use objc::{msg_send, sel, sel_impl};

    LIST_MATERIAL_REQUESTED.store(material.code(), std::sync::atomic::Ordering::Relaxed);
    // SAFETY: Render runs on the main thread with a live window; this only
    // reads the view tree, which calls nothing back into GPUI.
    let ns_window = unsafe {
        let Some(ns_window) = ns_window_of(window) else {
            return;
        };
        let content: id = msg_send![ns_window, contentView];
        if content.is_null() {
            return;
        }
        let shown = find_list_material(content);
        let settled = match (shown.as_slice(), material.identifier()) {
            ([], None) => true,
            ([(_, identifier)], Some(wanted)) => identifier == wanted,
            _ => false,
        };
        if settled {
            return;
        }
        let _: id = msg_send![ns_window, retain];
        ns_window as usize
    };
    // Adding a view lays the window out; do it after this frame so AppKit's
    // callbacks don't re-enter GPUI's App borrow.
    dispatch::Queue::main().exec_async(move || {
        // SAFETY: The window was retained for this block, and AppKit calls are
        // on the main thread.
        unsafe {
            let ns_window = ns_window as id;
            let latest = ListMaterial::from_code(
                LIST_MATERIAL_REQUESTED.load(std::sync::atomic::Ordering::Relaxed),
            );
            apply_list_material(ns_window, latest);
            let _: () = msg_send![ns_window, release];
        }
    });
}

/// Brings the window's material view in line with `material`. Looks again
/// first, so several frames asking for the same change make one view, and
/// removes any extra view.
///
/// # Safety
/// `ns_window` is a live, retained NSWindow; call on the main thread.
#[cfg(target_os = "macos")]
#[allow(deprecated, unexpected_cfgs)]
unsafe fn apply_list_material(ns_window: cocoa::base::id, material: ListMaterial) {
    use cocoa::{
        appkit::NSView,
        base::{id, nil},
        foundation::NSString,
    };
    use objc::{class, msg_send, sel, sel_impl};
    unsafe {
        let content: id = msg_send![ns_window, contentView];
        if content.is_null() {
            return;
        }
        let mut existing = find_list_material(content).into_iter();
        // Keep at most the first view when a material is wanted; remove the
        // rest (the superview held their only reference, so this frees them).
        let keep = if material.identifier().is_some() {
            existing.next()
        } else {
            None
        };
        for (extra, _) in existing {
            let _: () = msg_send![extra, removeFromSuperview];
        }
        let Some(identifier) = material.identifier() else {
            return;
        };
        let effect = match keep {
            Some((view, _)) => view,
            None => {
                let frame = NSView::bounds(content);
                let effect: id = msg_send![class!(NSVisualEffectView), alloc];
                let effect: id = msg_send![effect, initWithFrame: frame];
                if effect.is_null() {
                    return;
                }
                // NSVisualEffectMaterialSidebar, blending with what is behind
                // the window, dimming like a native sidebar when the window is
                // not key.
                let _: () = msg_send![effect, setMaterial: 7_isize];
                let _: () = msg_send![effect, setBlendingMode: 0_isize];
                let _: () = msg_send![effect, setState: 0_isize];
                // Width and height sizable.
                let _: () = msg_send![effect, setAutoresizingMask: 18_usize];
                // NSWindowBelow, under GPUI's own drawing. The superview
                // retains the view; drop the reference from alloc so the view
                // lives exactly as long as the window keeps it.
                let _: () =
                    msg_send![content, addSubview: effect positioned: -1_isize relativeTo: nil];
                let _: () = msg_send![effect, release];
                effect
            }
        };
        let dark = matches!(material, ListMaterial::Sidebar { dark: true });
        let name = NSString::alloc(nil).init_str(if dark {
            "NSAppearanceNameDarkAqua"
        } else {
            "NSAppearanceNameAqua"
        });
        let appearance: id = msg_send![class!(NSAppearance), appearanceNamed: name];
        let _: () = msg_send![name, release];
        let _: () = msg_send![effect, setAppearance: appearance];
        // Set last: the view says it shows this material only once it does.
        let identifier = NSString::alloc(nil).init_str(identifier);
        let _: () = msg_send![effect, setIdentifier: identifier];
        let _: () = msg_send![identifier, release];
    }
}

#[cfg(not(target_os = "macos"))]
pub fn set_list_material(_window: &gpui_kit::Window, _material: ListMaterial) {}

#[cfg(test)]
mod list_material_tests {
    use super::{LIST_MATERIAL_PREFIX, ListMaterial};

    /// Each window's material view names what it shows, so light, dark and
    /// none are told apart, and only our own view is ever matched.
    #[test]
    fn each_material_names_itself_and_off_names_nothing() {
        let light = ListMaterial::Sidebar { dark: false }.identifier();
        let dark = ListMaterial::Sidebar { dark: true }.identifier();
        assert_eq!(ListMaterial::Off.identifier(), None);
        assert_ne!(light, dark);
        for material in [
            ListMaterial::Off,
            ListMaterial::Sidebar { dark: false },
            ListMaterial::Sidebar { dark: true },
        ] {
            assert_eq!(ListMaterial::from_code(material.code()), material);
        }
        for name in [light, dark] {
            assert!(name.is_some_and(|name| name.starts_with(LIST_MATERIAL_PREFIX)));
        }
    }
}
