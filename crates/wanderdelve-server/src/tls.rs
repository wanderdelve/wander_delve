//! Encrypted connections: the server's own certificate, made on first start and kept in the save
//! file with the rest of the Game, and a listener that speaks TLS with it. Players' apps know the
//! server by the certificate's fingerprint.

use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;
use wanderdelve_saves::Saves;

/// The settings that keep the certificate and its key, as DER in hex.
const CERT: &str = "tls_certificate";
const KEY: &str = "tls_key";

/// How long a client has to finish the handshake.
const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);

/// The server's certificate and key.
pub struct Identity {
    pub cert: CertificateDer<'static>,
    pub key: PrivatePkcs8KeyDer<'static>,
}

impl Identity {
    /// The certificate's fingerprint, which players' apps know the server by.
    pub fn fingerprint(&self) -> String {
        wanderdelve_protocol::tls::fingerprint(&self.cert)
    }

    /// What a TLS listener needs.
    pub fn server_config(&self) -> Result<Arc<rustls::ServerConfig>, String> {
        let config = rustls::ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(
                vec![self.cert.clone()],
                PrivateKeyDer::Pkcs8(self.key.clone_key()),
            )
            .map_err(|e| format!("the certificate doesn't work: {e}"))?;
        Ok(Arc::new(config))
    }
}

/// The server's certificate and key, made and kept in the save file the first time.
pub fn identity(saves: &Saves) -> Result<Identity, String> {
    let kept = |key| saves.setting(key).map_err(|e| e.to_string());
    if let (Some(cert), Some(key)) = (kept(CERT)?, kept(KEY)?) {
        return Ok(Identity {
            cert: CertificateDer::from(unhex(&cert)?),
            key: PrivatePkcs8KeyDer::from(unhex(&key)?),
        });
    }
    let made = rcgen::generate_simple_self_signed(vec!["wanderdelve".to_string()])
        .map_err(|e| format!("couldn't make a certificate: {e}"))?;
    let identity = Identity {
        cert: made.cert.der().clone(),
        key: PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()),
    };
    saves
        .set_setting(CERT, Some(&hex(&identity.cert)))
        .and_then(|()| saves.set_setting(KEY, Some(&hex(identity.key.secret_pkcs8_der()))))
        .map_err(|e| e.to_string())?;
    Ok(identity)
}

/// The cryptography TLS uses: ring's, which builds anywhere Rust does. Its lack of post-quantum
/// key exchange is why rustls marks it deprecated.
#[allow(deprecated)]
pub fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>, String> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2).unwrap_or("zz"), 16))
        .collect::<Result<_, _>>()
        .map_err(|_| "the kept certificate isn't readable".to_string())
}

/// A listener that speaks TLS. Handshakes run on their own, so a slow client holds up no one.
pub struct TlsListener {
    local: std::net::SocketAddr,
    ready: mpsc::Receiver<(TlsStream<TcpStream>, std::net::SocketAddr)>,
}

impl TlsListener {
    /// Speaks TLS with `config` on what `listener` accepts.
    pub fn new(listener: TcpListener, config: Arc<rustls::ServerConfig>) -> std::io::Result<TlsListener> {
        let local = listener.local_addr()?;
        let (tx, ready) = mpsc::channel(64);
        let acceptor = TlsAcceptor::from(config);
        tokio::spawn(async move {
            loop {
                let (tcp, addr) = match listener.accept().await {
                    Ok(accepted) => accepted,
                    Err(e) => {
                        tracing::debug!("couldn't accept a connection: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                };
                if tx.is_closed() {
                    return;
                }
                let acceptor = acceptor.clone();
                let tx = tx.clone();
                tokio::spawn(async move {
                    match tokio::time::timeout(HANDSHAKE_WAIT, acceptor.accept(tcp)).await {
                        Ok(Ok(tls)) => {
                            let _ = tx.send((tls, addr)).await;
                        }
                        Ok(Err(e)) => tracing::debug!(%addr, "a TLS handshake failed: {e}"),
                        Err(_) => tracing::debug!(%addr, "a TLS handshake took too long"),
                    }
                });
            }
        });
        Ok(TlsListener { local, ready })
    }
}

impl axum::serve::Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = std::net::SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(ready) => ready,
            // The accepting task ends only when this listener's dropped.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(self.local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_certificate_is_made_once_and_kept() {
        let saves = Saves::in_memory().unwrap();
        let first = identity(&saves).unwrap();
        let again = identity(&saves).unwrap();
        assert_eq!(first.fingerprint(), again.fingerprint());
        assert_eq!(first.fingerprint().len(), 64);
        assert!(again.server_config().is_ok());
        assert_ne!(
            identity(&Saves::in_memory().unwrap()).unwrap().fingerprint(),
            first.fingerprint()
        );
    }
}
