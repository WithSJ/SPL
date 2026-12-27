//! Relocatable object files: ELF64 for Linux and COFF for Windows, both
//! x86-64. Each has three sections (code, read-only data, writable data),
//! the program's exported functions and its calls into the runtime library.

use super::x64::{Reloc, Target};

/// What goes into one object file.
pub struct Object<'a> {
    pub code: &'a [u8],
    pub relocs: &'a [Reloc],
    pub rodata: &'a [u8],
    pub data: &'a [u8],
    /// Exported functions: name and offset in the code.
    pub exports: &'a [(&'static str, u32)],
}

/// Runtime functions the code may call.
fn externs(relocs: &[Reloc]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = relocs.iter().filter_map(|r| match r.target { Target::Extern(n) => Some(n), _ => None }).collect();
    names.sort_unstable();
    names.dedup();
    names
}

fn u16le(v: &mut Vec<u8>, x: u16) { v.extend_from_slice(&x.to_le_bytes()); }
fn u32le(v: &mut Vec<u8>, x: u32) { v.extend_from_slice(&x.to_le_bytes()); }
fn u64le(v: &mut Vec<u8>, x: u64) { v.extend_from_slice(&x.to_le_bytes()); }
fn pad(v: &mut Vec<u8>, align: usize) { while v.len() % align != 0 { v.push(0); } }

pub fn elf(o: &Object) -> Vec<u8> {
    let ext = externs(o.relocs);
    // Strings.
    let mut strtab = vec![0u8];
    let name = |s: &str, t: &mut Vec<u8>| { let at = t.len() as u32; t.extend_from_slice(s.as_bytes()); t.push(0); at };
    let mut shstr = vec![0u8];
    let names: Vec<u32> = [".text", ".rodata", ".data", ".rela.text", ".symtab", ".strtab", ".shstrtab", ".note.GNU-stack"]
        .iter().map(|s| name(s, &mut shstr)).collect();
    // Symbols: null, three section symbols (local), then globals.
    let mut symtab = Vec::new();
    let sym = |t: &mut Vec<u8>, name: u32, info: u8, shndx: u16, value: u64, size: u64| {
        u32le(t, name); t.push(info); t.push(0); u16le(t, shndx); u64le(t, value); u64le(t, size);
    };
    sym(&mut symtab, 0, 0, 0, 0, 0);
    for s in 1..=3 { sym(&mut symtab, 0, 3, s, 0, 0); }
    let first_global = 4u32;
    for (n, off) in o.exports { let at = name(n, &mut strtab); sym(&mut symtab, at, 0x12, 1, u64::from(*off), 0); }
    let ext_index = |n: &str| first_global + o.exports.len() as u32 + ext.iter().position(|e| *e == n).unwrap() as u32;
    for n in &ext { let at = name(n, &mut strtab); sym(&mut symtab, at, 0x10, 0, 0, 0); }
    let nsyms = symtab.len() / 24;
    // Relocations: a call to the runtime is PLT32, data is PC32; both from the field's end.
    let mut rela = Vec::new();
    for r in o.relocs {
        let (s, kind, addend) = match r.target {
            Target::Extern(n) => (ext_index(n), 4u32, -4i64),
            Target::Rodata(off) => (2, 2, i64::from(off) - 4),
            Target::Data(off) => (3, 2, i64::from(off) - 4),
        };
        u64le(&mut rela, u64::from(r.at)); u64le(&mut rela, (u64::from(s) << 32) | u64::from(kind)); u64le(&mut rela, addend as u64);
    }
    // Layout: header, then section contents, then section headers.
    let mut out = vec![0u8; 64];
    let place = |out: &mut Vec<u8>, bytes: &[u8], align: usize| { pad(out, align); let at = out.len(); out.extend_from_slice(bytes); (at as u64, bytes.len() as u64) };
    let text = place(&mut out, o.code, 16);
    let rod = place(&mut out, o.rodata, 8);
    let dat = place(&mut out, o.data, 8);
    let rel = place(&mut out, &rela, 8);
    let syms = place(&mut out, &symtab, 8);
    let strs = place(&mut out, &strtab, 1);
    let shs = place(&mut out, &shstr, 1);
    pad(&mut out, 8);
    let shoff = out.len() as u64;
    let sh = |out: &mut Vec<u8>, name: u32, kind: u32, flags: u64, (off, size): (u64, u64), link: u32, info: u32, align: u64, entsize: u64| {
        u32le(out, name); u32le(out, kind); u64le(out, flags); u64le(out, 0); u64le(out, off); u64le(out, size);
        u32le(out, link); u32le(out, info); u64le(out, align); u64le(out, entsize);
    };
    out.extend_from_slice(&[0u8; 64]);
    sh(&mut out, names[0], 1, 6, text, 0, 0, 16, 0);
    sh(&mut out, names[1], 1, 2, rod, 0, 0, 8, 0);
    sh(&mut out, names[2], 1, 3, dat, 0, 0, 8, 0);
    sh(&mut out, names[3], 4, 0x40, rel, 5, 1, 8, 24);
    sh(&mut out, names[4], 2, 0, syms, 6, first_global, 8, 24);
    sh(&mut out, names[5], 3, 0, strs, 0, 0, 1, 0);
    sh(&mut out, names[6], 3, 0, shs, 0, 0, 1, 0);
    sh(&mut out, names[7], 1, 0, (shs.0, 0), 0, 0, 1, 0);
    let _ = nsyms;
    // ELF header.
    let mut h = Vec::new();
    h.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    u16le(&mut h, 1); u16le(&mut h, 62); u32le(&mut h, 1); u64le(&mut h, 0); u64le(&mut h, 0); u64le(&mut h, shoff);
    u32le(&mut h, 0); u16le(&mut h, 64); u16le(&mut h, 0); u16le(&mut h, 0); u16le(&mut h, 64); u16le(&mut h, 9); u16le(&mut h, 7);
    out[..64].copy_from_slice(&h);
    out
}

