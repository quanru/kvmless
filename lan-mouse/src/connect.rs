use crate::client::ClientManager;
use crate::config::local_commit;
use lan_mouse_ipc::{ClientHandle, DEFAULT_PORT};
use lan_mouse_proto::{MAX_EVENT_SIZE, ProtoEvent};
use local_channel::mpsc::{Receiver, Sender, channel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io,
    net::SocketAddr,
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use thiserror::Error;
use tokio::{
    net::UdpSocket,
    sync::Mutex,
    task::{JoinSet, spawn_local},
};
use webrtc_dtls::{
    config::{Config, ExtendedMasterSecretType},
    conn::DTLSConn,
    crypto::Certificate,
};
use webrtc_util::Conn;

#[derive(Debug, Error)]
pub(crate) enum LanMouseConnectionError {
    #[error(transparent)]
    Bind(#[from] io::Error),
    #[error(transparent)]
    Dtls(#[from] webrtc_dtls::Error),
    #[error(transparent)]
    Webrtc(#[from] webrtc_util::Error),
    #[error("not connected")]
    NotConnected,
    #[error("emulation is disabled on the target device")]
    TargetEmulationDisabled,
    #[error("Connection timed out")]
    Timeout,
}

const DEFAULT_CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

// Opt-in for the dedicated input sender only. A refused marking must never
// prevent the existing connection and handoff recovery from working.
#[cfg(target_os = "linux")]
fn set_input_priority(socket: &UdpSocket, enabled: bool) {
    if enabled {
        const EF: u32 = 46 << 2;
        if let Err(error) = socket.set_tos_v4(EF) {
            log::warn!("could not mark input traffic: {error}");
        }
    }
}

async fn connect(
    addr: SocketAddr,
    cert: Certificate,
) -> Result<(Arc<dyn Conn + Sync + Send>, SocketAddr), (SocketAddr, LanMouseConnectionError)> {
    log::info!("connecting to {addr} ...");
    let conn = Arc::new(
        UdpSocket::bind("0.0.0.0:0")
            .await
            .map_err(|e| (addr, e.into()))?,
    );
    #[cfg(target_os = "linux")]
    set_input_priority(&conn, std::env::var("LAN_MOUSE_INPUT_QOS").as_deref() == Ok("ef"));
    conn.connect(addr).await.map_err(|e| (addr, e.into()))?;
    let mut config = Config {
        certificates: vec![cert],
        server_name: "ignored".to_owned(),
        insecure_skip_verify: true,
        extended_master_secret: ExtendedMasterSecretType::Require,
        ..Default::default()
    };
    // Paired devices use self-signed identities, anchored to the fingerprint
    // the user selected on the receiver. Verify before any input is sent.
    if let Some(expected) = std::env::var_os("KVMLESS_RECEIVER_SHA256") {
        config.verify_peer_certificate = Some(Arc::new(move |certs, _| {
            if let [der] = certs {
                let hex = crate::crypto::generate_fingerprint(der).replace(':', "");
                if expected == hex.as_str() {
                    return Ok(());
                }
            }
            Err(webrtc_dtls::Error::ErrVerifyDataMismatch)
        }));
    }
    let timeout = tokio::time::sleep(DEFAULT_CONNECTION_TIMEOUT);
    tokio::select! {
        _ = timeout => Err((addr, LanMouseConnectionError::Timeout)),
        result = DTLSConn::new(conn, config, true, None) => match result {
            Ok(dtls_conn) => Ok((Arc::new(dtls_conn), addr)),
            Err(e) => Err((addr, e.into())),
        }
    }
}

#[cfg(target_os = "linux")]
pub async fn probe(addr: SocketAddr, path: &std::path::Path) -> io::Result<()> {
    if std::env::var_os("KVMLESS_RECEIVER_SHA256").is_none() {
        return Err(io::Error::other("Missing expected receiver fingerprint"));
    }
    let cert = crate::crypto::load_certificate(path).map_err(io::Error::other)?;
    let (conn, _) = connect(addr, cert).await.map_err(|(_, e)| io::Error::other(e))?;
    let _ = conn.close().await;
    Ok(())
}

async fn connect_any(
    addrs: &[SocketAddr],
    cert: Certificate,
) -> Result<(Arc<dyn Conn + Send + Sync>, SocketAddr), LanMouseConnectionError> {
    let mut joinset = JoinSet::new();
    for &addr in addrs {
        joinset.spawn_local(connect(addr, cert.clone()));
    }
    loop {
        match joinset.join_next().await {
            None => return Err(LanMouseConnectionError::NotConnected),
            Some(r) => match r.expect("join error") {
                Ok(conn) => return Ok(conn),
                Err((a, e)) => {
                    log::warn!("failed to connect to {a}: `{e}`")
                }
            },
        };
    }
}

pub(crate) struct LanMouseConnection {
    cert: Certificate,
    client_manager: ClientManager,
    conns: Rc<Mutex<HashMap<SocketAddr, Arc<dyn Conn + Send + Sync>>>>,
    connecting: Rc<Mutex<HashSet<ClientHandle>>>,
    recv_rx: Receiver<(ClientHandle, ProtoEvent)>,
    recv_tx: Sender<(ClientHandle, ProtoEvent)>,
    ping_response: Rc<RefCell<HashSet<SocketAddr>>>,
}

impl LanMouseConnection {
    pub(crate) fn new(cert: Certificate, client_manager: ClientManager) -> Self {
        let (recv_tx, recv_rx) = channel();
        Self {
            cert,
            client_manager,
            conns: Default::default(),
            connecting: Default::default(),
            recv_rx,
            recv_tx,
            ping_response: Default::default(),
        }
    }

    pub(crate) async fn recv(&mut self) -> (ClientHandle, ProtoEvent) {
        self.recv_rx.recv().await.expect("channel closed")
    }

    pub(crate) async fn send(
        &self,
        event: ProtoEvent,
        handle: ClientHandle,
    ) -> Result<(), LanMouseConnectionError> {
        let (buf, len): ([u8; MAX_EVENT_SIZE], usize) = event.into();
        let buf = &buf[..len];
        if let Some(addr) = self.client_manager.active_addr(handle) {
            let conn = {
                let conns = self.conns.lock().await;
                conns.get(&addr).cloned()
            };
            if let Some(conn) = conn {
                if !self.client_manager.alive(handle) {
                    return Err(LanMouseConnectionError::TargetEmulationDisabled);
                }
                match conn.send(buf).await {
                    Ok(_) => {}
                    Err(e) => {
                        log::warn!("client {handle} failed to send: {e}");
                        disconnect(&self.client_manager, handle, addr, &self.conns).await;
                    }
                }
                log::trace!("{event} >->->->->- {addr}");
                return Ok(());
            }
        }

        self.start_connection(handle).await;
        Err(LanMouseConnectionError::NotConnected)
    }

    // Start DTLS during the monitor's barrier mapping delay. Do not send
    // Enter or any input until normal capture and peer readiness checks.
    #[cfg(target_os = "linux")]
    pub(crate) async fn prepare(&self, handle: ClientHandle) {
        if !self.client_manager.get_state(handle).is_some_and(|(_, s)| s.active) {
            return;
        }
        if let Some(addr) = self.client_manager.active_addr(handle) {
            if self.conns.lock().await.contains_key(&addr) {
                return;
            }
        }
        self.start_connection(handle).await;
    }

    async fn start_connection(&self, handle: ClientHandle) {
        // check if we are already trying to connect
        let mut connecting = self.connecting.lock().await;
        if !connecting.contains(&handle) {
            connecting.insert(handle);
            // connect in the background
            spawn_local(connect_to_handle(
                self.client_manager.clone(),
                self.cert.clone(),
                handle,
                self.conns.clone(),
                self.connecting.clone(),
                self.recv_tx.clone(),
                self.ping_response.clone(),
            ));
        }
    }
}

async fn connect_to_handle(
    client_manager: ClientManager,
    cert: Certificate,
    handle: ClientHandle,
    conns: Rc<Mutex<HashMap<SocketAddr, Arc<dyn Conn + Send + Sync>>>>,
    connecting: Rc<Mutex<HashSet<ClientHandle>>>,
    tx: Sender<(ClientHandle, ProtoEvent)>,
    ping_response: Rc<RefCell<HashSet<SocketAddr>>>,
) -> Result<(), LanMouseConnectionError> {
    log::info!("client {handle} connecting ...");
    // sending did not work, figure out active conn.
    if let Some(addrs) = client_manager.get_ips(handle) {
        let port = client_manager.get_port(handle).unwrap_or(DEFAULT_PORT);
        let addrs = addrs
            .into_iter()
            .map(|a| SocketAddr::new(a, port))
            .collect::<Vec<_>>();
        log::info!("client ({handle}) connecting ... (ips: {addrs:?})");
        let res = connect_any(&addrs, cert).await;
        let (conn, addr) = match res {
            Ok(c) => c,
            Err(e) => {
                connecting.lock().await.remove(&handle);
                return Err(e);
            }
        };
        log::info!("client ({handle}) connected @ {addr}");
        client_manager.set_active_addr(handle, Some(addr));
        conns.lock().await.insert(addr, conn.clone());
        connecting.lock().await.remove(&handle);

        // Best-effort version handshake. Send our commit hash once
        // immediately after the DTLS handshake; the listen side
        // mirrors a Hello back so the receive loop can populate
        // `peer_commit`. Old peers will silently skip this event
        // per the forward-compat handler in [`receive_loop`].
        let (buf, len) = ProtoEvent::Hello {
            commit: local_commit(),
        }
        .into();
        if let Err(e) = conn.send(&buf[..len]).await {
            log::debug!("hello send to {addr} failed: {e}");
        }

        // poll connection for active
        spawn_local(ping_pong(addr, conn.clone(), ping_response.clone()));

        // receiver
        spawn_local(receive_loop(
            client_manager,
            handle,
            addr,
            conn,
            conns,
            tx,
            ping_response.clone(),
        ));
        return Ok(());
    }
    connecting.lock().await.remove(&handle);
    Err(LanMouseConnectionError::NotConnected)
}

async fn ping_pong(
    addr: SocketAddr,
    conn: Arc<dyn Conn + Send + Sync>,
    ping_response: Rc<RefCell<HashSet<SocketAddr>>>,
) {
    loop {
        let (buf, len) = ProtoEvent::Ping.into();

        // send 4 pings, at least one must be answered
        for _ in 0..4 {
            if let Err(e) = conn.send(&buf[..len]).await {
                log::warn!("{addr}: send error `{e}`, closing connection");
                let _ = conn.close().await;
                break;
            }
            log::trace!("PING >->->->->- {addr}");

            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        if !ping_response.borrow_mut().remove(&addr) {
            log::warn!("{addr} did not respond, closing connection");
            let _ = conn.close().await;
            return;
        }
    }
}

async fn receive_loop(
    client_manager: ClientManager,
    handle: ClientHandle,
    addr: SocketAddr,
    conn: Arc<dyn Conn + Send + Sync>,
    conns: Rc<Mutex<HashMap<SocketAddr, Arc<dyn Conn + Send + Sync>>>>,
    tx: Sender<(ClientHandle, ProtoEvent)>,
    ping_response: Rc<RefCell<HashSet<SocketAddr>>>,
) {
    let mut buf = [0u8; MAX_EVENT_SIZE];
    while conn.recv(&mut buf).await.is_ok() {
        match buf.try_into() {
            Ok(event) => {
                log::trace!("{addr} <==<==<== {event}");
                match event {
                    ProtoEvent::Pong(b) => {
                        client_manager.set_active_addr(handle, Some(addr));
                        client_manager.set_alive(handle, b);
                        ping_response.borrow_mut().insert(addr);
                    }
                    ProtoEvent::Hello { commit } => {
                        client_manager.set_peer_commit(handle, Some(commit));
                    }
                    event => tx.send((handle, event)).expect("channel closed"),
                }
            }
            // Skip undecodable datagrams without dropping the
            // connection. Each DTLS recv is one framed message, so
            // skipping is safe and keeps us forward-compatible with
            // peers that send event types we don't yet know about.
            Err(e) => log::debug!("ignoring undecodable event from {addr}: {e}"),
        }
    }
    log::warn!("recv error");
    disconnect(&client_manager, handle, addr, &conns).await;
}

async fn disconnect(
    client_manager: &ClientManager,
    handle: ClientHandle,
    addr: SocketAddr,
    conns: &Mutex<HashMap<SocketAddr, Arc<dyn Conn + Send + Sync>>>,
) {
    log::warn!("client ({handle}) @ {addr} connection closed");
    conns.lock().await.remove(&addr);
    client_manager.set_active_addr(handle, None);
    client_manager.set_peer_commit(handle, None);
    let active: Vec<SocketAddr> = conns.lock().await.keys().copied().collect();
    log::info!("active connections: {active:?}");
}

#[cfg(all(test, target_os = "linux"))]
mod monitor_tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn input_priority_is_opt_in_and_socket_local() {
        let input = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let other = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let default = other.tos_v4().unwrap();
        set_input_priority(&input, false);
        assert_eq!(input.tos_v4().unwrap(), default);
        set_input_priority(&input, true);
        assert_eq!(input.tos_v4().unwrap(), 184);
        assert_eq!(other.tos_v4().unwrap(), default);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn prepare_only_starts_one_connection_for_an_active_monitor() {
        tokio::task::LocalSet::new().run_until(async {
            let clients = ClientManager::default();
            let handle = clients.add_client();
            let cert = Certificate::generate_self_signed(["test".to_owned()]).unwrap();
            let conn = LanMouseConnection::new(cert, clients.clone());
            conn.prepare(handle).await;
            assert!(conn.connecting.lock().await.is_empty());
            clients.activate_client(handle);
            conn.prepare(handle).await;
            conn.prepare(handle).await;
            assert_eq!(conn.connecting.lock().await.len(), 1);
            assert!(clients.active_addr(handle).is_none());
        }).await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn prepare_reuses_transport_without_sending_input() {
        let clients = ClientManager::default();
        let handle = clients.add_client();
        clients.activate_client(handle);
        let cert = Certificate::generate_self_signed(["test".to_owned()]).unwrap();
        let conn = LanMouseConnection::new(cert, clients.clone());
        let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = peer.local_addr().unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        socket.connect(addr).await.unwrap();
        clients.set_active_addr(handle, Some(addr));
        conn.conns.lock().await.insert(addr, Arc::new(socket));
        conn.prepare(handle).await;
        assert!(conn.connecting.lock().await.is_empty());
        assert_eq!(peer.try_recv(&mut [0; 128]).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn cold_monitor_handshake_precedes_first_enter() {
        use webrtc_util::conn::Listener;
        let test = async {
            let config = Config {
                certificates: vec![Certificate::generate_self_signed(["test".to_owned()]).unwrap()],
                extended_master_secret: ExtendedMasterSecretType::Require,
                client_auth: webrtc_dtls::config::ClientAuthType::RequireAnyClientCert,
                ..Default::default()
            };
            let listener = webrtc_dtls::listener::listen("127.0.0.1:0", config).await.unwrap();
            let addr = listener.addr().await.unwrap();
            let clients = ClientManager::default();
            let handle = clients.add_client();
            clients.set_fix_ips(handle, vec![addr.ip()]);
            clients.set_port(handle, addr.port());
            clients.activate_client(handle);
            let cert = Certificate::generate_self_signed(["test".to_owned()]).unwrap();
            let conn = LanMouseConnection::new(cert, clients.clone());
            let start = std::time::Instant::now();
            conn.prepare(handle).await;
            let (peer, _) = listener.accept().await.unwrap();
            let mut buf = [0; MAX_EVENT_SIZE];
            loop {
                peer.recv(&mut buf).await.unwrap();
                match ProtoEvent::try_from(buf).unwrap() {
                    ProtoEvent::Hello { .. } => continue,
                    ProtoEvent::Ping => break,
                    _ => panic!("unexpected event during preparation"),
                }
            }
            let (pong, len) = ProtoEvent::Pong(true).into();
            peer.send(&pong[..len]).await.unwrap();
            while !clients.alive(handle) {
                tokio::task::yield_now().await;
            }
            eprintln!("loopback transport ready in {:?}", start.elapsed());
            conn.send(ProtoEvent::Enter(lan_mouse_proto::Position::Left), handle).await.unwrap();
            peer.recv(&mut buf).await.unwrap();
            assert!(matches!(ProtoEvent::try_from(buf), Ok(ProtoEvent::Enter(_))));
            peer.close().await.unwrap();
            listener.close().await.unwrap();
        };
        tokio::task::LocalSet::new().run_until(async {
            tokio::time::timeout(Duration::from_secs(5), test).await.unwrap();
        }).await;
    }
}
