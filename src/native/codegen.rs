//! Verified SIR to x86-64 machine code.
//!
//! Simple and checkable first: every SIR variable has its own stack slot, and
//! each instruction loads its operands, computes and stores the result. Every
//! check of the SIR program becomes a compare and a jump to a trap stub that
//! prints the same message as the other backends. Only checks that SIR
//! proved away (and the verifier accepted) are left out.
//!
//! Internal calls pass arguments on the stack and return in rax. The code
//! uses only rax, rcx, rdx and r8 to r11, which both the System V and the
//! Windows conventions let a function change, so the runtime can call into it.

use super::x64::{self, at, item, reg, Asm, Cond, Label, Target, RAX, RBP, RBX, RCX, RDX, RSP, R12, R13, R14, R15, R8, R9};
use crate::sir::{Arith, Block, Each, Func, Guard, Inst, Module, Proof, Pure, Site, Trap, Ty, Var};
use std::collections::HashMap;

/// The machine code of one program.
pub struct Code {
    pub code: Vec<u8>,
    pub relocs: Vec<x64::Reloc>,
    pub rodata: Vec<u8>,
    pub data: Vec<u8>,
    pub exports: Vec<(&'static str, u32)>,
}

/// Settings baked into the program.
#[derive(Clone, Copy)]
pub struct Settings { pub list: u64, pub depth: u64, pub data: u64, pub windows: bool }

/// Bytes of stack for everything but recursion.
const BASE_STACK: i64 = 64 << 20;
/// Where the recursion depth counter lives in the data section.
const DEPTH: Target = Target::Data(0);

pub fn generate(module: &Module, files: &[(usize, String)], s: Settings) -> Code {
    let mut g = Gen { a: Asm::default(), s, files, rodata: Vec::new(), traps: HashMap::new(), stubs: Vec::new(), funcs: Vec::new(), hidden: 0, nvars: 0, fused: Default::default(), ranges: HashMap::new(), regs: HashMap::new(), saved: Vec::new(), consts: HashMap::new(), bare: Default::default(), weights: Default::default(), depth: Default::default() };
    g.funcs = module.funcs.iter().map(|_| g.a.label()).collect();
    let mut max_frame = 0i64;
    for (i, f) in module.funcs.iter().enumerate() {
        max_frame = max_frame.max(g.func(i, f));
    }
    let main = module.main().expect("verified main");
    let kind = match module.funcs[main].ret { Ty::I64 => 0, Ty::Bool => 1, Ty::ListI64 => 2, Ty::ListBool => 3, Ty::Text => 4, Ty::ListText => 5 };
    let mf = &module.funcs[main];
    let input = match mf.params.get(1).map(|&p| mf.vars[p as usize]) { None => 0, Some(Ty::Text) => 1, Some(_) => 2 };
    let recursive = module.funcs.iter().any(|f| f.recursive);
    let stack = BASE_STACK + if recursive { s.depth as i64 * (max_frame + 256) } else { 0 };
    let mut exports = Vec::new();
    // spl_entry(args, input): C arguments become main's stack arguments.
    exports.push(("spl_entry", g.a.pos() as u32));
    let (c0, c1) = if s.windows { (RCX, RDX) } else { (x64::RDI, x64::RSI) };
    g.a.push_rbp();
    g.a.mov(RBP, RSP);
    g.a.sub_i(RSP, 16);
    g.a.store(at(RSP, 0), c0);
    g.a.store(at(RSP, 8), c1);
    g.a.call(g.funcs[main]);
    g.a.mov(RSP, RBP);
    g.a.pop_rbp();
    g.a.ret();
    for (name, v) in [("spl_kind", kind), ("spl_stack_bytes", stack), ("spl_data_limit", s.data as i64),
        ("spl_arity", mf.params.len() as i64), ("spl_input", input)] {
        exports.push((name, g.a.pos() as u32));
        g.a.imm(RAX, v);
        g.a.ret();
    }
    g.emit_stubs();
    let (code, relocs) = g.a.finish();
    Code { code, relocs, rodata: g.rodata, data: vec![0u8; 8], exports }
}

struct Gen<'a> {
    a: Asm,
    s: Settings,
    files: &'a [(usize, String)],
    rodata: Vec<u8>,
    /// One stub per distinct trap message.
    traps: HashMap<String, Label>,
    stubs: Vec<(Label, u32, u32)>,
    funcs: Vec<Label>,
    /// Hidden slots of the function being generated (loop counters and the like).
    hidden: i32,
    nvars: i32,
    /// Ranges used only as the list of loops: never built, the loops count.
    fused: std::collections::HashSet<Var>,
    /// For a fused range: slots holding its start and its length.
    ranges: HashMap<Var, (x64::Mem, x64::Mem)>,
    /// Slots (variables, then hidden slots) kept in a register for the whole function.
    regs: HashMap<i32, u8>,
    /// Registers saved by the function being generated, in push order.
    saved: Vec<u8>,
    /// Variables defined by an integer constant: used as immediates, not read from slots.
    consts: HashMap<Var, i64>,
    /// Constants read only as operands of arithmetic and comparisons: never stored.
    bare: std::collections::HashSet<Var>,
    /// While counting: how often each slot is used, weighted by loop depth.
    weights: std::cell::RefCell<HashMap<i32, u64>>,
    depth: std::cell::Cell<u32>,
}

