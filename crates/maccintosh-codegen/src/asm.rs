//! x86-64 instruction encoding helpers.
//!
//! Each function encodes a single instruction into a `Vec<u8>`.  The design
//! is intentionally low-level so that [`super::emit::Emitter`] can compose
//! these primitives without additional indirection.
//!
//! Reference: Intel SDM Vol. 2 (Instruction Set Reference).

use crate::reg::Reg;

// ---------------------------------------------------------------------------
// REX prefix helpers
// ---------------------------------------------------------------------------

/// Builds a REX prefix byte.
///
/// * `w`  -- set for 64-bit operand size
/// * `r`  -- extends the reg field of ModRM
/// * `x`  -- extends the SIB index field
/// * `b`  -- extends the ModRM r/m or SIB base field
#[inline]
pub fn rex(w: bool, r: bool, x: bool, b: bool) -> u8 {
    0x40
        | if w { 0x08 } else { 0 }
        | if r { 0x04 } else { 0 }
        | if x { 0x02 } else { 0 }
        | if b { 0x01 } else { 0 }
}

/// Emits a REX.W prefix if needed for the given register pair.
pub fn rex_rr(dst: Reg, src: Reg) -> Option<u8> {
    let w = true;
    let r = dst.needs_rex();
    let b = src.needs_rex();
    if w || r || b { Some(rex(w, r, false, b)) } else { None }
}

// ---------------------------------------------------------------------------
// ModRM encoding
// ---------------------------------------------------------------------------

/// Builds a ModRM byte.
///
/// * `mode` -- 0b11 for register-register, 0b00 for [reg], etc.
/// * `reg`  -- register or opcode extension
/// * `rm`   -- the r/m operand
#[inline]
pub fn modrm(mode: u8, reg: u8, rm: u8) -> u8 {
    ((mode & 0x3) << 6) | ((reg & 0x7) << 3) | (rm & 0x7)
}

// ---------------------------------------------------------------------------
// Common instruction encodings
// ---------------------------------------------------------------------------

/// `mov reg64, reg64`  (REX.W 89 /r  or  REX.W 8B /r)
pub fn mov_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x89); // MOV r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `mov reg64, imm64`  (REX.W B8+rd)
pub fn mov_ri64(dst: Reg, imm: i64) -> Vec<u8> {
    let mut b = Vec::with_capacity(10);
    b.push(rex(true, false, false, dst.needs_rex()));
    b.push(0xB8 | dst.enc());
    b.extend_from_slice(&imm.to_le_bytes());
    b
}

/// `mov reg64, imm32 (sign-extended)`  (REX.W C7 /0)
pub fn mov_ri32(dst: Reg, imm: i32) -> Vec<u8> {
    let mut b = Vec::with_capacity(7);
    b.push(rex(true, false, false, dst.needs_rex()));
    b.push(0xC7);
    b.push(modrm(0b11, 0, dst.enc()));
    b.extend_from_slice(&imm.to_le_bytes());
    b
}

/// `mov [rbp + disp32], reg64`  -- store to stack slot
pub fn mov_mem_rbp_r(disp: i32, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(8);
    b.push(rex(true, src.needs_rex(), false, false));
    b.push(0x89); // MOV r/m64, r64
    b.push(modrm(0b10, src.enc(), Reg::Rbp.enc())); // mod=10 (disp32), rm=rbp
    b.extend_from_slice(&disp.to_le_bytes());
    b
}

/// `mov reg64, [rbp + disp32]`  -- load from stack slot
pub fn mov_r_mem_rbp(dst: Reg, disp: i32) -> Vec<u8> {
    let mut b = Vec::with_capacity(8);
    b.push(rex(true, dst.needs_rex(), false, false));
    b.push(0x8B); // MOV r64, r/m64
    b.push(modrm(0b10, dst.enc(), Reg::Rbp.enc()));
    b.extend_from_slice(&disp.to_le_bytes());
    b
}

/// `push reg64`
pub fn push_r(reg: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(2);
    if reg.needs_rex() { b.push(rex(false, false, false, true)); }
    b.push(0x50 | reg.enc());
    b
}

/// `pop reg64`
pub fn pop_r(reg: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(2);
    if reg.needs_rex() { b.push(rex(false, false, false, true)); }
    b.push(0x58 | reg.enc());
    b
}

/// `add reg64, reg64`
pub fn add_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x01); // ADD r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `add reg64, imm32 (sign-extended)`
pub fn add_ri(dst: Reg, imm: i32) -> Vec<u8> {
    if imm >= -128 && imm <= 127 {
        // Short form: REX.W 83 /0 ib
        let mut b = Vec::with_capacity(4);
        b.push(rex(true, false, false, dst.needs_rex()));
        b.push(0x83);
        b.push(modrm(0b11, 0, dst.enc()));
        b.push(imm as i8 as u8);
        b
    } else {
        let mut b = Vec::with_capacity(7);
        b.push(rex(true, false, false, dst.needs_rex()));
        b.push(0x81); // ADD r/m64, imm32
        b.push(modrm(0b11, 0, dst.enc()));
        b.extend_from_slice(&imm.to_le_bytes());
        b
    }
}

