use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::app::AppCtx;
use crate::engine::CaretTracker;
use crate::ui;
use crate::ui::overlay;

pub const POLL_INTERVAL: Duration = Duration::from_millis(100);
const RESCAN_EVERY_TICKS: u32 = 10;

/// Watches the focused control's keyboard layout, caret position, and (while the
/// GUI is open) enabled Windows layouts, updating the overlay and main window.
pub fn spawn(ctx: Arc<AppCtx>, window: Arc<AtomicIsize>) {
    thread::spawn(move || {
        let tracker = CaretTracker::new();
        let mut ticks: u32 = 0;
        loop {
            thread::sleep(POLL_INTERVAL);
            ticks = ticks.wrapping_add(1);
            let mut list_changed = false;
            if ticks % RESCAN_EVERY_TICKS == 0 && ui::is_window_active() {
                if let Ok(true) = ctx.sync_if_changed() {
                    list_changed = true;
                }
            }

            let main_hwnd = window.load(Ordering::Relaxed);
            let (moved, active) = ctx.refresh_active();
            if moved || list_changed {
                ui::post_refresh(main_hwnd);
            }

            let anchor = tracker.locate(main_hwnd);
            let (tag, style) = match &active {
                Some((t, s)) => (Some(t.as_str()), Some(s)),
                None => (None, None),
            };
            let dark = ui::is_dark_theme();
            let title_pill = ctx.settings().title_pill;
            let spec = overlay::spec_from(anchor, tag, style, dark, title_pill);
            if overlay::set_spec(spec) {
                ui::post_overlay(main_hwnd);
            }
        }
    });
}
