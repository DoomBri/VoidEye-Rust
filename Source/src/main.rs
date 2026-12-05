#![cfg_attr(windows, windows_subsystem = "windows")]
mod art;
mod config;
mod coverage;

#[cfg(windows)]
mod audio;
#[cfg(windows)]
include!("windows.rs");

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    linux::run()
}

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("Void Eye supports Windows and Linux.");
