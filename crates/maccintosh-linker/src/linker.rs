//! The Mach-O binary assembler.
//!
//! [`Linker`] merges one or more [`ObjectFile`]s into a single executable
//! byte stream. The process has five phases:
//!
//! 1. **Merge sections** -- concatenate `text`, `rodata`, `data`, `bss`
//!    across all objects.
//! 2. **Assign virtual addresses** -- compute the VM layout of each section
//!    and segment.
//! 3. **Build symbol table** -- collect all defined and undefined symbols,
//!    compute their final addresses.
//! 4. **Apply relocations** -- patch every relocation entry using the
//!    resolved symbol addresses.
//! 5. **Emit binary** -- write the Mach-O header, load commands, section
//!    bodies, symbol table, and string table.

use std::collections::HashMap;

use maccintosh_codegen::{
    reloc::{ExportSection, ObjectFile, RelocationKind},
};

use crate::{
    error::LinkerError,
    macho::*,
    strtab::StringTable,
    symtab::{SymbolTableBuilder},
};

type Result<T> = std::result::Result<T, LinkerError>;

// ---------------------------------------------------------------------------
// Fixed strings embedded in load commands
// ---------------------------------------------------------------------------

const DYLINKER_PATH: &str = "/usr/lib/dyld\0";
const LIBSYSTEM_PATH: &str = "/usr/lib/libSystem.B.dylib\0";

/// Target macOS version baked into the binary: 12.0.0
const MACOS_MIN_VERSION: u32 = 0x000C_0000;

// ---------------------------------------------------------------------------
// Linker
// ---------------------------------------------------------------------------

/// The Mach-O linker.
pub struct Linker {
    /// Whether to mark the output as position-independent (MH_PIE).
    pub pie: bool,
    /// Minimum macOS deployment target (packed: major<<16 | minor<<8 | patch).
    pub min_macos: u32,
}

impl Linker {
    pub fn new() -> Self {
        Self {
            pie:       true,
            min_macos: MACOS_MIN_VERSION,
        }
    }