/// Registers that both calling conventions let a function keep, if it saves them.
const KEEP: [u8; 5] = [RBX, R12, R13, R14, R15];

impl Gen<'_> {
    /// Where slot `index` lives: its register, or its place below the saved registers.
    fn place(&self, index: i32) -> x64::Mem {
        *self.weights.borrow_mut().entry(index).or_default() += 8u64.pow(self.depth.get().min(6));
        match self.regs.get(&index) {
            Some(&r) => reg(r),
            None => at(RBP, -8 * (self.saved.len() as i32 + index + 1)),
        }
    }
    fn slot(&self, v: Var) -> x64::Mem { self.place(v as i32) }
    /// An operand to read: a constant is put into `scratch`, anything else is its slot.
    fn read(&mut self, v: Var, scratch: u8) -> x64::Mem {
        match self.consts.get(&v) {
            Some(&c) => { self.a.imm(scratch, c); reg(scratch) }
            None => self.slot(v),
        }
    }
    fn hidden_slot(&mut self) -> x64::Mem {
        self.hidden += 1;
        self.place(self.nvars + self.hidden - 1)
    }
    /// Counts one more use of a slot already placed, at the current loop depth.
    fn place_again(&self, m: x64::Mem) -> x64::Mem {
        let index = match m.reg {
            Some(r) => *self.regs.iter().find(|&(_, &x)| x == r).expect("assigned register").0,
            None => -(m.disp / 8) - 1 - self.saved.len() as i32,
        };
        self.place(index)
    }
    /// Code generated inside a loop counts more when registers are chosen.
    fn in_loop(&self) { self.depth.set(self.depth.get() + 1); }
    fn out_of_loop(&self) { self.depth.set(self.depth.get() - 1); }
    /// The label of the stub that reports `trap` at `site`.
    fn trap(&mut self, trap: Trap, site: Site) -> Label {
        let (start, file) = self.files.iter().rev().find(|(line, _)| *line <= site.line).expect("source file");
        let message = format!("trap[{}] at {file}:{}:{}\n", trap.name(), site.line - start + 1, site.col);
        if let Some(l) = self.traps.get(&message) { return *l; }
        let l = self.a.label();
        let off = self.rodata.len() as u32;
        self.rodata.extend_from_slice(message.as_bytes());
        self.stubs.push((l, off, message.len() as u32));
        self.traps.insert(message, l);
        l
    }
    fn emit_stubs(&mut self) {
        let (msg, len) = if self.s.windows { (RCX, RDX) } else { (x64::RDI, x64::RSI) };
        for (l, off, n) in std::mem::take(&mut self.stubs) {
            self.a.bind(l);
            self.a.lea_rip(msg, Target::Rodata(off));
            self.a.imm(len, i64::from(n));
            self.a.and_i(RSP, -16);
            self.a.sub_i(RSP, 32);
            self.a.call_extern("spl_rt_trap");
        }
    }
    /// rax = a runtime function's result; arguments by the platform's C convention.
    fn call_rt(&mut self, name: &'static str, args: &[Arg]) {
        let regs: [u8; 3] = if self.s.windows { [RCX, RDX, R8] } else { [x64::RDI, x64::RSI, RDX] };
        for (a, &r) in args.iter().zip(&regs) {
            match *a { Arg::Imm(v) => self.a.imm(r, v), Arg::Slot(v) => { let m = self.slot(v); self.a.load(r, m); } }
        }
        self.a.sub_i(RSP, 32);
        self.a.call_extern(name);
        self.a.add_i(RSP, 32);
    }
    /// A text literal in the read-only data: its length, then its bytes.
    fn text_literal(&mut self, value: &str) -> u32 {
        while self.rodata.len() % 8 != 0 { self.rodata.push(0); }
        let off = self.rodata.len() as u32;
        self.rodata.extend_from_slice(&(value.len() as i64).to_le_bytes());
        self.rodata.extend_from_slice(value.as_bytes());
        off
    }

    /// rax = a new list block with room for `len` (in rax) items; uses the C convention.
    fn new_list(&mut self) {
        let arg = if self.s.windows { RCX } else { x64::RDI };
        self.a.mov(arg, RAX);
        self.a.sub_i(RSP, 32);
        self.a.call_extern("spl_rt_list");
        self.a.add_i(RSP, 32);
    }
    /// Lowers `rsp` by `bytes`, touching every page so that a guard page is never skipped.
    fn grow_stack(&mut self, bytes: i32) {
        let mut left = bytes;
        while left > 4096 { self.a.sub_i(RSP, 4096); self.a.touch_rsp(); left -= 4096; }
        if left > 0 { self.a.sub_i(RSP, left); }
    }

    /// Generates one function; returns its frame size.
    /// Generates one function; returns its frame size. A first run only counts
    /// how often each slot is used; the busiest slots then get registers.
    fn func(&mut self, index: usize, f: &Func) -> i64 {
        let snapshot = (self.a.clone(), self.rodata.clone(), self.traps.clone(), self.stubs.clone());
        self.regs.clear();
        self.saved.clear();
        self.weights.borrow_mut().clear();
        self.func_once(index, f);
        (self.a, self.rodata, self.traps, self.stubs) = snapshot;
        let mut busy: Vec<(i32, u64)> = self.weights.borrow().iter().map(|(&k, &w)| (k, w)).collect();
        busy.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        self.regs = busy.iter().filter(|(_, w)| *w >= 2).take(KEEP.len()).zip(KEEP).map(|(&(k, _), r)| (k, r)).collect();
        let mut saved: Vec<u8> = self.regs.values().copied().collect();
        saved.sort_unstable();
        self.saved = saved;
        self.func_once(index, f)
    }

    fn func_once(&mut self, index: usize, f: &Func) -> i64 {
        self.nvars = f.vars.len() as i32;
        self.hidden = 0;
        self.depth.set(0);
        let hidden = count_hidden(&f.body);
        self.fused = fusable(&f.body);
        self.ranges.clear();
        self.consts.clear();
        constants(&f.body, &mut self.consts);
        self.bare = bare_constants(&f.body, &self.consts);
        let pushed = 8 * self.saved.len() as i32;
        let total = ((pushed + 8 * (self.nvars + hidden) + 15) / 16 * 16).max(16);
        let lf = self.funcs[index];
        self.a.bind(lf);
        self.a.push_rbp();
        self.a.mov(RBP, RSP);
        for r in self.saved.clone() { self.a.push(r); }
        self.grow_stack(total - pushed);
        for (i, &p) in f.params.iter().enumerate() {
            self.a.load(RAX, at(RBP, 16 + 8 * i as i32));
            let s = self.slot(p);
            self.a.store(s, RAX);
        }
        if f.recursive {
            let full = self.trap(Trap::Limit, f.entry);
            self.a.load_rip(RAX, DEPTH);
            self.a.imm(RCX, self.s.depth as i64);
            self.a.cmp(RAX, RCX);
            self.a.jcc(Cond::Ae, full);
            self.a.add_i(RAX, 1);
            self.a.store_rip(DEPTH, RAX);
        }
        self.block(f, &f.body);
        let r = self.slot(f.body.result);
        self.a.load(RAX, r);
        if f.recursive {
            self.a.load_rip(RCX, DEPTH);
            self.a.sub_i(RCX, 1);
            self.a.store_rip(DEPTH, RCX);
        }
        self.a.lea(RSP, at(RBP, -pushed));
        for r in self.saved.clone().into_iter().rev() { self.a.pop(r); }
        self.a.pop_rbp();
        self.a.ret();
        assert_eq!(self.hidden, hidden, "hidden slot count");
        i64::from(total)
    }

    /// rax = n / d or n % d for a constant d (not 0, not -1), by multiplying
    /// with a magic number instead of dividing (Hacker's Delight, 10-4).
    fn const_div(&mut self, n: x64::Mem, d: i64, rem: bool) {
        if d == 1 {
            if rem { self.a.imm(RAX, 0); } else { self.a.load(RAX, n); }
            return;
        }
        let (m, shift) = magic(d);
        self.a.imm(RAX, m);
        self.a.imul_wide_m(n);
        if d > 0 && m < 0 { self.a.add_m(RDX, n); }
        if d < 0 && m > 0 { self.a.sub_m(RDX, n); }
        if shift > 0 { self.a.sar_i(RDX, shift); }
        self.a.mov(RAX, RDX);
        self.a.shr_i(RAX, 63);
        self.a.add(RDX, RAX);
        if rem {
            // n - q * d: |q * d| <= |n|, so this cannot overflow.
            self.a.imm(RCX, d);
            self.a.imul(RDX, RCX);
            self.a.load(RAX, n);
            self.a.sub(RAX, RDX);
        } else {
            self.a.mov(RAX, RDX);
        }
    }

    /// Loop head: leaves for `done` after the last item, else stores item `i` in `si`.
    fn next_item(&mut self, range: Option<(x64::Mem, x64::Mem)>, list: x64::Mem, i: x64::Mem, si: x64::Mem, done: Label) {
        self.a.load(RAX, i);
        match range {
            Some((start, n)) => {
                self.a.cmp_m(RAX, n);
                self.a.jcc(Cond::Ge, done);
                self.a.add_m(RAX, start);
            }
            None => {
                self.a.load(RCX, list);
                self.a.cmp_m(RAX, at(RCX, 0));
                self.a.jcc(Cond::Ge, done);
                self.a.load(RAX, item(RCX, RAX, 8));
            }
        }
        self.a.store(si, RAX);
    }

    fn block(&mut self, f: &Func, b: &Block) {
        for inst in &b.insts { self.inst(f, inst); }
    }
    fn copy(&mut self, dst: Var, src: Var) {
        let (s, d) = (self.slot(src), self.slot(dst));
        self.a.load(RAX, s);
        self.a.store(d, RAX);
    }

    fn inst(&mut self, f: &Func, inst: &Inst) {
        if matches!(inst, Inst::Int { dst, .. } if self.bare.contains(dst)) { return; }
        let dst = self.slot(inst.dst());
        match inst {
            Inst::Int { value, .. } => { self.a.imm(RAX, *value); self.a.store(dst, RAX); }
            Inst::Bool { value, .. } => { self.a.imm(RAX, i64::from(*value)); self.a.store(dst, RAX); }
            Inst::Arith { op: op @ (Arith::Div | Arith::Rem), a, guard: Guard::Proven(Proof::ConstantDivisor { value }), .. } => {
                let sa = self.slot(*a);
                self.const_div(sa, *value, *op == Arith::Rem);
                self.a.store(dst, RAX);
            }
            Inst::Arith { op, a, b, guard, .. } => {
                let Guard::Check(site) = *guard else { unreachable!("verified: only a constant divisor drops its checks") };
                let (sa, sb) = (self.read(*a, RAX), self.read(*b, R8));
                match op {
                    Arith::Add | Arith::Sub | Arith::Mul => {
                        let over = self.trap(Trap::Overflow, site);
                        self.a.load(RAX, sa);
                        match op { Arith::Add => self.a.add_m(RAX, sb), Arith::Sub => self.a.sub_m(RAX, sb), _ => self.a.imul_m(RAX, sb) }
                        self.a.jcc(Cond::O, over);
                    }
                    Arith::Div | Arith::Rem => {
                        let zero = self.trap(Trap::DivByZero, site);
                        let over = self.trap(Trap::Overflow, site);
                        let ok = self.a.label();
                        self.a.load(RCX, sb);
                        self.a.test(RCX, RCX);
                        self.a.jcc(Cond::E, zero);
                        self.a.load(RAX, sa);
                        self.a.cmp_i(RCX, -1);
                        self.a.jcc(Cond::Ne, ok);
                        self.a.imm(RDX, i64::MIN);
                        self.a.cmp(RAX, RDX);
                        self.a.jcc(Cond::E, over);
                        self.a.bind(ok);
                        self.a.cqo();
                        self.a.idiv(RCX);
                        if *op == Arith::Rem { self.a.mov(RAX, RDX); }
                    }
                }
                self.a.store(dst, RAX);
            }
            Inst::Pure { op, a, b, .. } => {
                let (sa, sb) = (self.read(*a, RAX), if *op == Pure::Not { reg(RAX) } else { self.read(*b, R8) });
                self.a.load(RAX, sa);
                match op {
                    Pure::Not => self.a.xor_i(RAX, 1),
                    Pure::Min | Pure::Max => {
                        self.a.load(RCX, sb);
                        self.a.cmp(RAX, RCX);
                        self.a.cmov(if *op == Pure::Min { Cond::G } else { Cond::L }, RAX, RCX);
                    }
                    _ => {
                        self.a.load(RCX, sb);
                        self.a.cmp(RAX, RCX);
                        let c = match op { Pure::Lt => Cond::L, Pure::Le => Cond::Le, Pure::Gt => Cond::G, Pure::Ge => Cond::Ge, Pure::Eq => Cond::E, _ => Cond::Ne };
                        self.a.set_rax(c);
                    }
                }
                self.a.store(dst, RAX);
            }
            Inst::List { items, .. } => {
                self.a.imm(RAX, items.len() as i64);
                self.new_list();
                self.a.store(dst, RAX);
                for (i, &x) in items.iter().enumerate() {
                    let sx = self.slot(x);
                    self.a.load(RCX, dst);
                    self.a.load(RAX, sx);
                    self.a.store(at(RCX, 8 + 8 * i as i32), RAX);
                }
            }
            Inst::Len { list, .. } => {
                let sl = self.slot(*list);
                self.a.load(RCX, sl);
                self.a.load(RAX, at(RCX, 0));
                self.a.store(dst, RAX);
            }
            Inst::Sum { list, site, .. } => {
                let over = self.trap(Trap::Overflow, *site);
                let (top, done) = (self.a.label(), self.a.label());
                let sl = self.slot(*list);
                self.a.load(RCX, sl);
                self.a.load(R8, at(RCX, 0));
                self.a.imm(RAX, 0);
                self.a.imm(R9, 0);
                self.a.bind(top);
                self.a.cmp(R9, R8);
                self.a.jcc(Cond::Ge, done);
                self.a.add_m(RAX, item(RCX, R9, 8));
                self.a.jcc(Cond::O, over);
                self.a.add_i(R9, 1);
                self.a.jmp(top);
                self.a.bind(done);
                self.a.store(dst, RAX);
            }
            Inst::At { list, index, guard, .. } => {
                let (sl, si) = (self.slot(*list), self.slot(*index));
                self.a.load(RCX, sl);
                self.a.load(RAX, si);
                if let Guard::Check(site) = guard {
                    let out = self.trap(Trap::Index, *site);
                    // Unsigned: a negative index is above every length.
                    self.a.cmp_m(RAX, at(RCX, 0));
                    self.a.jcc(Cond::Ae, out);
                }
                self.a.load(RAX, item(RCX, RAX, 8));
                self.a.store(dst, RAX);
            }
            Inst::Range { a, b, site, dst: d } => {
                let limit = self.trap(Trap::Limit, *site);
                let (n, i) = (self.hidden_slot(), self.hidden_slot());
                let fused = self.fused.contains(d);
                let (sa, sb) = (self.slot(*a), self.slot(*b));
                let (empty, sized, top, done) = (self.a.label(), self.a.label(), self.a.label(), self.a.label());
                self.a.load(RAX, sb);
                self.a.load(RCX, sa);
                self.a.cmp(RAX, RCX);
                self.a.jcc(Cond::Le, empty);
                self.a.sub(RAX, RCX);
                self.a.jcc(Cond::O, limit);
                self.a.imm(RCX, self.s.list as i64);
                self.a.cmp(RAX, RCX);
                self.a.jcc(Cond::G, limit);
                self.a.jmp(sized);
                self.a.bind(empty);
                self.a.imm(RAX, 0);
                self.a.bind(sized);
                self.a.store(n, RAX);
                if fused {
                    // Same check as a built range; the loops count from the start instead.
                    self.a.load(RAX, sa);
                    self.a.store(i, RAX);
                    self.ranges.insert(*d, (i, n));
                    return;
                }
                self.new_list();
                self.a.store(dst, RAX);
                self.a.imm(RAX, 0);
                self.a.store(i, RAX);
                self.in_loop();
                self.a.bind(top);
                self.a.load(RAX, i);
                self.a.cmp_m(RAX, n);
                self.a.jcc(Cond::Ge, done);
                let (dst, sa) = (self.slot(inst.dst()), self.slot(*a));
                self.a.load(RCX, dst);
                self.a.load(RDX, sa);
                self.a.add(RDX, RAX);
                self.a.store(item(RCX, RAX, 8), RDX);
                self.a.add_i(RAX, 1);
                self.a.store(i, RAX);
                self.a.jmp(top);
                self.out_of_loop();
                self.a.bind(done);
            }
            Inst::If { cond, then, other, .. } => {
                let (no, end) = (self.a.label(), self.a.label());
                let sc = self.slot(*cond);
                self.a.load(RAX, sc);
                self.a.test(RAX, RAX);
                self.a.jcc(Cond::E, no);
                self.block(f, then);
                self.copy(inst.dst(), then.result);
                self.a.jmp(end);
                self.a.bind(no);
                self.block(f, other);
                self.copy(inst.dst(), other.result);
                self.a.bind(end);
            }
            Inst::Call { func, args, .. } => {
                let area = ((8 * args.len() as i32) + 15) / 16 * 16;
                if area > 0 { self.grow_stack(area); }
                for (i, &x) in args.iter().enumerate() {
                    let sx = self.slot(x);
                    self.a.load(RAX, sx);
                    self.a.store(at(RSP, 8 * i as i32), RAX);
                }
                self.a.call(self.funcs[*func]);
                if area > 0 { self.a.add_i(RSP, area); }
                self.a.store(dst, RAX);
            }
            Inst::Each { op, list, item: it, body, .. } => {
                let (i, k) = (self.hidden_slot(), self.hidden_slot());
                let sl = self.slot(*list);
                let _ = self.slot(*it);
                let (top, next, done, decided) = (self.a.label(), self.a.label(), self.a.label(), self.a.label());
                let range = self.ranges.get(list).copied();
                match op {
                    Each::Map | Each::Keep => {
                        match range { Some((_, n)) => self.a.load(RAX, n), None => { self.a.load(RCX, sl); self.a.load(RAX, at(RCX, 0)); } }
                        self.new_list();
                        self.a.store(dst, RAX);
                    }
                    Each::All | Each::Any => { self.a.imm(RAX, i64::from(*op == Each::All)); self.a.store(dst, RAX); }
                }
                self.a.imm(RAX, 0);
                self.a.store(i, RAX);
                self.a.store(k, RAX);
                self.in_loop();
                self.a.bind(top);
                let (sl, si, i, k) = (self.slot(*list), self.slot(*it), self.place_again(i), self.place_again(k));
                let range = range.map(|(s0, n0)| (self.place_again(s0), self.place_again(n0)));
                self.next_item(range, sl, i, si, done);
                self.block(f, body);
                let sr = self.slot(body.result);
                let dst = self.slot(inst.dst());
                match op {
                    Each::Map => {
                        self.a.load(RCX, dst);
                        self.a.load(RDX, i);
                        self.a.load(RAX, sr);
                        self.a.store(item(RCX, RDX, 8), RAX);
                    }
                    Each::Keep => {
                        self.a.load(RAX, sr);
                        self.a.test(RAX, RAX);
                        self.a.jcc(Cond::E, next);
                        self.a.load(RCX, dst);
                        self.a.load(RDX, k);
                        self.a.load(RAX, si);
                        self.a.store(item(RCX, RDX, 8), RAX);
                        self.a.add_i(RDX, 1);
                        self.a.store(k, RDX);
                    }
                    Each::All | Each::Any => {
                        self.a.load(RAX, sr);
                        self.a.test(RAX, RAX);
                        self.a.jcc(if *op == Each::All { Cond::E } else { Cond::Ne }, decided);
                    }
                }
                self.a.bind(next);
                self.a.load(RAX, i);
                self.a.add_i(RAX, 1);
                self.a.store(i, RAX);
                self.a.jmp(top);
                self.out_of_loop();
                self.a.bind(decided);
                self.a.imm(RAX, i64::from(*op == Each::Any));
                self.a.store(dst, RAX);
                self.a.bind(done);
                if *op == Each::Keep {
                    self.a.load(RCX, dst);
                    self.a.load(RAX, k);
                    self.a.store(at(RCX, 0), RAX);
                }
            }
            Inst::Str { value, .. } => {
                let off = self.text_literal(value);
                self.a.lea_rip(RAX, Target::Rodata(off));
                self.a.store(dst, RAX);
            }
            Inst::Text { op, args, .. } => {
                let mut call = vec![Arg::Imm(text_code(*op))];
                call.extend(args.iter().map(|&v| Arg::Slot(v)));
                self.call_rt("spl_rt_text", &call);
                self.a.store(dst, RAX);
            }
            Inst::Split { text, sep, site, .. } => {
                let limit = self.trap(Trap::Limit, *site);
                self.call_rt("spl_rt_split", &[Arg::Slot(*text), Arg::Slot(*sep), Arg::Imm(self.s.list as i64)]);
                self.a.test(RAX, RAX);
                self.a.jcc(Cond::E, limit);
                self.a.store(dst, RAX);
            }
            Inst::Join { list, sep, .. } => {
                self.call_rt("spl_rt_join", &[Arg::Slot(*list), Arg::Slot(*sep)]);
                self.a.store(dst, RAX);
            }
            Inst::Fold { list, seed, item: it, acc, body, .. } => {
                let i = self.hidden_slot();
                let sa = self.slot(*acc);
                let (top, done) = (self.a.label(), self.a.label());
                self.copy(*acc, *seed);
                self.a.imm(RAX, 0);
                self.a.store(i, RAX);
                let range = self.ranges.get(list).copied();
                self.in_loop();
                self.a.bind(top);
                let (sl, si, i) = (self.slot(*list), self.slot(*it), self.place_again(i));
                let range = range.map(|(s0, n0)| (self.place_again(s0), self.place_again(n0)));
                self.next_item(range, sl, i, si, done);
                self.block(f, body);
                self.copy(*acc, body.result);
                self.a.load(RAX, i);
                self.a.add_i(RAX, 1);
                self.a.store(i, RAX);
                self.a.jmp(top);
                self.out_of_loop();
                self.a.bind(done);
                self.a.load(RAX, sa);
                self.a.store(dst, RAX);
            }
        }
    }
}

