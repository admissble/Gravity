//! Low-overhead heap compaction and idle working-set trimming on Windows.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static LAST_TRIM_MS: AtomicU64 = AtomicU64::new(0);
static LAST_IDLE_TRIM_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Compact the process heap after cache evictions (safe on the UI thread, rate-limited to 5 s).
pub fn trim_working_set() {
    #[cfg(windows)]
    {
        let now = now_ms();
        let prev = LAST_TRIM_MS.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < 5_000 {
            return;
        }
        if LAST_TRIM_MS
            .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        unsafe {
            use windows::Win32::System::Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact};
            if let Ok(heap) = GetProcessHeap() {
                let _ = HeapCompact(heap, HEAP_FLAGS(0));
            }
        }
    }
}

/// Trim unused working-set pages once startup finishes settling (called from background thread).
pub fn trim_idle() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Memory::{
            GetProcessHeap, HEAP_FLAGS, HeapCompact, SETPROCESSWORKINGSETSIZEEX_FLAGS,
            SetProcessWorkingSetSizeEx,
        };
        use windows::Win32::System::Threading::GetCurrentProcess;

        if let Ok(heap) = GetProcessHeap() {
            let _ = HeapCompact(heap, HEAP_FLAGS(0));
        }
        let _ = SetProcessWorkingSetSizeEx(
            GetCurrentProcess(),
            usize::MAX,
            usize::MAX,
            SETPROCESSWORKINGSETSIZEEX_FLAGS(0),
        );
    }
}

/// Periodically compact the heap and trim unused working-set pages on Windows (rate-limited to 60 s).
pub fn trim_idle_periodic() {
    #[cfg(windows)]
    {
        let now = now_ms();
        let prev = LAST_IDLE_TRIM_MS.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < 60_000 {
            return;
        }
        if LAST_IDLE_TRIM_MS
            .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        trim_idle();
    }
}
