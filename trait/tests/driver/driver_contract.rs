//! Contract checks for the driver and network traits.
//!
//! Every mock below is `!Send`: it is backed by `Rc<Cell<...>>`, exactly like a
//! real driver that belongs to one core thread. That is the point of this file.
//! `Platform::new_driver`, the `sock_close` future and both standard socket
//! conversions must all work with no `Send` bound, while the unbound socket
//! handle is the one item that legally crosses a thread.
//!
//! The file stays usable under Miri: a loopback socket is only created in the
//! test gated on `not(miri)`.

#![expect(
  clippy::disallowed_methods,
  reason = "the contract test crosses a real thread boundary to exercise a !Send driver"
)]

#[cfg(not(miri))]
use std::net::TcpListener;
#[cfg(feature = "std")]
use std::net::{TcpStream, UdpSocket};
use std::{
  cell::Cell,
  future::Future,
  mem::{MaybeUninit, offset_of},
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  pin::pin,
  ptr,
  rc::Rc,
  sync::mpsc::{self, Receiver, Sender},
  task::{Context, Poll, Waker},
  thread,
  time::Duration,
};

use hio_test_support::block_on_once;
#[cfg(feature = "std")]
use hio_trait::NetStdDriver;
use hio_trait::{
  Advise, AsDriverFile, AsDriverSock, AsKtlsFd, BufResult, CpuInfo, DirEntry, Domain, DriverCfg,
  ErrorKind, FileStat, FsDriver, IoBuf, IoBufMut, IoDriver, IoError, IoResult, IoVecBuf,
  IoVecBufMut, KtlsCipher, KtlsKey, KtlsVersion, NetDriver, OpenOpt, PathOwned, PathView, Platform,
  RemoteWake, SendFileDriver, Shutdown, SockCfg, SockType, SyncMode, TcpDriver, Topology, UdpBatch,
  UdpBatchMut, UdpDriver, UdpPktMeta, UdsDriver,
};

/// Per-driver call counters, reachable only from the owning thread.
#[derive(Default)]
struct MockLog {
  /// Submission flushes observed.
  flush_cnt: Cell<u32>,
  /// Waits observed.
  wait_cnt: Cell<u32>,
  /// Timeout of the last wait, once one ran.
  wait_timeout: Cell<Option<Duration>>,
  /// Descriptors opened.
  open_cnt: Cell<u32>,
  /// Descriptors closed.
  close_cnt: Cell<u32>,
  /// Tag of the last closed socket.
  close_tag: Cell<u32>,
  /// Family of the last adopted socket.
  adopt_domain: Cell<Option<Domain>>,
  /// Configuration the driver was created with.
  cfg: Cell<Option<DriverCfg>>,
  /// Bytes handed to the mock send-file path.
  send_file_len: Cell<u64>,
  /// Batched sends that targeted one shared address.
  broadcast_cnt: Cell<u32>,
  /// Batched sends that paired one address per packet.
  per_packet_cnt: Cell<u32>,
  /// Datagrams handed to the last batched send.
  pkt_cnt: Cell<usize>,
  /// Segment size of the last coalesced send.
  gso_seg: Cell<Option<u16>>,
  /// Segments handed to the last coalesced send.
  gso_pkt_cnt: Cell<usize>,
  /// Source path length of the last rename.
  rename_src_len: Cell<usize>,
  /// Destination path length of the last rename.
  rename_dst_len: Cell<usize>,
}

/// Wake handle that reports every notification through a channel.
#[derive(Clone)]
struct MockWake {
  tx: Sender<()>,
}

impl RemoteWake for MockWake {
  fn wake(&self) -> IoResult<()> {
    self
      .tx
      .send(())
      .map_err(|_| IoError::new(ErrorKind::BrokenPipe))
  }
}

/// Driver that stays on its creating thread, so it is `!Send` by construction.
struct MockDriver {
  log: Rc<MockLog>,
  wake: MockWake,
  /// Receiving end of the wake channel, held like a real loop's event source.
  wake_rx: Receiver<()>,
}

impl IoDriver for MockDriver {
  type Wake = MockWake;

  fn flush_submit(&self) -> IoResult<usize> {
    self.log.flush_cnt.set(self.log.flush_cnt.get() + 1);
    Ok(1)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    self.log.wait_cnt.set(self.log.wait_cnt.get() + 1);
    self.log.wait_timeout.set(timeout);
    Ok(0)
  }

  fn local_wake(&self) -> MockWake {
    self.wake.clone()
  }
}

/// Opened handle with no loop ownership yet: plain data, so moving it is free.
struct UnboundToken {
  /// Family requested at open time.
  domain: Domain,
  /// Transport requested at open time.
  ty: SockType,
  /// Whether address reuse was requested.
  reuse_addr: bool,
  /// Position in the open order, reused as the socket tag.
  tag: u32,
}

