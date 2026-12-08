//! The version line: the app's name, when it was built and which Zbase it is
//! based on. Shown at the foot of Settings and in the About panel, so anyone
//! can tell which build they are running.
use chrono::{DateTime, Local, TimeZone};

/// Seconds since 1970, stamped by `build.rs` when the app was built.
const BUILD_UNIX_SECONDS: &str = env!("ZBASE_BUILD_UNIX");
/// The name shown when the app is not running from a `.app` bundle.
const FALLBACK_APP_NAME: &str = "Zbase";

/// "Slackbase, built Dec 8, 2026, 12:00 PM · based on Zbase 1.0.29".
pub fn format_build_line<Tz: TimeZone>(
    app_name: &str,
    built: &DateTime<Tz>,
    zbase_version: &str,
) -> String
where
    Tz::Offset: std::fmt::Display,
{
    format!(
        "{app_name}, built {} · based on Zbase {zbase_version}",
        built.format("%b %-d, %Y, %-I:%M %p")
    )
}

/// The name of the bundle the app runs from (`Slackbase.app` gives
/// "Slackbase"), or "Zbase" outside a bundle.
pub fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|path| bundle_name(&path))
        .unwrap_or_else(|| FALLBACK_APP_NAME.to_string())
}

/// `…/Name.app/Contents/MacOS/zbase` gives "Name".
fn bundle_name(executable: &std::path::Path) -> Option<String> {
    let bundle = executable.parent()?.parent()?.parent()?;
    if bundle.extension()? != "app" {
        return None;
    }
    let name = bundle.file_stem()?.to_str()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The version line for this build, in the local time zone.
pub fn build_line() -> String {
    let built = BUILD_UNIX_SECONDS
        .parse::<i64>()
        .ok()
        .and_then(|seconds| Local.timestamp_opt(seconds, 0).single());
    match built {
        Some(built) => format_build_line(&app_name(), &built, env!("CARGO_PKG_VERSION")),
        None => format!(
            "{}, based on Zbase {}",
            app_name(),
            env!("CARGO_PKG_VERSION")
        ),
    }
}

/// Opens the standard macOS About panel carrying the version line; elsewhere
/// it does nothing.
pub fn show_panel() {
    #[cfg(target_os = "macos")]
    mac::show_panel(&app_name(), &build_line());
}

#[cfg(target_os = "macos")]
// objc 0.2's `msg_send!` expands to a `cfg(feature = "cargo-clippy")` check.
#[allow(unexpected_cfgs)]
mod mac {
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    use std::ffi::CString;

    /// An autoreleased NSString, or null when `text` holds a NUL byte.
    unsafe fn ns_string(text: &str) -> *mut Object {
        let Ok(text) = CString::new(text) else {
            return std::ptr::null_mut();
        };
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    pub fn show_panel(name: &str, line: &str) {
        // SAFETY: AppKit calls on the main thread (GPUI runs actions there),
        // every object checked for nil before use; all are autoreleased.
        unsafe {
            let is_main: bool = msg_send![class!(NSThread), isMainThread];
            if !is_main {
                return;
            }
            let (name, line) = (ns_string(name), ns_string(line));
            if name.is_null() || line.is_null() {
                return;
            }
            // The system label color and font, so the line is readable in light
            // and dark (plain attributed text would be drawn black).
            let attributes: *mut Object = msg_send![class!(NSMutableDictionary), dictionary];
            let color_key = ns_string("NSColor");
            let font_key = ns_string("NSFont");
            if attributes.is_null() || color_key.is_null() || font_key.is_null() {
                return;
            }
            let color: *mut Object = msg_send![class!(NSColor), labelColor];
            let font: *mut Object = msg_send![class!(NSFont), systemFontOfSize: 11.0f64];
            if color.is_null() || font.is_null() {
                return;
            }
            let _: () = msg_send![attributes, setObject: color forKey: color_key];
            let _: () = msg_send![attributes, setObject: font forKey: font_key];
            let credits: *mut Object = msg_send![class!(NSAttributedString), alloc];
            let credits: *mut Object =
                msg_send![credits, initWithString: line attributes: attributes];
            let credits: *mut Object = msg_send![credits, autorelease];
            let options: *mut Object = msg_send![class!(NSMutableDictionary), dictionary];
            let name_key = ns_string("ApplicationName");
            let credits_key = ns_string("Credits");
            if options.is_null() || name_key.is_null() || credits_key.is_null() {
                return;
            }
            let _: () = msg_send![options, setObject: name forKey: name_key];
            let _: () = msg_send![options, setObject: credits forKey: credits_key];
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, activateIgnoringOtherApps: true];
            let _: () = msg_send![app, orderFrontStandardAboutPanelWithOptions: options];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::path::Path;

    #[test]
    fn the_line_names_the_app_the_build_time_and_the_zbase_version() {
        let built = Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
        assert_eq!(
            format_build_line("Slackbase", &built, "1.0.29"),
            "Slackbase, built Dec 8, 2026, 12:00 PM · based on Zbase 1.0.29"
        );
    }

    #[test]
    fn the_time_uses_a_twelve_hour_clock_without_leading_zeros() {
        let morning = Utc.with_ymd_and_hms(2027, 1, 2, 0, 5, 0).unwrap();
        assert_eq!(
            format_build_line("Zbase", &morning, "0.1.0"),
            "Zbase, built Jan 2, 2027, 12:05 AM · based on Zbase 0.1.0"
        );
        let evening = Utc.with_ymd_and_hms(2026, 12, 31, 23, 45, 0).unwrap();
        assert!(format_build_line("Zbase", &evening, "0.1.0").contains("Dec 31, 2026, 11:45 PM"));
    }

    #[test]
    fn the_app_name_comes_from_the_bundle() {
        assert_eq!(
            bundle_name(Path::new(
                "/Applications/Slackbase.app/Contents/MacOS/zbase"
            )),
            Some("Slackbase".to_string())
        );
        assert_eq!(
            bundle_name(Path::new("/dist/zBase.app/Contents/MacOS/zbase")),
            Some("zBase".to_string())
        );
    }

    #[test]
    fn outside_a_bundle_there_is_no_bundle_name() {
        assert_eq!(bundle_name(Path::new("/work/target/debug/zbase")), None);
        assert_eq!(bundle_name(Path::new("zbase")), None);
    }

    #[test]
    fn this_build_has_a_line_ending_with_the_crate_version() {
        let line = build_line();
        assert!(line.ends_with(concat!("Zbase ", env!("CARGO_PKG_VERSION"))));
        assert!(line.contains(", built "));
    }
}
