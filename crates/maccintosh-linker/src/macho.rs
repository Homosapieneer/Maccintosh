//! Mach-O 64-bit format constants and raw struct definitions.
//!
//! All values are little-endian (x86-64 target). Field names mirror those in
//! Apple's `<mach-o/loader.h>` and `<mach-o/nlist.h>` so it is easy to
//! cross-reference against the official headers.
//!
//! References:
//! - https://github.com/apple-oss-distributions/xnu/blob/main/EXTERNAL_HEADERS/mach-o/loader.h
//! - https://github.com/apple-oss-distributions/xnu/blob/main/EXTERNAL_HEADERS/mach-o/nlist.h

// ---------------------------------------------------------------------------
// Magic numbers
// ---------------------------------------------------------------------------

/// Magic for a 64-bit Mach-O file (little-endian host).
pub const MH_MAGIC_64: u32 = 0xFEED_FACF;

// ---------------------------------------------------------------------------
// CPU type / subtype
// ---------------------------------------------------------------------------

pub const CPU_TYPE_X86_64: u32    = 0x0100_0007;
pub const CPU_SUBTYPE_ALL: u32    = 0x0000_0003;

// ---------------------------------------------------------------------------
// File type
// ---------------------------------------------------------------------------

/// A demand-paged executable.
pub const MH_EXECUTE: u32 = 0x2;

// ---------------------------------------------------------------------------
// Header flags
// ---------------------------------------------------------------------------

/// The binary was linked with two-level namespace.
pub const MH_TWOLEVEL: u32       = 0x0000_0080;
/// `dyld` should handle PIE.
pub const MH_PIE: u32            = 0x0020_0000;

// ---------------------------------------------------------------------------
// Load command identifiers
// ---------------------------------------------------------------------------

pub const LC_SEGMENT_64:      u32 = 0x19;
pub const LC_SYMTAB:          u32 = 0x02;
pub const LC_DYSYMTAB:        u32 = 0x0B;
pub const LC_LOAD_DYLINKER:   u32 = 0x0E;
pub const LC_LOAD_DYLIB:      u32 = 0x0C;
pub const LC_MAIN:            u32 = 0x8000_0028;
pub const LC_VERSION_MIN_MACOSX: u32 = 0x24;

// ---------------------------------------------------------------------------
// Section flags
// ---------------------------------------------------------------------------

pub const S_REGULAR:          u32 = 0x0;
pub const S_ZEROFILL:         u32 = 0x1;

// ---------------------------------------------------------------------------
// VM protection flags
// ---------------------------------------------------------------------------

pub const VM_PROT_NONE:    u32 = 0x00;
pub const VM_PROT_READ:    u32 = 0x01;
pub const VM_PROT_WRITE:   u32 = 0x02;
pub const VM_PROT_EXECUTE: u32 = 0x04;

// ---------------------------------------------------------------------------
// nlist_64 type byte fields
// ---------------------------------------------------------------------------

/// Symbol is undefined (import from dylib).
pub const N_UNDF: u8 = 0x00;
/// Symbol is defined in a section.
pub const N_SECT: u8 = 0x0E;
/// External visibility bit.
pub const N_EXT:  u8 = 0x01;

// ---------------------------------------------------------------------------
// Relocation: r_type values for X86_64
// ---------------------------------------------------------------------------

/// 32-bit PC-relative displacement.
pub const X86_64_RELOC_BRANCH:  u8 = 2;
/// 64-bit absolute address.
pub const X86_64_RELOC_UNSIGNED: u8 = 0;
/// 32-bit PC-relative (for RIP-relative data refs).
pub const X86_64_RELOC_SIGNED:  u8 = 1;

// ---------------------------------------------------------------------------
// Layout constants
// ---------------------------------------------------------------------------

/// Size of the `mach_header_64` struct.
pub const MACH_HEADER_SIZE: usize = 32;
/// Size of one `segment_command_64`.
pub const SEGMENT_CMD_SIZE: usize = 72;
/// Size of one `section_64` struct embedded inside a segment.
pub const SECTION_64_SIZE: usize  = 80;
/// Size of `symtab_command`.
pub const SYMTAB_CMD_SIZE: usize  = 24;
/// Size of `dysymtab_command`.
pub const DYSYMTAB_CMD_SIZE: usize = 80;
/// Size of `dylinker_command` header (before name string).
pub const DYLINKER_CMD_HEADER: usize = 12;
/// Size of `dylib_command` header (before name string).
pub const DYLIB_CMD_HEADER: usize = 24;
/// Size of `entry_point_command` (LC_MAIN).
pub const LC_MAIN_SIZE: usize = 24;
/// Size of `version_min_command`.
pub const VERSION_MIN_SIZE: usize = 16;
/// Size of one `nlist_64` entry.
pub const NLIST64_SIZE: usize = 16;
/// Size of one `relocation_info` entry.
pub const RELOC_INFO_SIZE: usize = 8;

// ---------------------------------------------------------------------------
// Virtual address layout (position-independent; base chosen to match ld defaults)
// ---------------------------------------------------------------------------

/// Default load address for the __TEXT segment on macOS x86-64.
pub const TEXT_VMADDR: u64 = 0x0000_0001_0000_0000;
/// Page size used for segment alignment.
pub const PAGE_SIZE: u64   = 0x1000;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Round `v` up to the next multiple of `align` (which must be a power of 2).
#[inline]
pub fn align_up(v: usize, align: usize) -> usize {
    debug_assert!(align.is_power_of_two());
    (v + align - 1) & !(align - 1)
}

/// Round `v` up to the next page boundary.
#[inline]
pub fn page_align(v: usize) -> usize {
    align_up(v, PAGE_SIZE as usize)
}

/// Encode a macOS version as a packed u32: `major << 16 | minor << 8 | patch`.
pub fn macos_version(major: u16, minor: u8, patch: u8) -> u32 {
    ((major as u32) << 16) | ((minor as u32) << 8) | (patch as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_up_power_of_two() {
        assert_eq!(align_up(0, 16), 0);
        assert_eq!(align_up(1, 16), 16);
        assert_eq!(align_up(16, 16), 16);
        assert_eq!(align_up(17, 16), 32);
    }

    #[test]
    fn page_align_multiples() {
        assert_eq!(page_align(0), 0);
        assert_eq!(page_align(1), 0x1000);
        assert_eq!(page_align(0x1000), 0x1000);
        assert_eq!(page_align(0x1001), 0x2000);
    }

    #[test]
    fn macos_version_encoding() {
        // macOS 12.0.0
        assert_eq!(macos_version(12, 0, 0), 0x000C_0000);
        // macOS 13.2.1
        assert_eq!(macos_version(13, 2, 1), 0x000D_0201);
    }

    #[test]
    fn magic_sanity() {
        assert_eq!(MH_MAGIC_64, 0xFEED_FACF);
    }
}
