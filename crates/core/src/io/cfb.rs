//! Compound File Binary reader (the published [MS-CFB] container: a header, the FAT and mini FAT
//! sector chains, a directory of storages and streams). Read only, with caps on every count and
//! chain, so damaged or hostile files give an error and never a panic or an endless loop.
use std::collections::HashMap;

const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// Sector numbers at or above this mark the end of a chain or a free/special sector.
const MAXREG: u32 = 0xFFFF_FFFA;
const NOSTREAM: u32 = 0xFFFF_FFFF;

/// A storage or stream of the directory, by its path ("a/b/c", names as stored).
#[derive(Clone, Debug)]
pub struct Entry { pub path: String, pub stream: bool, start: u32, size: u64 }

pub struct Cfb<'a> {
    d: &'a [u8],
    ss: usize,
    mss: usize,
    cutoff: u64,
    fat: Vec<u32>,
    minifat: Vec<u32>,
    mini: Vec<u8>,
    pub entries: Vec<Entry>,
    by_path: HashMap<String, usize>,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?)) }
fn u32_at(d: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?)) }
fn u64_at(d: &[u8], o: usize) -> Option<u64> { Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?)) }

/// Whether the bytes start like a compound file.
pub fn is_cfb(d: &[u8]) -> bool { d.starts_with(&MAGIC) }

