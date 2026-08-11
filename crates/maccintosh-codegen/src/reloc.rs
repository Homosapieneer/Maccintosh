//! Relocatable object file representation.
//!
//! An [`ObjectFile`] is the output of compiling a single translation unit.
//! It holds raw byte sections alongside a relocation table. The linker
//! (`maccintosh-linker`) consumes this to produce the final Mach-O binary.

/// The kind of a relocation entry.
#[derive(Debug, Clone, PartialEq)]
pub enum RelocationKind {
    /// A 32-bit PC-relative displacement (used for `call rel32`, `jmp rel32`,
    /// `lea [rip+disp32]`, etc.). The offset stored in the instruction is
    /// relative to the *end* of the instruction (i.e. the next PC).
    PcRel32,
    /// An absolute 64-bit address.
    Abs64,
    /// A 32-bit absolute address (rare on macOS x86-64, mostly for data refs).
    Abs32,
}

/// A single relocation entry.
#[derive(Debug, Clone)]
pub struct Relocation {
    /// Byte offset within the owning section where the patch should be applied.
    pub offset: usize,
    /// Name of the target symbol.
    pub symbol: String,
    /// What kind of relocation to apply.
    pub kind:   RelocationKind,
    /// Addend to apply in addition to the symbol address.
    pub addend: i64,
}

impl Relocation {
    pub fn pcrel32(offset: usize, symbol: impl Into<String>) -> Self {
        Self { offset, symbol: symbol.into(), kind: RelocationKind::PcRel32, addend: -4 }
    }

    pub fn abs64(offset: usize, symbol: impl Into<String>) -> Self {
        Self { offset, symbol: symbol.into(), kind: RelocationKind::Abs64, addend: 0 }
    }
}

/// A named section of bytes.
#[derive(Debug, Clone)]
pub struct Section {
    /// Mach-O segment/section name, e.g. `__TEXT,__text` or `__DATA,__data`.
    pub name:  String,
    /// Raw bytes.
    pub bytes: Vec<u8>,
    /// Relocations that apply to this section's bytes.
    pub relocs: Vec<Relocation>,
    /// Required alignment (power of two).
    pub align: usize,
}

impl Section {
    pub fn new(name: impl Into<String>, align: usize) -> Self {
        Self { name: name.into(), bytes: Vec::new(), relocs: Vec::new(), align }
    }

    /// Appends bytes and returns the offset of the first appended byte.
    pub fn emit(&mut self, bytes: &[u8]) -> usize {
        let off = self.bytes.len();
        self.bytes.extend_from_slice(bytes);
        off
    }

    /// Current byte length.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Patches a 32-bit little-endian value at `offset`.
    pub fn patch_i32(&mut self, offset: usize, value: i32) {
        self.bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    /// Patches a 64-bit little-endian value at `offset`.
    pub fn patch_u64(&mut self, offset: usize, value: u64) {
        self.bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
}

/// The complete output of one codegen pass: sections + symbol definitions.
#[derive(Debug, Default)]
pub struct ObjectFile {
    /// Machine code (`__TEXT,__text`).
    pub text:    Section,
    /// Read-only data -- string literals, float constants (`__TEXT,__const`).
    pub rodata:  Section,
    /// Mutable global data (`__DATA,__data`).
    pub data:    Section,
    /// Zero-initialised data (`__DATA,__bss`).
    pub bss:     Section,
    /// Exported symbol definitions: name -> offset within `text` or `data`.
    pub exports: Vec<ExportedSymbol>,
    /// Undefined symbols this object requires from other objects or dylibs.
    pub imports: Vec<String>,
}

impl ObjectFile {
    pub fn new() -> Self {
        Self {
            text:    Section::new("__TEXT,__text",    16),
            rodata:  Section::new("__TEXT,__const",   8),
            data:    Section::new("__DATA,__data",    8),
            bss:     Section::new("__DATA,__bss",     8),
            exports: Vec::new(),
            imports: Vec::new(),
        }
    }
}

/// A symbol defined in this object file.
#[derive(Debug, Clone)]
pub struct ExportedSymbol {
    pub name:    String,
    pub section: ExportSection,
    pub offset:  usize,
    pub global:  bool,
}

/// Which section an exported symbol lives in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExportSection {
    Text,
    Data,
    Bss,
    RoData,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_emit_and_patch() {
        let mut s = Section::new("__TEXT,__text", 16);
        let off = s.emit(&[0x00, 0x00, 0x00, 0x00]);
        s.patch_i32(off, 42_i32);
        assert_eq!(&s.bytes[off..off + 4], &42_i32.to_le_bytes());
    }

    #[test]
    fn relocation_pcrel32_addend() {
        let r = Relocation::pcrel32(10, "foo");
        assert_eq!(r.addend, -4);
        assert_eq!(r.symbol, "foo");
    }

    #[test]
    fn object_file_default_section_names() {
        let obj = ObjectFile::new();
        assert_eq!(obj.text.name, "__TEXT,__text");
        assert_eq!(obj.rodata.name, "__TEXT,__const");
        assert_eq!(obj.data.name, "__DATA,__data");
        assert_eq!(obj.bss.name, "__DATA,__bss");
    }
}
