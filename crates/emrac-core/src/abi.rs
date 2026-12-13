//! The symbol-level check (u40): the dynamic symbols a shared library exports and a program
//! imports, read from ELF64 section tables without running anything. See
//! `docs/plan/r3/u40-symbol-abi-check.md`.

use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom};

const MAX_SECTIONS: u64 = 4096;
const MAX_TABLE: u64 = 64 * 1024 * 1024;
const SHT_DYNSYM: u32 = 11;
const SHT_DYNAMIC: u32 = 6;
const SHT_STRTAB: u32 = 3;
const DT_NEEDED: u64 = 1;
const DT_SONAME: u64 = 14;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Elf {
    pub soname: Option<String>,
    pub needed: Vec<String>,
    /// Defined, global or weak.
    pub exports: BTreeSet<String>,
    /// Undefined and global (weak ones are optional and left out).
    pub imports: BTreeSet<String>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

struct Section {
    kind: u32,
    offset: u64,
    size: u64,
    link: u32,
}

fn read_range<R: Read + Seek>(r: &mut R, len: u64, offset: u64, size: u64) -> Option<Vec<u8>> {
    if size > MAX_TABLE || offset.checked_add(size)? > len {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    r.seek(SeekFrom::Start(offset)).ok()?;
    r.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// The NUL-terminated name at `at` in a string table; `None` when it runs off the table.
fn name_at(table: &[u8], at: u32) -> Option<String> {
    let rest = table.get(at as usize..)?;
    let end = rest.iter().position(|&b| b == 0)?;
    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

/// Reads a little-endian ELF64 file. `symbols` false reads only `DT_NEEDED` and `DT_SONAME`.
/// `None`: not such a file, or a malformed one.
pub fn read<R: Read + Seek>(r: &mut R, symbols: bool) -> Option<Elf> {
    let len = r.seek(SeekFrom::End(0)).ok()?;
    let head = read_range(r, len, 0, 64)?;
    if &head[..4] != b"\x7fELF" || head[4] != 2 || head[5] != 1 {
        return None;
    }
    let shoff = u64_at(&head, 0x28)?;
    let shentsize = u16_at(&head, 0x3a)? as u64;
    let shnum = u16_at(&head, 0x3c)? as u64;
    if shnum == 0 || shnum > MAX_SECTIONS || shentsize < 64 {
        return None;
    }
    let table = read_range(r, len, shoff, shentsize.checked_mul(shnum)?)?;
    let mut sections = Vec::new();
    for i in 0..shnum as usize {
        let at = i * shentsize as usize;
        sections.push(Section {
            kind: u32_at(&table, at + 4)?,
            offset: u64_at(&table, at + 0x18)?,
            size: u64_at(&table, at + 0x20)?,
            link: u32_at(&table, at + 0x28)?,
        });
    }
    let strings = |r: &mut R, s: &Section| -> Option<Vec<u8>> {
        let t = sections.get(s.link as usize)?;
        if t.kind != SHT_STRTAB {
            return None;
        }
        read_range(r, len, t.offset, t.size)
    };
    let mut elf = Elf::default();
    if let Some(dynamic) = sections.iter().find(|s| s.kind == SHT_DYNAMIC) {
        let data = read_range(r, len, dynamic.offset, dynamic.size)?;
        let names = strings(r, dynamic)?;
        for entry in data.as_chunks::<16>().0 {
            let tag = u64_at(entry, 0)?;
            let val = u64_at(entry, 8)?;
            if tag == 0 {
                break;
            }
            let Ok(val) = u32::try_from(val) else {
                continue;
            };
            match tag {
                DT_NEEDED => elf.needed.extend(name_at(&names, val)),
                DT_SONAME => elf.soname = name_at(&names, val),
                _ => {}
            }
        }
    }
    if symbols {
        let dynsym = sections.iter().find(|s| s.kind == SHT_DYNSYM)?;
        let data = read_range(r, len, dynsym.offset, dynsym.size)?;
        let names = strings(r, dynsym)?;
        for sym in data.as_chunks::<24>().0.iter().skip(1) {
            let name = u32_at(sym, 0)?;
            let bind = sym[4] >> 4;
            let defined = u16_at(sym, 6)? != 0;
            if bind != 1 && bind != 2 {
                continue;
            }
            let Some(name) = name_at(&names, name).filter(|n| !n.is_empty()) else {
                continue;
            };
            if defined {
                elf.exports.insert(name);
            } else if bind == 1 {
                elf.imports.insert(name);
            }
        }
    }
    Some(elf)
}

/// What the installed library exports that the new one does not.
pub fn lost(old: &Elf, new: &Elf) -> Vec<String> {
    old.exports.difference(&new.exports).cloned().collect()
}

/// The lost symbols a program imports, if it needs `soname`.
pub fn affected(program: &Elf, soname: &str, lost: &[String]) -> Vec<String> {
    if !program.needed.iter().any(|n| n == soname) {
        return Vec::new();
    }
    lost.iter()
        .filter(|s| program.imports.contains(*s))
        .cloned()
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolHit {
    pub program: String,
    pub package: String,
    pub from: String,
    pub to: String,
    pub lib: String,
    pub symbols: Vec<String>,
}

/// One line for a hit, at most `limit` symbols named.
pub fn line(h: &SymbolHit, limit: usize) -> String {
    let shown: Vec<&str> = h.symbols.iter().take(limit).map(String::as_str).collect();
    let more = if h.symbols.len() > limit {
        format!(" and {} more", h.symbols.len() - limit)
    } else {
        String::new()
    };
    format!(
        "{} imports {}{more}, which {} {} \u{2192} {} no longer exports from {}",
        h.program,
        shown.join(", "),
        h.package,
        h.from,
        h.to,
        h.lib
    )
}

#[cfg(test)]
pub(crate) mod fixtures {
    /// A minimal ELF64 image: header, `.dynsym`, `.dynstr`, `.dynamic`, and a section table.
    /// `syms`: (name, bind, defined). `needed` and `soname` go in the dynamic section.
    pub fn image(syms: &[(&str, u8, bool)], needed: &[&str], soname: Option<&str>) -> Vec<u8> {
        let mut strtab = vec![0u8];
        let add = |s: &str, t: &mut Vec<u8>| {
            let at = t.len() as u32;
            t.extend(s.as_bytes());
            t.push(0);
            at
        };
        let mut dynsym = vec![0u8; 24];
        for (name, bind, defined) in syms {
            let n = add(name, &mut strtab);
            dynsym.extend(n.to_le_bytes());
            dynsym.push(bind << 4 | 2);
            dynsym.push(0);
            dynsym.extend((if *defined { 1u16 } else { 0 }).to_le_bytes());
            dynsym.extend([0u8; 16]);
        }
        let mut dynamic = Vec::new();
        for n in needed {
            let at = add(n, &mut strtab);
            dynamic.extend(1u64.to_le_bytes());
            dynamic.extend((at as u64).to_le_bytes());
        }
        if let Some(s) = soname {
            let at = add(s, &mut strtab);
            dynamic.extend(14u64.to_le_bytes());
            dynamic.extend((at as u64).to_le_bytes());
        }
        dynamic.extend([0u8; 16]);
        let mut img = vec![0u8; 64];
        let off_sym = img.len() as u64;
        img.extend(&dynsym);
        let off_str = img.len() as u64;
        img.extend(&strtab);
        let off_dyn = img.len() as u64;
        img.extend(&dynamic);
        while !img.len().is_multiple_of(8) {
            img.push(0);
        }
        let shoff = img.len() as u64;
        let sh = |kind: u32, off: u64, size: u64, link: u32| {
            let mut s = vec![0u8; 64];
            s[4..8].copy_from_slice(&kind.to_le_bytes());
            s[0x18..0x20].copy_from_slice(&off.to_le_bytes());
            s[0x20..0x28].copy_from_slice(&size.to_le_bytes());
            s[0x28..0x2c].copy_from_slice(&link.to_le_bytes());
            s
        };
        img.extend(vec![0u8; 64]);
        img.extend(sh(11, off_sym, dynsym.len() as u64, 2));
        img.extend(sh(3, off_str, strtab.len() as u64, 0));
        img.extend(sh(6, off_dyn, dynamic.len() as u64, 2));
        img[..4].copy_from_slice(b"\x7fELF");
        img[4] = 2;
        img[5] = 1;
        img[0x28..0x30].copy_from_slice(&shoff.to_le_bytes());
        img[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes());
        img[0x3c..0x3e].copy_from_slice(&4u16.to_le_bytes());
        img
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::image;
    use super::*;
    use std::io::Cursor;

    fn parse(img: Vec<u8>, symbols: bool) -> Option<Elf> {
        read(&mut Cursor::new(img), symbols)
    }

    fn lib() -> Vec<u8> {
        image(
            &[
                ("foo_open", 1, true),
                ("foo_close", 1, true),
                ("foo_weak", 2, true),
                ("malloc", 1, false),
                ("optional", 2, false),
            ],
            &["libc.so.6"],
            Some("libfoo.so.1"),
        )
    }

    #[test]
    fn exports_imports_needed_and_soname_are_read() {
        let e = parse(lib(), true).unwrap();
        assert_eq!(e.soname.as_deref(), Some("libfoo.so.1"));
        assert_eq!(e.needed, ["libc.so.6"]);
        assert_eq!(
            e.exports.iter().map(String::as_str).collect::<Vec<_>>(),
            ["foo_close", "foo_open", "foo_weak"]
        );
        assert_eq!(
            e.imports.iter().map(String::as_str).collect::<Vec<_>>(),
            ["malloc"],
            "a weak undefined symbol is optional"
        );
    }

    #[test]
    fn without_symbols_only_the_dynamic_section_is_read() {
        let e = parse(lib(), false).unwrap();
        assert_eq!(e.soname.as_deref(), Some("libfoo.so.1"));
        assert!(e.exports.is_empty() && e.imports.is_empty());
    }

    #[test]
    fn what_is_not_a_well_formed_elf64_is_none_and_never_a_panic() {
        assert!(parse(Vec::new(), true).is_none());
        assert!(parse(b"#!/bin/sh\necho\n".to_vec(), true).is_none());
        let mut elf32 = lib();
        elf32[4] = 1;
        assert!(parse(elf32, true).is_none(), "ELF32 is not read");
        let mut be = lib();
        be[5] = 2;
        assert!(parse(be, true).is_none(), "big-endian is not read");
        let full = lib();
        for cut in [10, 63, 64, 100, full.len() / 2, full.len() - 1] {
            assert!(parse(full[..cut].to_vec(), true).is_none(), "cut at {cut}");
        }
        let mut huge = lib();
        huge[0x3c..0x3e].copy_from_slice(&60000u16.to_le_bytes());
        assert!(parse(huge, true).is_none(), "too many sections");
        let mut far = lib();
        far[0x28..0x30].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(parse(far, true).is_none(), "section table out of range");
        // every single byte flipped to 0xff: may read or not, must not panic
        for i in 0..full.len() {
            let mut f = full.clone();
            f[i] = 0xff;
            let _ = parse(f, true);
        }
    }

    #[test]
    fn a_name_that_runs_off_its_table_is_dropped_not_read_past() {
        let mut img = image(&[("only", 1, true)], &[], None);
        // point the symbol's name past the string table
        let sym_name_at = 64 + 24;
        img[sym_name_at..sym_name_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let e = parse(img, true).unwrap();
        assert!(e.exports.is_empty());
    }

    #[test]
    fn lost_is_what_the_old_exports_and_the_new_does_not() {
        let old = parse(lib(), true).unwrap();
        let new = parse(
            image(
                &[("foo_open", 1, true), ("foo_extra", 1, true)],
                &[],
                Some("libfoo.so.1"),
            ),
            true,
        )
        .unwrap();
        assert_eq!(lost(&old, &new), ["foo_close", "foo_weak"]);
        assert!(lost(&new, &new).is_empty());
    }

    #[test]
    fn a_program_is_affected_only_for_a_symbol_it_imports_from_a_library_it_needs() {
        let program = parse(
            image(
                &[
                    ("foo_close", 1, false),
                    ("foo_weak", 2, false),
                    ("printf", 1, false),
                ],
                &["libfoo.so.1"],
                None,
            ),
            true,
        )
        .unwrap();
        let lost = vec![
            "foo_close".to_string(),
            "foo_weak".to_string(),
            "unused".to_string(),
        ];
        assert_eq!(
            affected(&program, "libfoo.so.1", &lost),
            ["foo_close"],
            "weak imports are ignored"
        );
        assert!(
            affected(&program, "libbar.so.2", &lost).is_empty(),
            "does not need that library"
        );
    }

    #[test]
    fn a_line_names_the_program_the_symbols_and_the_change() {
        let h = SymbolHit {
            program: "/home/u/.local/bin/tool".into(),
            package: "foo".into(),
            from: "1.0-1".into(),
            to: "1.1-1".into(),
            lib: "libfoo.so.1".into(),
            symbols: (1..=7).map(|i| format!("sym{i}")).collect(),
        };
        let l = line(&h, 5);
        assert!(
            l.contains("sym5") && !l.contains("sym6") && l.contains("and 2 more"),
            "{l}"
        );
        assert!(
            l.contains("foo 1.0-1") && l.contains("1.1-1") && l.contains("libfoo.so.1"),
            "{l}"
        );
    }

    #[test]
    fn a_real_system_library_reads_when_there_is_one() {
        let Some(path) = [
            "/usr/lib/libc.so.6",
            "/lib/x86_64-linux-gnu/libc.so.6",
            "/usr/lib64/libc.so.6",
        ]
        .iter()
        .find(|p| std::path::Path::new(p).is_file()) else {
            return;
        };
        let mut f = std::fs::File::open(path).unwrap();
        let Some(e) = read(&mut f, true) else { return }; // not x86-64 ELF64 little-endian
        assert_eq!(e.soname.as_deref(), Some("libc.so.6"));
        assert!(e.exports.contains("malloc") && e.exports.contains("printf"));
    }
}
