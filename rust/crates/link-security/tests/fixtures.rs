//! R1: SHA-256, komitmen, dan kode pairing harus sama dengan `Crypto.cpp` milik client C++.

use link_security::{pairing_code, pairing_commitment, sha256, to_hex};

const CPP: &str = include_str!("../../../fixtures/cpp.txt");

fn fixture(label: &str) -> &'static str {
    CPP.lines()
        .find_map(|l| l.strip_prefix(label)?.strip_prefix(' '))
        .unwrap_or_else(|| panic!("fixture '{label}' tidak ada"))
        .trim()
}

fn range(start: u8) -> [u8; 32] {
    std::array::from_fn(|i| start.wrapping_add(i as u8))
}

#[test]
fn pairing_matches_cpp() {
    let (host_fp, client_fp, host_nonce) = (range(0x00), range(0x20), range(0x40));
    assert_eq!(
        to_hex(&pairing_commitment(&host_fp, &client_fp, &host_nonce).unwrap()),
        fixture("pair-commitment")
    );
    assert_eq!(
        pairing_code(&host_fp, &client_fp, &host_nonce, &range(0x60)).unwrap(),
        fixture("pair-code")
    );
    assert_eq!(
        pairing_code(&host_fp, &client_fp, &host_nonce, &range(0x61)).unwrap(),
        fixture("pair-code-2")
    );
    assert_eq!(to_hex(&sha256(&[b"abc"]).unwrap()), fixture("sha256-abc"));
}
