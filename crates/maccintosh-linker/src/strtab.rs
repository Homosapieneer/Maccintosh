//! String table builder.
//!
//! The Mach-O string table is a contiguous block of null-terminated C strings.
//! The first byte is always `\0` (the empty string, used as a sentinel).
//! Symbol names reference entries by their byte offset into this table.

/// Builds a Mach-O string table incrementally.
#[derive(Debug, Default)]
pub struct StringTable {
    /// Raw bytes, starting with a leading `\0`.
    bytes: Vec<u8>,
}

impl StringTable {
    /// Creates a new string table with the mandatory leading null byte.
    pub fn new() -> Self {
        Self { bytes: vec![0u8] }
    }

    /// Adds a string to the table and returns its byte offset.
    ///
    /// If the same string was already added, returns the offset of the
    /// existing entry rather than duplicating it.
    pub fn add(&mut self, s: &str) -> u32 {
        // Search for an existing entry to avoid duplicates.
        if let Some(pos) = self.find(s) {
            return pos;
        }
        let offset = self.bytes.len() as u32;
        self.bytes.extend_from_slice(s.as_bytes());
        self.bytes.push(0); // null terminator
        offset
    }

    /// Looks for an existing null-terminated entry and returns its offset.
    fn find(&self, s: &str) -> Option<u32> {
        let needle = s.as_bytes();
        let mut i = 0usize;
        while i < self.bytes.len() {
            // Find the null terminator of the current entry.
            let end = self.bytes[i..]
                .iter()
                .position(|&b| b == 0)
                .map(|p| i + p)
                .unwrap_or(self.bytes.len());
            if &self.bytes[i..end] == needle {
                return Some(i as u32);
            }
            i = end + 1;
        }
        None
    }

    /// Returns the raw bytes of the string table.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the total byte length of the string table.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.len() <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_null() {
        let t = StringTable::new();
        assert_eq!(t.bytes()[0], 0);
    }

    #[test]
    fn add_returns_correct_offset() {
        let mut t = StringTable::new();
        let off = t.add("hello");
        // Offset 0 is the leading null, so "hello" starts at 1.
        assert_eq!(off, 1);
        assert_eq!(&t.bytes()[1..6], b"hello");
        assert_eq!(t.bytes()[6], 0); // null terminator
    }

    #[test]
    fn add_deduplicates() {
        let mut t = StringTable::new();
        let a = t.add("foo");
        let b = t.add("foo");
        assert_eq!(a, b);
    }

    #[test]
    fn multiple_strings() {
        let mut t = StringTable::new();
        let a = t.add("_main");
        let b = t.add("_puts");
        assert_ne!(a, b);
        // Both should be findable.
        assert_eq!(t.add("_main"), a);
        assert_eq!(t.add("_puts"), b);
    }

    #[test]
    fn empty_string_at_zero() {
        let mut t = StringTable::new();
        let off = t.add("");
        // The empty string matches the leading null at offset 0.
        assert_eq!(off, 0);
    }
}
