//! Whether the main window may be see-through. The Native Mac look blurs the
//! desktop behind the conversation list on macOS; with the Mac's Reduce
//! transparency setting on (System Settings › Accessibility › Display), or on
//! any other platform, every surface is solid.

/// Whether the main window draws its list see-through over the blurred desktop.
pub fn main_window_translucent() -> bool {
    if cfg!(test) || !cfg!(target_os = "macos") {
        return false;
    }
    #[cfg(feature = "demo-fixtures")]
    if let Some(reduce) = demo_reduce_transparency() {
        return !reduce;
    }
    !reduce_transparency()
}

/// The demo build's stand-in for the Mac setting, so a screenshot can show the
/// solid fallback without changing the Mac: `ZBASE_DEMO_REDUCE_TRANSPARENCY=1`.
#[cfg(feature = "demo-fixtures")]
fn demo_reduce_transparency() -> Option<bool> {
    let raw = std::env::var("ZBASE_DEMO_REDUCE_TRANSPARENCY").ok()?;
    Some(matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    ))
}

/// The Mac's Reduce transparency setting. Cheap to read: AppKit keeps it in
/// memory and updates it when the person changes it.
#[cfg(target_os = "macos")]
// objc 0.2's `msg_send!` expands to a `cfg(feature = "cargo-clippy")` check.
#[allow(unexpected_cfgs)]
fn reduce_transparency() -> bool {
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    // SAFETY: `+[NSWorkspace sharedWorkspace]` is never nil once AppKit is up,
    // and the property is a plain BOOL read; checked for nil all the same.
    unsafe {
        let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        if workspace.is_null() {
            return true;
        }
        let reduce: objc::runtime::BOOL =
            msg_send![workspace, accessibilityDisplayShouldReduceTransparency];
        reduce != objc::runtime::NO
    }
}

#[cfg(not(target_os = "macos"))]
fn reduce_transparency() -> bool {
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn tests_and_other_platforms_draw_every_surface_solid() {
        assert!(!super::main_window_translucent());
    }
}