/// Driver-side handle minted by adoption or by a standard socket conversion.
struct SockHandle {
  /// Value read back after a close.
  tag: u32,
}

impl NetDriver for MockDriver {
  type UnboundSock = UnboundToken;
  type Sock = SockHandle;
  type BufPool = (u16, u32);
  type ManagedBuf = Vec<u8>;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<UnboundToken> {
    let tag = self.log.open_cnt.get() + 1;
    self.log.open_cnt.set(tag);
    Ok(UnboundToken {
      domain,
      ty,
      reuse_addr: cfg.reuse_addr,
      tag,
    })
  }

  fn sock_adopt(&self, unbound: UnboundToken) -> IoResult<SockHandle> {
    self.log.adopt_domain.set(Some(unbound.domain));
    Ok(SockHandle { tag: unbound.tag })
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<(u16, u32)> {
    Ok((buf_cap, buf_len))
  }

  // The trait declares `impl Future + use<'a, Self>`; an impl may still spell
  // the body as `async fn`, which captures exactly that set.
  async fn sock_close(&self, sock: SockHandle) -> IoResult<()> {
    self.log.close_cnt.set(self.log.close_cnt.get() + 1);
    self.log.close_tag.set(sock.tag);
    Ok(())
  }
}

#[cfg(feature = "std")]
impl NetStdDriver for MockDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<SockHandle> {
    Ok(SockHandle {
      tag: u32::from(sock.local_addr()?.port()),
    })
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<SockHandle> {
    Ok(SockHandle {
      tag: u32::from(sock.local_addr()?.port()),
    })
  }
}

/// Loopback address on `port`, used by every mock that has to report one.
fn mock_addr(port: u16) -> SocketAddr {
  SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
}

/// Opaque file handle minted by the mock driver.
struct MockFile;

impl TcpDriver for MockDriver {
  fn tcp_bind(&self, _sock: &SockHandle, _addr: SocketAddr) -> IoResult<()> {
    Ok(())
  }

  fn tcp_listen(&self, _sock: &SockHandle, _backlog: i32) -> IoResult<()> {
    Ok(())
  }

  fn tcp_local_addr(&self, _sock: &SockHandle) -> IoResult<SocketAddr> {
    Ok(mock_addr(9_500))
  }

  fn tcp_peer_addr(&self, _sock: &SockHandle) -> IoResult<SocketAddr> {
    Ok(mock_addr(9_501))
  }

  fn tcp_set_nodelay(&self, _sock: &SockHandle, _nodelay: bool) -> IoResult<()> {
    Ok(())
  }

  async fn tcp_accept_unbound(
    &self,
    _listener: &SockHandle,
  ) -> IoResult<(UnboundToken, SocketAddr)> {
    let unbound = UnboundToken {
      domain: Domain::V4,
      ty: SockType::Stream,
      reuse_addr: false,
      tag: 0,
    };
    Ok((unbound, mock_addr(9_502)))
  }

  async fn tcp_connect(&self, _sock: &SockHandle, _addr: SocketAddr) -> IoResult<()> {
    Ok(())
  }

  async fn tcp_connect_with<B: IoBuf>(
    &self,
    _sock: &SockHandle,
    _addr: SocketAddr,
    buf: B,
  ) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn tcp_recv<B: IoBufMut>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    (Ok(0), buf)
  }

  async fn tcp_recv_managed(&self, _sock: &SockHandle, pool: &(u16, u32)) -> IoResult<Vec<u8>> {
    let cap = usize::try_from(pool.1).unwrap_or(0);
    Ok(vec![0u8; cap])
  }

  async fn tcp_recv_vec<B: IoVecBufMut>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    (Ok(0), buf)
  }

  async fn tcp_send<B: IoBuf>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn tcp_send_zc<B: IoBuf>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn tcp_send_vec<B: IoVecBuf>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    let len = buf.total_len();
    (Ok(len), buf)
  }

  async fn tcp_shutdown(&self, _sock: &SockHandle, _how: Shutdown) -> IoResult<()> {
    Ok(())
  }
}

impl UdpDriver for MockDriver {
  fn udp_bind(&self, _sock: &SockHandle, _addr: SocketAddr) -> IoResult<()> {
    Ok(())
  }

  fn udp_connect(&self, _sock: &SockHandle, _addr: SocketAddr) -> IoResult<()> {
    Ok(())
  }

  fn udp_local_addr(&self, _sock: &SockHandle) -> IoResult<SocketAddr> {
    Ok(mock_addr(9_600))
  }

  fn set_gro(&self, _sock: &SockHandle, _enabled: bool) -> IoResult<()> {
    Ok(())
  }

  fn gso_max_seg(&self, _sock: &SockHandle) -> u16 {
    64
  }

  fn set_tos_ecn(&self, _sock: &SockHandle, _tos: u8) -> IoResult<()> {
    Ok(())
  }

