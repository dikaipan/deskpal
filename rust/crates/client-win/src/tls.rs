//! TLS 1.3 lewat Schannel (ADR-009): client dengan sertifikat client, tanpa validasi rantai.
//! Pemanggil memeriksa sidik jari sertifikat peer (pinning); jangan percaya sertifikat tanpa itu.
//!
//! Satu thread pembaca (`TlsStream`: `Read`) dan banyak thread penulis (`TlsWriter`: `Write`,
//! `Clone`) boleh aktif bersamaan. Urutan kunci selalu `send` lalu `ctx`, seperti `TlsStream.cpp`.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};

use windows::Win32::Foundation::{
    SEC_E_INCOMPLETE_MESSAGE, SEC_E_OK, SEC_I_CONTINUE_NEEDED, SEC_I_INCOMPLETE_CREDENTIALS,
    SEC_I_RENEGOTIATE,
};
use windows::Win32::Security::Authentication::Identity::{
    AcquireCredentialsHandleW, DecryptMessage, DeleteSecurityContext, EncryptMessage,
    FreeContextBuffer, FreeCredentialsHandle, ISC_REQ_ALLOCATE_MEMORY, ISC_REQ_CONFIDENTIALITY,
    ISC_REQ_EXTENDED_ERROR, ISC_REQ_FLAGS, ISC_REQ_MANUAL_CRED_VALIDATION, ISC_REQ_REPLAY_DETECT,
    ISC_REQ_SEQUENCE_DETECT, ISC_REQ_STREAM, ISC_REQ_USE_SUPPLIED_CREDS,
    InitializeSecurityContextW, QueryContextAttributesW, SCH_CRED_MANUAL_CRED_VALIDATION,
    SCH_CRED_NO_DEFAULT_CREDS, SCH_CREDENTIALS, SCH_CREDENTIALS_VERSION, SCH_USE_STRONG_CRYPTO,
    SECBUFFER_DATA, SECBUFFER_EMPTY, SECBUFFER_EXTRA, SECBUFFER_STREAM_HEADER,
    SECBUFFER_STREAM_TRAILER, SECBUFFER_TOKEN, SECBUFFER_VERSION, SECPKG_ATTR_REMOTE_CERT_CONTEXT,
    SECPKG_ATTR_STREAM_SIZES, SECPKG_CRED_OUTBOUND, SP_PROT_TLS1_3_CLIENT, SecBuffer,
    SecBufferDesc, SecPkgContext_StreamSizes, TLS_PARAMETERS, UNISP_NAME_W,
};
use windows::Win32::Security::Credentials::SecHandle;
use windows::Win32::Security::Cryptography::{CERT_CONTEXT, CertFreeCertificateContext};
use windows::core::{HRESULT, PCWSTR};

use crate::cert::ClientCert;
use crate::error::{Error, Result, win};

const CONTEXT_FLAGS: ISC_REQ_FLAGS = ISC_REQ_FLAGS(
    ISC_REQ_SEQUENCE_DETECT.0
        | ISC_REQ_REPLAY_DETECT.0
        | ISC_REQ_CONFIDENTIALITY.0
        | ISC_REQ_EXTENDED_ERROR.0
        | ISC_REQ_ALLOCATE_MEMORY.0
        | ISC_REQ_STREAM.0
        | ISC_REQ_MANUAL_CRED_VALIDATION.0
        | ISC_REQ_USE_SUPPLIED_CREDS.0,
);