/// `sub reg64, reg64`
pub fn sub_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x29); // SUB r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `sub reg64, imm32`
pub fn sub_ri(dst: Reg, imm: i32) -> Vec<u8> {
    if imm >= -128 && imm <= 127 {
        let mut b = Vec::with_capacity(4);
        b.push(rex(true, false, false, dst.needs_rex()));
        b.push(0x83);
        b.push(modrm(0b11, 5, dst.enc())); // /5 = SUB
        b.push(imm as i8 as u8);
        b
    } else {
        let mut b = Vec::with_capacity(7);
        b.push(rex(true, false, false, dst.needs_rex()));
        b.push(0x81);
        b.push(modrm(0b11, 5, dst.enc()));
        b.extend_from_slice(&imm.to_le_bytes());
        b
    }
}

/// `imul reg64, reg64`
pub fn imul_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(4);
    b.push(rex(true, dst.needs_rex(), false, src.needs_rex()));
    b.push(0x0F);
    b.push(0xAF); // IMUL r64, r/m64
    b.push(modrm(0b11, dst.enc(), src.enc()));
    b
}

/// `cqo`  -- sign-extend rax into rdx:rax (for idiv)
pub fn cqo() -> Vec<u8> {
    vec![0x48, 0x99]
}

/// `idiv reg64`  -- signed divide rdx:rax by reg; result in rax, remainder in rdx
pub fn idiv_r(src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, false, false, src.needs_rex()));
    b.push(0xF7);
    b.push(modrm(0b11, 7, src.enc())); // /7 = IDIV
    b
}

/// `and reg64, reg64`
pub fn and_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x21); // AND r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `or reg64, reg64`
pub fn or_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x09); // OR r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `xor reg64, reg64`
pub fn xor_rr(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, src.needs_rex(), false, dst.needs_rex()));
    b.push(0x31); // XOR r/m64, r64
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `xor reg32, reg32`  -- zero-extends to 64 bits, no REX.W needed
pub fn xor_rr32(dst: Reg, src: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    if dst.needs_rex() || src.needs_rex() {
        b.push(rex(false, src.needs_rex(), false, dst.needs_rex()));
    }
    b.push(0x31);
    b.push(modrm(0b11, src.enc(), dst.enc()));
    b
}

/// `not reg64`
pub fn not_r(reg: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, false, false, reg.needs_rex()));
    b.push(0xF7);
    b.push(modrm(0b11, 2, reg.enc())); // /2 = NOT
    b
}

/// `neg reg64`
pub fn neg_r(reg: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, false, false, reg.needs_rex()));
    b.push(0xF7);
    b.push(modrm(0b11, 3, reg.enc())); // /3 = NEG
    b
}

/// `shl reg64, cl`
pub fn shl_r_cl(dst: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, false, false, dst.needs_rex()));
    b.push(0xD3);
    b.push(modrm(0b11, 4, dst.enc())); // /4 = SHL
    b
}

/// `sar reg64, cl`  (arithmetic right shift)
pub fn sar_r_cl(dst: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, false, false, dst.needs_rex()));
    b.push(0xD3);
    b.push(modrm(0b11, 7, dst.enc())); // /7 = SAR
    b
}

/// `cmp reg64, reg64`
pub fn cmp_rr(lhs: Reg, rhs: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, rhs.needs_rex(), false, lhs.needs_rex()));
    b.push(0x39); // CMP r/m64, r64
    b.push(modrm(0b11, rhs.enc(), lhs.enc()));
    b
}

/// `test reg64, reg64`
pub fn test_rr(lhs: Reg, rhs: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    b.push(rex(true, rhs.needs_rex(), false, lhs.needs_rex()));
    b.push(0x85); // TEST r/m64, r64
    b.push(modrm(0b11, rhs.enc(), lhs.enc()));
    b
}

/// `sete al`  -- set byte on equal
pub fn sete_al() -> Vec<u8> { vec![0x0F, 0x94, 0xC0] }
/// `setne al`
pub fn setne_al() -> Vec<u8> { vec![0x0F, 0x95, 0xC0] }
/// `setl al`  (signed less-than)
pub fn setl_al() -> Vec<u8>  { vec![0x0F, 0x9C, 0xC0] }
/// `setle al` (signed less-or-equal)
pub fn setle_al() -> Vec<u8> { vec![0x0F, 0x9E, 0xC0] }
/// `setg al`  (signed greater-than)
pub fn setg_al() -> Vec<u8>  { vec![0x0F, 0x9F, 0xC0] }
/// `setge al` (signed greater-or-equal)
pub fn setge_al() -> Vec<u8> { vec![0x0F, 0x9D, 0xC0] }

