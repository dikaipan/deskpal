//! Mencari HP di jaringan lokal lewat DNS-SD bawaan Windows (PROTOCOL.md "Discovery", ADR-009).
//! Iklan jaringan tidak dipercaya: identitas tetap diputuskan sidik jari TLS.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use link_security::TrustStore;
use windows::Win32::NetworkManagement::Dns::{
    DNS_QUERY_REQUEST_VERSION1, DNS_RECORDW, DNS_SERVICE_BROWSE_REQUEST, DNS_SERVICE_CANCEL,
    DNS_SERVICE_INSTANCE, DNS_SERVICE_RESOLVE_REQUEST, DNS_TYPE_PTR, DnsFree, DnsFreeRecordList,
    DnsServiceBrowse, DnsServiceBrowseCancel, DnsServiceFreeInstance, DnsServiceResolve,
    DnsServiceResolveCancel,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::error::{Error, Result};

const SERVICE: PCWSTR = w!("_deskpal._tcp.local");
/// `DNS_REQUEST_PENDING` (winerror.h).
const PENDING: i32 = 9506;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoveredPhone {
    pub name: String,
    /// Alamat IPv4, atau nama `.local` bila HP tidak memberi alamat.
    pub host: String,
    /// Port control.
    pub port: u16,
    /// Awal sidik jari sertifikat (hex), hanya untuk memilih HP.
    pub fp_prefix: String,
}

/// HP yang akan disambungi bila pengguna tidak memberi `--host`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    /// `None` = port default / dari opsi (alamat terakhir).
    pub port: Option<u16>,
    pub name: String,
    pub expected_fp: Option<String>,
}

/// HP tepercaya lebih dulu; lalu HP pertama (akan pairing); bila tidak ada yang menjawab,
/// alamat terakhir HP tepercaya.
pub fn choose(phones: &[DiscoveredPhone], trust: &TrustStore) -> Option<Target> {
    let chosen = phones
        .iter()
        .find(|p| trust.find_by_prefix(&p.fp_prefix).is_some())
        .or_else(|| phones.first());
    if let Some(p) = chosen {
        return Some(Target {
            host: p.host.clone(),
            port: Some(p.port),
            name: p.name.clone(),
            expected_fp: trust
                .find_by_prefix(&p.fp_prefix)
                .map(|t| t.fingerprint_hex.clone()),
        });
    }
    // Multicast bisa diblokir (Wi-Fi tamu, firewall).
    trust
        .phones()
        .last()
        .filter(|t| !t.last_host.is_empty())
        .map(|t| Target {
            host: t.last_host.clone(),
            port: None,
            name: t.name.clone(),
            expected_fp: Some(t.fingerprint_hex.clone()),
        })
}

/// Nama instance yang sudah terlihat. Statis karena callback bisa datang sampai pembatalan selesai.
static FOUND: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

unsafe fn text(p: PWSTR) -> String {
    if p.is_null() {
        String::new()
    } else {
        // SAFETY: pemanggil menjamin string berakhir nol dari API DNS.
        String::from_utf16_lossy(unsafe { p.as_wide() })
    }
}

unsafe extern "system" fn on_browse(
    status: u32,
    _context: *const core::ffi::c_void,
    records: *const DNS_RECORDW,
) {
    // SAFETY: daftar record milik kita sesudah callback; dibaca lalu dibebaskan sekali.
    unsafe {
        if status == 0 {
            let mut found = FOUND.lock().unwrap_or_else(PoisonError::into_inner);
            let mut next = records;
            while let Some(record) = next.as_ref() {
                if record.wType == DNS_TYPE_PTR.0 {
                    let name = text(record.Data.PTR.pNameHost);
                    if !name.is_empty() {
                        found.insert(name);
                    }
                }
                next = record.pNext;
            }
        }
        if !records.is_null() {
            DnsFree(Some(records.cast()), DnsFreeRecordList);
        }
    }
}

unsafe fn phone_from(instance: &DNS_SERVICE_INSTANCE) -> Option<DiscoveredPhone> {
    // SAFETY: field instance valid selama objeknya hidup; larik properti berisi
    // `dwPropertyCount` elemen.
    unsafe {
        let host = match instance.ip4Address.as_ref() {
            Some(ip) => Ipv4Addr::from(ip.to_ne_bytes()).to_string(),
            None => text(instance.pszHostName),
        };
        let mut phone = DiscoveredPhone {
            host,
            port: instance.wPort,
            ..Default::default()
        };
        for i in 0..instance.dwPropertyCount as usize {
            let key = text(*instance.keys.add(i));
            let value = text(*instance.values.add(i));
            match key.as_str() {
                "name" => phone.name = value,
                "fp" => phone.fp_prefix = value,
                _ => {}
            }
        }
        if phone.name.is_empty() {
            let full = text(instance.pszInstanceName);
            phone.name = full.split("._").next().unwrap_or_default().to_owned();
        }
        (!phone.host.is_empty() && phone.port != 0).then_some(phone)
    }
}

