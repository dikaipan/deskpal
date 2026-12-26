//! Menanam logo Deskpal sebagai ikon `.exe` (resource id 1). Berkas `.res` ditulis sendiri,
//! tanpa rc.exe dan tanpa crate tambahan.

use std::path::PathBuf;

/// Logo dari `tools/logo/make_logo.py`; dipakai apa adanya sebagai resource ikon.
const ICO: &[u8] = include_bytes!("deskpal.ico");

fn number(at: usize, length: usize) -> usize {
    ICO[at..at + length]
        .iter()
        .rev()
        .fold(0, |total, &byte| total << 8 | usize::from(byte))
}

/// Satu entri berkas `.res` (RESOURCEHEADER dengan tipe dan nama berupa ordinal).
fn resource(res: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    for ordinal in [kind, name] {
        res.extend_from_slice(&0xFFFFu16.to_le_bytes());
        res.extend_from_slice(&ordinal.to_le_bytes());
    }
    // DataVersion, MemoryFlags, LanguageId, Version, Characteristics.
    res.extend_from_slice(&[0; 4]);
    res.extend_from_slice(&0x0030u16.to_le_bytes());
    res.extend_from_slice(&[0; 10]);
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=deskpal.ico");
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let mut res = Vec::new();
    // Entri kosong penanda berkas .res 32-bit.
    resource(&mut res, 0, 0, &[]);
    // Berkas .ico: kepala 6 byte, lalu 16 byte per ukuran. Resource grupnya sama,
    // hanya posisi data (4 byte terakhir) diganti nomor ikon (2 byte).
    let count = number(4, 2);
    let mut group = ICO[..6].to_vec();
    for (id, index) in (1u16..).zip(0..count) {
        let entry = 6 + 16 * index;
        let (length, offset) = (number(entry + 8, 4), number(entry + 12, 4));
        resource(&mut res, RT_ICON, id, &ICO[offset..offset + length]);
        group.extend_from_slice(&ICO[entry..entry + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut res, RT_GROUP_ICON, 1, &group);
    // Common Controls 6 (petunjuk di kotak alamat) dan tanpa permintaan admin, termasuk untuk
    // berkas bernama "setup".
    const RT_MANIFEST: u16 = 24;
    resource(&mut res, RT_MANIFEST, 1, MANIFEST.as_bytes());

    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("deskpal.res");
    std::fs::write(&out, res).expect("menulis deskpal.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
    // Manifest sudah ada di .res.
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
