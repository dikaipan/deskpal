//! Mencetak identitas dan trust store pengguna ini dalam format yang sama dengan
//! `cpp_fixtures.exe dump-local`, untuk dibandingkan oleh `rust/fixtures/generate.ps1 -CompareLocal`.
//! Hanya membaca.

use link_security::{ClientIdentity, TrustStore, data_directory};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = data_directory()?;
    match ClientIdentity::open_existing(&dir)? {
        Some(id) => println!("identity {}", id.fingerprint_hex()),
        // C++ mencetak sidik jari berkas apa adanya; bila Rust menolak (kunci tidak cocok/hilang)
        // keluaran ini akan berbeda dan perbandingan gagal, seperti seharusnya.
        None => println!("identity none"),
    }
    for p in TrustStore::load_from(&TrustStore::default_path()?)?.phones() {
        println!("phone {}\t{}\t{}", p.fingerprint_hex, p.last_host, p.name);
    }
    Ok(())
}
