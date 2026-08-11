//! The expression and statement emitter.
//!
//! [`Emitter`] walks the AST for a single function and translates it into
//! x86-64 machine code bytes, tracking:
//!
//! * A stack-frame layout (locals at negative rbp offsets)
//! * A mini register allocator for temporaries
//! * A list of relocation entries to be resolved by the linker
//!
//! Conventions used here:
//! * Results of expressions land in `rax`.
//! * Operands are staged in scratch registers (via [`RegAlloc`]).
//! * All function calls follow the System V AMD64 ABI.

use std::collections::HashMap;

use maccintosh_ast::{
    expr::{Expr, ExprKind},
    item::{FnParam, ItemKind},
    lit::Lit,
    op::{BinOp, UnaryOp},
    stmt::{Stmt, StmtKind},
    span::Span,
};

use crate::{
    asm,
    error::CodegenError,
    reg::{Reg, RegAlloc, ARG_REGS},
    reloc::{ExportSection, ExportedSymbol, ObjectFile, Relocation},
    symbol::{Symbol, SymbolKind, SymbolTable},
};

type Result<T> = std::result::Result<T, CodegenError>;

/// Tracks a pending jump that needs its displacement back-patched once the
/// target offset is known.
struct PatchSite {
    /// Byte offset inside `text` of the 4-byte displacement field.
    disp_offset: usize,
    /// The byte offset of the instruction *following* the jump (i.e. rip at
    /// the time the displacement is evaluated).
    instr_end:   usize,
}

/// Per-function code emitter.
pub struct Emitter<'obj> {
    obj:          &'obj mut ObjectFile,
    symbols:      SymbolTable,
    alloc:        RegAlloc,
    /// Running frame size in bytes (grows as locals are declared).
    frame_size:   u32,
    /// Maps local variable names to their frame offsets.
    locals:       HashMap<String, i32>,
    /// Offset in `text` where the current function's prologue started.
    fn_start:     usize,
    /// Offset where the `sub rsp, N` immediate lives (patched after frame is known).
    frame_patch:  Option<usize>,
    /// Sites that need patching to reach the function epilogue (return stmts).
    return_sites: Vec<PatchSite>,
}

impl<'obj> Emitter<'obj> {
    pub fn new(obj: &'obj mut ObjectFile, global_symbols: SymbolTable) -> Self {
        Self {
            obj,
            symbols: global_symbols,
            alloc: RegAlloc::new(),
            frame_size: 0,
            locals: HashMap::new(),
            fn_start: 0,
            frame_patch: None,
            return_sites: Vec::new(),
        }
    }

    // -----------------------------------------------------------------------
    // Frame helpers
    // -----------------------------------------------------------------------

    /// Allocates a new local slot, returns its (negative) rbp offset.
    fn alloc_local(&mut self, size: u32) -> i32 {
        self.frame_size += size;
        // Align to `size` bytes
        let mask = size - 1;
        self.frame_size = (self.frame_size + mask) & !mask;
        -(self.frame_size as i32)
    }

    fn text_pos(&self) -> usize {
        self.obj.text.len()
    }

    fn emit_bytes(&mut self, bytes: &[u8]) {
        self.obj.text.emit(bytes);
    }

    // -----------------------------------------------------------------------
    // Function entry/exit
    // -----------------------------------------------------------------------