fn sspi(what: &'static str, status: HRESULT) -> Error {
    Error::Sspi {
        what,
        status: status.0,
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn buffer(kind: u32, data: &mut [u8]) -> SecBuffer {
    SecBuffer {
        cbBuffer: u32::try_from(data.len()).expect("buffer SSPI di bawah 4 GiB"),
        BufferType: kind,
        pvBuffer: data.as_mut_ptr().cast(),
    }
}

fn empty_buffer(kind: u32) -> SecBuffer {
    SecBuffer {
        cbBuffer: 0,
        BufferType: kind,
        pvBuffer: std::ptr::null_mut(),
    }
}

fn desc(buffers: &mut [SecBuffer]) -> SecBufferDesc {
    SecBufferDesc {
        ulVersion: SECBUFFER_VERSION,
        cBuffers: buffers.len() as u32,
        pBuffers: buffers.as_mut_ptr(),
    }
}

/// Konteks keamanan bersama pembaca dan penulis.
struct Shared {
    cred: SecHandle,
    ctx: Mutex<SecHandle>,
    sizes: SecPkgContext_StreamSizes,
    /// Soket untuk menulis; juga kunci urutan enkripsi → kirim.
    send: Mutex<TcpStream>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        let ctx = self
            .ctx
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // SAFETY: handle dibuat InitializeSecurityContext/AcquireCredentialsHandle dan dibebaskan
        // tepat sekali di sini (Arc terakhir).
        unsafe {
            let _ = DeleteSecurityContext(ctx);
            let _ = FreeCredentialsHandle(&self.cred);
        }
    }
}

/// Sisi baca (dan pemilik koneksi). `Read` mengembalikan `Ok(0)` saat peer menutup.
pub struct TlsStream {
    shared: Arc<Shared>,
    tcp: TcpStream,
    incoming: Vec<u8>,
    plain: Vec<u8>,
    plain_pos: usize,
    peer_cert: Vec<u8>,
}

/// Sisi tulis; boleh di-clone ke banyak thread.
#[derive(Clone)]
pub struct TlsWriter {
    shared: Arc<Shared>,
}

impl TlsStream {
    /// Handshake TLS 1.3 sebagai client, menyodorkan `cert`. `server_name` hanya untuk SNI.
    pub fn connect(tcp: TcpStream, server_name: &str, cert: &ClientCert) -> Result<Self> {
        // Hanya TLS 1.3: matikan semua protokol lain (ADR-009).
        let mut params = TLS_PARAMETERS {
            grbitDisabledProtocols: !SP_PROT_TLS1_3_CLIENT,
            ..Default::default()
        };
        let mut certs = [cert.as_ptr().cast_mut()];
        let credentials = SCH_CREDENTIALS {
            dwVersion: SCH_CREDENTIALS_VERSION,
            cCreds: 1,
            paCred: certs.as_mut_ptr(),
            dwFlags: SCH_CRED_MANUAL_CRED_VALIDATION.0
                | SCH_CRED_NO_DEFAULT_CREDS.0
                | SCH_USE_STRONG_CRYPTO.0,
            cTlsParameters: 1,
            pTlsParameters: &mut params,
            ..Default::default()
        };
        let mut cred = SecHandle::default();
        // SAFETY: `credentials`, `certs`, `params` hidup selama panggilan; Schannel menyalin.
        unsafe {
            AcquireCredentialsHandleW(
                PCWSTR::null(),
                UNISP_NAME_W,
                SECPKG_CRED_OUTBOUND,
                None,
                Some(std::ptr::from_ref(&credentials).cast()),
                None,
                None,
                &mut cred,
                None,
            )
        }
        .map_err(win("AcquireCredentialsHandleW"))?;
        handshake_client(tcp, cred, server_name)
    }

    /// DER sertifikat server (sudah diterima di handshake).
    pub fn peer_certificate(&self) -> &[u8] {
        &self.peer_cert
    }

    pub fn writer(&self) -> TlsWriter {
        TlsWriter {
            shared: Arc::clone(&self.shared),
        }
    }

    pub fn set_read_timeout(&self, timeout: Option<std::time::Duration>) -> io::Result<()> {
        self.tcp.set_read_timeout(timeout)
    }

    /// Membuka blokir thread yang sedang membaca (dipakai saat berhenti).
    pub fn shutdown(&self) {
        let _ = self.tcp.shutdown(Shutdown::Both);
    }

    /// Menambah byte ciphertext dari soket. `Ok(false)` = peer menutup.
    fn read_more(&mut self) -> io::Result<bool> {
        let mut chunk = [0u8; 64 * 1024];
        let n = self.tcp.read(&mut chunk)?;
        self.incoming.extend_from_slice(&chunk[..n]);
        Ok(n > 0)
    }

    /// Mendekripsi sampai ada plaintext. `Ok(false)` = koneksi berakhir (EOF / close_notify).
    fn decrypt_some(&mut self) -> Result<bool> {
        self.plain.clear();
        self.plain_pos = 0;
        while self.plain.is_empty() {
            if self.incoming.is_empty() && !self.read_more()? {
                return Ok(false);
            }
            let mut buffers = [
                buffer(SECBUFFER_DATA, &mut self.incoming),
                empty_buffer(SECBUFFER_EMPTY),
                empty_buffer(SECBUFFER_EMPTY),
                empty_buffer(SECBUFFER_EMPTY),
            ];
            let message = desc(&mut buffers);
            let status = {
                let ctx = lock(&self.shared.ctx);
                // SAFETY: buffer menunjuk `incoming` yang hidup; DecryptMessage mendekripsi di tempat.
                unsafe { DecryptMessage(&*ctx, &message, 0, None) }
            };
            if status == SEC_E_INCOMPLETE_MESSAGE {
                if !self.read_more()? {
                    return Ok(false);
                }
                continue;
            }
            if status != SEC_E_OK && status != SEC_I_RENEGOTIATE {
                // Termasuk SEC_I_CONTEXT_EXPIRED (close_notify): koneksi berakhir.
                return Ok(false);
            }
            let mut rest = Vec::new();
            for b in &buffers[1..] {
                if b.cbBuffer == 0 || b.pvBuffer.is_null() {
                    continue;
                }
                // SAFETY: SSPI menunjuk bagian dari `incoming` sepanjang cbBuffer.
                let bytes = unsafe {
                    std::slice::from_raw_parts(b.pvBuffer.cast::<u8>(), b.cbBuffer as usize)
                };
                match b.BufferType {
                    SECBUFFER_DATA => self.plain.extend_from_slice(bytes),
                    SECBUFFER_EXTRA => rest = bytes.to_vec(),
                    _ => {}
                }
            }
            self.incoming = rest;
            // Pesan pasca-handshake TLS 1.3 (session ticket, key update): umpan balik ke Schannel.
            if status == SEC_I_RENEGOTIATE && !self.handle_post_handshake()? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn handle_post_handshake(&mut self) -> Result<bool> {
        let mut send = lock(&self.shared.send);
        let ctx = lock(&self.shared.ctx);
        let mut input = [
            buffer(SECBUFFER_TOKEN, &mut self.incoming),
            empty_buffer(SECBUFFER_EMPTY),
        ];
        let in_desc = desc(&mut input);
        let mut output = [empty_buffer(SECBUFFER_TOKEN)];
        let mut out_desc = desc(&mut output);
        let mut attrs = 0u32;
        // SAFETY: semua buffer hidup selama panggilan; konteks dikunci.
        let status = unsafe {
            InitializeSecurityContextW(
                Some(&self.shared.cred),
                Some(&*ctx),
                None,
                CONTEXT_FLAGS,
                0,
                0,
                Some(&in_desc),
                0,
                None,
                Some(&mut out_desc),
                &mut attrs,
                None,
            )
        };
        let token = take_token(&mut output[0]);
        if !token.is_empty() {
            send.write_all(&token)?;
        }
        if input[1].BufferType == SECBUFFER_EXTRA && input[1].cbBuffer > 0 {
            let extra = input[1].cbBuffer as usize;
            let keep_from = self.incoming.len() - extra;
            self.incoming.drain(..keep_from);
        } else if status != SEC_E_INCOMPLETE_MESSAGE {
            self.incoming.clear();
        }
        Ok(status == SEC_E_OK
            || status == SEC_I_CONTINUE_NEEDED
            || status == SEC_E_INCOMPLETE_MESSAGE)
    }
}

impl Read for TlsStream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.plain_pos >= self.plain.len() {
            match self.decrypt_some() {
                Ok(true) => {}
                Ok(false) => return Ok(0),
                Err(Error::Io(e)) => return Err(e),
                Err(e) => return Err(io::Error::other(e.to_string())),
            }
        }
        let n = out.len().min(self.plain.len() - self.plain_pos);
        out[..n].copy_from_slice(&self.plain[self.plain_pos..self.plain_pos + n]);
        self.plain_pos += n;
        Ok(n)
    }
}

impl Write for TlsStream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.writer().write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl TlsWriter {
    /// Menutup koneksi dari thread lain (membuka blokir pembaca).
    pub fn shutdown(&self) {
        let _ = lock(&self.shared.send).shutdown(Shutdown::Both);
    }
}

impl Write for TlsWriter {
    /// Mengenkripsi dan mengirim seluruh `data` (potongan sebesar `cbMaximumMessage`).
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let sizes = &self.shared.sizes;
        let mut send = lock(&self.shared.send);
        for chunk in data.chunks(sizes.cbMaximumMessage as usize) {
            let (header, trailer) = (sizes.cbHeader as usize, sizes.cbTrailer as usize);
            let mut message = vec![0u8; header + chunk.len() + trailer];
            message[header..header + chunk.len()].copy_from_slice(chunk);
            let (head, rest) = message.split_at_mut(header);
            let (body, tail) = rest.split_at_mut(chunk.len());
            let mut buffers = [
                buffer(SECBUFFER_STREAM_HEADER, head),
                buffer(SECBUFFER_DATA, body),
                buffer(SECBUFFER_STREAM_TRAILER, tail),
                empty_buffer(SECBUFFER_EMPTY),
            ];
            let message_desc = desc(&mut buffers);
            let status = {
                let ctx = lock(&self.shared.ctx);
                // SAFETY: tiga buffer menunjuk potongan `message` yang hidup selama panggilan.
                unsafe { EncryptMessage(&*ctx, 0, &message_desc, 0) }
            };
            if status != SEC_E_OK {
                return Err(io::Error::other(format!(
                    "EncryptMessage 0x{:08X}",
                    status.0 as u32
                )));
            }
            let total = (buffers[0].cbBuffer + buffers[1].cbBuffer + buffers[2].cbBuffer) as usize;
            send.write_all(&message[..total])?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Mengambil token keluaran SSPI (dialokasikan SSPI) dan membebaskannya.
fn take_token(out: &mut SecBuffer) -> Vec<u8> {
    if out.cbBuffer == 0 || out.pvBuffer.is_null() {
        return Vec::new();
    }
    // SAFETY: SSPI mengalokasikan pvBuffer sepanjang cbBuffer (ISC_REQ_ALLOCATE_MEMORY); disalin
    // lalu dibebaskan tepat sekali dengan FreeContextBuffer.
    unsafe {
        let token =
            std::slice::from_raw_parts(out.pvBuffer.cast::<u8>(), out.cbBuffer as usize).to_vec();
        let _ = FreeContextBuffer(out.pvBuffer);
        out.pvBuffer = std::ptr::null_mut();
        out.cbBuffer = 0;
        token
    }
}

fn handshake_client(tcp: TcpStream, cred: SecHandle, server_name: &str) -> Result<TlsStream> {
    // Bebaskan `cred` bila handshake gagal sebelum `Shared` dibuat.
    struct CredGuard(Option<SecHandle>);
    impl Drop for CredGuard {
        fn drop(&mut self) {
            if let Some(c) = self.0.take() {
                // SAFETY: handle dari AcquireCredentialsHandle, dibebaskan sekali.
                unsafe {
                    let _ = FreeCredentialsHandle(&c);
                }
            }
        }
    }
    let mut cred_guard = CredGuard(Some(cred));
    let target: Vec<u16> = server_name.encode_utf16().chain(Some(0)).collect();
    let mut tcp = tcp;
    let mut ctx = SecHandle::default();
    let mut incoming: Vec<u8> = Vec::new();
    let mut attrs = 0u32;

    let mut output = [empty_buffer(SECBUFFER_TOKEN)];
    let mut out_desc = desc(&mut output);
    // SAFETY: semua pointer hidup selama panggilan; `ctx` ditulis SSPI.
    let mut status = unsafe {
        InitializeSecurityContextW(
            Some(&cred),
            None,
            Some(target.as_ptr()),
            CONTEXT_FLAGS,
            0,
            0,
            None,
            0,
            Some(&mut ctx),
            Some(&mut out_desc),
            &mut attrs,
            None,
        )
    };
    if status != SEC_I_CONTINUE_NEEDED {
        return Err(sspi("TLS: memulai handshake gagal", status));
    }
    // Mulai sini `ctx` valid: bebaskan bila gagal.
    struct CtxGuard(Option<SecHandle>);
    impl Drop for CtxGuard {
        fn drop(&mut self) {
            if let Some(c) = self.0.take() {
                // SAFETY: konteks dari InitializeSecurityContext, dihapus sekali.
                unsafe {
                    let _ = DeleteSecurityContext(&c);
                }
            }
        }
    }
    let mut ctx_guard = CtxGuard(Some(ctx));
    let token = take_token(&mut output[0]);
    tcp.write_all(&token)
        .map_err(|_| Error::Protocol("koneksi putus saat handshake TLS".into()))?;

    let mut need_read = true;
    while status == SEC_I_CONTINUE_NEEDED
        || status == SEC_E_INCOMPLETE_MESSAGE
        || status == SEC_I_INCOMPLETE_CREDENTIALS
    {
        if need_read || incoming.is_empty() {
            let mut chunk = [0u8; 64 * 1024];
            let n = tcp.read(&mut chunk)?;
            if n == 0 {
                return Err(Error::Protocol(
                    "koneksi ditutup saat handshake TLS (HP mungkin menolak sertifikat laptop ini)"
                        .into(),
                ));
            }
            incoming.extend_from_slice(&chunk[..n]);
        }
        let mut input = [
            buffer(SECBUFFER_TOKEN, &mut incoming),
            empty_buffer(SECBUFFER_EMPTY),
        ];
        let in_desc = desc(&mut input);
        let mut output = [empty_buffer(SECBUFFER_TOKEN)];
        let mut out_desc = desc(&mut output);
        // SAFETY: buffer hidup selama panggilan.
        status = unsafe {
            InitializeSecurityContextW(
                Some(&cred),
                Some(&ctx),
                Some(target.as_ptr()),
                CONTEXT_FLAGS,
                0,
                0,
                Some(&in_desc),
                0,
                None,
                Some(&mut out_desc),
                &mut attrs,
                None,
            )
        };
        if status == SEC_E_INCOMPLETE_MESSAGE {
            need_read = true;
            continue;
        }
        // Juga mengirim alert yang dibuat Schannel saat handshake gagal.
        let token = take_token(&mut output[0]);
        if !token.is_empty() && tcp.write_all(&token).is_err() && !status.is_err() {
            return Err(Error::Protocol("koneksi putus saat handshake TLS".into()));
        }
        if input[1].BufferType == SECBUFFER_EXTRA && input[1].cbBuffer > 0 {
            let keep_from = incoming.len() - input[1].cbBuffer as usize;
            incoming.drain(..keep_from);
            need_read = false;
        } else {
            incoming.clear();
            need_read = true;
        }
        if status.is_err() {
            return Err(sspi("TLS: handshake gagal", status));
        }
    }
    if status != SEC_E_OK {
        return Err(sspi("TLS: handshake gagal", status));
    }
    // Sisa `incoming` sudah data aplikasi (atau session ticket).

    let mut sizes = SecPkgContext_StreamSizes::default();
    // SAFETY: `sizes` adalah struktur keluaran yang sesuai atribut.
    unsafe {
        QueryContextAttributesW(
            &ctx,
            SECPKG_ATTR_STREAM_SIZES,
            std::ptr::from_mut(&mut sizes).cast(),
        )
    }
    .map_err(win("QueryContextAttributesW(STREAM_SIZES)"))?;
    let peer_cert = peer_certificate_der(&ctx)?;

    let write_half = tcp.try_clone()?;
    ctx_guard.0 = None;
    cred_guard.0 = None;
    Ok(TlsStream {
        shared: Arc::new(Shared {
            cred,
            ctx: Mutex::new(ctx),
            sizes,
            send: Mutex::new(write_half),
        }),
        tcp,
        incoming,
        plain: Vec::new(),
        plain_pos: 0,
        peer_cert,
    })
}

/// DER sertifikat remote dari konteks Schannel.
fn peer_certificate_der(ctx: &SecHandle) -> Result<Vec<u8>> {
    let mut remote: *const CERT_CONTEXT = std::ptr::null();
    // SAFETY: atribut mengisi pointer CERT_CONTEXT yang kita bebaskan sesudah menyalin DER.
    unsafe {
        QueryContextAttributesW(
            ctx,
            SECPKG_ATTR_REMOTE_CERT_CONTEXT,
            std::ptr::from_mut(&mut remote).cast(),
        )
    }
    .map_err(win("QueryContextAttributesW(REMOTE_CERT_CONTEXT)"))?;
    if remote.is_null() {
        return Err(Error::Protocol("HP tidak mengirim sertifikat".into()));
    }
    // SAFETY: remote valid sampai dibebaskan di bawah.
    unsafe {
        let der =
            std::slice::from_raw_parts((*remote).pbCertEncoded, (*remote).cbCertEncoded as usize)
                .to_vec();
        let _ = CertFreeCertificateContext(Some(remote));
        Ok(der)
    }
}

/// Sisi server TLS 1.3 hanya untuk tes loopback (host tiruan).
#[cfg(test)]
pub(crate) mod server {
    use super::*;
    use windows::Win32::Security::Authentication::Identity::{
        ASC_REQ_ALLOCATE_MEMORY, ASC_REQ_CONFIDENTIALITY, ASC_REQ_EXTENDED_ERROR, ASC_REQ_FLAGS,
        ASC_REQ_MUTUAL_AUTH, ASC_REQ_REPLAY_DETECT, ASC_REQ_SEQUENCE_DETECT, ASC_REQ_STREAM,
        AcceptSecurityContext, SECPKG_CRED_INBOUND, SP_PROT_TLS1_3_SERVER,
    };

    const SERVER_FLAGS: ASC_REQ_FLAGS = ASC_REQ_FLAGS(
        ASC_REQ_SEQUENCE_DETECT.0
            | ASC_REQ_REPLAY_DETECT.0
            | ASC_REQ_CONFIDENTIALITY.0
            | ASC_REQ_EXTENDED_ERROR.0
            | ASC_REQ_ALLOCATE_MEMORY.0
            | ASC_REQ_STREAM.0
            | ASC_REQ_MUTUAL_AUTH.0,
    );

    /// Handshake server yang meminta sertifikat client. Peer = sertifikat client.
    pub(crate) fn accept(tcp: TcpStream, cert: &ClientCert) -> Result<TlsStream> {
        let mut params = TLS_PARAMETERS {
            grbitDisabledProtocols: !SP_PROT_TLS1_3_SERVER,
            ..Default::default()
        };
        let mut certs = [cert.as_ptr().cast_mut()];
        let credentials = SCH_CREDENTIALS {
            dwVersion: SCH_CREDENTIALS_VERSION,
            cCreds: 1,
            paCred: certs.as_mut_ptr(),
            dwFlags: SCH_CRED_MANUAL_CRED_VALIDATION.0,
            cTlsParameters: 1,
            pTlsParameters: &mut params,
            ..Default::default()
        };
        let mut cred = SecHandle::default();
        // SAFETY: seperti sisi client.
        unsafe {
            AcquireCredentialsHandleW(
                PCWSTR::null(),
                UNISP_NAME_W,
                SECPKG_CRED_INBOUND,
                None,
                Some(std::ptr::from_ref(&credentials).cast()),
                None,
                None,
                &mut cred,
                None,
            )
        }
        .map_err(win("AcquireCredentialsHandleW(server)"))?;

        let mut tcp = tcp;
        let mut ctx = SecHandle::default();
        let mut have_ctx = false;
        let mut incoming: Vec<u8> = Vec::new();
        let mut attrs = 0u32;
        loop {
            let mut chunk = [0u8; 64 * 1024];
            let n = tcp.read(&mut chunk)?;
            if n == 0 {
                return Err(Error::Protocol("client menutup saat handshake".into()));
            }
            incoming.extend_from_slice(&chunk[..n]);
            loop {
                let mut input = [
                    buffer(SECBUFFER_TOKEN, &mut incoming),
                    empty_buffer(SECBUFFER_EMPTY),
                ];
                let in_desc = desc(&mut input);
                let mut output = [empty_buffer(SECBUFFER_TOKEN)];
                let mut out_desc = desc(&mut output);
                // SAFETY: buffer hidup selama panggilan.
                let status = unsafe {
                    AcceptSecurityContext(
                        Some(&cred),
                        if have_ctx { Some(&ctx) } else { None },
                        Some(&in_desc),
                        SERVER_FLAGS,
                        0,
                        if have_ctx { None } else { Some(&mut ctx) },
                        Some(&mut out_desc),
                        &mut attrs,
                        None,
                    )
                };
                if status != SEC_E_INCOMPLETE_MESSAGE {
                    have_ctx = true;
                }
                let token = take_token(&mut output[0]);
                if !token.is_empty() {
                    tcp.write_all(&token)?;
                }
                if status == SEC_E_INCOMPLETE_MESSAGE {
                    break; // butuh byte lagi
                }
                let extra =
                    (input[1].BufferType == SECBUFFER_EXTRA).then_some(input[1].cbBuffer as usize);
                match extra {
                    Some(n) if n > 0 => {
                        let keep_from = incoming.len() - n;
                        incoming.drain(..keep_from);
                    }
                    _ => incoming.clear(),
                }
                if status.is_err() {
                    return Err(sspi("TLS server: handshake gagal", status));
                }
                if status == SEC_E_OK {
                    let mut sizes = SecPkgContext_StreamSizes::default();
                    // SAFETY: seperti sisi client.
                    unsafe {
                        QueryContextAttributesW(
                            &ctx,
                            SECPKG_ATTR_STREAM_SIZES,
                            std::ptr::from_mut(&mut sizes).cast(),
                        )
                    }
                    .map_err(win("QueryContextAttributesW(STREAM_SIZES)"))?;
                    let peer_cert = peer_certificate_der(&ctx)?;
                    let write_half = tcp.try_clone()?;
                    return Ok(TlsStream {
                        shared: Arc::new(Shared {
                            cred,
                            ctx: Mutex::new(ctx),
                            sizes,
                            send: Mutex::new(write_half),
                        }),
                        tcp,
                        incoming,
                        plain: Vec::new(),
                        plain_pos: 0,
                        peer_cert,
                    });
                }
                if incoming.is_empty() {
                    break; // tunggu pesan berikutnya dari client
                }
            }
        }
    }
}
