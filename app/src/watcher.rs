use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::app::AppCtx;
use crate::ui;

pub const POLL_INTERVAL: Duration = Duration::from_millis(250);

const RESCAN_EVERY_TICKS: u32 = 4;

/// Watches the focused window's keyboard layout and enabled Windows layouts on
/// its own thread, telling the window when the list or active caret changes.
pub fn spawn(ctx: Arc<AppCtx>, window: Arc<AtomicIsize>) {
    thread::spawn(move || {
        let mut ticks: u32 = 0;
        loop {
            thread::sleep(POLL_INTERVAL);
            ticks = ticks.wrapping_add(1);
            let mut changed = false;
            if ticks % RESCAN_EVERY_TICKS == 0 && ui::is_window_active() {
                if let Ok(true) = ctx.sync_if_changed() {
                    changed = true;
                }
            }
            if ctx.refresh_active() || changed {
                ui::post_refresh(window.load(Ordering::Relaxed));
            }
        }
    });
}