    /// Links the given object files into a flat Mach-O binary.
    pub fn link(&self, objects: &[ObjectFile]) -> Result<Vec<u8>> {
        // ----------------------------------------------------------------
        // Phase 1: Merge section bytes from all objects
        // ----------------------------------------------------------------
        let mut text_bytes:   Vec<u8> = Vec::new();
        let mut rodata_bytes: Vec<u8> = Vec::new();
        let mut data_bytes:   Vec<u8> = Vec::new();
        let mut bss_size:     usize   = 0;

        // Track the byte offset at which each object's text section starts
        // in the merged text section. Needed for relocation resolution.
        let mut obj_text_base:   Vec<usize> = Vec::new();
        let mut obj_rodata_base: Vec<usize> = Vec::new();
        let mut obj_data_base:   Vec<usize> = Vec::new();

        for obj in objects {
            obj_text_base.push(text_bytes.len());
            text_bytes.extend_from_slice(&obj.text.bytes);

            obj_rodata_base.push(rodata_bytes.len());
            rodata_bytes.extend_from_slice(&obj.rodata.bytes);

            obj_data_base.push(data_bytes.len());
            data_bytes.extend_from_slice(&obj.data.bytes);

            bss_size += obj.bss.len();
        }

        // Pad sections to their required alignments.
        let text_size   = align_up(text_bytes.len(),   16);
        let rodata_size = align_up(rodata_bytes.len(),  8);
        let data_size   = align_up(data_bytes.len(),    8);
        text_bytes.resize(text_size, 0x90);      // pad text with NOP
        rodata_bytes.resize(rodata_size, 0);
        data_bytes.resize(data_size, 0);

        // ----------------------------------------------------------------
        // Phase 2: Compute load-command sizes to find file offsets
        // ----------------------------------------------------------------

        // We emit these load commands (in order):
        //  LC_SEGMENT_64 __TEXT   (2 sections: __text, __const)
        //  LC_SEGMENT_64 __DATA   (2 sections: __data, __bss)
        //  LC_VERSION_MIN_MACOSX
        //  LC_SYMTAB
        //  LC_DYSYMTAB
        //  LC_LOAD_DYLINKER
        //  LC_LOAD_DYLIB  (libSystem.B)
        //  LC_MAIN

        let dylinker_name_len  = DYLINKER_PATH.len();
        let dylinker_cmd_size  = align_up(DYLINKER_CMD_HEADER + dylinker_name_len, 8);
        let libsys_name_len    = LIBSYSTEM_PATH.len();
        let libsys_cmd_size    = align_up(DYLIB_CMD_HEADER + libsys_name_len, 8);

        let lc_text_size  = SEGMENT_CMD_SIZE + 2 * SECTION_64_SIZE;
        let lc_data_size  = SEGMENT_CMD_SIZE + 2 * SECTION_64_SIZE;
        let lc_linkedit   = SEGMENT_CMD_SIZE; // __LINKEDIT has no embedded sections

        let total_lc_size = lc_text_size
            + lc_data_size
            + lc_linkedit
            + VERSION_MIN_SIZE
            + SYMTAB_CMD_SIZE
            + DYSYMTAB_CMD_SIZE
            + dylinker_cmd_size
            + libsys_cmd_size
            + LC_MAIN_SIZE;

        let num_load_cmds: u32 = 9; // one per LC_* above

        let header_and_lc = MACH_HEADER_SIZE + total_lc_size;

        // ----------------------------------------------------------------
        // Phase 3: Virtual address layout
        // ----------------------------------------------------------------

        // __TEXT segment: starts at TEXT_VMADDR, covers header+LCs+text+rodata
        let text_file_off:   usize = header_and_lc;
        let rodata_file_off: usize = text_file_off + text_size;

        let text_seg_file_off: usize = 0; // segment starts at file offset 0
        let text_seg_file_size = page_align(header_and_lc + text_size + rodata_size);
        let text_seg_vmaddr: u64 = TEXT_VMADDR;
        let text_seg_vmsize: u64 = text_seg_file_size as u64;

        let text_sect_vmaddr:   u64 = TEXT_VMADDR + text_file_off as u64;
        let rodata_sect_vmaddr: u64 = TEXT_VMADDR + rodata_file_off as u64;

        // __DATA segment: immediately after __TEXT (on next page boundary)
        let data_seg_file_off:  usize = text_seg_file_size;
        let data_file_off:      usize = data_seg_file_off;
        let bss_file_off:       usize = data_file_off + data_size;
        let data_seg_file_size: usize = page_align(data_size + bss_size);
        let data_seg_vmaddr:    u64   = TEXT_VMADDR + text_seg_file_size as u64;
        let data_seg_vmsize:    u64   = data_seg_file_size as u64;
        let data_sect_vmaddr:   u64   = data_seg_vmaddr;
        let bss_sect_vmaddr:    u64   = data_seg_vmaddr + data_size as u64;

        // __LINKEDIT: after __DATA
        let linkedit_file_off: usize = data_seg_file_off + data_seg_file_size;
        let linkedit_vmaddr:   u64   = data_seg_vmaddr + data_seg_file_size as u64;

        // ----------------------------------------------------------------
        // Phase 4: Build symbol table
        // ----------------------------------------------------------------

        // Collect all defined symbols with their final VM addresses.
        let mut defined_syms: HashMap<String, u64> = HashMap::new();

        for (oi, obj) in objects.iter().enumerate() {
            let tbase = obj_text_base[oi];
            let dbase = obj_data_base[oi];
            for exp in &obj.exports {
                let addr = match exp.section {
                    ExportSection::Text   => text_sect_vmaddr + (tbase + exp.offset) as u64,
                    ExportSection::Data   => data_sect_vmaddr + (dbase + exp.offset) as u64,
                    ExportSection::RoData => rodata_sect_vmaddr + (obj_rodata_base[oi] + exp.offset) as u64,
                    ExportSection::Bss    => bss_sect_vmaddr,
                };
                if defined_syms.contains_key(&exp.name) {
                    return Err(LinkerError::DuplicateSymbol { name: exp.name.clone() });
                }
                defined_syms.insert(exp.name.clone(), addr);
            }
        }

        // Verify a `main` entry point exists.
        let main_addr = defined_syms.get("main").copied()
            .ok_or(LinkerError::NoEntryPoint)?;
        let main_text_offset = main_addr - text_sect_vmaddr;

        let mut strtab  = StringTable::new();
        let mut symbuilder = SymbolTableBuilder::new();

        // Add all exported symbols.
        for (name, &addr) in &defined_syms {
            // Determine which section (1 = __text, 2 = __const, 3 = __data, 4 = __bss)
            let sect = if addr >= bss_sect_vmaddr { 4u8 }
                       else if addr >= data_sect_vmaddr { 3u8 }
                       else if addr >= rodata_sect_vmaddr { 2u8 }
                       else { 1u8 };
            let prefixed = format!("_{}", name);
            symbuilder.add_defined(&prefixed, sect, addr, &mut strtab);
        }

        // Collect all imports.
        let mut all_imports: Vec<String> = Vec::new();
        for obj in objects {
            for imp in &obj.imports {
                if !all_imports.contains(imp) {
                    all_imports.push(imp.clone());
                }
            }
        }
        for imp in &all_imports {
            let prefixed = format!("_{}", imp);
            symbuilder.add_undefined(&prefixed, &mut strtab);
        }

        let (symtab_bytes, dysym_off) = symbuilder.serialise();
        let strtab_bytes = strtab.bytes().to_vec();

        let symtab_file_off  = linkedit_file_off;
        let strtab_file_off  = symtab_file_off + symtab_bytes.len();
        let linkedit_size    = page_align(symtab_bytes.len() + strtab_bytes.len());
        let linkedit_vmsize  = linkedit_size as u64;

        // ----------------------------------------------------------------
        // Phase 5: Apply relocations
        // ----------------------------------------------------------------

        for (oi, obj) in objects.iter().enumerate() {
            let tbase = obj_text_base[oi];
            let rbase = obj_rodata_base[oi];

            for reloc in &obj.text.relocs {
                let patch_addr = tbase + reloc.offset;
                let sym_addr = match defined_syms.get(&reloc.symbol) {
                    Some(&a) => a,
                    None => {
                        // Undefined symbols patch with 0; the dynamic linker resolves them.
                        0u64
                    }
                };
                match reloc.kind {
                    RelocationKind::PcRel32 => {
                        // The patch site is at `patch_addr` in the merged text.
                        // The instruction end (next PC) = patch_addr + 4.
                        let pc = text_sect_vmaddr + (patch_addr + 4) as u64;
                        let disp = sym_addr.wrapping_add(reloc.addend as u64).wrapping_sub(pc) as i64;
                        if disp < i32::MIN as i64 || disp > i32::MAX as i64 {
                            return Err(LinkerError::RelocationOverflow {
                                name: reloc.symbol.clone(),
                                disp,
                            });
                        }
                        let patch = &mut text_bytes[patch_addr..patch_addr + 4];
                        patch.copy_from_slice(&(disp as i32).to_le_bytes());
                    }
                    RelocationKind::Abs64 => {
                        let patch = &mut text_bytes[patch_addr..patch_addr + 8];
                        patch.copy_from_slice(&sym_addr.to_le_bytes());
                    }
                    RelocationKind::Abs32 => {
                        let patch = &mut text_bytes[patch_addr..patch_addr + 4];
                        patch.copy_from_slice(&(sym_addr as u32).to_le_bytes());
                    }
                }
            }

            // rodata relocations (e.g. float constant labels) -- abs64
            for reloc in &obj.rodata.relocs {
                let patch_addr = rbase + reloc.offset;
                if let RelocationKind::Abs64 = reloc.kind {
                    // Self-referential rodata labels: the address of the constant itself.
                    let addr = rodata_sect_vmaddr + patch_addr as u64;
                    let patch = &mut rodata_bytes[patch_addr..patch_addr + 8];
                    patch.copy_from_slice(&addr.to_le_bytes());
                }
            }
        }

        // ----------------------------------------------------------------
        // Phase 6: Emit the binary
        // ----------------------------------------------------------------

        let mut out: Vec<u8> = Vec::new();

        // --- Mach-O header (32 bytes) ---
        emit_u32(&mut out, MH_MAGIC_64);
        emit_u32(&mut out, CPU_TYPE_X86_64);
        emit_u32(&mut out, CPU_SUBTYPE_ALL);
        emit_u32(&mut out, MH_EXECUTE);
        emit_u32(&mut out, num_load_cmds);
        emit_u32(&mut out, total_lc_size as u32);
        emit_u32(&mut out, MH_TWOLEVEL | if self.pie { MH_PIE } else { 0 });
        emit_u32(&mut out, 0); // reserved

        // --- LC_SEGMENT_64 __TEXT ---
        emit_segment64(
            &mut out,
            b"__TEXT\0\0\0\0\0\0\0\0\0\0",
            text_seg_vmaddr, text_seg_vmsize,
            text_seg_file_off as u64, text_seg_file_size as u64,
            VM_PROT_READ | VM_PROT_EXECUTE,
            VM_PROT_READ | VM_PROT_EXECUTE,
            2, // nsects
        );
        emit_section64(
            &mut out,
            b"__text\0\0\0\0\0\0\0\0\0\0",
            b"__TEXT\0\0\0\0\0\0\0\0\0\0",
            text_sect_vmaddr,
            text_size as u64,
            text_file_off as u32,
            4, // align = 2^4 = 16
            0, 0,
            S_REGULAR,
        );
        emit_section64(
            &mut out,
            b"__const\0\0\0\0\0\0\0\0\0",
            b"__TEXT\0\0\0\0\0\0\0\0\0\0",
            rodata_sect_vmaddr,
            rodata_size as u64,
            rodata_file_off as u32,
            3, // align = 2^3 = 8
            0, 0,
            S_REGULAR,
        );

        // --- LC_SEGMENT_64 __DATA ---
        emit_segment64(
            &mut out,
            b"__DATA\0\0\0\0\0\0\0\0\0\0",
            data_seg_vmaddr, data_seg_vmsize,
            data_seg_file_off as u64, data_seg_file_size as u64,
            VM_PROT_READ | VM_PROT_WRITE,
            VM_PROT_READ | VM_PROT_WRITE,
            2,
        );
        emit_section64(
            &mut out,
            b"__data\0\0\0\0\0\0\0\0\0\0",
            b"__DATA\0\0\0\0\0\0\0\0\0\0",
            data_sect_vmaddr,
            data_size as u64,
            data_file_off as u32,
            3, 0, 0,
            S_REGULAR,
        );
        emit_section64(
            &mut out,
            b"__bss\0\0\0\0\0\0\0\0\0\0\0",
            b"__DATA\0\0\0\0\0\0\0\0\0\0",
            bss_sect_vmaddr,
            bss_size as u64,
            0, // bss has no file data
            3, 0, 0,
            S_ZEROFILL,
        );

        // --- LC_SEGMENT_64 __LINKEDIT ---
        emit_segment64(
            &mut out,
            b"__LINKEDIT\0\0\0\0\0\0",
            linkedit_vmaddr, linkedit_vmsize,
            linkedit_file_off as u64, linkedit_size as u64,
            VM_PROT_READ,
            VM_PROT_READ,
            0,
        );

        // --- LC_VERSION_MIN_MACOSX ---
        emit_u32(&mut out, LC_VERSION_MIN_MACOSX);
        emit_u32(&mut out, VERSION_MIN_SIZE as u32);
        emit_u32(&mut out, self.min_macos);
        emit_u32(&mut out, 0); // sdk version (0 = unspecified)

        // --- LC_SYMTAB ---
        emit_u32(&mut out, LC_SYMTAB);
        emit_u32(&mut out, SYMTAB_CMD_SIZE as u32);
        emit_u32(&mut out, symtab_file_off as u32);
        emit_u32(&mut out, symbuilder.total_count() as u32);
        emit_u32(&mut out, strtab_file_off as u32);
        emit_u32(&mut out, strtab_bytes.len() as u32);

        // --- LC_DYSYMTAB ---
        emit_u32(&mut out, LC_DYSYMTAB);
        emit_u32(&mut out, DYSYMTAB_CMD_SIZE as u32);
        emit_u32(&mut out, dysym_off.i_local_sym);
        emit_u32(&mut out, dysym_off.n_local_sym);
        emit_u32(&mut out, dysym_off.i_ext_def_sym);
        emit_u32(&mut out, dysym_off.n_ext_def_sym);
        emit_u32(&mut out, dysym_off.i_undef_sym);
        emit_u32(&mut out, dysym_off.n_undef_sym);
        // Remaining fields: tocoff, ntoc, modtaboff, nmodtab, extrefsymoff,
        // nextrefsyms, indirectsymoff, nindirectsyms, extreloff, nextrel,
        // locreloff, nlocrel -- all zero (not used for simple executables).
        for _ in 0..12 { emit_u32(&mut out, 0); }

        // --- LC_LOAD_DYLINKER ---
        emit_u32(&mut out, LC_LOAD_DYLINKER);
        emit_u32(&mut out, dylinker_cmd_size as u32);
        emit_u32(&mut out, DYLINKER_CMD_HEADER as u32); // name offset
        out.extend_from_slice(DYLINKER_PATH.as_bytes());
        // Pad to dylinker_cmd_size
        let cur = DYLINKER_CMD_HEADER + DYLINKER_PATH.len();
        for _ in cur..dylinker_cmd_size { out.push(0); }

        // --- LC_LOAD_DYLIB (libSystem.B) ---
        emit_u32(&mut out, LC_LOAD_DYLIB);
        emit_u32(&mut out, libsys_cmd_size as u32);
        emit_u32(&mut out, DYLIB_CMD_HEADER as u32); // name offset
        emit_u32(&mut out, 2);           // timestamp (dummy)
        emit_u32(&mut out, macos_version(1, 0, 0)); // current_version
        emit_u32(&mut out, macos_version(1, 0, 0)); // compatibility_version
        out.extend_from_slice(LIBSYSTEM_PATH.as_bytes());
        let cur = DYLIB_CMD_HEADER + LIBSYSTEM_PATH.len();
        for _ in cur..libsys_cmd_size { out.push(0); }

        // --- LC_MAIN ---
        emit_u32(&mut out, LC_MAIN);
        emit_u32(&mut out, LC_MAIN_SIZE as u32);
        emit_u64(&mut out, main_text_offset);    // entryoff: offset from start of __TEXT,__text
        emit_u64(&mut out, 0);                   // stacksize (0 = default)

        assert_eq!(out.len(), MACH_HEADER_SIZE + total_lc_size,
            "header+LC size mismatch: emitted {} expected {}",
            out.len(), MACH_HEADER_SIZE + total_lc_size);

        // --- Section bodies ---
        out.extend_from_slice(&text_bytes);
        out.extend_from_slice(&rodata_bytes);

        // Pad out to data segment file offset
        while out.len() < data_seg_file_off { out.push(0); }

        out.extend_from_slice(&data_bytes);
        // bss is zero-fill: no bytes to emit, just advance conceptually

        // Pad to linkedit
        while out.len() < linkedit_file_off { out.push(0); }

        // --- Symbol table and string table ---
        out.extend_from_slice(&symtab_bytes);
        out.extend_from_slice(&strtab_bytes);

        // Pad to page boundary
        while out.len() % (PAGE_SIZE as usize) != 0 { out.push(0); }

        Ok(out)
    }
}

