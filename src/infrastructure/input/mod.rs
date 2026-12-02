#[cfg(windows)]
pub mod capture;
#[cfg(windows)]
pub mod hook;
#[cfg(windows)]
pub mod mapper;
#[cfg(windows)]
pub mod simulator;

#[cfg(target_os = "linux")]
pub mod linux;
