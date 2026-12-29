#[cfg(target_os = "macos")]
pub fn available_bytes() -> Option<u64> {
    unsafe extern "C" {
        fn mach_host_self() -> libc::mach_port_t;
    }
    // Reclaimable VM pages estimate; engine allocation can still fail.
    unsafe {
        let host = mach_host_self();
        let mut stats: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let status = libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            (&mut stats as *mut libc::vm_statistics64).cast(),
            &mut count,
        );
        let _ = mach2::mach_port::mach_port_deallocate(mach2::traps::mach_task_self(), host);
        let page = libc::sysconf(libc::_SC_PAGESIZE);
        if status != 0 || page <= 0 {
            return None;
        }
        Some((stats.free_count as u64 + stats.inactive_count as u64).saturating_mul(page as u64))
    }
}
#[cfg(not(target_os = "macos"))]
pub fn available_bytes() -> Option<u64> {
    None
}

#[cfg(target_os = "macos")]
pub fn physical_bytes() -> Option<u64> {
    let mut size = std::mem::size_of::<u64>();
    let mut bytes = 0u64;
    let rc = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&mut bytes as *mut u64).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0).then_some(bytes)
}
#[cfg(not(target_os = "macos"))]
pub fn physical_bytes() -> Option<u64> {
    None
}
