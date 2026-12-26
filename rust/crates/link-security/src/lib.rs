//! Keamanan Deskpal Link sisi laptop (ADR-009): SHA-256/acak lewat CNG, kode pairing, identitas
//! client, dan trust store terenkripsi DPAPI.
//!
//! Format berkas sama persis dengan client C++ (`windows-client/src/security/`), agar laptop yang
//! sudah dipasangkan tidak perlu pairing ulang setelah pindah ke client Rust:
//! - `%LOCALAPPDATA%\Deskpal\client.cer`: DER sertifikat client, kuncinya di CNG
//!   ("Deskpal Link client", Microsoft Software Key Storage Provider).
//! - `%LOCALAPPDATA%\Deskpal\trusted.dat`: DPAPI pengguna, entropy
//!   `"Deskpal Link trusted phones v1"`, isi teks `fingerprint\tlast_host\tname\n` per HP.
//!
//! Hanya Windows. Semua `unsafe` dibatasi pada pemanggilan API Windows di modul `win`.

mod crypto;
mod error;
mod identity;
mod trust;
mod win;

pub use crypto::{
    Fingerprint, from_hex, grouped_hex, pairing_code, pairing_commitment, random_bytes, sha256,
    to_hex,
};
pub use error::SecurityError;
pub use identity::{ClientIdentity, KEY_NAME, data_directory};
pub use trust::{TrustStore, TrustedPhone};