/// Hidden slots a block's code uses: two per Range or Each loop, one per Fold.
fn count_hidden(b: &Block) -> i32 {
    b.insts.iter().map(|inst| match inst {
        Inst::Range { .. } => 2,
        Inst::Each { body, .. } => 2 + count_hidden(body),
        Inst::Fold { body, .. } => 1 + count_hidden(body),
        Inst::If { then, other, .. } => count_hidden(then) + count_hidden(other),
        _ => 0,
    }).sum()
}

/// Ranges read only as the list of `map`, `keep`, `all`, `any` or `fold`.
fn fusable(body: &Block) -> std::collections::HashSet<Var> {
    fn walk(b: &Block, ranges: &mut Vec<Var>, loops: &mut HashMap<Var, usize>) {
        for inst in &b.insts {
            match inst {
                Inst::Range { dst, .. } => ranges.push(*dst),
                Inst::Each { list, .. } | Inst::Fold { list, .. } => *loops.entry(*list).or_default() += 1,
                _ => {}
            }
            for inner in inst.blocks() { walk(inner, ranges, loops); }
        }
    }
    let (mut ranges, mut loops) = (Vec::new(), HashMap::new());
    walk(body, &mut ranges, &mut loops);
    let mut reads = HashMap::new();
    crate::sir::read_counts(body, &mut reads);
    ranges.into_iter().filter(|r| loops.get(r).is_some_and(|n| reads.get(r) == Some(n))).collect()
}

