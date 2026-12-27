//! A small x86-64 assembler: only the instructions the native backend emits,
//! all on 64-bit registers, with labels and relocations.

pub const RAX: u8 = 0;
pub const RCX: u8 = 1;
pub const RDX: u8 = 2;
pub const RSP: u8 = 4;
pub const RBP: u8 = 5;
pub const RSI: u8 = 6;
pub const RDI: u8 = 7;
pub const R8: u8 = 8;
pub const R9: u8 = 9;
pub const RBX: u8 = 3;
pub const R12: u8 = 12;
pub const R13: u8 = 13;
pub const R14: u8 = 14;
pub const R15: u8 = 15;

/// A place in the code that a jump can target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(usize);

/// Condition codes, as the low nibble of `jcc`/`setcc`/`cmovcc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cond { O = 0, B = 2, Ae = 3, E = 4, Ne = 5, L = 0xC, Ge = 0xD, Le = 0xE, G = 0xF }

/// What a 4-byte PC-relative field refers to outside the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A function in the runtime library.
    Extern(&'static str),
    /// An offset into the read-only data section.
    Rodata(u32),
    /// An offset into the writable data section.
    Data(u32),
}

/// A 4-byte PC-relative field at `at`, measured from its own end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reloc { pub at: u32, pub target: Target }

#[derive(Default, Clone)]
pub struct Asm {
    pub code: Vec<u8>,
    labels: Vec<Option<usize>>,
    fixups: Vec<(usize, Label)>,
    pub relocs: Vec<Reloc>,
}

/// An operand: memory at `[base + disp]` or `[base + index*8 + disp]`, or,
/// with `reg`, a register in its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mem { pub base: u8, pub index: Option<u8>, pub disp: i32, pub reg: Option<u8> }

pub fn at(base: u8, disp: i32) -> Mem { Mem { base, index: None, disp, reg: None } }
pub fn item(base: u8, index: u8, disp: i32) -> Mem { Mem { base, index: Some(index), disp, reg: None } }
/// A register used where a memory operand could be.
pub fn reg(r: u8) -> Mem { Mem { base: 0, index: None, disp: 0, reg: Some(r) } }