impl<'a> Cfb<'a> {
    pub fn open(d: &'a [u8]) -> Result<Cfb<'a>, String> {
        let bad = |w: &str| format!("The file is damaged ({w})."); // i18n
        if !is_cfb(d) { return Err("The file is not a compound file.".into()) }
        let h = |o| u32_at(d, o).ok_or_else(|| bad("short header"));
        let (major, order, shift, mshift) = (u16_at(d, 26), u16_at(d, 28), u16_at(d, 30), u16_at(d, 32));
        if order != Some(0xFFFE) { return Err(bad("byte order")) }
        let ss = match (major, shift) { (Some(3), Some(9)) => 512, (Some(4), Some(12)) => 4096, _ => return Err(bad("sector size")) };
        let mss = match mshift { Some(6) => 64, _ => return Err(bad("mini sector size")) };
        let (nfat, dir0, cutoff, mf0, nmf, df0, ndf) = (h(44)?, h(48)?, h(56)? as u64, h(60)?, h(64)?, h(68)?, h(72)?);
        let nsec = (d.len().saturating_sub(ss) / ss) as u64;
        if nfat as u64 > nsec + 1 || nmf as u64 > nsec + 1 || ndf as u64 > nsec + 1 { return Err(bad("sector counts")) }
        let sector = |n: u32| -> Option<&'a [u8]> { let o = (n as usize).checked_add(1)?.checked_mul(ss)?; d.get(o..o.checked_add(ss)?) };
        // The DIFAT: 109 sector numbers in the header, then a chain of DIFAT sectors.
        let mut difat: Vec<u32> = (0..109).filter_map(|k| u32_at(d, 76 + 4 * k)).collect();
        let (mut s, mut seen) = (df0, 0u32);
        while s < MAXREG && seen < ndf {
            let b = sector(s).ok_or_else(|| bad("DIFAT"))?;
            let per = ss / 4 - 1;
            difat.extend((0..per).filter_map(|k| u32_at(b, 4 * k)));
            s = u32_at(b, 4 * per).unwrap_or(NOSTREAM);
            seen += 1;
        }
        let mut fat = Vec::with_capacity(nfat as usize * ss / 4);
        for &f in difat.iter().take(nfat as usize) {
            if f >= MAXREG { continue }
            let b = sector(f).ok_or_else(|| bad("FAT"))?;
            fat.extend((0..ss / 4).filter_map(|k| u32_at(b, 4 * k)));
        }
        let mut c = Cfb { d, ss, mss, cutoff, fat, minifat: vec![], mini: vec![], entries: vec![], by_path: HashMap::new() };
        let dir = c.chain_bytes(dir0, u64::MAX).ok_or_else(|| bad("directory"))?;
        let mf = c.chain_bytes(mf0, nmf as u64 * ss as u64).unwrap_or_default();
        c.minifat = (0..mf.len() / 4).filter_map(|k| u32_at(&mf, 4 * k)).collect();
        // Directory entries: 128 bytes each; the root's stream is the mini stream.
        let raw: Vec<(String, u8, u32, u32, u32, u32, u64)> = (0..dir.len() / 128).map(|k| {
            let e = &dir[k * 128..k * 128 + 128];
            let nl = (u16_at(e, 64).unwrap_or(0) as usize).min(64);
            let name: Vec<u16> = (0..nl.saturating_sub(2) / 2).filter_map(|i| u16_at(e, 2 * i)).collect();
            let size = u64_at(e, 120).unwrap_or(0);
            let size = if ss == 512 { size & 0xFFFF_FFFF } else { size };
            (String::from_utf16_lossy(&name), e[66], u32_at(e, 68).unwrap_or(NOSTREAM), u32_at(e, 72).unwrap_or(NOSTREAM), u32_at(e, 76).unwrap_or(NOSTREAM), u32_at(e, 116).unwrap_or(0), size)
        }).collect();
        let root = raw.first().filter(|r| r.1 == 5).ok_or_else(|| bad("no root entry"))?;
        c.mini = c.chain_bytes(root.5, root.6).unwrap_or_default();
        c.mini.truncate(root.6 as usize);
        // Walk the tree of each storage (left, right, child), each entry at most once.
        let mut seen = vec![false; raw.len()];
        let mut stack: Vec<(u32, String, u32)> = vec![(root.4, String::new(), 0)];
        while let Some((i, pre, depth)) = stack.pop() {
            let Some(r) = raw.get(i as usize) else { continue };
            if seen[i as usize] || depth > 64 || i == 0 { continue }
            seen[i as usize] = true;
            stack.push((r.2, pre.clone(), depth + 1));
            stack.push((r.3, pre.clone(), depth + 1));
            let path = if pre.is_empty() { r.0.clone() } else { format!("{pre}/{}", r.0) };
            match r.1 {
                1 => { stack.push((r.4, path.clone(), depth + 1)); c.push(Entry { path, stream: false, start: 0, size: 0 }) }
                2 => c.push(Entry { path, stream: true, start: r.5, size: r.6 }),
                _ => {}
            }
        }
        Ok(c)
    }

    fn push(&mut self, e: Entry) { self.by_path.entry(e.path.clone()).or_insert(self.entries.len()); self.entries.push(e) }

    /// The bytes of a regular sector chain from `s`, at most `max` bytes; None when a sector is
    /// missing, the chain loops or runs past the file.
    fn chain_bytes(&self, mut s: u32, max: u64) -> Option<Vec<u8>> {
        let (mut out, mut seen) = (vec![], vec![false; self.fat.len()]);
        while s < MAXREG && (out.len() as u64) < max {
            if std::mem::replace(seen.get_mut(s as usize)?, true) { return None }
            let o = (s as usize).checked_add(1)?.checked_mul(self.ss)?;
            out.extend_from_slice(self.d.get(o..o.checked_add(self.ss)?)?);
            s = *self.fat.get(s as usize)?;
        }
        Some(out)
    }

    /// The stream at `path`, or None when there is none or it cannot be read.
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let e = self.entries.get(*self.by_path.get(path)?).filter(|e| e.stream)?;
        if e.size > self.d.len() as u64 { return None }
        let mut out = if e.size < self.cutoff {
            let (mut s, mut v, mut seen) = (e.start, vec![], vec![false; self.minifat.len()]);
            while s < MAXREG && (v.len() as u64) < e.size {
                if std::mem::replace(seen.get_mut(s as usize)?, true) { return None }
                let o = (s as usize).checked_mul(self.mss)?;
                v.extend_from_slice(self.mini.get(o..o.checked_add(self.mss)?)?);
                s = *self.minifat.get(s as usize)?;
            }
            v
        } else { self.chain_bytes(e.start, e.size)? };
        if (out.len() as u64) < e.size { return None }
        out.truncate(e.size as usize);
        Some(out)
    }

    /// Whether there is a storage or stream at `path`.
    pub fn has(&self, path: &str) -> bool { self.by_path.contains_key(path) }
}

#[cfg(test)]
pub(crate) mod t {
    use super::*;