/// The magic multiplier and shift for signed 64-bit division by `d`, |d| >= 2
/// (Hacker's Delight, figure 10-1).
pub fn magic(d: i64) -> (i64, u8) {
    let two63: u64 = 1 << 63;
    let ad = d.unsigned_abs();
    let t = two63 + ((d as u64) >> 63);
    let anc = t - 1 - t % ad;
    let mut p = 63u32;
    let (mut q1, mut r1) = (two63 / anc, two63 - (two63 / anc) * anc);
    let (mut q2, mut r2) = (two63 / ad, two63 - (two63 / ad) * ad);
    loop {
        p += 1;
        q1 = q1.wrapping_mul(2); r1 = r1.wrapping_mul(2);
        if r1 >= anc { q1 = q1.wrapping_add(1); r1 = r1.wrapping_sub(anc); }
        q2 = q2.wrapping_mul(2); r2 = r2.wrapping_mul(2);
        if r2 >= ad { q2 = q2.wrapping_add(1); r2 = r2.wrapping_sub(ad); }
        let delta = ad - r2;
        if !(q1 < delta || (q1 == delta && r1 == 0)) { break; }
    }
    let m = q2.wrapping_add(1) as i64;
    (if d < 0 { m.wrapping_neg() } else { m }, (p - 64) as u8)
}

