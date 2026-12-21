//! The servers the app knows, by their certificates' fingerprints. A server's certificate is its
//! own rather than an authority's, so the app trusts it the first time it sees it, or as an
//! invite says, and refuses it if it ever changes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use wanderdelve_protocol::tls::{fingerprint, short};

/// The servers the app knows, kept in a file of `address fingerprint` lines.
#[derive(Debug, Default)]
pub struct Pins {
    /// The file they're kept in, or none to keep them only while the app runs.
    path: Option<PathBuf>,
    known: Mutex<BTreeMap<String, String>>,
}

impl Pins {
    /// The servers known in the file at `path`, kept there as more become known.
    pub fn at(path: impl Into<PathBuf>) -> Pins {
        let path = path.into();
        let known = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(addr, print)| (addr.to_string(), print.trim().to_string()))
            .collect();
        Pins {
            path: Some(path),
            known: Mutex::new(known),
        }
    }

    /// The fingerprint known for the server at `addr`.
    pub fn get(&self, addr: &str) -> Option<String> {
        self.known.lock().unwrap().get(addr).cloned()
    }

    /// Knows the server at `addr` by `print` from now on, as an invite says.
    pub fn set(&self, addr: &str, print: &str) {
        let mut known = self.known.lock().unwrap();
        known.insert(addr.to_string(), print.to_string());
        self.keep(&known);
    }

    /// Forgets the server at `addr`, so the next certificate seen there is trusted as a first.
    pub fn remove(&self, addr: &str) {
        let mut known = self.known.lock().unwrap();
        if known.remove(addr).is_some() {
            self.keep(&known);
        }
    }

    /// Writes the servers known to the file, if they're kept in one.
    fn keep(&self, known: &BTreeMap<String, String>) {
        if let Some(path) = &self.path {
            let lines: String = known.iter().map(|(a, p)| format!("{a} {p}\n")).collect();
            if let Err(e) = std::fs::write(path, lines) {
                tracing::warn!(
                    "couldn't keep the servers the app knows in {}: {e}",
                    path.display()
                );
            }
        }
    }

    /// Whether the server at `addr` may be `print`: it is if it's the one known, or if none is.
    /// The first one seen becomes the one known.
    pub fn check(&self, addr: &str, print: &str) -> Result<(), String> {
        match self.get(addr) {
            Some(known) if known == print => Ok(()),
            Some(known) => Err(format!(
                "the server at {addr} isn't the one you knew: its certificate was {}, and now it's {}. \
                 Someone may be pretending to be it.",
                short(&known),
                short(print)
            )),
            None => {
                tracing::info!(%addr, fingerprint = %short(print), "trusting a server seen for the first time");
                self.set(addr, print);
                Ok(())
            }
        }
    }

    /// What TLS needs to talk to the server at `addr`, trusting it as these pins say.
    pub fn client_config(self: &Arc<Pins>, addr: &str) -> Arc<rustls::ClientConfig> {
        let provider = wanderdelve_server::tls::provider();
        let verifier = Pinned {
            addr: addr.to_string(),
            pins: self.clone(),
            provider: provider.clone(),
        };
        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring supports the default protocol versions")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        Arc::new(config)
    }
}

/// Trusts a server's certificate by its fingerprint, as the pins say, rather than by authority.
#[derive(Debug)]
struct Pinned {
    addr: String,
    pins: Arc<Pins>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        self.pins
            .check(&self.addr, &fingerprint(end_entity))
            .map(|()| ServerCertVerified::assertion())
            .map_err(rustls::Error::General)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
