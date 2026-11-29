//! The system saying it's short of memory, for whoever listens ([`subscribe`]): the Browser
//! suspends all but its last few background tabs (`panels::browser::suspend`).
//!
//! - macOS: a dispatch source of type `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`, for its warning and
//!   critical levels, as Safari and the system's own apps hear it.
//! - Windows: the system's low-memory resource notification (`CreateMemoryResourceNotification`),
//!   which stays signalled while memory is low: heard once, then again a minute later if it
//!   still is.
//! - Linux: `/proc/meminfo`, read every 15 seconds: less than a tenth of memory available is
//!   pressure ([`low_on_memory`]), heard as it starts and each minute it lasts.

use std::sync::{Mutex, Once};

static LISTENERS: Mutex<Vec<async_channel::Sender<()>>> = Mutex::new(Vec::new());
static START: Once = Once::new();

/// Each time the system reports memory pressure from now on, one message (several reports
/// before it's read come to one). Starts watching the system the first time it's called.
pub fn subscribe() -> async_channel::Receiver<()> {
    START.call_once(watch);
    let (tx, rx) = async_channel::bounded(1);
    if let Ok(mut l) = LISTENERS.lock() {
        l.push(tx);
    }
    rx
}

/// Tell every listener (the system said so, or the capture build's `browser pressure`).
pub fn report() {
    if let Ok(mut l) = LISTENERS.lock() {
        l.retain(|tx| !tx.is_closed());
        for tx in l.iter() {
            let _ = tx.try_send(());
        }
    }
}

#[cfg(target_os = "macos")]
fn watch() {
    use objc2::runtime::AnyObject;
    use std::ffi::c_void;
    #[repr(C)]
    struct SourceType {
        _private: [u8; 0],
    }
    unsafe extern "C" {
        static _dispatch_source_type_memorypressure: SourceType;
        fn dispatch_source_create(
            kind: *const SourceType,
            handle: usize,
            mask: usize,
            queue: *mut AnyObject,
        ) -> *mut c_void;
        fn dispatch_set_context(object: *mut c_void, context: *mut c_void);
        fn dispatch_source_set_event_handler_f(
            source: *mut c_void,
            handler: extern "C" fn(*mut c_void),
        );
        fn dispatch_source_get_data(source: *mut c_void) -> usize;
        fn dispatch_resume(object: *mut c_void);
        // As `test_display` declares it (one signature for the crate).
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut AnyObject;
    }
    const WARN: usize = 0x2;
    const CRITICAL: usize = 0x4;
    extern "C" fn heard(source: *mut c_void) {
        // SAFETY: the context is the source itself (set below), alive for the app's life.
        let level = unsafe { dispatch_source_get_data(source) };
        if level & (WARN | CRITICAL) != 0 {
            tracing::info!("memory pressure: the system says memory is low ({level:#x})");
            report();
        }
    }
    // SAFETY: plain libdispatch calls (libSystem). The source is never released: it's watched
    // for as long as the app runs, its handler on a global queue.
    unsafe {
        let source = dispatch_source_create(
            &_dispatch_source_type_memorypressure,
            0,
            WARN | CRITICAL,
            dispatch_get_global_queue(0, 0),
        );
        if source.is_null() {
            tracing::warn!("memory pressure: no dispatch source");
            return;
        }
        dispatch_set_context(source, source);
        dispatch_source_set_event_handler_f(source, heard);
        dispatch_resume(source);
    }
}

#[cfg(windows)]
fn watch() {
    use windows_sys::Win32::System::Memory::{
        CreateMemoryResourceNotification, LowMemoryResourceNotification,
    };
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    let spawned = std::thread::Builder::new()
        .name("trek-memory-pressure".into())
        .spawn(|| {
            // SAFETY: a plain call; the handle is kept (and waited on) for the app's life.
            let low = unsafe { CreateMemoryResourceNotification(LowMemoryResourceNotification) };
            if low.is_null() {
                tracing::warn!("memory pressure: no low-memory notification");
                return;
            }
            loop {
                // SAFETY: a live handle, waited on from this thread alone.
                unsafe { WaitForSingleObject(low, INFINITE) };
                tracing::info!("memory pressure: Windows says memory is low");
                report();
                std::thread::sleep(std::time::Duration::from_secs(60));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("memory pressure: couldn't watch: {e}");
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn watch() {
    let spawned = std::thread::Builder::new()
        .name("trek-memory-pressure".into())
        .spawn(|| {
            let mut last: Option<std::time::Instant> = None;
            loop {
                let low = std::fs::read_to_string("/proc/meminfo")
                    .ok()
                    .and_then(|m| low_on_memory(&m))
                    .unwrap_or(false);
                if !low {
                    last = None;
                } else if last.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(60)) {
                    tracing::info!("memory pressure: under a tenth of memory available");
                    last = Some(std::time::Instant::now());
                    report();
                }
                std::thread::sleep(std::time::Duration::from_secs(15));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("memory pressure: couldn't watch: {e}");
    }
}

/// Whether `/proc/meminfo` (its text) says memory is short: less than a tenth of it available.
/// `None` when it doesn't say.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
pub fn low_on_memory(meminfo: &str) -> Option<bool> {
    let field = |name: &str| {
        meminfo.lines().find_map(|l| {
            let rest = l.strip_prefix(name)?.strip_prefix(':')?;
            rest.split_whitespace().next()?.parse::<u64>().ok()
        })
    };
    let (total, available) = (field("MemTotal")?, field("MemAvailable")?);
    (total > 0).then(|| available * 10 < total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_a_tenth_available_is_pressure() {
        let info = |avail: u64| {
            format!(
                "MemTotal:       16000000 kB\nMemFree:          100000 kB\nMemAvailable:   {avail} kB\nBuffers: 1 kB\n"
            )
        };
        assert_eq!(low_on_memory(&info(8_000_000)), Some(false));
        assert_eq!(low_on_memory(&info(1_600_000)), Some(false));
        assert_eq!(low_on_memory(&info(1_500_000)), Some(true));
        assert_eq!(low_on_memory("MemTotal: 100 kB\n"), None);
        assert_eq!(low_on_memory(""), None);
    }

    #[test]
    fn every_listener_hears_a_report_once_however_many_came() {
        let (a, b) = (subscribe(), subscribe());
        report();
        report();
        assert!(a.try_recv().is_ok());
        assert!(a.try_recv().is_err(), "two reports unread come to one");
        assert!(b.try_recv().is_ok());
        drop(b);
        report();
        assert!(a.try_recv().is_ok());
    }
}