#[cfg(test)]
mod tests {
    use super::magic;
    /// The same steps as the emitted code, in Rust.
    fn divide(n: i64, d: i64) -> i64 {
        if d == 1 { return n; }
        let (m, s) = magic(d);
        let mut q = ((i128::from(m) * i128::from(n)) >> 64) as i64;
        if d > 0 && m < 0 { q = q.wrapping_add(n); }
        if d < 0 && m > 0 { q = q.wrapping_sub(n); }
        q >>= s;
        q + ((q as u64) >> 63) as i64
    }
    #[test]
    fn magic_division_matches_division() {
        let mut ds: Vec<i64> = (-300..=300).filter(|d| *d != 0 && *d != -1).collect();
        ds.extend([1_000_000_007, 2_147_483_647, 4_294_967_296, 16_777_619, i64::MAX, i64::MIN, i64::MIN + 1, -1_000_000_007, 1 << 62, -(1 << 62), 3 << 40]);
        let mut ns: Vec<i64> = (-1000..=1000).collect();
        ns.extend([i64::MAX, i64::MIN, i64::MIN + 1, i64::MAX - 1, 1 << 62, -(1 << 62), 999_999_999_999, -999_999_999_999]);
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..2000 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; ns.push(x as i64); }
        for &d in &ds {
            for &n in &ns {
                assert_eq!(divide(n, d), n / d, "{n} / {d}");
            }
        }
    }
}

