//! Dark or light: the person's choice, or Windows' own setting when they chose "Match Windows".

use downloadfast_core::Config;

/// Whether the system can tell us its light/dark setting, so "Match Windows" is offered.
pub const CAN_FOLLOW_SYSTEM: bool = cfg!(windows);

/// Windows' "app mode" (Settings > Personalization > Colors): Some(true) when dark.
#[cfg(windows)]
pub fn system_prefers_dark() -> Option<bool> {
    crate::winreg::get_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme")
        .map(|light| light == 0)
}

#[cfg(not(windows))]
pub fn system_prefers_dark() -> Option<bool> {
    None
}

/// Dark mode as shown: Windows' setting when following it (if it can be read), else the saved one.
pub fn is_dark(follow_system: bool, saved_dark: bool) -> bool {
    if follow_system {
        system_prefers_dark().unwrap_or(saved_dark)
    } else {
        saved_dark
    }
}

pub fn config_is_dark(c: &Config) -> bool {
    is_dark(c.follow_system_theme, c.dark_mode)
}