    /// Emits the function prologue and records where the frame-size immediate
    /// will need to be back-patched.
    pub fn begin_function(&mut self, name: &str, params: &[FnParam]) {
        self.fn_start  = self.text_pos();
        self.frame_size = 0;
        self.locals.clear();
        self.return_sites.clear();

        // push rbp
        self.emit_bytes(&asm::push_r(Reg::Rbp));
        // mov rbp, rsp
        self.emit_bytes(&asm::mov_rr(Reg::Rbp, Reg::Rsp));
        // sub rsp, <frame_size>  -- placeholder, patched in end_function
        // REX.W 81 /5 imm32
        self.frame_patch = Some(self.text_pos() + 3); // offset of the imm32
        self.emit_bytes(&asm::sub_ri(Reg::Rsp, 0));   // imm=0 placeholder

        // Spill incoming arguments to the frame
        for (i, param) in params.iter().enumerate() {
            let offset = self.alloc_local(8);
            self.locals.insert(param.name.clone(), offset);
            self.symbols.insert(Symbol::local(param.name.clone(), offset));
            if i < ARG_REGS.len() {
                self.emit_bytes(&asm::mov_mem_rbp_r(offset, ARG_REGS[i]));
            }
            // Arguments beyond 6 are already on the stack above rbp; we'd
            // load them with positive offsets. For simplicity we cap at 6.
        }

        // Register this function in the exports table
        self.obj.exports.push(ExportedSymbol {
            name:    name.to_string(),
            section: ExportSection::Text,
            offset:  self.fn_start,
            global:  true,
        });
    }

