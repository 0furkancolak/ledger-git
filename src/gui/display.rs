//! Whether there is a screen to open a window on.

/// Without one, the window system of Linux would wait forever instead of failing.
#[cfg(target_os = "linux")]
pub fn is_available() -> bool {
    let is_set = |variable| std::env::var_os(variable).is_some_and(|value| !value.is_empty());
    is_set("WAYLAND_DISPLAY") || is_set("DISPLAY")
}

#[cfg(not(target_os = "linux"))]
pub fn is_available() -> bool {
    true
}