impl Default for Linker {
    fn default() -> Self { Self::new() }
}

// ---------------------------------------------------------------------------
// Binary emission helpers
// ---------------------------------------------------------------------------

fn emit_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn emit_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Emits a `segment_command_64` (without embedded sections).
#[allow(clippy::too_many_arguments)]
fn emit_segment64(
    out:      &mut Vec<u8>,
    segname:  &[u8; 16],
    vmaddr:   u64,
    vmsize:   u64,
    fileoff:  u64,
    filesize: u64,
    maxprot:  u32,
    initprot: u32,
    nsects:   u32,
) {
    let cmd_size = SEGMENT_CMD_SIZE + nsects as usize * SECTION_64_SIZE;
    emit_u32(out, LC_SEGMENT_64);
    emit_u32(out, cmd_size as u32);
    out.extend_from_slice(segname);
    emit_u64(out, vmaddr);
    emit_u64(out, vmsize);
    emit_u64(out, fileoff);
    emit_u64(out, filesize);
    emit_u32(out, maxprot);
    emit_u32(out, initprot);
    emit_u32(out, nsects);
    emit_u32(out, 0); // flags
}

/// Emits a `section_64` struct embedded inside a segment command.
#[allow(clippy::too_many_arguments)]
fn emit_section64(
    out:      &mut Vec<u8>,
    sectname: &[u8; 16],
    segname:  &[u8; 16],
    addr:     u64,
    size:     u64,
    offset:   u32,
    align:    u32,
    reloff:   u32,
    nreloc:   u32,
    flags:    u32,
) {
    out.extend_from_slice(sectname);
    out.extend_from_slice(segname);
    emit_u64(out, addr);
    emit_u64(out, size);
    emit_u32(out, offset);
    emit_u32(out, align);
    emit_u32(out, reloff);
    emit_u32(out, nreloc);
    emit_u32(out, flags);
    emit_u32(out, 0); // reserved1
    emit_u32(out, 0); // reserved2
    emit_u32(out, 0); // reserved3
}
