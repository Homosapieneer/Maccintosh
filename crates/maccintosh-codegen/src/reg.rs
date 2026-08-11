//! x86-64 register definitions and a simple linear-scan allocator.
//!
//! Follows the **System V AMD64 ABI** (used on macOS):
//!
//! | Role             | Registers                          |
//! |------------------|------------------------------------|
//! | Arguments        | rdi, rsi, rdx, rcx, r8, r9         |
//! | Return value     | rax (+ rdx for 128-bit)            |
//! | Caller-saved     | rax, rcx, rdx, rsi, rdi, r8-r11    |
//! | Callee-saved     | rbx, rbp, r12-r15                  |
//! | Stack pointer    | rsp                                |
//! | Frame pointer    | rbp                                |

use std::fmt;

/// Every general-purpose 64-bit register, numbered by their REX encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Reg {
    Rax = 0,
    Rcx = 1,
    Rdx = 2,
    Rbx = 3,
    Rsp = 4,
    Rbp = 5,
    Rsi = 6,
    Rdi = 7,
    R8  = 8,
    R9  = 9,
    R10 = 10,
    R11 = 11,
    R12 = 12,
    R13 = 13,
    R14 = 14,
    R15 = 15,
}

impl Reg {
    /// Returns the 3-bit rm/reg field value (lower 3 bits of the encoding).
    pub fn enc(self) -> u8 {
        (self as u8) & 0x7
    }

    /// Returns `true` if this register requires the REX.R / REX.B bit set (r8-r15).
    pub fn needs_rex(self) -> bool {
        (self as u8) >= 8
    }

    /// The 64-bit name of this register (for diagnostics / disassembly).
    pub fn name64(self) -> &'static str {
        match self {
            Reg::Rax => "rax", Reg::Rcx => "rcx", Reg::Rdx => "rdx", Reg::Rbx => "rbx",
            Reg::Rsp => "rsp", Reg::Rbp => "rbp", Reg::Rsi => "rsi", Reg::Rdi => "rdi",
            Reg::R8  => "r8",  Reg::R9  => "r9",  Reg::R10 => "r10", Reg::R11 => "r11",
            Reg::R12 => "r12", Reg::R13 => "r13", Reg::R14 => "r14", Reg::R15 => "r15",
        }
    }

    /// The 32-bit name of this register.
    pub fn name32(self) -> &'static str {
        match self {
            Reg::Rax => "eax", Reg::Rcx => "ecx", Reg::Rdx => "edx", Reg::Rbx => "ebx",
            Reg::Rsp => "esp", Reg::Rbp => "ebp", Reg::Rsi => "esi", Reg::Rdi => "edi",
            Reg::R8  => "r8d", Reg::R9  => "r9d", Reg::R10 => "r10d", Reg::R11 => "r11d",
            Reg::R12 => "r12d", Reg::R13 => "r13d", Reg::R14 => "r14d", Reg::R15 => "r15d",
        }
    }
}

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name64())
    }
}

/// Argument-passing registers in SysV AMD64 order.
pub const ARG_REGS: [Reg; 6] = [Reg::Rdi, Reg::Rsi, Reg::Rdx, Reg::Rcx, Reg::R8, Reg::R9];

/// Caller-saved registers (scratch), excluding rax (used for return) and arg regs.
pub const CALLER_SAVED: [Reg; 5] = [Reg::R10, Reg::R11, Reg::Rcx, Reg::Rdx, Reg::Rsi];

/// Callee-saved registers (must be preserved across calls).
pub const CALLEE_SAVED: [Reg; 5] = [Reg::Rbx, Reg::R12, Reg::R13, Reg::R14, Reg::R15];

/// A simple pool-based register allocator.
///
/// Tracks which scratch registers are currently in use. Does not perform
/// full live-range analysis; instead the function compiler explicitly
/// calls `alloc` / `free` around short-lived value computations.
#[derive(Debug)]
pub struct RegAlloc {
    /// Pool of available scratch registers (those not currently allocated).
    available: Vec<Reg>,
    /// Tracks which registers are currently live.
    in_use:    Vec<Reg>,
}

impl RegAlloc {
    /// Creates an allocator pre-loaded with the caller-saved scratch registers
    /// (r10, r11) plus rax as the primary accumulator.
    pub fn new() -> Self {
        // Start with a small scratch pool. The function compiler manages
        // callee-saved registers separately.
        let available = vec![
            Reg::R10, Reg::R11, Reg::Rcx, Reg::Rdx,
            Reg::Rsi, Reg::Rdi, Reg::R8, Reg::R9,
        ];
        Self { available, in_use: Vec::new() }
    }

    /// Allocates one register from the pool.
    ///
    /// Returns `None` if all registers are in use (caller must spill).
    pub fn alloc(&mut self) -> Option<Reg> {
        let reg = self.available.pop()?;
        self.in_use.push(reg);
        Some(reg)
    }

    /// Returns a register to the pool.
    pub fn free(&mut self, reg: Reg) {
        if let Some(pos) = self.in_use.iter().position(|r| *r == reg) {
            self.in_use.remove(pos);
            self.available.push(reg);
        }
    }

    /// Marks a specific register as allocated (used when the ABI requires a
    /// particular register, e.g. argument registers).
    pub fn reserve(&mut self, reg: Reg) {
        if let Some(pos) = self.available.iter().position(|r| *r == reg) {
            self.available.remove(pos);
            self.in_use.push(reg);
        }
    }

    /// Returns how many registers are currently in use.
    pub fn in_use_count(&self) -> usize {
        self.in_use.len()
    }

    /// Releases all registers back to the pool (used after a call site).
    pub fn reset_caller_saved(&mut self) {
        let caller: &[Reg] = &CALLER_SAVED;
        for &r in caller {
            if let Some(pos) = self.in_use.iter().position(|x| *x == r) {
                self.in_use.remove(pos);
                self.available.push(r);
            }
        }
    }
}

impl Default for RegAlloc {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_and_free() {
        let mut ra = RegAlloc::new();
        let r1 = ra.alloc().expect("should get a register");
        let r2 = ra.alloc().expect("should get a second register");
        assert_ne!(r1, r2);
        ra.free(r1);
        let r3 = ra.alloc().expect("should reuse freed register");
        assert_eq!(r1, r3);
    }

    #[test]
    fn enc_correctness() {
        assert_eq!(Reg::Rax.enc(), 0);
        assert_eq!(Reg::Rsp.enc(), 4);
        assert_eq!(Reg::R8.enc(),  0); // lower 3 bits of 8
        assert_eq!(Reg::R15.enc(), 7);
    }

    #[test]
    fn needs_rex_r8_to_r15() {
        for r in [Reg::R8, Reg::R9, Reg::R10, Reg::R11, Reg::R12, Reg::R13, Reg::R14, Reg::R15] {
            assert!(r.needs_rex(), "{} should need REX", r);
        }
        for r in [Reg::Rax, Reg::Rcx, Reg::Rdx, Reg::Rbx, Reg::Rsp, Reg::Rbp, Reg::Rsi, Reg::Rdi] {
            assert!(!r.needs_rex(), "{} should not need REX", r);
        }
    }

    #[test]
    fn reserve_removes_from_available() {
        let mut ra = RegAlloc::new();
        ra.reserve(Reg::Rdi);
        // Rdi should no longer come out of alloc until freed
        let mut found_rdi = false;
        while let Some(r) = ra.alloc() {
            if r == Reg::Rdi { found_rdi = true; break; }
        }
        assert!(!found_rdi, "reserved Rdi should not be returned by alloc");
    }
}
