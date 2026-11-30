#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod autostart;
mod engine;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod watcher;

fn main() {
    #[cfg(windows)]
    ui::run();

    #[cfg(not(windows))]
    {
        eprintln!("{}", engine::NOT_WINDOWS);
        std::process::exit(1);
    }
}