  async fn udp_recv_from<B: IoBufMut>(
    &self,
    _sock: &SockHandle,
    buf: B,
  ) -> BufResult<(usize, SocketAddr), B> {
    (Ok((0, mock_addr(9_601))), buf)
  }

  async fn udp_recv_connected<B: IoBufMut>(
    &self,
    _sock: &SockHandle,
    buf: B,
  ) -> BufResult<usize, B> {
    (Ok(0), buf)
  }

  async fn udp_send_to<B: IoBuf>(
    &self,
    _sock: &SockHandle,
    buf: B,
    _addr: SocketAddr,
  ) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn udp_recv_batch<B: UdpBatchMut>(
    &self,
    _sock: &SockHandle,
    batch: B,
  ) -> BufResult<usize, B> {
    (Ok(0), batch)
  }

  async fn udp_send_batch<B: UdpBatch>(&self, _sock: &SockHandle, batch: B) -> BufResult<usize, B> {
    let len = batch.batch_len();
    (Ok(len), batch)
  }

  async fn udp_send_gso<B: IoBuf>(
    &self,
    _sock: &SockHandle,
    buf: B,
    _addr: SocketAddr,
    _seg_size: u16,
  ) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  fn try_recv_from(
    &self,
    _sock: &SockHandle,
    _buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    None
  }

  fn try_recv_connected(&self, _sock: &SockHandle, _buf: &mut [u8]) -> Option<IoResult<usize>> {
    None
  }

  fn try_send_to(
    &self,
    _sock: &SockHandle,
    buf: &[u8],
    _addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    Some(Ok(buf.len()))
  }

  fn try_recv_batch(
    &self,
    _sock: &SockHandle,
    _buf_li: &mut [&mut [u8]],
    _meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    None
  }

  fn try_send_batch(
    &self,
    _sock: &SockHandle,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    self.log.pkt_cnt.set(pkt_li.len());
    let sent = if addr_li.len() == 1 {
      self.log.broadcast_cnt.set(self.log.broadcast_cnt.get() + 1);
      pkt_li.len()
    } else {
      self
        .log
        .per_packet_cnt
        .set(self.log.per_packet_cnt.get() + 1);
      pkt_li.len().min(addr_li.len())
    };
    Some(Ok(sent))
  }

  fn try_send_gso(
    &self,
    _sock: &SockHandle,
    seg_li: &[&[u8]],
    _addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    self.log.gso_seg.set(Some(seg_size));
    self.log.gso_pkt_cnt.set(seg_li.len());
    Some(Ok(seg_li.iter().map(|seg| seg.len()).sum()))
  }
}

impl UdsDriver for MockDriver {
  fn uds_bind(&self, _path: PathView<'_>) -> IoResult<SockHandle> {
    Ok(SockHandle { tag: 0 })
  }

  fn uds_listen(&self, _sock: &SockHandle, _backlog: i32) -> IoResult<()> {
    Ok(())
  }

  async fn uds_accept_unbound(&self, _listener: &SockHandle) -> IoResult<UnboundToken> {
    Ok(UnboundToken {
      domain: Domain::V4,
      ty: SockType::Stream,
      reuse_addr: false,
      tag: 0,
    })
  }

  async fn uds_connect(&self, _path: PathView<'_>) -> IoResult<SockHandle> {
    Ok(SockHandle { tag: 0 })
  }

  async fn uds_recv<B: IoBufMut>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    (Ok(0), buf)
  }

  async fn uds_send<B: IoBuf>(&self, _sock: &SockHandle, buf: B) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn uds_shutdown(&self, _sock: &SockHandle, _how: Shutdown) -> IoResult<()> {
    Ok(())
  }
}

impl FsDriver for MockDriver {
  type File = MockFile;

  async fn file_open(&self, _path: PathView<'_>, _opt: OpenOpt) -> IoResult<MockFile> {
    Ok(MockFile)
  }

  async fn file_read_at<B: IoBufMut>(
    &self,
    _file: &MockFile,
    buf: B,
    _off: u64,
  ) -> BufResult<usize, B> {
    (Ok(0), buf)
  }

  async fn file_write_at<B: IoBuf>(
    &self,
    _file: &MockFile,
    buf: B,
    _off: u64,
  ) -> BufResult<usize, B> {
    let len = buf.buf_len();
    (Ok(len), buf)
  }

  async fn file_sync(&self, _file: &MockFile, _mode: SyncMode) -> IoResult<()> {
    Ok(())
  }

  async fn file_set_len(&self, _file: &MockFile, _len: u64) -> IoResult<()> {
    Ok(())
  }

  async fn file_alloc(&self, _file: &MockFile, _off: u64, _len: u64) -> IoResult<()> {
    Ok(())
  }

  async fn file_advise(
    &self,
    _file: &MockFile,
    _off: u64,
    _len: u64,
    _mode: Advise,
  ) -> IoResult<()> {
    Ok(())
  }

