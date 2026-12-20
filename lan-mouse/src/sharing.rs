//! Fixed-function TLS endpoint for explicitly granted Mac features.
use crate::crypto::generate_fingerprint;
use rustls::{
    DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection,
    SignatureScheme, StreamOwned,
    client::danger::HandshakeSignatureValid,
    crypto::{ring::default_provider, verify_tls13_signature},
    pki_types::{CertificateDer, PrivatePkcs8KeyDer, UnixTime},
    server::danger::{ClientCertVerified, ClientCertVerifier},
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, RwLock},
    time::Duration,
};
use tokio::{net::TcpListener, sync::Semaphore, task::JoinHandle};
use webrtc_dtls::crypto::Certificate;

type Grants = HashMap<String, u8>;
type Channel = StreamOwned<ServerConnection, TcpStream>;
const MAX: usize = 256 * 1024;
const MEDIA: &str = "/opt/homebrew/bin/media-control";

#[derive(Debug, Default)]
struct Peers(RwLock<Grants>);
impl Peers {
    fn mask(&self, id: &str) -> u8 {
        self.0.read().unwrap().get(id).copied().unwrap_or_default()
    }
}

// Self-signed peer certificates are pinned by SHA-256. rustls checks possession
// of the private key via the TLS 1.3 CertificateVerify signature.
impl ClientCertVerifier for Peers {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(
        &self,
        leaf: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        if chain.is_empty() && self.mask(&generate_fingerprint(leaf)) != 0 {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(Error::General("not paired for sharing".into()))
        }
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("TLS 1.3 required".into()))
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            msg,
            cert,
            sig,
            &default_provider().signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub(crate) struct Sharing {
    peers: Arc<Peers>,
    config: Arc<ServerConfig>,
    listener: Option<(u16, JoinHandle<()>)>,
    slots: Arc<Semaphore>,
}
impl Sharing {
    pub fn new(cert: &Certificate) -> io::Result<Self> {
        let peers = Arc::new(Peers::default());
        let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(io::Error::other)?
            .with_client_cert_verifier(peers.clone())
            .with_single_cert(
                cert.certificate.clone(),
                PrivatePkcs8KeyDer::from(cert.private_key.serialized_der.clone()).into(),
            )
            .map_err(io::Error::other)?;
        Ok(Self {
            peers,
            config: Arc::new(config),
            listener: None,
            slots: Arc::new(Semaphore::new(8)),
        })
    }
    pub fn update(&mut self, port: u16, grants: Grants) -> io::Result<()> {
        let enabled = !grants.is_empty();
        *self.peers.0.write().unwrap() = grants;
        if let Some((bound, task)) = &self.listener {
            if enabled && port == *bound && !task.is_finished() {
                return Ok(());
            }
        }
        if let Some((_, task)) = self.listener.take() {
            task.abort()
        }
        if !enabled {
            return Ok(());
        }
        let listener = std::net::TcpListener::bind(("0.0.0.0", port))?;
        listener.set_nonblocking(true)?;
        let listener = TcpListener::from_std(listener)?;
        let (peers, config, slots) = (self.peers.clone(), self.config.clone(), self.slots.clone());
        let dir = std::env::current_exe()?
            .parent()
            .ok_or_else(|| io::Error::other("app directory"))?
            .to_owned();
        let task = tokio::task::spawn_local(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let Ok(permit) = slots.clone().try_acquire_owned() else {
                    continue;
                };
                let Ok(socket) = socket.into_std() else {
                    continue;
                };
                let (peers, config, dir) = (peers.clone(), config.clone(), dir.clone());
                let _ = std::thread::Builder::new().spawn(move || {
                    let _permit = permit;
                    let _ = serve(socket, config, peers, dir);
                });
            }
        });
        self.listener = Some((port, task));
        Ok(())
    }
}
impl Drop for Sharing {
    fn drop(&mut self) {
        self.peers.0.write().unwrap().clear();
        if let Some((_, task)) = self.listener.take() {
            task.abort()
        }
    }
}
fn serve(
    socket: TcpStream,
    config: Arc<ServerConfig>,
    peers: Arc<Peers>,
    dir: PathBuf,
) -> io::Result<()> {
    socket.set_nonblocking(false)?;
    socket.set_nodelay(true)?;
    let timeout = Some(Duration::from_secs(4));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    let mut s = Channel::new(
        ServerConnection::new(config).map_err(io::Error::other)?,
        socket,
    );
    let mut request = [0; 5];
    s.read_exact(&mut request)?;
    if &request[..4] != b"KVL1" {
        return Ok(());
    }
    let Some([cert]) = s.conn.peer_certificates() else {
        return Ok(());
    };
    let id = generate_fingerprint(cert);
    let mask = peers.mask(&id);
    let player = dir.join("kvmless-player");
    let clip = dir.join("followkvm-clipboard");
    let op = request[4];
    match op {
        b'?' => {
            let available = (player.is_file() as u8)
                | ((std::path::Path::new(MEDIA).is_file() as u8) << 1)
                | ((clip.is_file() as u8) << 2);
            s.write_all(&[mask, available])?;
        }
        b'A' if mask & 1 != 0 => {
            let mut child = Command::new(player)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            let result = (|| -> io::Result<()> {
                let mut ready = [0; 6];
                child.stdout.take().unwrap().read_exact(&mut ready)?;
                if &ready != b"ready\n" {
                    return Ok(());
                }
                s.write_all(b"+")?;
                s.flush()?;
                let mut buf = [0; 3840];
                let mut input = child.stdin.take().unwrap();
                loop {
                    let n = s.read(&mut buf)?;
                    if n == 0 || peers.mask(&id) & 1 == 0 {
                        break;
                    }
                    input.write_all(&buf[..n])?;
                }
                Ok(())
            })();
            let _ = child.kill();
            let _ = child.wait();
            return result;
        }
        b'P' if mask & 2 != 0 => {
            let status = Command::new(MEDIA)
                .arg("pause")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .status()?;
            s.write_all(if status.success() { b"+" } else { b"-" })?;
        }
        b'V' | b'R' | b'W' if mask & 4 != 0 => {
            let mut data = vec![];
            if op == b'W' {
                let mut len = [0; 4];
                s.read_exact(&mut len)?;
                let len = u32::from_be_bytes(len) as usize;
                if !(1..=MAX).contains(&len) {
                    return Ok(());
                }
                data.resize(len, 0);
                s.read_exact(&mut data)?;
                if data.contains(&0) || std::str::from_utf8(&data).is_err() {
                    return Ok(());
                }
            }
            if peers.mask(&id) & 4 == 0 {
                return Ok(());
            }
            let mut cmd = Command::new(clip);
            cmd.arg(match op {
                b'V' => "version",
                b'R' => "read",
                _ => "write",
            });
            let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
            let sent = child.stdin.take().unwrap().write_all(&data);
            let output = child.wait_with_output()?;
            sent?;
            if !output.status.success() || output.stdout.len() > MAX || peers.mask(&id) & 4 == 0 {
                s.write_all(b"-")?;
            } else {
                s.write_all(b"+")?;
                s.write_all(&(output.stdout.len() as u32).to_be_bytes())?;
                s.write_all(&output.stdout)?;
            }
        }
        _ => s.write_all(b"-")?,
    }
    s.flush()
}