unsafe extern "system" fn on_resolve(
    status: u32,
    context: *const core::ffi::c_void,
    instance: *const DNS_SERVICE_INSTANCE,
) {
    // SAFETY: `context` adalah Box<Sender> yang dibuat `resolve`; callback dipanggil tepat sekali.
    unsafe {
        let reply = Box::from_raw(context.cast_mut().cast::<Sender<Option<DiscoveredPhone>>>());
        let phone = match instance.as_ref() {
            Some(found) if status == 0 => phone_from(found),
            _ => None,
        };
        if !instance.is_null() {
            DnsServiceFreeInstance(instance);
        }
        let _ = reply.send(phone); // penerima mungkin sudah menyerah
    }
}

fn resolve(instance: &str) -> Option<DiscoveredPhone> {
    let name = HSTRING::from(instance);
    let (tx, rx) = channel();
    let context = Box::into_raw(Box::new(tx));
    let request = DNS_SERVICE_RESOLVE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        InterfaceIndex: 0,
        QueryName: PWSTR(name.as_ptr().cast_mut()),
        pResolveCompletionCallback: Some(on_resolve),
        pQueryContext: context.cast(),
    };
    let mut cancel = DNS_SERVICE_CANCEL::default();
    // SAFETY: request dan nama hidup sampai callback selesai atau dibatalkan di bawah.
    if unsafe { DnsServiceResolve(&request, &mut cancel) } != PENDING {
        // SAFETY: callback tidak akan dipanggil; ambil kembali Box.
        drop(unsafe { Box::from_raw(context) });
        return None;
    }
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(phone) => phone,
        Err(_) => {
            // SAFETY: handle dari DnsServiceResolve; callback tetap datang dan membebaskan Box.
            unsafe { DnsServiceResolveCancel(&cancel) };
            rx.recv_timeout(Duration::from_millis(500)).ok().flatten()
        }
    }
}

/// Mencari selama `wait`, lalu mengambil alamat tiap HP yang menjawab.
pub fn discover(wait: Duration) -> Result<Vec<DiscoveredPhone>> {
    FOUND.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let mut request = DNS_SERVICE_BROWSE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        QueryName: SERVICE,
        ..Default::default()
    };
    request.Anonymous.pBrowseCallback = Some(on_browse);
    let mut cancel = DNS_SERVICE_CANCEL::default();
    // SAFETY: request valid; callback hanya menyentuh data statis.
    let status = unsafe { DnsServiceBrowse(&request, &mut cancel) };
    if status != PENDING {
        return Err(Error::Refused(format!(
            "pencarian HP (DNS-SD) gagal, kode {status}"
        )));
    }
    std::thread::sleep(wait);
    // SAFETY: handle dari DnsServiceBrowse di atas.
    unsafe { DnsServiceBrowseCancel(&cancel) };
    let instances: Vec<String> = FOUND
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .cloned()
        .collect();
    Ok(instances.iter().filter_map(|i| resolve(i)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use link_security::TrustedPhone;

    fn phone(host: &str, fp: &str) -> DiscoveredPhone {
        DiscoveredPhone {
            name: host.into(),
            host: host.into(),
            port: 47800,
            fp_prefix: fp.into(),
        }
    }

    fn trust() -> TrustStore {
        let mut t = TrustStore::default();
        t.put(TrustedPhone {
            fingerprint_hex: "bbbbbbbbbbbbbbbbcccc".into(),
            name: "iQOO".into(),
            last_host: "10.0.0.9".into(),
        });
        t
    }

    #[test]
    fn trusted_phone_wins_and_is_pinned() {
        let phones = [
            phone("10.0.0.2", "aaaaaaaaaaaaaaaa"),
            phone("10.0.0.3", "bbbbbbbbbbbbbbbb"),
        ];
        let target = choose(&phones, &trust()).unwrap();
        assert_eq!(target.host, "10.0.0.3");
        assert_eq!(target.expected_fp.as_deref(), Some("bbbbbbbbbbbbbbbbcccc"));
    }

    #[test]
    fn unknown_phone_is_offered_without_a_pin() {
        let target = choose(&[phone("10.0.0.2", "aaaaaaaaaaaaaaaa")], &trust()).unwrap();
        assert_eq!(target.expected_fp, None);
    }

    #[test]
    fn falls_back_to_last_address() {
        let target = choose(&[], &trust()).unwrap();
        assert_eq!(target.host, "10.0.0.9");
        assert!(target.expected_fp.is_some());
        assert_eq!(choose(&[], &TrustStore::default()), None);
    }
}
