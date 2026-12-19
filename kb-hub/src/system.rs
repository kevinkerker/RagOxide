//! Hardware detection (F-D2) and free space (F-D3).

use std::io;
use std::path::Path;

use kb_core::{Error, HardwareInfo, Result};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// Total physical memory as the operating system reports it (on Windows `ullTotalPhys`
/// of `GlobalMemoryStatusEx`, the value of `TotalPhysicalMemory` of
/// `Win32_ComputerSystem`) and the number of logical processors of the system, not
/// limited by the affinity of the process (`dwNumberOfProcessors`).
pub(crate) fn hardware() -> Result<HardwareInfo> {
    let refresh = RefreshKind::nothing()
        .with_memory(MemoryRefreshKind::nothing().with_ram())
        .with_cpu(CpuRefreshKind::nothing());
    let system = System::new_with_specifics(refresh)
        .map_err(|e| Error::Io(io::Error::other(format!("hardware detection: {e}"))))?;
    let total_ram_bytes = system.total_memory();
    let logical_cpus = u32::try_from(system.cpus().len()).unwrap_or(u32::MAX);
    if total_ram_bytes == 0 || logical_cpus == 0 {
        return Err(Error::Io(io::Error::other(
            "hardware detection: the system reported no memory or no processor",
        )));
    }
    Ok(HardwareInfo {
        total_ram_bytes,
        logical_cpus,
    })
}

/// Bytes the calling user may still write on the volume of `dir` (with quota). If `dir`
/// does not exist, the nearest existing parent counts. Creates nothing.
pub(crate) fn free_bytes(dir: &Path) -> Result<u64> {
    let existing = dir.ancestors().find(|p| p.is_dir()).ok_or_else(|| {
        Error::Io(io::Error::other(format!(
            "no existing folder above {}",
            dir.display()
        )))
    })?;
    fs4::available_space(existing).map_err(|e| {
        Error::Io(io::Error::new(
            e.kind(),
            format!("free space of {}: {e}", existing.display()),
        ))
    })
}
