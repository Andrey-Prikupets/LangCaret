use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::app::AppCtx;
use crate::ui;

pub const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Watches the focused window's keyboard layout on its own thread and tells the
/// window when the caret it installed is out of date.
pub fn spawn(ctx: Arc<AppCtx>, window: Arc<AtomicIsize>) {
    thread::spawn(move || loop {
        thread::sleep(POLL_INTERVAL);
        if ctx.refresh_active() {
            ui::post_refresh(window.load(Ordering::Relaxed));
        }
    });
}