  async fn file_stat(&self, _file: &MockFile) -> IoResult<FileStat> {
    Ok(FileStat {
      size: 0,
      is_file: true,
      is_dir: false,
      mtime_ns: 0,
      birthtime_ns: None,
      atime_ns: 0,
      ctime_ns: 0,
      ino: 1,
      mode: 0o100644,
      nlink: 1,
    })
  }

  async fn file_close(&self, _file: MockFile) -> IoResult<()> {
    Ok(())
  }

  async fn fs_stat(&self, _path: PathView<'_>) -> IoResult<FileStat> {
    Ok(FileStat {
      size: 0,
      is_file: false,
      is_dir: true,
      mtime_ns: 0,
      birthtime_ns: None,
      atime_ns: 0,
      ctime_ns: 0,
      ino: 2,
      mode: 0o040755,
      nlink: 2,
    })
  }

  async fn fs_mkdir(&self, _path: PathView<'_>) -> IoResult<()> {
    Ok(())
  }

  async fn fs_mkdir_all(&self, _path: PathView<'_>) -> IoResult<()> {
    Ok(())
  }

  async fn fs_unlink(&self, _path: PathView<'_>) -> IoResult<()> {
    Ok(())
  }

  async fn fs_rmdir(&self, _path: PathView<'_>) -> IoResult<()> {
    Ok(())
  }

  async fn fs_rename(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    self.log.rename_src_len.set(src.len());
    self.log.rename_dst_len.set(dst.len());
    Ok(())
  }

  async fn fs_sync_dir(&self, _path: PathView<'_>) -> IoResult<()> {
    Ok(())
  }

  async fn fs_read_dir(&self, _path: PathView<'_>) -> IoResult<Vec<DirEntry>> {
    Ok(vec![DirEntry {
      name: PathOwned::from("seg-0001.log"),
      is_file: true,
      is_dir: false,
    }])
  }
}

impl SendFileDriver for MockDriver {
  async fn send_file_raw(
    &self,
    _file: &MockFile,
    _sock: &SockHandle,
    _off: u64,
    len: u64,
  ) -> IoResult<u64> {
    self.log.send_file_len.set(len);
    Ok(len)
  }
}

/// Socket wrapper that hands out its driver beside the handle.
struct MockSockHandle {
  /// Driver that owns the handle.
  driver: Rc<MockDriver>,
  /// Wrapped socket handle.
  sock: SockHandle,
}

impl AsDriverSock<MockDriver> for MockSockHandle {
  fn driver(&self) -> &Rc<MockDriver> {
    &self.driver
  }

  fn driver_sock(&self) -> &SockHandle {
    &self.sock
  }
}

impl AsKtlsFd for MockSockHandle {}

/// Wrapper that overrides both offload hooks, so forwarding is observable.
struct MockKtlsFd {
  /// Descriptor the wrapper reports.
  fd: i32,
  /// Number of install calls that reached the wrapper.
  install_cnt: Cell<u32>,
}

impl AsKtlsFd for MockKtlsFd {
  fn ktls_raw_fd(&self) -> Option<i32> {
    Some(self.fd)
  }

  fn install_ktls(&self, _tx: &KtlsKey, _rx: &KtlsKey) -> IoResult<()> {
    self.install_cnt.set(self.install_cnt.get() + 1);
    Ok(())
  }
}

/// File wrapper that hands out its driver beside the handle.
struct MockFileHandle {
  /// Driver that owns the handle.
  driver: Rc<MockDriver>,
  /// Wrapped file handle.
  file: MockFile,
}

impl AsDriverFile<MockDriver> for MockFileHandle {
  fn driver(&self) -> &Rc<MockDriver> {
    &self.driver
  }

  fn driver_file(&self) -> &MockFile {
    &self.file
  }
}

/// Topology the driver contract never consults beyond the probe.
struct MockTopo;

impl Topology for MockTopo {
  fn probe() -> IoResult<Self> {
    Ok(Self)
  }

  fn allowed_cpu_li(&self) -> &[CpuInfo] {
    &[]
  }

  fn pin_current(_cpu: &CpuInfo) -> IoResult<()> {
    Ok(())
  }

  fn pin_verify(_cpu: u16) -> bool {
    false
  }
}

/// Backend whose driver, wake channel and counters all belong to one thread.
struct MockPlatform;

impl Platform for MockPlatform {
  type Topo = MockTopo;
  type Wake = MockWake;
  type Driver = MockDriver;