    /// A compound file (version 3, 512-byte sectors) holding `streams` by path; storages are made
    /// for the folders. Streams under 4,096 bytes go to the mini stream, as the format says.
    pub fn build(streams: &[(&str, &[u8])]) -> Vec<u8> {
        struct D { name: String, kind: u8, kids: Vec<usize>, data: Vec<u8>, start: u32, size: u64 }
        let mut ds = vec![D { name: "Root Entry".into(), kind: 5, kids: vec![], data: vec![], start: NOSTREAM, size: 0 }];
        for (path, data) in streams {
            let mut at = 0;
            let parts: Vec<&str> = path.split('/').collect();
            for (k, part) in parts.iter().enumerate() {
                let last = k + 1 == parts.len();
                let found = ds[at].kids.iter().copied().find(|&c| ds[c].name == *part);
                at = match found { Some(c) => c, None => {
                    ds.push(D { name: part.to_string(), kind: if last { 2 } else { 1 }, kids: vec![], data: if last { data.to_vec() } else { vec![] }, start: NOSTREAM, size: 0 });
                    let n = ds.len() - 1;
                    ds[at].kids.push(n);
                    n
                } };
            }
        }
        // Mini stream for small streams, regular sectors for the rest.
        let mut mini: Vec<u8> = vec![];
        let mut minifat: Vec<u32> = vec![];
        let mut sectors: Vec<Vec<u8>> = vec![];
        let mut fat: Vec<u32> = vec![];
        let put = |bytes: &[u8], sectors: &mut Vec<Vec<u8>>, fat: &mut Vec<u32>| -> u32 {
            if bytes.is_empty() { return 0xFFFF_FFFE }
            let first = sectors.len() as u32;
            for (k, c) in bytes.chunks(512).enumerate() {
                let mut s = c.to_vec();
                s.resize(512, 0);
                sectors.push(s);
                fat.push(if (k + 1) * 512 >= bytes.len() { 0xFFFF_FFFE } else { first + k as u32 + 1 });
            }
            first
        };
        for d in ds.iter_mut().skip(1).filter(|d| d.kind == 2) {
            d.size = d.data.len() as u64;
            if d.data.is_empty() { d.start = 0xFFFF_FFFE; continue }
            if d.data.len() < 4096 {
                let first = (mini.len() / 64) as u32;
                for (k, c) in d.data.chunks(64).enumerate() {
                    let mut s = c.to_vec();
                    s.resize(64, 0);
                    mini.extend(s);
                    minifat.push(if (k + 1) * 64 >= d.data.len() { 0xFFFF_FFFE } else { first + k as u32 + 1 });
                }
                d.start = first;
            } else {
                d.start = put(&d.data, &mut sectors, &mut fat);
            }
        }
        ds[0].start = put(&mini, &mut sectors, &mut fat);
        ds[0].size = mini.len() as u64;
        let mf: Vec<u8> = minifat.iter().flat_map(|x| x.to_le_bytes()).collect();
        let mf0 = put(&mf, &mut sectors, &mut fat);
        // Directory: each storage's children chained as a right-leaning list (all black).
        let mut dir = vec![];
        for (i, d) in ds.iter().enumerate() {
            let mut e = vec![0u8; 128];
            let name: Vec<u16> = d.name.encode_utf16().collect();
            for (k, c) in name.iter().enumerate().take(31) { e[2 * k..2 * k + 2].copy_from_slice(&c.to_le_bytes()) }
            e[64..66].copy_from_slice(&((name.len().min(31) as u16 + 1) * 2).to_le_bytes());
            e[66] = d.kind;
            e[67] = 1;
            let sib = |id: usize| ds.iter().find_map(|p| p.kids.iter().position(|&k| k == id).map(|j| p.kids.get(j + 1).map_or(NOSTREAM, |&n| n as u32))).unwrap_or(NOSTREAM);
            e[68..72].copy_from_slice(&NOSTREAM.to_le_bytes());
            e[72..76].copy_from_slice(&(if i == 0 { NOSTREAM } else { sib(i) }).to_le_bytes());
            e[76..80].copy_from_slice(&d.kids.first().map_or(NOSTREAM, |&k| k as u32).to_le_bytes());
            e[116..120].copy_from_slice(&(if d.kind == 1 { 0 } else { d.start }).to_le_bytes());
            e[120..128].copy_from_slice(&d.size.to_le_bytes());
            dir.extend(e);
        }
        let dir0 = put(&dir, &mut sectors, &mut fat);
        // FAT sectors last (they mark themselves 0xFFFFFFFD).
        let per = 128usize;
        let mut nfat = 1;
        while (sectors.len() + nfat) > nfat * per { nfat += 1 }
        let fat0 = sectors.len() as u32;
        for _ in 0..nfat { fat.push(0xFFFF_FFFD) }
        fat.resize(nfat * per, 0xFFFF_FFFF);
        for c in fat.chunks(per) { sectors.push(c.iter().flat_map(|x| x.to_le_bytes()).collect()) }
        let mut h = vec![0u8; 512];
        h[..8].copy_from_slice(&MAGIC);
        h[24..26].copy_from_slice(&0x3Eu16.to_le_bytes());
        h[26..28].copy_from_slice(&3u16.to_le_bytes());
        h[28..30].copy_from_slice(&0xFFFEu16.to_le_bytes());
        h[30..32].copy_from_slice(&9u16.to_le_bytes());
        h[32..34].copy_from_slice(&6u16.to_le_bytes());
        h[44..48].copy_from_slice(&(nfat as u32).to_le_bytes());
        h[48..52].copy_from_slice(&dir0.to_le_bytes());
        h[56..60].copy_from_slice(&4096u32.to_le_bytes());
        h[60..64].copy_from_slice(&mf0.to_le_bytes());
        h[64..68].copy_from_slice(&(mf.len().div_ceil(512) as u32).to_le_bytes());
        h[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        for k in 0..109 { h[76 + 4 * k..80 + 4 * k].copy_from_slice(&(if k < nfat { fat0 + k as u32 } else { NOSTREAM }).to_le_bytes()) }
        h.extend(sectors.concat());
        h
    }

    #[test]
    fn reads_streams_from_the_mini_stream_and_from_sector_chains() {
        let big: Vec<u8> = (0..9000u32).map(|x| (x % 251) as u8).collect();
        let f = build(&[("a/small", b"hello"), ("a/b/big", &big), ("top", &[7u8; 64]), ("empty", b"")]);
        let c = Cfb::open(&f).unwrap();
        assert_eq!(c.read("a/small").as_deref(), Some(&b"hello"[..]));
        assert_eq!(c.read("a/b/big"), Some(big));
        assert_eq!(c.read("top"), Some(vec![7u8; 64]));
        assert_eq!(c.read("empty"), Some(vec![]));
        assert!(c.has("a/b") && c.read("a/b").is_none() && c.read("nope").is_none());
    }

    #[test]
    fn damaged_files_give_errors_not_panics() {
        let big = vec![1u8; 5000];
        let good = build(&[("s", b"abc"), ("t", &big)]);
        assert!(Cfb::open(b"not a compound file").is_err());
        assert!(Cfb::open(&good[..100]).is_err(), "a short header");
        let mut f = good.clone();
        f[30] = 10; // sector size
        assert!(Cfb::open(&f).is_err());
        // A chain that points at itself: the FAT entry of the big stream's first sector.
        let c = Cfb::open(&good).unwrap();
        let start = c.entries.iter().find(|e| e.path == "t").unwrap().start as usize;
        let fat0 = u32_at(&good, 76).unwrap() as usize;
        let mut f = good.clone();
        let o = (fat0 + 1) * 512 + 4 * start;
        f[o..o + 4].copy_from_slice(&(start as u32).to_le_bytes());
        let c = Cfb::open(&f).unwrap();
        assert!(c.read("t").is_none(), "a loop in a chain");
        // A huge size in a directory entry.
        let mut f = good.clone();
        let dir0 = u32_at(&good, 48).unwrap() as usize;
        let k = (1..8).find(|&k| u16_at(&good, (dir0 + 1) * 512 + 128 * k).is_some_and(|ch| ch == 't' as u16)).unwrap();
        let o = (dir0 + 1) * 512 + 128 * k + 120;
        f[o..o + 4].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert!(Cfb::open(&f).unwrap().read("t").is_none());
        // Every truncation and many random bytes: never a panic.
        let mut r = 0x2545_F491_4F6C_DD1Du64;
        for n in (0..good.len()).step_by(97) { if let Ok(c) = Cfb::open(&good[..n]) { let _ = (c.read("s"), c.read("t")); } }
        for _ in 0..2000 {
            let mut f = good.clone();
            for _ in 0..4 { r ^= r << 13; r ^= r >> 7; r ^= r << 17; let i = (r % f.len() as u64) as usize; f[i] = (r >> 32) as u8 }
            if let Ok(c) = Cfb::open(&f) { for e in c.entries.clone() { let _ = c.read(&e.path); } }
        }
    }
}
