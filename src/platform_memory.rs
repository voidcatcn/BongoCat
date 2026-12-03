#![allow(unsafe_code)]

#[cfg(target_os = "windows")]
pub(crate) fn memory_snapshot() -> Option<(u64, u64)> {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_physical: u64,
        available_physical: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        length: size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_physical: 0,
        available_physical: 0,
        total_page_file: 0,
        available_page_file: 0,
        total_virtual: 0,
        available_virtual: 0,
        available_extended_virtual: 0,
    };
    // SAFETY: the structure is initialized with the exact size required by
    // GlobalMemoryStatusEx and remains valid for the duration of the call.
    let success = unsafe { GlobalMemoryStatusEx(&mut status) };
    (success != 0 && status.total_physical > 0)
        .then_some((status.total_physical, status.available_physical))
}

#[cfg(target_os = "linux")]
pub(crate) fn memory_snapshot() -> Option<(u64, u64)> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kib = None;
    let mut available_kib = None;
    let mut free_kib = 0u64;
    let mut buffers_kib = 0u64;
    let mut cached_kib = 0u64;
    for line in info.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value
            .split_whitespace()
            .next()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        match key {
            "MemTotal" => total_kib = Some(value),
            "MemAvailable" => available_kib = Some(value),
            "MemFree" => free_kib = value,
            "Buffers" => buffers_kib = value,
            "Cached" => cached_kib = value,
            _ => {}
        }
    }
    let total_kib = total_kib?;
    let available_kib = available_kib.unwrap_or(free_kib + buffers_kib + cached_kib);
    Some((
        total_kib.saturating_mul(1024),
        available_kib.saturating_mul(1024),
    ))
}

#[cfg(target_os = "macos")]
pub(crate) fn memory_snapshot() -> Option<(u64, u64)> {
    use std::ffi::c_void;
    use std::mem::MaybeUninit;
    use std::ptr;

    let mut total_bytes = 0u64;
    let mut size = size_of::<u64>();
    // SAFETY: sysctlbyname receives valid buffers and their exact lengths.
    let result = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr().cast(),
            (&mut total_bytes as *mut u64).cast::<c_void>(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if result != 0 || total_bytes == 0 {
        return None;
    }

    let mut statistics = MaybeUninit::<libc::vm_statistics64>::zeroed();
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: host_statistics64 writes one vm_statistics64 into the provided
    // buffer; count is initialized to the matching field count.
    let result = unsafe {
        libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_VM_INFO64,
            statistics.as_mut_ptr().cast(),
            &mut count,
        )
    };
    if result != 0 {
        return None;
    }
    // SAFETY: the successful call above initialized the structure.
    let statistics = unsafe { statistics.assume_init() };
    // SAFETY: sysconf has no pointer preconditions.
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size <= 0 {
        return None;
    }
    let available_pages = u64::from(statistics.free_count)
        .saturating_add(u64::from(statistics.inactive_count))
        .saturating_add(u64::from(statistics.speculative_count));
    let available_bytes = available_pages.saturating_mul(page_size as u64);
    Some((total_bytes, available_bytes.min(total_bytes)))
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub(crate) fn memory_snapshot() -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn memory_snapshot_reports_plausible_values() {
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        {
            let (total, available) = super::memory_snapshot().expect("memory information");
            assert!(total > 0);
            assert!(available <= total);
        }
    }
}
