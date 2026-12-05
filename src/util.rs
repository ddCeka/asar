use std::path::{Component, Path};

pub const fn align_size(size: usize) -> usize {
    // ASAR headers are padded to 4-byte boundaries.
    size.next_multiple_of(4)
}

pub fn read_u32(buffer: &[u8]) -> u32 {
    let bytes: [u8; 4] = buffer[..4]
        .try_into()
        .expect("slice must be at least 4 bytes");
    u32::from_le_bytes(bytes)
}

pub fn write_u32(buffer: &mut [u8], value: u32) {
    buffer[..4].copy_from_slice(&value.to_le_bytes());
}

/// Rejects traversal components (`..`, root `/`, or prefixes) to prevent directory escape.
pub fn sanitize_archive_path(path: &Path) -> Option<&Path> {
    if path.as_os_str().is_empty() {
        return None;
    }
    if path.components().all(|c| matches!(c, Component::Normal(_))) {
        Some(path)
    } else {
        None
    }
}