  fn probe_topo() -> IoResult<MockTopo> {
    MockTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<(Rc<MockDriver>, MockWake)> {
    let log = Rc::new(MockLog {
      cfg: Cell::new(Some(*cfg)),
      ..MockLog::default()
    });
    let (tx, wake_rx) = mpsc::channel();
    let wake = MockWake { tx: tx.clone() };
    let driver = MockDriver {
      log,
      wake: MockWake { tx },
      wake_rx,
    };
    Ok((Rc::new(driver), wake))
  }
}

/// Static proof that the unbound handle crosses a thread by plain move.
const _: fn() = || {
  fn require_send<T: Send>() {}
  require_send::<<MockDriver as NetDriver>::UnboundSock>();
};

#[test]
fn driver_cfg_builder_round_trip() {
  let cfg = DriverCfg::new();
  assert_eq!(cfg, DriverCfg::default());
  assert_eq!(cfg.sq_cap, 256);
  assert_eq!(cfg.cq_mult, 2);
  assert_eq!(cfg.fixed_fd_cap, 0);
  assert!(cfg.submit_all);

  let full = cfg
    .with_sq_cap(4096)
    .with_cq_mult(8)
    .with_fixed_fd_cap(1024)
    .with_submit_all(false);
  assert_eq!(full.sq_cap, 4096);
  assert_eq!(full.cq_mult, 8);
  assert_eq!(full.fixed_fd_cap, 1024);
  assert!(!full.submit_all);
  // Builders take `self` by value, so the original keeps its defaults.
  assert_eq!(cfg, DriverCfg::new());
}

#[test]
fn sock_cfg_builder_round_trip() {
  let cfg = SockCfg::new();
  assert_eq!(cfg, SockCfg::default());
  assert!(!cfg.reuse_addr);
  assert!(!cfg.reuse_port);
  assert!(!cfg.nodelay);
  assert_eq!(cfg.snd_buf, None);
  assert_eq!(cfg.rcv_buf, None);
  assert_eq!(cfg.v6_only, None);

  let full = cfg
    .with_reuse_addr(true)
    .with_reuse_port(true)
    .with_nodelay(true)
    .with_snd_buf(Some(65_536))
    .with_rcv_buf(Some(131_072))
    .with_v6_only(Some(false));
  assert!(full.reuse_addr);
  assert!(full.reuse_port);
  assert!(full.nodelay);
  assert_eq!(full.snd_buf, Some(65_536));
  assert_eq!(full.rcv_buf, Some(131_072));
  assert_eq!(full.v6_only, Some(false));
  assert_eq!(cfg, SockCfg::new());
}

#[test]
fn domain_from_addr_matches_family() {
  let v4 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 80);
  let v6 = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 443);
  assert_eq!(Domain::from_addr(v4), Domain::V4);
  assert_eq!(Domain::from_addr(v6), Domain::V6);
}

#[test]
fn new_driver_hands_out_wake_and_cfg() {
  let cfg = DriverCfg::new()
    .with_sq_cap(512)
    .with_cq_mult(4)
    .with_fixed_fd_cap(8)
    .with_submit_all(false);
  let (driver, wake) = MockPlatform::new_driver(&cfg).unwrap();
  assert_eq!(driver.log.cfg.get(), Some(cfg));
  assert_eq!(Rc::strong_count(&driver), 1);
  assert!(
    MockPlatform::probe_topo()
      .unwrap()
      .allowed_cpu_li()
      .is_empty()
  );

  // Both the handle handed out and the one kept by the loop reach the channel.
  wake.wake().unwrap();
  driver.local_wake().wake().unwrap();
  assert_eq!(driver.wake_rx.try_iter().count(), 2);

  assert_eq!(driver.flush_submit().unwrap(), 1);
  assert_eq!(
    driver.submit_wait(Some(Duration::from_millis(5))).unwrap(),
    0
  );
  assert_eq!(driver.log.flush_cnt.get(), 1);
  assert_eq!(driver.log.wait_cnt.get(), 1);
  assert_eq!(
    driver.log.wait_timeout.get(),
    Some(Duration::from_millis(5))
  );
}

#[test]
fn reclaim_idle_default_keeps_log_quiet() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  // The trait default must not reach any backend method, so no counter moves.
  driver.reclaim_idle();
  assert_eq!(driver.log.flush_cnt.get(), 0);
  assert_eq!(driver.log.wait_cnt.get(), 0);
  assert_eq!(driver.log.open_cnt.get(), 0);
  assert_eq!(driver.log.close_cnt.get(), 0);
}

#[test]
fn unbound_sock_crosses_thread_before_adopt() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let cfg = SockCfg::new()
    .with_reuse_addr(true)
    .with_reuse_port(true)
    .with_nodelay(true)
    .with_snd_buf(Some(65_536))
    .with_rcv_buf(Some(131_072))
    .with_v6_only(Some(true));
  let token = driver.sock_open(Domain::V6, SockType::Dgram, &cfg).unwrap();
  assert_eq!(token.domain, Domain::V6);
  assert_eq!(token.ty, SockType::Dgram);
  assert!(token.reuse_addr);

  // The driver stays on this thread; only the plain-data handle crosses.
  let token = thread::spawn(move || token).join().unwrap();
  assert_eq!(driver.log.adopt_domain.get(), None);
  let sock = driver.sock_adopt(token).unwrap();
  assert_eq!(sock.tag, 1);
  assert_eq!(driver.log.adopt_domain.get(), Some(Domain::V6));
  assert_eq!(driver.buf_pool_new(32, 4096).unwrap(), (32, 4096));
}

