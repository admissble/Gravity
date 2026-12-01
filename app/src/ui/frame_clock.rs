//! Which frame of an animated picture a text run draws now. Pictures inside text are painted by the text element
//! itself (not by an `img` element), so they pick their own frame from one shared clock.
use gpui::{App, RenderImage, Window};
use std::{
    cell::Cell,
    sync::OnceLock,
    time::{Duration, Instant},
};

thread_local! {
    /// Earliest scheduled wake for an inline animated picture so multiple emojis share one timer and never spin at
    /// monitor refresh rate when their frame delays are 50–100 ms.
    static NEXT_WAKE: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn schedule_wake(window: &mut Window, cx: &App, delay: Duration) {
    let now = Instant::now();
    let delay = delay.max(Duration::from_millis(16));
    let due = now + delay;
    let should_spawn = NEXT_WAKE.with(|slot| match slot.get() {
        Some(existing) if existing <= due => false,
        _ => {
            slot.set(Some(due));
            true
        }
    });
    if !should_spawn {
        return;
    }
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            let _ = cx.update(|window, _| {
                NEXT_WAKE.with(|slot| {
                    if slot.get().is_some_and(|existing| existing <= Instant::now()) {
                        slot.set(None);
                    }
                });
                window.refresh();
            });
        })
        .detach();
}

/// The frame of `data` to draw, looping; schedules a timer for the next frame boundary when the picture has more than
/// one. Nothing plays in a window that is not focused (module 565645: the animated file is asked for only while the
/// window is focused).
pub(crate) fn frame_index(data: &RenderImage, window: &mut Window, cx: &App) -> usize {
    static START: OnceLock<Instant> = OnceLock::new();
    let count = data.frame_count();
    if count <= 1 || !window.is_window_active() {
        return 0;
    }
    let mut total = Duration::ZERO;
    for index in 0..count {
        total += super::gif_tiles::browser_delay(Duration::from(data.delay(index)));
    }
    if total.is_zero() {
        return 0;
    }
    let elapsed = START.get_or_init(Instant::now).elapsed();
    let mut left = Duration::from_nanos((elapsed.as_nanos() % total.as_nanos()) as u64);
    for index in 0..count {
        let delay = super::gif_tiles::browser_delay(Duration::from(data.delay(index)));
        if left < delay {
            schedule_wake(window, cx, delay - left);
            return index;
        }
        left -= delay;
    }
    0
}

#[cfg(test)]
fn frame_at(delays: &[Duration], total: Duration, elapsed: Duration) -> usize {
    if total.is_zero() {
        return 0;
    }
    let mut left = Duration::from_nanos((elapsed.as_nanos() % total.as_nanos()) as u64);
    for (index, delay) in delays.iter().enumerate() {
        if left < *delay {
            return index;
        }
        left -= *delay;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_loops_over_the_frames() {
        let delays = [Duration::from_millis(40), Duration::from_millis(60)];
        let total = Duration::from_millis(100);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(0)), 0);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(39)), 0);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(40)), 1);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(99)), 1);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(100)), 0);
        assert_eq!(frame_at(&delays, total, Duration::from_millis(1_040)), 1);
    }
}