/// `movzx reg64, al`  -- zero-extend the byte result of a setcc into a 64-bit reg
pub fn movzx_r64_al(dst: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(4);
    b.push(rex(true, dst.needs_rex(), false, false));
    b.push(0x0F);
    b.push(0xB6); // MOVZX r64, r/m8
    b.push(modrm(0b11, dst.enc(), Reg::Rax.enc())); // al = rax's low byte
    b
}

/// `jmp rel32`  -- unconditional near jump, target filled in by caller
pub fn jmp_rel32(rel: i32) -> Vec<u8> {
    let mut b = vec![0xE9];
    b.extend_from_slice(&rel.to_le_bytes());
    b
}

/// `je rel32`
pub fn je_rel32(rel: i32) -> Vec<u8> {
    let mut b = vec![0x0F, 0x84];
    b.extend_from_slice(&rel.to_le_bytes());
    b
}

/// `jne rel32`
pub fn jne_rel32(rel: i32) -> Vec<u8> {
    let mut b = vec![0x0F, 0x85];
    b.extend_from_slice(&rel.to_le_bytes());
    b
}

/// `call rel32`  -- near call
pub fn call_rel32(rel: i32) -> Vec<u8> {
    let mut b = vec![0xE8];
    b.extend_from_slice(&rel.to_le_bytes());
    b
}

/// `call [rax]`  -- indirect call through rax (used for function-pointer calls)
pub fn call_r(reg: Reg) -> Vec<u8> {
    let mut b = Vec::with_capacity(3);
    if reg.needs_rex() { b.push(rex(false, false, false, true)); }
    b.push(0xFF);
    b.push(modrm(0b11, 2, reg.enc())); // /2 = CALL
    b
}

/// `ret`
pub fn ret() -> Vec<u8> { vec![0xC3] }

/// `nop`
pub fn nop() -> Vec<u8> { vec![0x90] }

/// Standard function prologue: push rbp; mov rbp, rsp; sub rsp, frame_size
pub fn prologue(frame_size: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(push_r(Reg::Rbp));
    b.extend(mov_rr(Reg::Rbp, Reg::Rsp));
    if frame_size > 0 {
        // Align frame to 16 bytes
        let aligned = (frame_size + 15) & !15;
        b.extend(sub_ri(Reg::Rsp, aligned as i32));
    }
    b
}

/// Standard function epilogue: mov rsp, rbp; pop rbp; ret
pub fn epilogue() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(mov_rr(Reg::Rsp, Reg::Rbp));
    b.extend(pop_r(Reg::Rbp));
    b.extend(ret());
    b
}

/// `lea reg64, [rip + disp32]`  -- PC-relative address load
pub fn lea_rip_rel(dst: Reg, disp: i32) -> Vec<u8> {
    let mut b = Vec::with_capacity(7);
    b.push(rex(true, dst.needs_rex(), false, false));
    b.push(0x8D); // LEA
    // ModRM: mod=00, reg=dst, rm=101 (RIP-relative)
    b.push(modrm(0b00, dst.enc(), 0b101));
    b.extend_from_slice(&disp.to_le_bytes());
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mov_rr_rax_rcx() {
        // REX.W=1, opcode=0x89, ModRM(11, rcx=1, rax=0)
        let bytes = mov_rr(Reg::Rax, Reg::Rcx);
        assert_eq!(bytes, vec![0x48, 0x89, 0xC8]);
    }

    #[test]
    fn mov_ri32_rax_zero() {
        let bytes = mov_ri32(Reg::Rax, 0);
        // REX.W=1, 0xC7, ModRM(11,0,0), imm32=0
        assert_eq!(bytes[0], 0x48);
        assert_eq!(bytes[1], 0xC7);
        assert_eq!(bytes[2], modrm(0b11, 0, 0));
    }

    #[test]
    fn add_ri_short_form() {
        // Small immediate -> 83 /0 ib
        let bytes = add_ri(Reg::Rax, 1);
        assert_eq!(bytes[1], 0x83);
        assert_eq!(bytes[3], 1u8);
    }

    #[test]
    fn push_pop_roundtrip_encoding() {
        let push = push_r(Reg::Rbx);
        let pop  = pop_r(Reg::Rbx);
        assert_eq!(push, vec![0x53]);
        assert_eq!(pop,  vec![0x5B]);
    }

    #[test]
    fn ret_encoding() {
        assert_eq!(ret(), vec![0xC3]);
    }

    #[test]
    fn rex_r8_needs_rex_bit() {
        let bytes = push_r(Reg::R8);
        // R8 requires REX.B: 41 50
        assert_eq!(bytes[0], rex(false, false, false, true));
        assert_eq!(bytes[1], 0x50 | Reg::R8.enc());
    }

    #[test]
    fn jmp_rel32_encoding() {
        let bytes = jmp_rel32(0);
        assert_eq!(bytes[0], 0xE9);
        assert_eq!(bytes.len(), 5);
    }
}