pub fn coff(o: &Object) -> Vec<u8> {
    let ext = externs(o.relocs);
    let mut strtab = Vec::new();
    // An 8-byte name field: short names inline, longer ones in the string table.
    let mut name8 = |s: &str, out: &mut Vec<u8>| {
        if s.len() <= 8 { let mut b = [0u8; 8]; b[..s.len()].copy_from_slice(s.as_bytes()); out.extend_from_slice(&b); }
        else { let at = 4 + strtab.len() as u32; strtab.extend_from_slice(s.as_bytes()); strtab.push(0); u32le(out, 0); u32le(out, at); }
    };
    // Symbols: three section symbols with one auxiliary record each, then exports, then externs.
    let mut syms = Vec::new();
    let sizes = [o.code.len(), o.rodata.len(), o.data.len()];
    let relocs_in_text = o.relocs.len() as u16;
    for (i, n) in [".text", ".rdata", ".data"].iter().enumerate() {
        name8(n, &mut syms); u32le(&mut syms, 0); u16le(&mut syms, (i + 1) as u16); u16le(&mut syms, 0); syms.push(3); syms.push(1);
        u32le(&mut syms, sizes[i] as u32); u16le(&mut syms, if i == 0 { relocs_in_text } else { 0 }); u16le(&mut syms, 0);
        u32le(&mut syms, 0); u16le(&mut syms, 0); syms.push(0); syms.extend_from_slice(&[0, 0, 0]);
    }
    let first_export = 6u32;
    for (n, off) in o.exports { name8(n, &mut syms); u32le(&mut syms, *off); u16le(&mut syms, 1); u16le(&mut syms, 0x20); syms.push(2); syms.push(0); }
    let ext_index = |n: &str| first_export + o.exports.len() as u32 + ext.iter().position(|e| *e == n).unwrap() as u32;
    for n in &ext { name8(n, &mut syms); u32le(&mut syms, 0); u16le(&mut syms, 0); u16le(&mut syms, 0x20); syms.push(2); syms.push(0); }
    let nsyms = (syms.len() / 18) as u32;
    // REL32 adds the 4 bytes already in the code, so offsets into data go there.
    let mut code = o.code.to_vec();
    let mut rel = Vec::new();
    for r in o.relocs {
        let (s, off) = match r.target { Target::Extern(n) => (ext_index(n), 0), Target::Rodata(off) => (2, off), Target::Data(off) => (4, off) };
        let at = r.at as usize;
        code[at..at + 4].copy_from_slice(&off.to_le_bytes());
        u32le(&mut rel, r.at); u32le(&mut rel, s); u16le(&mut rel, 4);
    }
    // Layout: header (20), three section headers (40 each), contents, relocations, symbols, strings.
    let mut out = vec![0u8; 20 + 3 * 40];
    let place = |out: &mut Vec<u8>, bytes: &[u8]| { pad(out, 16); let at = out.len() as u32; out.extend_from_slice(bytes); at };
    let text_at = place(&mut out, &code);
    let rod_at = place(&mut out, o.rodata);
    let dat_at = place(&mut out, o.data);
    let rel_at = place(&mut out, &rel);
    let sym_at = place(&mut out, &syms);
    u32le(&mut out, 4 + strtab.len() as u32);
    out.extend_from_slice(&strtab);
    let mut h = Vec::new();
    u16le(&mut h, 0x8664); u16le(&mut h, 3); u32le(&mut h, 0); u32le(&mut h, sym_at); u32le(&mut h, nsyms); u16le(&mut h, 0); u16le(&mut h, 0);
    let section = |h: &mut Vec<u8>, n: &[u8; 8], size: usize, at: u32, rels: u32, nrel: u16, flags: u32| {
        h.extend_from_slice(n); u32le(h, 0); u32le(h, 0); u32le(h, size as u32); u32le(h, if size == 0 { 0 } else { at });
        u32le(h, rels); u32le(h, 0); u16le(h, nrel); u16le(h, 0); u32le(h, flags);
    };
    section(&mut h, b".text\0\0\0", code.len(), text_at, if relocs_in_text > 0 { rel_at } else { 0 }, relocs_in_text, 0x6050_0020);
    section(&mut h, b".rdata\0\0", o.rodata.len(), rod_at, 0, 0, 0x4040_0040);
    section(&mut h, b".data\0\0\0", o.data.len(), dat_at, 0, 0, 0xC040_0040);
    out[..h.len()].copy_from_slice(&h);
    out
}
