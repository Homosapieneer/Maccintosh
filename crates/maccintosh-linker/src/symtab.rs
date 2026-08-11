//! Symbol table builder.
//!
//! Builds the `nlist_64` array that Mach-O embeds after the last section.
//! Symbols are split into two groups as required by `LC_DYSYMTAB`:
//!
//! 1. **Local** symbols -- defined in this file, not exported.
//! 2. **External defined** symbols -- exported to other objects / the dynamic linker.
//! 3. **Undefined** symbols -- imports from dylibs (sorted alphabetically).

use crate::{
    macho::{N_EXT, N_SECT, N_UNDF, NLIST64_SIZE},
    strtab::StringTable,
};

/// One entry in the symbol table, before serialisation.
#[derive(Debug, Clone)]
pub struct NlistEntry {
    /// Index into the string table.
    pub n_strx:  u32,
    /// Type byte: combination of N_* constants.
    pub n_type:  u8,
    /// 1-based section index (0 = NO_SECT).
    pub n_sect:  u8,
    /// Flags / stab description.
    pub n_desc:  u16,
    /// Symbol value (address for defined symbols, 0 for undefined).
    pub n_value: u64,
}

impl NlistEntry {
    /// Serialises this entry as 16 little-endian bytes.
    pub fn to_bytes(&self) -> [u8; NLIST64_SIZE] {
        let mut b = [0u8; NLIST64_SIZE];
        b[0..4].copy_from_slice(&self.n_strx.to_le_bytes());
        b[4]   = self.n_type;
        b[5]   = self.n_sect;
        b[6..8].copy_from_slice(&self.n_desc.to_le_bytes());
        b[8..16].copy_from_slice(&self.n_value.to_le_bytes());
        b
    }
}

/// Collects all symbols and produces the final `nlist_64` byte stream plus
/// the associated string table and `LC_DYSYMTAB` bookkeeping values.
#[derive(Debug, Default)]
pub struct SymbolTableBuilder {
    /// External-defined symbols (exported functions, public globals).
    pub ext_defined: Vec<NlistEntry>,
    /// Undefined symbols (extern declarations, dylib imports).
    pub undefined:   Vec<NlistEntry>,
    /// Local symbols (static functions, internal globals).
    pub local:       Vec<NlistEntry>,
}

impl SymbolTableBuilder {
    pub fn new() -> Self { Self::default() }

    /// Adds an externally defined symbol (a function or global defined here
    /// and visible to the linker).
    pub fn add_defined(&mut self, name: &str, sect_idx: u8, address: u64, strtab: &mut StringTable) {
        let n_strx = strtab.add(name);
        self.ext_defined.push(NlistEntry {
            n_strx,
            n_type:  N_SECT | N_EXT,
            n_sect:  sect_idx,
            n_desc:  0,
            n_value: address,
        });
    }

    /// Adds an undefined (imported) symbol.
    pub fn add_undefined(&mut self, name: &str, strtab: &mut StringTable) {
        // Avoid duplicate undefined entries.
        if self.undefined.iter().any(|e| e.n_strx == strtab.add(name)) {
            return;
        }
        let n_strx = strtab.add(name);
        self.undefined.push(NlistEntry {
            n_strx,
            n_type:  N_UNDF | N_EXT,
            n_sect:  0,
            n_desc:  0,
            n_value: 0,
        });
    }

    /// Adds a local (file-scope) defined symbol.
    pub fn add_local(&mut self, name: &str, sect_idx: u8, address: u64, strtab: &mut StringTable) {
        let n_strx = strtab.add(name);
        self.local.push(NlistEntry {
            n_strx,
            n_type:  N_SECT,
            n_sect:  sect_idx,
            n_desc:  0,
            n_value: address,
        });
    }

    /// Total number of symbol entries across all groups.
    pub fn total_count(&self) -> usize {
        self.local.len() + self.ext_defined.len() + self.undefined.len()
    }

    /// Serialise all entries in Mach-O order: locals, then ext-defined, then
    /// undefined. Returns the flat byte vector and the `LC_DYSYMTAB` offsets.
    pub fn serialise(&self) -> (Vec<u8>, DysymtabOffsets) {
        let mut bytes = Vec::with_capacity(self.total_count() * NLIST64_SIZE);

        let i_local_start = 0usize;
        for e in &self.local      { bytes.extend_from_slice(&e.to_bytes()); }
        let i_ext_start = self.local.len();
        for e in &self.ext_defined { bytes.extend_from_slice(&e.to_bytes()); }
        let i_undef_start = self.local.len() + self.ext_defined.len();
        for e in &self.undefined   { bytes.extend_from_slice(&e.to_bytes()); }

        let offsets = DysymtabOffsets {
            i_local_sym:   i_local_start as u32,
            n_local_sym:   self.local.len() as u32,
            i_ext_def_sym: i_ext_start as u32,
            n_ext_def_sym: self.ext_defined.len() as u32,
            i_undef_sym:   i_undef_start as u32,
            n_undef_sym:   self.undefined.len() as u32,
        };

        (bytes, offsets)
    }
}

/// The six index/count fields required by `LC_DYSYMTAB`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DysymtabOffsets {
    pub i_local_sym:   u32,
    pub n_local_sym:   u32,
    pub i_ext_def_sym: u32,
    pub n_ext_def_sym: u32,
    pub i_undef_sym:   u32,
    pub n_undef_sym:   u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nlist_entry_serialises_correctly() {
        let e = NlistEntry {
            n_strx:  4,
            n_type:  N_SECT | N_EXT,
            n_sect:  1,
            n_desc:  0,
            n_value: 0x0000_0001_0000_0010,
        };
        let b = e.to_bytes();
        assert_eq!(&b[0..4], &4u32.to_le_bytes());
        assert_eq!(b[4], N_SECT | N_EXT);
        assert_eq!(b[5], 1);
        assert_eq!(&b[8..16], &0x0000_0001_0000_0010u64.to_le_bytes());
    }

    #[test]
    fn builder_counts_groups() {
        let mut st  = StringTable::new();
        let mut stb = SymbolTableBuilder::new();
        stb.add_defined("_main", 1, 0x100, &mut st);
        stb.add_undefined("_puts", &mut st);
        assert_eq!(stb.ext_defined.len(), 1);
        assert_eq!(stb.undefined.len(), 1);
        assert_eq!(stb.total_count(), 2);
    }

    #[test]
    fn undefined_deduplication() {
        let mut st  = StringTable::new();
        let mut stb = SymbolTableBuilder::new();
        stb.add_undefined("_printf", &mut st);
        stb.add_undefined("_printf", &mut st);
        assert_eq!(stb.undefined.len(), 1);
    }

    #[test]
    fn serialise_order_local_ext_undef() {
        let mut st  = StringTable::new();
        let mut stb = SymbolTableBuilder::new();
        stb.add_local("_static_fn", 1, 0x50, &mut st);
        stb.add_defined("_main", 1, 0x100, &mut st);
        stb.add_undefined("_exit", &mut st);

        let (bytes, off) = stb.serialise();
        assert_eq!(bytes.len(), 3 * NLIST64_SIZE);
        assert_eq!(off.i_local_sym, 0);
        assert_eq!(off.n_local_sym, 1);
        assert_eq!(off.i_ext_def_sym, 1);
        assert_eq!(off.n_ext_def_sym, 1);
        assert_eq!(off.i_undef_sym, 2);
        assert_eq!(off.n_undef_sym, 1);
    }
}