impl Asm {
    pub fn label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() - 1)
    }
    pub fn bind(&mut self, l: Label) {
        assert!(self.labels[l.0].is_none(), "label bound twice");
        self.labels[l.0] = Some(self.code.len());
    }
    pub fn pos(&self) -> usize { self.code.len() }
    pub fn offset_of(&self, l: Label) -> usize { self.labels[l.0].expect("bound label") }

    fn b(&mut self, bytes: &[u8]) { self.code.extend_from_slice(bytes); }
    fn d32(&mut self, v: i32) { self.code.extend_from_slice(&v.to_le_bytes()); }

    /// REX.W prefix with the high bits of reg, index and base.
    fn rex(&mut self, reg: u8, index: u8, base: u8) {
        self.b(&[0x48 | ((reg >> 3) & 1) << 2 | ((index >> 3) & 1) << 1 | ((base >> 3) & 1)]);
    }
    /// `op reg, r/m` with a memory operand (always disp32).
    fn rm(&mut self, op: &[u8], reg: u8, m: Mem) {
        if let Some(r) = m.reg {
            self.rex(reg, 0, r);
            self.b(op);
            self.b(&[0xC0 | (reg & 7) << 3 | (r & 7)]);
            return;
        }
        assert!(m.base != RSP || m.index.is_none(), "no index with rsp");
        self.rex(reg, m.index.unwrap_or(0), m.base);
        self.b(op);
        match m.index {
            None if m.base & 7 == RSP => { self.b(&[0x80 | (reg & 7) << 3 | 4, 0x24]); }
            None => self.b(&[0x80 | (reg & 7) << 3 | (m.base & 7)]),
            Some(i) => {
                assert!(i != RSP, "rsp cannot be an index");
                self.b(&[0x80 | (reg & 7) << 3 | 4, 3 << 6 | (i & 7) << 3 | (m.base & 7)]);
            }
        }
        self.d32(m.disp);
    }
    /// `op dst, src` on two registers (`op r/m=dst, reg=src`).
    fn rr(&mut self, op: &[u8], src: u8, dst: u8) {
        self.rex(src, 0, dst);
        self.b(op);
        self.b(&[0xC0 | (src & 7) << 3 | (dst & 7)]);
    }

    pub fn load(&mut self, r: u8, m: Mem) { self.rm(&[0x8B], r, m); }
    pub fn store(&mut self, m: Mem, r: u8) { self.rm(&[0x89], r, m); }
    pub fn mov(&mut self, dst: u8, src: u8) { self.rr(&[0x89], src, dst); }
    pub fn imm(&mut self, r: u8, v: i64) {
        self.rex(0, 0, r);
        self.b(&[0xB8 | (r & 7)]);
        self.code.extend_from_slice(&v.to_le_bytes());
    }
    pub fn add_m(&mut self, r: u8, m: Mem) { self.rm(&[0x03], r, m); }
    pub fn sub_m(&mut self, r: u8, m: Mem) { self.rm(&[0x2B], r, m); }
    pub fn imul_m(&mut self, r: u8, m: Mem) { self.rm(&[0x0F, 0xAF], r, m); }
    pub fn cmp_m(&mut self, r: u8, m: Mem) { self.rm(&[0x3B], r, m); }
    pub fn add(&mut self, dst: u8, src: u8) { self.rr(&[0x01], src, dst); }
    pub fn sub(&mut self, dst: u8, src: u8) { self.rr(&[0x29], src, dst); }
    pub fn cmp(&mut self, a: u8, b: u8) { self.rr(&[0x39], b, a); }
    pub fn test(&mut self, a: u8, b: u8) { self.rr(&[0x85], b, a); }
    /// `cmp r, imm32` (sign-extended).
    pub fn cmp_i(&mut self, r: u8, v: i32) { self.rex(0, 0, r); self.b(&[0x81, 0xF8 | (r & 7)]); self.d32(v); }
    pub fn add_i(&mut self, r: u8, v: i32) { self.rex(0, 0, r); self.b(&[0x81, 0xC0 | (r & 7)]); self.d32(v); }
    pub fn sub_i(&mut self, r: u8, v: i32) { self.rex(0, 0, r); self.b(&[0x81, 0xE8 | (r & 7)]); self.d32(v); }
    pub fn and_i(&mut self, r: u8, v: i32) { self.rex(0, 0, r); self.b(&[0x81, 0xE0 | (r & 7)]); self.d32(v); }
    pub fn xor_i(&mut self, r: u8, v: i32) { self.rex(0, 0, r); self.b(&[0x81, 0xF0 | (r & 7)]); self.d32(v); }
    /// `or qword [rsp], 0`: touches a stack page.
    pub fn touch_rsp(&mut self) { self.b(&[0x48, 0x83, 0x0C, 0x24, 0x00]); }
    /// `rdx:rax = rax * m` (signed, one operand).
    pub fn imul_wide_m(&mut self, m: Mem) { self.rm(&[0xF7], 5, m); }
    /// `dst = dst * src`.
    pub fn imul(&mut self, dst: u8, src: u8) { self.rex(dst, 0, src); self.b(&[0x0F, 0xAF, 0xC0 | (dst & 7) << 3 | (src & 7)]); }
    pub fn sar_i(&mut self, r: u8, n: u8) { self.rex(0, 0, r); self.b(&[0xC1, 0xF8 | (r & 7), n]); }
    pub fn shr_i(&mut self, r: u8, n: u8) { self.rex(0, 0, r); self.b(&[0xC1, 0xE8 | (r & 7), n]); }
    pub fn cqo(&mut self) { self.b(&[0x48, 0x99]); }
    pub fn idiv(&mut self, r: u8) { self.rex(0, 0, r); self.b(&[0xF7, 0xF8 | (r & 7)]); }
    /// `cmovcc dst, src`.
    pub fn cmov(&mut self, c: Cond, dst: u8, src: u8) {
        self.rex(dst, 0, src);
        self.b(&[0x0F, 0x40 | c as u8, 0xC0 | (dst & 7) << 3 | (src & 7)]);
    }
    /// `rax = cond ? 1 : 0` from the flags.
    pub fn set_rax(&mut self, c: Cond) {
        self.b(&[0x0F, 0x90 | c as u8, 0xC0]); // setcc al
        self.b(&[0x0F, 0xB6, 0xC0]); // movzx eax, al
    }
    pub fn push(&mut self, r: u8) { if r >= 8 { self.b(&[0x41]); } self.b(&[0x50 | (r & 7)]); }
    pub fn pop(&mut self, r: u8) { if r >= 8 { self.b(&[0x41]); } self.b(&[0x58 | (r & 7)]); }
    pub fn lea(&mut self, r: u8, m: Mem) { self.rm(&[0x8D], r, m); }
    pub fn push_rbp(&mut self) { self.b(&[0x55]); }
    pub fn pop_rbp(&mut self) { self.b(&[0x5D]); }
    pub fn ret(&mut self) { self.b(&[0xC3]); }

    fn rel32(&mut self, l: Label) {
        self.fixups.push((self.code.len(), l));
        self.d32(0);
    }
    pub fn jmp(&mut self, l: Label) { self.b(&[0xE9]); self.rel32(l); }
    pub fn jcc(&mut self, c: Cond, l: Label) { self.b(&[0x0F, 0x80 | c as u8]); self.rel32(l); }
    pub fn call(&mut self, l: Label) { self.b(&[0xE8]); self.rel32(l); }
    pub fn call_extern(&mut self, name: &'static str) {
        self.b(&[0xE8]);
        self.relocs.push(Reloc { at: self.code.len() as u32, target: Target::Extern(name) });
        self.d32(0);
    }
    /// `lea r, [rip + target]` or `mov r, [rip + target]`.
    fn rip(&mut self, op: u8, r: u8, t: Target) {
        self.rex(r, 0, 0);
        self.b(&[op, (r & 7) << 3 | 5]);
        self.relocs.push(Reloc { at: self.code.len() as u32, target: t });
        self.d32(0);
    }
    pub fn lea_rip(&mut self, r: u8, t: Target) { self.rip(0x8D, r, t); }
    pub fn load_rip(&mut self, r: u8, t: Target) { self.rip(0x8B, r, t); }
    pub fn store_rip(&mut self, t: Target, r: u8) { self.rip(0x89, r, t); }

    /// Resolves jumps to labels; relocations stay for the object file.
    pub fn finish(mut self) -> (Vec<u8>, Vec<Reloc>) {
        for (at, l) in std::mem::take(&mut self.fixups) {
            let target = self.labels[l.0].expect("every label is bound") as i64;
            let rel = i32::try_from(target - (at as i64 + 4)).expect("code under 2 GiB");
            self.code[at..at + 4].copy_from_slice(&rel.to_le_bytes());
        }
        (self.code, self.relocs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Encodings checked against a reference assembler.
    #[test]
    fn encodings() {
        let mut a = Asm::default();
        a.load(RAX, at(RBP, -8)); // mov rax,[rbp-8]
        a.store(at(RBP, -16), RCX); // mov [rbp-16],rcx
        a.load(RAX, item(RCX, RAX, 8)); // mov rax,[rcx+rax*8+8]
        a.store(at(RSP, 8), RAX); // mov [rsp+8],rax
        a.imm(R8, -1); // movabs r8,-1
        a.cmov(Cond::G, RAX, RCX); // cmovg rax,rcx
        a.idiv(RCX); // idiv rcx
        a.cmp_i(R9, 7); // cmp r9,7
        a.mov(RDI, RAX); // mov rdi,rax
        a.load(RAX, reg(R12)); // mov rax,r12
        a.store(reg(RBX), RCX); // mov rbx,rcx
        a.add_m(RDX, reg(R15)); // add rdx,r15
        a.push(R13); // push r13
        a.pop(RBX); // pop rbx
        a.lea(RSP, at(RBP, -16)); // lea rsp,[rbp-16]
        let (code, _) = a.finish();
        let want: &[u8] = &[
            0x48, 0x8B, 0x85, 0xF8, 0xFF, 0xFF, 0xFF,
            0x48, 0x89, 0x8D, 0xF0, 0xFF, 0xFF, 0xFF,
            0x48, 0x8B, 0x84, 0xC1, 0x08, 0x00, 0x00, 0x00,
            0x48, 0x89, 0x84, 0x24, 0x08, 0x00, 0x00, 0x00,
            0x49, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
            0x48, 0x0F, 0x4F, 0xC1,
            0x48, 0xF7, 0xF9,
            0x49, 0x81, 0xF9, 0x07, 0x00, 0x00, 0x00,
            0x48, 0x89, 0xC7,
            0x49, 0x8B, 0xC4,
            0x48, 0x89, 0xCB,
            0x49, 0x03, 0xD7,
            0x41, 0x55,
            0x5B,
            0x48, 0x8D, 0xA5, 0xF0, 0xFF, 0xFF, 0xFF,
        ];
        assert_eq!(code, want);
    }
}