/// Variables defined by an integer constant, anywhere in the function.
fn constants(b: &Block, out: &mut HashMap<Var, i64>) {
    for inst in &b.insts {
        if let Inst::Int { dst, value } = inst { out.insert(*dst, *value); }
        for inner in inst.blocks() { constants(inner, out); }
    }
}

/// Constants whose every read is an operand of `Arith` (without a proof) or `Pure`.
fn bare_constants(body: &Block, consts: &HashMap<Var, i64>) -> std::collections::HashSet<Var> {
    fn operand_reads(b: &Block, out: &mut HashMap<Var, usize>) {
        for inst in &b.insts {
            match inst {
                Inst::Arith { a, b, guard: Guard::Check(_), .. } => { *out.entry(*a).or_default() += 1; *out.entry(*b).or_default() += 1; }
                Inst::Pure { op: Pure::Not, a, .. } => *out.entry(*a).or_default() += 1,
                Inst::Pure { a, b, .. } => { *out.entry(*a).or_default() += 1; *out.entry(*b).or_default() += 1; }
                _ => {}
            }
            for inner in inst.blocks() { operand_reads(inner, out); }
        }
    }
    let (mut all, mut ops) = (HashMap::new(), HashMap::new());
    crate::sir::read_counts(body, &mut all);
    operand_reads(body, &mut ops);
    consts.keys().copied().filter(|v| all.get(v) == ops.get(v)).collect()
}

/// An argument of a runtime call.
#[derive(Clone, Copy)]
enum Arg { Imm(i64), Slot(Var) }

/// The runtime's number for each total text operation (see `spl_rt_text`).
fn text_code(op: crate::spl5_text::TextOp) -> i64 {
    use crate::spl5_text::TextOp as T;
    match op {
        T::Concat => 0, T::Len => 1, T::Bytes => 2, T::Eq => 3, T::Contains => 4, T::Starts => 5, T::Ends => 6,
        T::FromI64 => 7, T::FromBool => 8, T::IsBlankAscii => 9, T::TrimAscii => 10,
        T::At | T::Slice | T::ParseI64 | T::ErrorInvalidText => unreachable!("verified total text operation"),
    }
}