#[test]
fn sock_close_polls_ready_without_send() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let token = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .unwrap();
  let sock = driver.sock_adopt(token).unwrap();
  let tag = sock.tag;

  // `MockDriver` is `!Send`, so this future is `!Send` too: the call only
  // compiles because the trait method imposes no `Send` bound.
  let mut close = pin!(driver.sock_close(sock));
  let mut cx = Context::from_waker(Waker::noop());
  let out = match close.as_mut().poll(&mut cx) {
    Poll::Ready(out) => out,
    Poll::Pending => panic!("the mock close must complete at once"),
  };
  out.unwrap();
  assert_eq!(driver.log.close_cnt.get(), 1);
  assert_eq!(driver.log.close_tag.get(), tag);
}

/// Exercise the standard conversions without relying on backend-specific methods.
#[cfg(all(feature = "std", not(miri)))]
fn adopt_std_sock<D: NetStdDriver>(
  driver: &D,
  tcp: TcpStream,
  udp: UdpSocket,
) -> IoResult<[D::Sock; 2]> {
  Ok([
    driver.sock_from_std_tcp(tcp)?,
    driver.sock_from_std_udp(udp)?,
  ])
}

#[cfg(all(feature = "std", not(miri)))]
#[test]
fn std_sock_conversion_adopts_loopback() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();

  let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).unwrap();
  let _peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
  let (accepted, _) = listener.accept().unwrap();
  let tcp_port = u32::from(accepted.local_addr().unwrap().port());

  let udp = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).unwrap();
  let udp_port = u32::from(udp.local_addr().unwrap().port());
  let [tcp_sock, udp_sock] = adopt_std_sock(driver.as_ref(), accepted, udp).unwrap();
  assert_eq!(tcp_sock.tag, tcp_port);
  assert_eq!(udp_sock.tag, udp_port);
}

/// Transfers one file range to a socket through the two bridge traits.
///
/// The helper names neither the driver nor either wrapper, so it proves that a
/// protocol package can compose `SendFileDriver`, `AsDriverFile` and
/// `AsDriverSock` with zero knowledge of the concrete backend. The driver pointer
/// guard rejects a file and a socket that belong to different loops.
async fn send_file<D, F, S>(file: &F, sock: &S, off: u64, len: u64) -> IoResult<u64>
where
  D: SendFileDriver,
  F: AsDriverFile<D>,
  S: AsDriverSock<D>,
{
  let driver = file.driver();
  assert!(
    Rc::ptr_eq(driver, sock.driver()),
    "a file and a socket must share one driver"
  );
  driver
    .send_file_raw(file.driver_file(), sock.driver_sock(), off, len)
    .await
}

/// Key material with distinct marker bytes, so a leak shows up in formatting.
fn ktls_key() -> KtlsKey {
  KtlsKey {
    version: KtlsVersion::Tls13,
    cipher: KtlsCipher::Aes256Gcm,
    key: [0xAB; 32],
    iv: [0xCD; 12],
    salt: [0xEF; 4],
    seq: 7,
  }
}

/// Renames from a long-lived source onto a path local to this function.
///
/// The destination cannot outlive `this` call, so the helper only compiles when
/// `fs_rename` keeps the source and destination lifetimes separate.
fn rename_with_short_dst<D: FsDriver>(driver: &D, src: PathView<'_>) -> IoResult<()> {
  let dst = PathView::new(b"dst-seg");
  block_on_once(driver.fs_rename(src, dst))
}

#[test]
fn send_file_bridge_checks_driver_pointer() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = MockSockHandle {
    driver: Rc::clone(&driver),
    sock: SockHandle { tag: 4 },
  };
  let file = MockFileHandle {
    driver: Rc::clone(&driver),
    file: MockFile,
  };

  let sent = block_on_once(send_file::<MockDriver, _, _>(&file, &sock, 512, 8192)).unwrap();
  assert_eq!(sent, 8192);
  assert_eq!(driver.log.send_file_len.get(), 8192);
}

