//! Açılış süresi ve bellek ölçümü.
//!
//! Not: `rss_mb` yalnızca bu sürecin belleğidir. WebKitGTK (ve WebView2) sayfayı ayrı
//! bir süreçte çizer; toplam bellek ölçümü Görev 7'de alt süreçlerle birlikte alınır.

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// `main`'in ilk satırında çağrılır.
pub fn mark_start() {
    let _ = START.set(Instant::now());
}

/// Süreç başlangıcından (`mark_start`) bu yana geçen milisaniye.
pub fn since_start_ms() -> u128 {
    START.get_or_init(Instant::now).elapsed().as_millis()
}

/// Bu sürecin yerleşik belleği (MB).
#[cfg(target_os = "linux")]
pub fn rss_mb() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .map(|kb| kb / 1024.0)
        .unwrap_or(0.0)
}

/// Bu sürecin çalışma kümesi (MB). Yalnızca Windows'ta derleme ve deneme için.
#[cfg(windows)]
pub fn rss_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) == 0 {
            return 0.0;
        }
        c.WorkingSetSize as f64 / (1024.0 * 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_is_positive_and_sane() {
        let m = rss_mb();
        assert!(m > 1.0 && m < 4096.0);
    }
}
