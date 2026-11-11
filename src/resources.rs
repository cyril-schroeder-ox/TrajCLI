//! Best-effort preflight against Linux host and enclosing cgroup memory limits.
//! A check is not a reservation: another process can consume memory afterwards.
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MIB: u64 = 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Refusal {
    pub message: String,
    pub suggested_gib: u64,
}
type PendingRefusal = (Option<Refusal>, Option<(String, u64)>);
static REFUSAL: Mutex<PendingRefusal> = Mutex::new((None, None));

pub fn take_refusal() -> Option<Refusal> {
    REFUSAL.lock().ok()?.0.take()
}
pub fn permit_retry() {
    if let Ok(mut notice) = REFUSAL.lock() {
        notice.1 = None;
    }
}

fn with_headroom(bytes: u64) -> u64 {
    bytes.saturating_add(bytes.div_ceil(10).max(64 * MIB))
}

fn suggested_gib(current_mib: u64, additional: u64, available: u64) -> u64 {
    // Estimate the total working set after the operation, then allow 10%.
    // Round to whole GiB and offer at least one GiB above this allocation.
    let current = current_mib.saturating_mul(MIB);
    let projected = current.saturating_add(additional).saturating_sub(available);
    with_headroom(projected)
        .div_ceil(1024 * MIB)
        .max(current.div_ceil(1024 * MIB).saturating_add(1))
        .max(2)
}

fn remaining(directory: &Path, limit: &str, usage: &str) -> Option<u64> {
    let limit: u64 = std::fs::read_to_string(directory.join(limit))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let used: u64 = std::fs::read_to_string(directory.join(usage))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(limit.saturating_sub(used))
}

fn cgroup_remaining(root: &Path, relative: &Path, v2: bool) -> Option<u64> {
    let (limit, used) = if v2 {
        ("memory.max", "memory.current")
    } else {
        ("memory.limit_in_bytes", "memory.usage_in_bytes")
    };
    let mut directory = root.join(relative.strip_prefix("/").unwrap_or(relative));
    let mut available: Option<u64> = None;
    while directory.starts_with(root) {
        if let Some(bytes) = remaining(&directory, limit, used) {
            available = Some(available.map_or(bytes, |old| old.min(bytes)));
        }
        if directory == root || !directory.pop() {
            break;
        }
    }
    available
}

pub fn available() -> Option<u64> {
    let host = std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| {
        s.lines().find_map(|line| {
            line.strip_prefix("MemAvailable:")
                .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
                .map(|n| n.saturating_mul(1024))
        })
    });
    let groups = std::fs::read_to_string("/proc/self/cgroup").ok();
    let mut available = host;
    for line in groups.as_deref().unwrap_or("").lines() {
        let parts: Vec<_> = line.splitn(3, ':').collect();
        if parts.len() != 3 {
            continue;
        }
        let (root, v2) = if parts[1].is_empty() {
            (PathBuf::from("/sys/fs/cgroup"), true)
        } else if parts[1].split(',').any(|s| s == "memory") {
            (PathBuf::from("/sys/fs/cgroup/memory"), false)
        } else {
            continue;
        };
        // Kernel-provided paths must still stay below the mounted hierarchy.
        let path = Path::new(parts[2]);
        if path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        {
            continue;
        }
        if let Some(bytes) = cgroup_remaining(&root, path, v2) {
            available = Some(available.map_or(bytes, |old| old.min(bytes)));
        }
    }
    available
}

pub fn require_bytes(additional: u64, operation: &str) -> anyhow::Result<()> {
    if let Some(available) = available() {
        let needed = with_headroom(additional);
        if needed > available {
            let message = format!(
                "Not enough memory for {operation}: about {} MiB additional plus {} MiB headroom required, {} MiB available. The operation was refused; the current session stays open.",
                additional.div_ceil(MIB),
                needed.saturating_sub(additional).div_ceil(MIB),
                available / MIB
            );
            let current = crate::branding::var_os("TRAJCLI_ALLOCATION_MIB")
                .and_then(|v| v.into_string().ok())
                .ok_or(std::env::VarError::NotPresent)
                .ok()
                .or_else(|| std::env::var("SLURM_MEM_PER_NODE").ok())
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if let Ok(mut notice) = REFUSAL.lock() {
                let key = (operation.to_owned(), additional);
                if notice.1.as_ref() != Some(&key) {
                    notice.0 = Some(Refusal {
                        message: message.clone(),
                        suggested_gib: suggested_gib(current, additional, available),
                    });
                    notice.1 = Some(key);
                }
            }
            anyhow::bail!(
                "{message} Relaunch from a login shell with more memory, for example trajcli --mem {}G.",
                suggested_gib(current, additional, available)
            );
        }
    }
    Ok(())
}

pub fn structure(path: &str) -> anyhow::Result<()> {
    permit_retry();
    let bytes = std::fs::metadata(path)?.len();
    require_bytes(
        bytes.saturating_mul(16).saturating_add(128 * MIB),
        "opening this structure",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggestions_include_existing_working_set_and_headroom() {
        assert_eq!(with_headroom(100 * MIB), 164 * MIB);
        assert_eq!(with_headroom(1000 * MIB), 1100 * MIB);
        assert_eq!(suggested_gib(1024, 1024 * MIB, 512 * MIB), 2);
        assert_eq!(suggested_gib(4096, 1024 * MIB, 512 * MIB), 5);
        assert!(suggested_gib(0, 8192 * MIB, MIB) >= 9);
    }
    #[test]
    fn nested_cgroups_respect_tighter_parent_and_current_usage() {
        let root = tempfile::tempdir().unwrap();
        let child = root.path().join("slurm/job/step");
        std::fs::create_dir_all(&child).unwrap();
        for (path, limit, used) in [
            (root.path(), "max", "0"),
            (child.parent().unwrap(), "1024", "700"),
            (&child, "1000", "400"),
        ] {
            std::fs::write(path.join("memory.max"), limit).unwrap();
            std::fs::write(path.join("memory.current"), used).unwrap();
        }
        assert_eq!(
            cgroup_remaining(root.path(), Path::new("/slurm/job/step"), true),
            Some(324)
        );
        std::fs::write(child.join("memory.current"), "1200").unwrap();
        assert_eq!(
            cgroup_remaining(root.path(), Path::new("slurm/job/step"), true),
            Some(0)
        );
        assert_eq!(
            cgroup_remaining(root.path(), Path::new("missing"), false),
            None
        );
    }
}