#[test]
#[should_panic(expected = "must share one driver")]
fn send_file_bridge_reject_foreign_driver() {
  let (file_driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let (sock_driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = MockSockHandle {
    driver: sock_driver,
    sock: SockHandle { tag: 5 },
  };
  let file = MockFileHandle {
    driver: file_driver,
    file: MockFile,
  };
  // The guard must reject handles from two different loops instead of
  // transferring a file through a driver that never opened it.
  let _ = block_on_once(send_file::<MockDriver, _, _>(&file, &sock, 0, 1));
}

#[test]
fn as_ktls_fd_default_is_unsupported() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let handle = MockSockHandle {
    driver: Rc::clone(&driver),
    sock: SockHandle { tag: 6 },
  };
  assert_eq!(handle.ktls_raw_fd(), None);
  assert_eq!(handle.driver_sock().tag, 6);

  let tx = ktls_key();
  let rx = ktls_key();
  let err = handle.install_ktls(&tx, &rx).unwrap_err();
  assert_eq!(err.kind(), ErrorKind::Unsupported);

  // Both blanket impls forward to the wrapped handle.
  let borrowed = &handle;
  assert_eq!(AsKtlsFd::ktls_raw_fd(&borrowed), None);
  let mut owned = handle;
  let borrowed_mut = &mut owned;
  assert_eq!(AsKtlsFd::ktls_raw_fd(&borrowed_mut), None);
  assert!(AsKtlsFd::install_ktls(&borrowed_mut, &tx, &rx).is_err());
}

#[test]
fn as_ktls_fd_forward_reference() {
  let base = MockKtlsFd {
    fd: 42,
    install_cnt: Cell::new(0),
  };
  let tx = ktls_key();
  let rx = ktls_key();

  let shared = &base;
  assert_eq!(AsKtlsFd::ktls_raw_fd(&shared), Some(42));
  AsKtlsFd::install_ktls(&shared, &tx, &rx).unwrap();
  assert_eq!(base.install_cnt.get(), 1);

  let mut owned = base;
  let exclusive = &mut owned;
  assert_eq!(AsKtlsFd::ktls_raw_fd(&exclusive), Some(42));
  AsKtlsFd::install_ktls(&exclusive, &tx, &rx).unwrap();
  assert_eq!(owned.install_cnt.get(), 2);
}

#[test]
fn ktls_key_debug_redact_secret() {
  let text = format!("{:?}", ktls_key());
  assert!(text.contains("version: Tls13"));
  assert!(text.contains("cipher: Aes256Gcm"));
  assert!(text.contains("seq: 7"));
  assert_eq!(text.matches("[redacted]").count(), 3);
  // Decimal renderings of the marker bytes must never reach the output.
  assert!(!text.contains("171"));
  assert!(!text.contains("205"));
  assert!(!text.contains("239"));
}

#[test]
fn ktls_key_secret_slice_len_follows_cipher() {
  let key = ktls_key();
  assert_eq!(key.key_slice(), &[0xAB; 32]);
  assert_eq!(key.iv_slice(), &[0xCD; 8]);

  let aes128 = KtlsKey {
    cipher: KtlsCipher::Aes128Gcm,
    ..ktls_key()
  };
  assert_eq!(aes128.key_slice(), &[0xAB; 16]);
  assert_eq!(aes128.iv_slice(), &[0xCD; 8]);

  let chacha = KtlsKey {
    cipher: KtlsCipher::Chacha20Poly1305,
    ..ktls_key()
  };
  assert_eq!(chacha.key_slice(), &[0xAB; 32]);
  assert_eq!(chacha.iv_slice(), &[0xCD; 12]);
}

/// Reads `len` bytes starting at `offset` in a dropped-but-still-allocated
/// object and reports whether every one of them is zero.
///
/// No reference (`&KtlsKey` or `&[u8]`) is ever formed over the slot, so the
/// inspection stays sound after [`ptr::drop_in_place`].
///
/// # Safety
///
/// `base` must point to a live allocation of at least `offset + len` bytes,
/// the bytes in that range must be initialized, and no reference into the
/// allocation may exist for the duration of the call.
unsafe fn is_zero_field(base: *const u8, offset: usize, len: usize) -> bool {
  (0..len).all(|idx| {
    // SAFETY: the caller guarantees `offset + len` initialized bytes start at
    // `base`, so `offset + idx` stays in bounds for every `idx < len`; `read`
    // copies one `u8` without creating a reference.
    unsafe { base.add(offset + idx).read() == 0 }
  })
}

#[test]
fn ktls_key_drop_wipe() {
  let mut slot = MaybeUninit::new(ktls_key());
  // Run the destructor in place, then inspect the stack slot it just cleared.
  // The slot stays allocated until this function returns, and no reference is
  // formed over it afterwards, so the observation is sound and Miri validates
  // every volatile write of the wipe.
  let base = slot.as_mut_ptr();
  // SAFETY: `slot` holds an initialized `KtlsKey` and its destructor runs
  // exactly once here; `MaybeUninit` suppresses any second drop when the scope
  // ends.
  unsafe { ptr::drop_in_place(base) };
  let base = base.cast::<u8>();
  // SAFETY: `base` covers the whole, still allocated `KtlsKey`; the destructor
  // wiped the three secret arrays to zero, leaving those bytes initialized, and
  // `offset_of!` keeps every read inside the object.
  unsafe {
    assert!(is_zero_field(base, offset_of!(KtlsKey, key), 32));
    assert!(is_zero_field(base, offset_of!(KtlsKey, iv), 12));
    assert!(is_zero_field(base, offset_of!(KtlsKey, salt), 4));
  }
}

#[test]
fn open_opt_default_and_builder() {
  let opt = OpenOpt::new();
  assert_eq!(opt, OpenOpt::default());
  assert_eq!(opt.mode, 0o666);
  assert!(!opt.read);
  assert!(!opt.write);
  assert!(!opt.create);
  assert!(!opt.create_new);
  assert!(!opt.truncate);
  assert!(!opt.append);
  assert!(!opt.direct);
  assert!(!opt.no_cache);

  let full = opt
    .with_read(true)
    .with_write(true)
    .with_create(true)
    .with_create_new(true)
    .with_truncate(true)
    .with_append(true)
    .with_direct(true)
    .with_no_cache(true)
    .with_mode(0o600);
  assert!(full.read);
  assert!(full.write);
  assert!(full.create);
  assert!(full.create_new);
  assert!(full.truncate);
  assert!(full.append);
  assert!(full.direct);
  assert!(full.no_cache);
  assert_eq!(full.mode, 0o600);
  // Builders take `self` by value, so the original keeps its defaults.
  assert_eq!(opt, OpenOpt::new());
}

#[test]
fn fs_rename_accept_distinct_path_lifetime() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let src = PathView::new(b"src-seg");
  rename_with_short_dst(driver.as_ref(), src).unwrap();
  assert_eq!(driver.log.rename_src_len.get(), src.len());
  assert_eq!(
    driver.log.rename_dst_len.get(),
    PathView::new(b"dst-seg").len()
  );
}

