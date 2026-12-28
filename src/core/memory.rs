//! Keeps the launcher's resident memory low.

/// Call before any thread starts: glibc otherwise keeps a separate heap per thread
/// and holds on to large freed buffers.
pub fn limit_heap_growth() {
    #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
    // SAFETY: mallopt only changes allocator settings.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
    }
}

/// Gives freed heap and library pages that were only needed once (mostly the start-up of
/// the graphics driver) back to the system. Pages still in use are mapped again on demand.
pub fn release_unused() {
    #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
    // SAFETY: malloc_trim only returns free heap pages; `release_segments` matches the
    // callback contract, and the loader lock held here keeps libraries from changing.
    unsafe {
        libc::malloc_trim(0);
        libc::dl_iterate_phdr(Some(release_segments), std::ptr::null_mut());
    }
    #[cfg(target_os = "windows")]
    // SAFETY: the pseudo handle is always valid; MAX, MAX is the documented way to empty
    // the working set. Pages still in use come back on the next access.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone and goal 0 mean "all zones, as much as possible".
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
}

/// Drops the pages of every segment of a program or library that is never writable.
#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
unsafe extern "C" fn release_segments(
    info: *mut libc::dl_phdr_info,
    _size: usize,
    _data: *mut libc::c_void,
) -> libc::c_int {
    let info = &*info;
    let name = std::ffi::CStr::from_ptr(info.dlpi_name).to_bytes();
    // The empty name is the launcher itself; "linux-vdso.so.1" is not a file.
    if !name.is_empty() && !name.starts_with(b"/") {
        return 0;
    }
    let page = libc::sysconf(libc::_SC_PAGESIZE) as usize;
    for ph in std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum as usize) {
        if ph.p_type != libc::PT_LOAD || ph.p_flags & libc::PF_W != 0 {
            continue;
        }
        let from = info.dlpi_addr as usize + ph.p_vaddr as usize;
        // Whole pages only, so a neighbouring writable segment is never touched.
        let start = from.next_multiple_of(page);
        let end = (from + ph.p_filesz as usize) / page * page;
        if start < end {
            // Unmodified file pages: the kernel reads them from the file again when needed.
            libc::madvise(start as *mut libc::c_void, end - start, libc::MADV_DONTNEED);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_keeps_working_after_release() {
        static TABLE: [u8; 64 * 1024] = [7; 64 * 1024];
        let data: Vec<u32> = (0..500_000).collect();
        let worker = std::thread::spawn(|| (0..2_000_000u64).map(|x| x ^ 7).sum::<u64>());
        for _ in 0..20 {
            release_unused();
        }
        assert_eq!(data.iter().map(|&x| x as u64).sum::<u64>(), 124_999_750_000);
        assert!(std::hint::black_box(&TABLE).iter().all(|&b| b == 7));
        assert!(worker.join().unwrap() > 0);
    }
}