    /// Emits the epilogue, back-patches the frame-size and all return jumps.
    pub fn end_function(&mut self) {
        let epilogue_start = self.text_pos();

        // Patch all `return` jump sites to land here
        for site in self.return_sites.drain(..) {
            let rel = (epilogue_start as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }

        // mov rsp, rbp
        self.emit_bytes(&asm::mov_rr(Reg::Rsp, Reg::Rbp));
        // pop rbp
        self.emit_bytes(&asm::pop_r(Reg::Rbp));
        // ret
        self.emit_bytes(&asm::ret());

        // Back-patch frame size. Align to 16 bytes (ABI requirement).
        let aligned = (self.frame_size + 15) & !15;
        if let Some(patch_off) = self.frame_patch.take() {
            self.obj.text.patch_i32(patch_off, aligned as i32);
        }
    }

    // -----------------------------------------------------------------------
    // Statement emission
    // -----------------------------------------------------------------------

    pub fn emit_stmt(&mut self, stmt: &Stmt) -> Result<()> {
        match &stmt.kind {
            StmtKind::Block(stmts) => {
                self.symbols.push_scope();
                for s in stmts { self.emit_stmt(s)?; }
                self.symbols.pop_scope();
            }
            StmtKind::Let { name, init, .. } => {
                let offset = self.alloc_local(8);
                self.locals.insert(name.clone(), offset);
                self.symbols.insert(Symbol::local(name.clone(), offset));
                if let Some(expr) = init {
                    self.emit_expr(expr)?;
                    // Result is in rax; spill to frame slot
                    self.emit_bytes(&asm::mov_mem_rbp_r(offset, Reg::Rax));
                }
            }
            StmtKind::Expr(expr) => {
                self.emit_expr(expr)?;
            }
            StmtKind::Return(expr) => {
                if let Some(e) = expr {
                    self.emit_expr(e)?; // result in rax
                }
                // Jump to epilogue (patched in end_function)
                let disp_offset = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let instr_end = self.text_pos();
                self.return_sites.push(PatchSite { disp_offset, instr_end });
            }
            StmtKind::If { cond, then_body, else_body } => {
                self.emit_if(cond, then_body, else_body.as_deref())?;
            }
            StmtKind::While { cond, body } => {
                self.emit_while(cond, body)?;
            }
            StmtKind::For { init, cond, step, body } => {
                self.emit_for(init.as_deref(), cond.as_deref(), step.as_deref(), body)?;
            }
            StmtKind::Loop(body) => {
                self.emit_loop_stmt(body)?;
            }
            StmtKind::DoWhile { body, cond } => {
                self.emit_do_while(body, cond)?;
            }
            StmtKind::Break => {
                // Break is handled by the surrounding loop emitter via a patch site.
                // We emit a placeholder jmp that the loop will back-patch.
                let disp_offset = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let instr_end = self.text_pos();
                // Store the break site so the enclosing loop can patch it.
                // We reuse the return_sites vec with a sentinel -- the loop
                // emitter drains it after it's done.
                self.return_sites.push(PatchSite { disp_offset, instr_end });
            }
            StmtKind::Continue => {
                // Handled similarly to break; the loop emitter handles it.
                let disp_offset = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let instr_end = self.text_pos();
                self.return_sites.push(PatchSite { disp_offset, instr_end });
            }
            StmtKind::Switch { expr, cases } => {
                self.emit_switch(expr, cases)?;
            }
            StmtKind::Empty => {}
        }
        Ok(())
    }

    fn emit_if(&mut self, cond: &Expr, then_body: &Stmt, else_body: Option<&Stmt>) -> Result<()> {
        self.emit_expr(cond)?;
        // test rax, rax
        self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
        // je to else/end
        let je_disp = self.text_pos() + 2;
        self.emit_bytes(&asm::je_rel32(0));
        let je_end = self.text_pos();

        self.emit_stmt(then_body)?;

        if let Some(else_s) = else_body {
            // jmp past else block
            let jmp_disp = self.text_pos() + 1;
            self.emit_bytes(&asm::jmp_rel32(0));
            let jmp_end = self.text_pos();

            // Patch the je to land here (start of else)
            let je_rel = (self.text_pos() as i64 - je_end as i64) as i32;
            self.obj.text.patch_i32(je_disp, je_rel);

            self.emit_stmt(else_s)?;

            // Patch the jmp to land here (end of else)
            let jmp_rel = (self.text_pos() as i64 - jmp_end as i64) as i32;
            self.obj.text.patch_i32(jmp_disp, jmp_rel);
        } else {
            let je_rel = (self.text_pos() as i64 - je_end as i64) as i32;
            self.obj.text.patch_i32(je_disp, je_rel);
        }
        Ok(())
    }

    fn emit_while(&mut self, cond: &Expr, body: &Stmt) -> Result<()> {
        let loop_top = self.text_pos();
        self.emit_expr(cond)?;
        self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
        let je_disp = self.text_pos() + 2;
        self.emit_bytes(&asm::je_rel32(0));
        let je_end = self.text_pos();

        // Save return_sites count so we can detect break/continue added by body
        let saved_len = self.return_sites.len();
        self.emit_stmt(body)?;

        // Patch break/continue sites emitted by the body
        let after_loop_pos = self.text_pos() + 5; // approx after jmp back
        for site in self.return_sites.drain(saved_len..) {
            let rel = (after_loop_pos as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }

        // jmp back to loop_top
        let jmp_rel = (loop_top as i64 - (self.text_pos() + 5) as i64) as i32;
        self.emit_bytes(&asm::jmp_rel32(jmp_rel));

        let exit = self.text_pos();
        let je_rel = (exit as i64 - je_end as i64) as i32;
        self.obj.text.patch_i32(je_disp, je_rel);
        Ok(())
    }

    fn emit_for(
        &mut self,
        init:  Option<&Stmt>,
        cond:  Option<&Expr>,
        step:  Option<&Expr>,
        body:  &Stmt,
    ) -> Result<()> {
        self.symbols.push_scope();
        if let Some(s) = init { self.emit_stmt(s)?; }

        let loop_top = self.text_pos();
        let mut je_disp_opt = None;
        let mut je_end_opt  = None;

        if let Some(c) = cond {
            self.emit_expr(c)?;
            self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
            je_disp_opt = Some(self.text_pos() + 2);
            self.emit_bytes(&asm::je_rel32(0));
            je_end_opt  = Some(self.text_pos());
        }

        let saved_len = self.return_sites.len();
        self.emit_stmt(body)?;

        let after_step = self.text_pos() + 5;
        for site in self.return_sites.drain(saved_len..) {
            let rel = (after_step as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }

        if let Some(s) = step { self.emit_expr(s)?; }

        let jmp_rel = (loop_top as i64 - (self.text_pos() + 5) as i64) as i32;
        self.emit_bytes(&asm::jmp_rel32(jmp_rel));

        if let (Some(je_disp), Some(je_end)) = (je_disp_opt, je_end_opt) {
            let exit = self.text_pos();
            let je_rel = (exit as i64 - je_end as i64) as i32;
            self.obj.text.patch_i32(je_disp, je_rel);
        }
        self.symbols.pop_scope();
        Ok(())
    }

    fn emit_loop_stmt(&mut self, body: &Stmt) -> Result<()> {
        let loop_top  = self.text_pos();
        let saved_len = self.return_sites.len();
        self.emit_stmt(body)?;

        let after_loop = self.text_pos() + 5;
        for site in self.return_sites.drain(saved_len..) {
            let rel = (after_loop as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }

        let jmp_rel = (loop_top as i64 - (self.text_pos() + 5) as i64) as i32;
        self.emit_bytes(&asm::jmp_rel32(jmp_rel));
        Ok(())
    }

    fn emit_do_while(&mut self, body: &Stmt, cond: &Expr) -> Result<()> {
        let loop_top  = self.text_pos();
        let saved_len = self.return_sites.len();
        self.emit_stmt(body)?;

        let after_loop = self.text_pos();
        for site in self.return_sites.drain(saved_len..) {
            let rel = (after_loop as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }

        self.emit_expr(cond)?;
        self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
        let jmp_rel = (loop_top as i64 - (self.text_pos() + 6) as i64) as i32;
        self.emit_bytes(&asm::jne_rel32(jmp_rel));
        Ok(())
    }

    fn emit_switch(&mut self, expr: &Expr, cases: &[maccintosh_ast::stmt::SwitchCase]) -> Result<()> {
        self.emit_expr(expr)?;
        // Save discriminant on the stack
        let disc_off = self.alloc_local(8);
        self.emit_bytes(&asm::mov_mem_rbp_r(disc_off, Reg::Rax));

        let mut jump_to_end: Vec<PatchSite> = Vec::new();

        for case in cases {
            if let Some(val_expr) = &case.value {
                // Load discriminant
                self.emit_bytes(&asm::mov_r_mem_rbp(Reg::Rax, disc_off));
                // Load case value
                self.emit_expr(val_expr)?;
                let scratch = self.alloc.alloc().unwrap_or(Reg::R10);
                self.emit_bytes(&asm::mov_rr(scratch, Reg::Rax));
                self.emit_bytes(&asm::mov_r_mem_rbp(Reg::Rax, disc_off));
                self.emit_bytes(&asm::cmp_rr(Reg::Rax, scratch));
                self.alloc.free(scratch);

                let je_disp = self.text_pos() + 2;
                self.emit_bytes(&asm::je_rel32(0));
                let je_end  = self.text_pos();

                // Skip this case
                let skip_disp = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let skip_end  = self.text_pos();

                // Patch je to land here
                let je_rel = (self.text_pos() as i64 - je_end as i64) as i32;
                self.obj.text.patch_i32(je_disp, je_rel);

                for s in &case.body { self.emit_stmt(s)?; }

                // jmp to end of switch
                let end_disp = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let end_instr = self.text_pos();
                jump_to_end.push(PatchSite { disp_offset: end_disp, instr_end: end_instr });

                // Patch skip jmp to land here
                let skip_rel = (self.text_pos() as i64 - skip_end as i64) as i32;
                self.obj.text.patch_i32(skip_disp, skip_rel);
            } else {
                // Default arm
                for s in &case.body { self.emit_stmt(s)?; }
                let end_disp = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let end_instr = self.text_pos();
                jump_to_end.push(PatchSite { disp_offset: end_disp, instr_end: end_instr });
            }
        }

        let switch_end = self.text_pos();
        for site in jump_to_end {
            let rel = (switch_end as i64 - site.instr_end as i64) as i32;
            self.obj.text.patch_i32(site.disp_offset, rel);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Expression emission -- result always in rax
    // -----------------------------------------------------------------------

    pub fn emit_expr(&mut self, expr: &Expr) -> Result<()> {
        match &expr.kind {
            ExprKind::Lit(lit) => self.emit_lit(lit, expr.span),
            ExprKind::Ident(name) => self.emit_ident(name, expr.span),
            ExprKind::Binary { op, left, right } => self.emit_binary(*op, left, right),
            ExprKind::Unary  { op, operand }     => self.emit_unary(*op, operand),
            ExprKind::Call   { callee, args }     => self.emit_call(callee, args, expr.span),
            ExprKind::Paren(inner) => self.emit_expr(inner),
            ExprKind::Index { array, index } => self.emit_index(array, index),
            ExprKind::Field { object, field } => self.emit_field(object, field, expr.span),
            ExprKind::Cast  { expr: inner, .. } => self.emit_expr(inner), // type-cast is a no-op at this stage
            ExprKind::SizeOf(ty) => {
                use maccintosh_ast::ty::{TyKind, IntSize};
                let size: u64 = match &ty.kind {
                    TyKind::Int(s) | TyKind::UInt(s) => s.byte_size() as u64,
                    TyKind::F32 => 4,
                    TyKind::F64 => 8,
                    TyKind::Bool | TyKind::Char => 4,
                    TyKind::Void => 0,
                    TyKind::Ptr(_) => 8,
                    TyKind::Array(elem, n) => {
                        let esz = match &elem.kind {
                            TyKind::Int(s) | TyKind::UInt(s) => s.byte_size(),
                            TyKind::F32 => 4, TyKind::F64 => 8,
                            _ => 8,
                        };
                        (esz * n) as u64
                    }
                    _ => 8, // struct/named -- treat as pointer-sized for now
                };
                self.emit_bytes(&asm::mov_ri64(Reg::Rax, size as i64));
                Ok(())
            }
            ExprKind::Ternary { cond, then_expr, else_expr } => {
                self.emit_expr(cond)?;
                self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
                let je_disp = self.text_pos() + 2;
                self.emit_bytes(&asm::je_rel32(0));
                let je_end = self.text_pos();
                self.emit_expr(then_expr)?;
                let jmp_disp = self.text_pos() + 1;
                self.emit_bytes(&asm::jmp_rel32(0));
                let jmp_end = self.text_pos();
                let je_rel = (self.text_pos() as i64 - je_end as i64) as i32;
                self.obj.text.patch_i32(je_disp, je_rel);
                self.emit_expr(else_expr)?;
                let jmp_rel = (self.text_pos() as i64 - jmp_end as i64) as i32;
                self.obj.text.patch_i32(jmp_disp, jmp_rel);
                Ok(())
            }
            ExprKind::ArrayLit(_) | ExprKind::StructLit { .. } => {
                Err(CodegenError::Unsupported {
                    feature: "aggregate literals in expressions".into(),
                    span: expr.span,
                })
            }
        }
    }

    fn emit_lit(&mut self, lit: &Lit, _span: Span) -> Result<()> {
        match lit {
            Lit::Int(v)   => { self.emit_bytes(&asm::mov_ri64(Reg::Rax, *v)); }
            Lit::UInt(v)  => { self.emit_bytes(&asm::mov_ri64(Reg::Rax, *v as i64)); }
            Lit::Bool(v)  => { self.emit_bytes(&asm::mov_ri32(Reg::Rax, if *v { 1 } else { 0 })); }
            Lit::Null     => { self.emit_bytes(&asm::xor_rr32(Reg::Rax, Reg::Rax)); }
            Lit::F32(_) | Lit::F64(_) => {
                // Float literals are stored in __TEXT,__const and loaded via RIP-relative lea.
                // We emit a placeholder and record the relocation.
                let float_bytes: Vec<u8> = match lit {
                    Lit::F32(v) => v.to_le_bytes().to_vec(),
                    Lit::F64(v) => v.to_le_bytes().to_vec(),
                    _ => unreachable!(),
                };
                let data_off = self.obj.rodata.emit(&float_bytes);
                let rodata_label = format!(".float_{}", data_off);
                self.obj.rodata.relocs.push(Relocation::abs64(data_off, &rodata_label));

                // lea rax, [rip + disp]  -- disp will be patched by linker
                let lea_off = self.text_pos();
                self.emit_bytes(&asm::lea_rip_rel(Reg::Rax, 0)); // placeholder disp
                self.obj.text.relocs.push(Relocation::pcrel32(lea_off + 3, rodata_label));
            }
            Lit::Str(s) => {
                // Null-terminate and store in rodata
                let mut bytes = s.as_bytes().to_vec();
                bytes.push(0);
                let data_off   = self.obj.rodata.emit(&bytes);
                let str_label  = format!(".str_{}", data_off);

                let lea_off = self.text_pos();
                self.emit_bytes(&asm::lea_rip_rel(Reg::Rax, 0));
                self.obj.text.relocs.push(Relocation::pcrel32(lea_off + 3, str_label));
            }
            Lit::Char(c) => {
                self.emit_bytes(&asm::mov_ri32(Reg::Rax, *c as i32));
            }
        }
        Ok(())
    }

    fn emit_ident(&mut self, name: &str, span: Span) -> Result<()> {
        match self.symbols.lookup(name).cloned() {
            Some(sym) => match sym.kind {
                SymbolKind::Local { frame_offset } => {
                    self.emit_bytes(&asm::mov_r_mem_rbp(Reg::Rax, frame_offset));
                }
                SymbolKind::Global { .. } | SymbolKind::Function { .. } | SymbolKind::Extern => {
                    // Load the address via RIP-relative LEA
                    let lea_off = self.text_pos();
                    self.emit_bytes(&asm::lea_rip_rel(Reg::Rax, 0));
                    self.obj.text.relocs.push(Relocation::pcrel32(lea_off + 3, name.to_string()));
                }
            },
            None => return Err(CodegenError::UndefinedSymbol { name: name.into(), span }),
        }
        Ok(())
    }

    fn emit_binary(&mut self, op: BinOp, left: &Expr, right: &Expr) -> Result<()> {
        // Assignments: lhs must be an lvalue (ident or deref/index)
        if op == BinOp::Assign {
            return self.emit_assign(left, right);
        }
        if op.is_assign() {
            return self.emit_compound_assign(op, left, right);
        }

        // Evaluate left -> rax, spill to scratch; evaluate right -> rax
        self.emit_expr(left)?;
        let lreg = self.alloc.alloc().unwrap_or(Reg::R10);
        self.emit_bytes(&asm::mov_rr(lreg, Reg::Rax));

        self.emit_expr(right)?;
        // right is now in rax; left is in lreg

        match op {
            BinOp::Add => { self.emit_bytes(&asm::add_rr(Reg::Rax, lreg)); }
            BinOp::Sub => {
                // sub lreg, rax; mov rax, lreg
                self.emit_bytes(&asm::sub_rr(lreg, Reg::Rax));
                self.emit_bytes(&asm::mov_rr(Reg::Rax, lreg));
            }
            BinOp::Mul => { self.emit_bytes(&asm::imul_rr(Reg::Rax, lreg)); }
            BinOp::Div => {
                self.emit_bytes(&asm::mov_rr(Reg::R10, Reg::Rax)); // divisor
                self.emit_bytes(&asm::mov_rr(Reg::Rax, lreg));     // dividend
                self.emit_bytes(&asm::cqo());
                self.emit_bytes(&asm::idiv_r(Reg::R10));
            }
            BinOp::Rem => {
                self.emit_bytes(&asm::mov_rr(Reg::R10, Reg::Rax));
                self.emit_bytes(&asm::mov_rr(Reg::Rax, lreg));
                self.emit_bytes(&asm::cqo());
                self.emit_bytes(&asm::idiv_r(Reg::R10));
                self.emit_bytes(&asm::mov_rr(Reg::Rax, Reg::Rdx)); // remainder
            }
            BinOp::BitAnd => {
                self.emit_bytes(&asm::mov_rr(Reg::R10, lreg));
                self.emit_bytes(&asm::and_rr(Reg::Rax, Reg::R10));
            }
            BinOp::BitOr => {
                self.emit_bytes(&asm::mov_rr(Reg::R10, lreg));
                self.emit_bytes(&asm::or_rr(Reg::Rax, Reg::R10));
            }
            BinOp::BitXor => {
                self.emit_bytes(&asm::mov_rr(Reg::R10, lreg));
                self.emit_bytes(&asm::xor_rr(Reg::Rax, Reg::R10));
            }
            BinOp::Shl => {
                // rax=shift amount; lreg=value. Move shift amount to rcx.
                self.emit_bytes(&asm::mov_rr(Reg::Rcx, Reg::Rax));
                self.emit_bytes(&asm::mov_rr(Reg::Rax, lreg));
                self.emit_bytes(&asm::shl_r_cl(Reg::Rax));
            }
            BinOp::Shr => {
                self.emit_bytes(&asm::mov_rr(Reg::Rcx, Reg::Rax));
                self.emit_bytes(&asm::mov_rr(Reg::Rax, lreg));
                self.emit_bytes(&asm::sar_r_cl(Reg::Rax));
            }
            BinOp::And => {
                // Short-circuit: already evaluated both; just and the boolean results
                self.emit_bytes(&asm::and_rr(Reg::Rax, lreg));
            }
            BinOp::Or => {
                self.emit_bytes(&asm::or_rr(Reg::Rax, lreg));
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                self.emit_bytes(&asm::cmp_rr(lreg, Reg::Rax));
                let setcc = match op {
                    BinOp::Eq => asm::sete_al(),
                    BinOp::Ne => asm::setne_al(),
                    BinOp::Lt => asm::setl_al(),
                    BinOp::Le => asm::setle_al(),
                    BinOp::Gt => asm::setg_al(),
                    BinOp::Ge => asm::setge_al(),
                    _ => unreachable!(),
                };
                self.emit_bytes(&setcc);
                self.emit_bytes(&asm::movzx_r64_al(Reg::Rax));
            }
            _ => {}
        }
        self.alloc.free(lreg);
        Ok(())
    }

    fn emit_assign(&mut self, lhs: &Expr, rhs: &Expr) -> Result<()> {
        self.emit_expr(rhs)?;
        match &lhs.kind {
            ExprKind::Ident(name) => {
                let offset = match self.symbols.lookup(name).cloned() {
                    Some(sym) => match sym.kind {
                        SymbolKind::Local { frame_offset } => frame_offset,
                        _ => return Err(CodegenError::Unsupported {
                            feature: "assignment to global/extern".into(), span: lhs.span }),
                    },
                    None => return Err(CodegenError::UndefinedSymbol { name: name.clone(), span: lhs.span }),
                };
                self.emit_bytes(&asm::mov_mem_rbp_r(offset, Reg::Rax));
            }
            _ => return Err(CodegenError::Unsupported {
                feature: "assignment to non-ident lvalue".into(), span: lhs.span }),
        }
        Ok(())
    }

    fn emit_compound_assign(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Result<()> {
        // Desugar `x op= rhs` to `x = x op rhs`
        use maccintosh_ast::op::BinOp::*;
        let inner_op = match op {
            AddAssign => Add, SubAssign => Sub, MulAssign => Mul,
            DivAssign => Div, RemAssign => Rem, ShlAssign => Shl,
            ShrAssign => Shr, BitAndAssign => BitAnd, BitOrAssign => BitOr,
            BitXorAssign => BitXor,
            _ => return Err(CodegenError::internal("unexpected compound assign op")),
        };
        let span = Span::merge(lhs.span, rhs.span);
        let inner = maccintosh_ast::expr::Expr::new(
            maccintosh_ast::expr::ExprKind::Binary {
                op: inner_op,
                left:  Box::new(lhs.clone()),
                right: Box::new(rhs.clone()),
            },
            span,
        );
        self.emit_assign(lhs, &inner)
    }

    fn emit_unary(&mut self, op: UnaryOp, operand: &Expr) -> Result<()> {
        self.emit_expr(operand)?;
        match op {
            UnaryOp::Neg    => { self.emit_bytes(&asm::neg_r(Reg::Rax)); }
            UnaryOp::Not    => {
                // !x: test rax,rax; sete al; movzx rax,al
                self.emit_bytes(&asm::test_rr(Reg::Rax, Reg::Rax));
                self.emit_bytes(&asm::sete_al());
                self.emit_bytes(&asm::movzx_r64_al(Reg::Rax));
            }
            UnaryOp::BitNot => { self.emit_bytes(&asm::not_r(Reg::Rax)); }
            UnaryOp::Addr   => {
                // For an ident, compute the frame address via lea
                if let ExprKind::Ident(name) = &operand.kind {
                    if let Some(sym) = self.symbols.lookup(name).cloned() {
                        if let SymbolKind::Local { frame_offset } = sym.kind {
                            self.emit_bytes(&asm::lea_rip_rel(Reg::Rax, frame_offset));
                        }
                    }
                }
            }
            UnaryOp::Deref  => {
                // rax holds pointer; load 64-bit value from [rax]
                // REX.W 8B /r  with ModRM(00, rax, rax)
                self.emit_bytes(&[0x48, 0x8B, 0x00]);
            }
        }
        Ok(())
    }

    fn emit_call(&mut self, callee: &Expr, args: &[Expr], span: Span) -> Result<()> {
        // Evaluate and push args in reverse (spill to stack), then move to regs
        // For simplicity we only handle up to 6 register arguments here.
        if args.len() > 6 {
            return Err(CodegenError::Unsupported {
                feature: "more than 6 call arguments".into(), span });
        }

        // Evaluate each arg and temporarily spill to the frame
        let arg_offsets: Vec<i32> = (0..args.len())
            .map(|_| self.alloc_local(8))
            .collect();

        for (i, arg) in args.iter().enumerate() {
            self.emit_expr(arg)?;
            self.emit_bytes(&asm::mov_mem_rbp_r(arg_offsets[i], Reg::Rax));
        }

        // Load args into ABI registers
        for (i, &off) in arg_offsets.iter().enumerate() {
            self.emit_bytes(&asm::mov_r_mem_rbp(ARG_REGS[i], off));
        }

        // Call site: either direct (named fn) or indirect (fn-ptr via rax)
        match &callee.kind {
            ExprKind::Ident(name) => {
                let call_off = self.text_pos();
                self.emit_bytes(&asm::call_rel32(0)); // placeholder
                self.obj.text.relocs.push(Relocation::pcrel32(call_off + 1, name.clone()));

                // Mark as import if not locally defined
                let is_local = self.symbols.lookup(name)
                    .map(|s| matches!(s.kind, SymbolKind::Function { .. }))
                    .unwrap_or(false);
                if !is_local && !self.obj.imports.contains(name) {
                    self.obj.imports.push(name.clone());
                }
            }
            _ => {
                self.emit_expr(callee)?;
                self.emit_bytes(&asm::call_r(Reg::Rax));
            }
        }
        Ok(())
    }

    fn emit_index(&mut self, array: &Expr, index: &Expr) -> Result<()> {
        // Evaluate array base -> lreg, index -> rax, then load [lreg + rax*8]
        self.emit_expr(array)?;
        let lreg = self.alloc.alloc().unwrap_or(Reg::R10);
        self.emit_bytes(&asm::mov_rr(lreg, Reg::Rax));

        self.emit_expr(index)?;
        // imul rax, 8 (element size = 8 for now)
        self.emit_bytes(&[0x48, 0x6B, 0xC0, 0x08]); // imul rax, rax, 8
        self.emit_bytes(&asm::add_rr(Reg::Rax, lreg));

        // mov rax, [rax]
        self.emit_bytes(&[0x48, 0x8B, 0x00]);
        self.alloc.free(lreg);
        Ok(())
    }

    fn emit_field(&mut self, _object: &Expr, _field: &str, span: Span) -> Result<()> {
        Err(CodegenError::Unsupported {
            feature: "struct field access requires type-checking pass".into(), span })
    }
}
