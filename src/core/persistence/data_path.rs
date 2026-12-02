#[cfg(any(not(target_os = "linux"), test))]
use std::ffi::OsStr;
use std::path::PathBuf;

pub(super) enum Location {
    Settings,
    Data,
}

pub(super) fn configured_directory(_location: Location) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        let (variable, fallback) = match _location {
            Location::Settings => ("XDG_CONFIG_HOME", ".config"),
            Location::Data => ("XDG_DATA_HOME", ".local/share"),
        };
        xdg_directory(std::env::var_os(variable).map(PathBuf::from), || {
            std::env::home_dir()
                .filter(|home| home.is_absolute())
                .expect("Mxchro needs a home directory or absolute XDG paths")
                .join(fallback)
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        windows_directory(std::env::var_os("APPDATA").as_deref())
    }
}

#[cfg(target_os = "linux")]
pub(super) fn xdg_directory(value: Option<PathBuf>, fallback: impl FnOnce() -> PathBuf) -> PathBuf {
    value
        .filter(|path| path.is_absolute())
        .unwrap_or_else(fallback)
        .join("mxchro-native")
}

#[cfg(any(not(target_os = "linux"), test))]
pub(super) fn windows_directory(appdata: Option<&OsStr>) -> PathBuf {
    appdata
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mxchro-native")
}
