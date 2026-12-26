//! Soket data tambahan (audio, file) ke HP yang sama dengan sesi control.

use std::sync::Arc;
use std::time::Duration;

use link_security::{sha256, to_hex};

use super::client::tcp_connect;
use crate::cert::ClientCert;
use crate::error::{Error, Result};
use crate::tls::TlsStream;

/// Cara membuka soket data: sertifikat client yang sama, sidik jari HP harus sama.
#[derive(Clone)]
pub struct DataChannel {
    pub host: String,
    pub port: u16,
    pub cert: Arc<ClientCert>,
    pub host_fp_hex: String,
    pub session_id: u32,
}

impl DataChannel {
    pub fn open(&self, timeout: Duration) -> Result<TlsStream> {
        let tcp = tcp_connect(&self.host, self.port, timeout)?;
        let stream = TlsStream::connect(tcp, &self.host, &self.cert)?;
        if to_hex(&sha256(&[stream.peer_certificate()])?) != self.host_fp_hex {
            return Err(Error::Refused(
                "sertifikat HP pada koneksi data berbeda; ditolak".into(),
            ));
        }
        Ok(stream)
    }
}
