//! The disks: which are worth showing, how full they are, and what is read and written.

use super::*;
use serde_json::{Value, json};
use std::ffi::CString;

const DISKS: usize = 4;
/// Smaller than this is a boot partition or the like.
const SMALL: u64 = 3_000_000_000;

/// The disks worth showing, with how full they are, as df counts it.
pub(super) fn disks(mounts: &str) -> Vec<Value> {
    let full = |(name, path): (String, String)| {
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        let at = CString::new(path.as_bytes()).ok()?;
        if unsafe { libc::statvfs(at.as_ptr(), &mut s) } != 0 {
            return None;
        }
        // The sizes of these differ between machines.
        #[allow(clippy::unnecessary_cast)]
        let (size, all, free, open) = (s.f_frsize as u64, s.f_blocks as u64, s.f_bfree as u64, s.f_bavail as u64);
        let (all, used) = (all * size, all.saturating_sub(free) * size);
        (path == "/" || all >= SMALL)
            .then(|| json!({ "name": name, "path": path, "all": all, "used": used, "free": open * size }))
    };
    places(mounts).into_iter().filter_map(full).take(DISKS).collect()
}
/// The mount points of the local disks, by name and path, the system's first.
fn places(mounts: &str) -> Vec<(String, String)> {
    // Of two things mounted on one path only the later one is visible.
    let mut seen: Vec<(String, &str, &str)> = Vec::new();
    for line in mounts.lines() {
        let mut words = line.split(' ');
        let (Some(source), Some(path), Some(kind)) = (words.next(), words.next(), words.next()) else { continue };
        let path = plain(path);
        seen.retain(|s| s.0 != path);
        seen.push((path, source, kind));
    }
    let mut found: Vec<(&str, String)> = Vec::new();
    for (path, source, kind) in seen {
        let device = match kind {
            // All datasets of a pool share its room.
            "zfs" => source.split('/').next().unwrap_or(source),
            "bcachefs" => source,
            "squashfs" | "iso9660" | "udf" | "erofs" => continue,
            _ if !source.starts_with("/dev/") || source.starts_with("/dev/loop") => continue,
            _ => source,
        };
        match found.iter_mut().find(|f| f.0 == device) {
            Some(known) if path.len() < known.1.len() => known.1 = path,
            Some(_) => {}
            None => found.push((device, path)),
        }
    }
    let mut places: Vec<_> = found.into_iter().map(|(_, path)| (called_disk(&path), path)).collect();
    places.sort_by_key(|(_, path)| (path != "/", path != "/home", path.len()));
    places
}
fn called_disk(path: &str) -> String {
    match path {
        "/" => "System".into(),
        "/home" => "Home".into(),
        _ => last(path).to_owned(),
    }
}
/// The list of mounts writes spaces and the like as \040.
fn plain(path: &str) -> String {
    let (from, mut to) = (path.as_bytes(), Vec::with_capacity(path.len()));
    let mut i = 0;
    while i < from.len() {
        let code = path.get(i + 1..i + 4).filter(|_| from[i] == b'\\').and_then(|c| u8::from_str_radix(c, 8).ok());
        to.push(code.unwrap_or(from[i]));
        i += if code.is_some() { 4 } else { 1 };
    }
    String::from_utf8_lossy(&to).into_owned()
}
/// A line of /proc/diskstats: the name, bytes read, bytes written. It counts in units of
/// 512 bytes on every disk.
pub(super) fn moved(line: &str) -> Option<(&str, u64, u64)> {
    let mut words = line.split_ascii_whitespace().skip(2);
    let name = words.next()?;
    let read = words.nth(2)?.parse::<u64>().ok()?;
    let written = words.nth(3)?.parse::<u64>().ok()?;
    Some((name, read * 512, written * 512))
}
/// Whether it is a disk, and not a layer over another one or a part of memory.
pub(super) fn physical(name: &str) -> bool {
    !["loop", "ram", "zram", "dm-", "md", "sr", "fd"]
        .iter()
        .any(|p| name.strip_prefix(p).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit() || c == '_')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disks_from_mounts() {
        let of = |t: &str| places(t).into_iter().map(|(n, p)| format!("{n} {p}")).collect::<Vec<_>>();
        let mounts = "proc /proc proc rw 0 0\n\
            /dev/nvme0n1p2 /nix/store btrfs ro,subvol=/nix 0 0\n\
            /dev/nvme0n1p2 / btrfs rw,subvol=/root 0 0\n\
            /dev/nvme0n1p2 /home btrfs rw,subvol=/home 0 0\n\
            /dev/nvme0n1p1 /boot vfat rw 0 0\n\
            /dev/loop3 /snap/core/1 squashfs ro 0 0\n\
            tmpfs /tmp tmpfs rw 0 0\n\
            systemd-1 /mnt/big autofs rw 0 0\n\
            /dev/sda1 /mnt/big ext4 rw 0 0\n\
            /dev/sda1 /srv/a/bind ext4 rw 0 0\n\
            /dev/sdb1 /run/media/me/My\\040Disk ext4 rw 0 0\n\
            server:/x /net nfs rw 0 0\n";
        assert_eq!(of(mounts), ["System /", "boot /boot", "big /mnt/big", "My Disk /run/media/me/My Disk"]);
        let pool = "tank/root / zfs rw 0 0\ntank/home /home zfs rw 0 0\n/dev/sdc:/dev/sdd /home/me bcachefs rw 0 0\n";
        assert_eq!(of(pool), ["System /", "me /home/me"]);
        assert_eq!(of("/dev/sda2 /home ext4 rw 0 0\n/dev/sda1 / ext4 rw 0 0\n"), ["System /", "Home /home"]);
        // Hidden under something that is not a disk.
        assert_eq!(of("/dev/sda1 /x ext4 rw 0 0\ntmpfs /x tmpfs rw 0 0\n"), [""; 0]);
    }

    #[test]
    fn disk_counters() {
        assert_eq!(moved(" 259 0 nvme0n1 10 0 8 5 20 0 16 7 0 1 2 3"), Some(("nvme0n1", 4096, 8192)));
        assert_eq!(moved(" 259 0 nvme0n1"), None);
        for name in ["sda", "nvme0n1", "vda", "mmcblk0", "nbd0"] {
            assert!(physical(name), "{name}");
        }
        for name in ["loop0", "ram1", "zram0", "dm-0", "md127", "md_d0", "sr0"] {
            assert!(!physical(name), "{name}");
        }
    }
}