#[test]
fn dir_entry_name_str() {
  let entry = DirEntry {
    name: PathOwned::from("seg-0001.log"),
    is_file: true,
    is_dir: false,
  };
  assert_eq!(entry.name_str(), Some("seg-0001.log"));
  assert!(entry.is_file);
  assert!(!entry.is_dir);

  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let entry_li = block_on_once(driver.fs_read_dir(PathView::new(b"data"))).unwrap();
  let first = entry_li.first().unwrap();
  assert_eq!(first.name_str(), Some("seg-0001.log"));
  assert!(first.is_file);
}

#[test]
fn try_send_batch_broadcast_single_addr() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = SockHandle { tag: 9 };
  let pkt_li: [&[u8]; 3] = [b"a", b"bb", b"ccc"];
  let out = driver.try_send_batch(&sock, &pkt_li, &[mock_addr(7_000)]);
  assert!(matches!(out, Some(Ok(3))));
  assert_eq!(driver.log.broadcast_cnt.get(), 1);
  assert_eq!(driver.log.per_packet_cnt.get(), 0);
  assert_eq!(driver.log.pkt_cnt.get(), 3);
}

#[test]
fn try_send_batch_per_packet_addr() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = SockHandle { tag: 10 };
  let pkt_li: [&[u8]; 2] = [b"x", b"yy"];
  let addr_li = [mock_addr(7_000), mock_addr(7_001)];
  let out = driver.try_send_batch(&sock, &pkt_li, &addr_li);
  assert!(matches!(out, Some(Ok(2))));
  assert_eq!(driver.log.broadcast_cnt.get(), 0);
  assert_eq!(driver.log.per_packet_cnt.get(), 1);
  assert_eq!(driver.log.pkt_cnt.get(), 2);
}

#[test]
fn try_send_gso_single_call() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = SockHandle { tag: 12 };
  let seg_li: [&[u8]; 2] = [b"hello", b"world"];
  let out = driver.try_send_gso(&sock, &seg_li, mock_addr(7_001), 1_200);
  // The count is payload bytes, matching the single-datagram send contract.
  assert!(matches!(out, Some(Ok(10))));
  assert_eq!(driver.log.gso_seg.get(), Some(1_200));
  assert_eq!(driver.log.gso_pkt_cnt.get(), 2);
}

#[test]
fn try_send_batch_empty_and_truncated() {
  let (driver, _) = MockPlatform::new_driver(&DriverCfg::new()).unwrap();
  let sock = SockHandle { tag: 11 };
  let pkt_li: [&[u8]; 3] = [b"a", b"bb", b"ccc"];

  // No destination at all: nothing is sent and the count is zero.
  let out = driver.try_send_batch(&sock, &pkt_li, &[]);
  assert!(matches!(out, Some(Ok(0))));

  // Fewer addresses than packets: only the paired prefix is sent.
  let addr_li = [mock_addr(7_000), mock_addr(7_001)];
  let out = driver.try_send_batch(&sock, &pkt_li, &addr_li);
  assert!(matches!(out, Some(Ok(2))));
}
