//! Contract coverage of the deterministic mock backend: topology, wake handles,
//! the event loop, clocks, sockets, datagrams, local streams and files.
//!
//! Every future is driven by the shared single-thread loop, which alternates
//! one poll with one `tick` until the operation completes. No executor crate is
//! needed, and the whole suite still runs unchanged under Miri's Tree Borrows
//! checker; the thread-crossing cases use plain `std::thread` only to prove the
//! wake-handle and unbound-handle contracts.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to prove the mock wake and unbound-handle contracts"
)]

#[cfg(not(miri))]
use std::net::TcpListener;
use std::{
  future::Future,
  io::ErrorKind,
  net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket},
  path::Path,
  pin::pin,
  task::Poll,
  thread,
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockSock, MockTopo, is_enobufs};
use hio_trait::{
  Advise, Cap, Clock, CoreId, CoreKind, CpuInfo, Domain, DriverCfg, ErrorKind as HioTraitErrorKind,
  FsDriver, FsExtDriver, IntoPathView, IoBuf, IoBufMut, IoDriver, IoResult, IoSliceMutRaw,
  IoSliceRaw, NetDriver, NetExtDriver, NetStdDriver, NumaId, OpenOpt, Placement, Platform,
  ReactorKind, RemoteWake, SendFileDriver, SetLen, Shutdown, SignalDriver, SignalSet, SockCfg,
  SockType, SyncMode, TcpDriver, Topology, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta, UdsDriver,
};

use super::{block_on, poll_once};

/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;

/// Port requested from the in-memory fabric when the caller lets it choose.
const PORT_ANY: u16 = 0;

/// Length reported by a poll that must already be ready.
fn ready_len<B>(poll: Poll<(IoResult<usize>, B)>) -> usize {
  match poll {
    Poll::Ready((res, _buf)) => res.expect("operation result"),
    Poll::Pending => unreachable!("buffered future completed before the poll"),
  }
}

/// Loopback address at `port`.
fn loopback(port: u16) -> SocketAddr {
  SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}

/// Genuine loopback stream whose adoption the mock must reject.
///
/// The mock refuses every standard stream before touching it, so the stub only
/// has to be a live socket that can be closed safely.
#[cfg(not(miri))]
fn std_tcp_stub() -> TcpStream {
  let listener = TcpListener::bind(loopback(PORT_ANY)).expect("bind stub listener");
  let addr = listener.local_addr().expect("stub listener address");
  TcpStream::connect(addr).expect("connect stub stream")
}

/// Stream cloned from standard input, used when the host cannot open a socket.
///
/// Miri refuses the socket syscall, so the stub hands over a duplicated
/// descriptor instead; the mock still rejects it before touching anything.
#[cfg(miri)]
fn std_tcp_stub() -> TcpStream {
  use std::{io::stdin, os::fd::AsFd};
  let owned = stdin()
    .as_fd()
    .try_clone_to_owned()
    .expect("duplicate standard input");
  TcpStream::from(owned)
}

/// Genuine loopback datagram socket whose adoption the mock must reject.
#[cfg(not(miri))]
fn std_udp_stub() -> UdpSocket {
  UdpSocket::bind(loopback(PORT_ANY)).expect("bind stub datagram socket")
}

/// Datagram socket cloned from standard input, used when the host cannot open
/// a socket.
#[cfg(miri)]
fn std_udp_stub() -> UdpSocket {
  use std::{io::stdin, os::fd::AsFd};
  let owned = stdin()
    .as_fd()
    .try_clone_to_owned()
    .expect("duplicate standard input");
  UdpSocket::from(owned)
}

/// Opens one unbound handle and adopts it on `driver`.
fn open_sock(driver: &MockDriver, ty: SockType) -> MockSock {
  let unbound = driver
    .sock_open(Domain::V4, ty, &SockCfg::new())
    .expect("open unbound socket");
  driver.sock_adopt(unbound).expect("adopt socket")
}

/// Builds a bound and listening TCP endpoint on a kernel-chosen port.
fn tcp_listener(driver: &MockDriver) -> (MockSock, SocketAddr) {
  let sock = open_sock(driver, SockType::Stream);
  driver
    .tcp_bind(&sock, loopback(PORT_ANY))
    .expect("bind listener");
  driver.tcp_listen(&sock, 16).expect("listen");
  let addr = driver.tcp_local_addr(&sock).expect("listener address");
  (sock, addr)
}

/// Builds a bound datagram endpoint on a kernel-chosen port.
fn udp_endpoint(driver: &MockDriver) -> (MockSock, SocketAddr) {
  let sock = open_sock(driver, SockType::Dgram);
  driver
    .udp_bind(&sock, loopback(PORT_ANY))
    .expect("bind datagram socket");
  let addr = driver.udp_local_addr(&sock).expect("datagram address");
  (sock, addr)
}

/// Maps a selected CPU list to its identifiers.
fn id_li(cpu_li: &[CpuInfo]) -> Vec<u16> {
  cpu_li.iter().map(|cpu| cpu.id).collect()
}

#[test]
fn topo_probe_layout() {
  let topo = MockPlatform::probe_topo().expect("probe topology");
  let cpu_li = topo.allowed_cpu_li();
  assert_eq!(cpu_li.len(), 12);

  for numa in [NumaId(0), NumaId(1)] {
    let node_li: Vec<&CpuInfo> = cpu_li.iter().filter(|cpu| cpu.numa == numa).collect();
    assert_eq!(node_li.len(), 6);
    let perf_li: Vec<&CpuInfo> = node_li
      .iter()
      .copied()
      .filter(|cpu| cpu.kind == CoreKind::Perf)
      .collect();
    let eff_li: Vec<&CpuInfo> = node_li
      .iter()
      .copied()
      .filter(|cpu| cpu.kind == CoreKind::Eff)
      .collect();
    assert_eq!(perf_li.len(), 4);
    assert_eq!(eff_li.len(), 2);

    let mut group_li: Vec<u16> = perf_li.iter().map(|cpu| cpu.smt_group).collect();
    group_li.sort_unstable();
    group_li.dedup();
    assert_eq!(group_li.len(), 2);
    for group in group_li {
      let sibling_cnt = perf_li.iter().filter(|cpu| cpu.smt_group == group).count();
      assert_eq!(sibling_cnt, 2);
    }
  }

  let mut seen_li = id_li(cpu_li);
  seen_li.sort_unstable();
  seen_li.dedup();
  assert_eq!(seen_li.len(), 12);
}

#[test]
fn topo_select_core_placement() {
  let topo = MockTopo::new();
  assert_eq!(
    id_li(&topo.select_core_li(12, Placement::PerfCoreFirst)),
    [0, 2, 6, 8, 4, 5, 10, 11, 1, 3, 7, 9]
  );
  assert_eq!(
    id_li(&topo.select_core_li(12, Placement::Auto)),
    [0, 2, 4, 5, 6, 8, 10, 11, 1, 3, 7, 9]
  );
  assert_eq!(
    id_li(&topo.select_core_li(4, Placement::PerfCoreFirst)),
    [0, 2, 6, 8]
  );

  let request = Placement::PinList(vec![5, 5, 99, 0, 1, 5]);
  assert_eq!(id_li(&topo.select_core_li(3, request.clone())), [5, 0, 1]);
  assert_eq!(id_li(&topo.select_core_li(1, request.clone())), [5]);
  assert_eq!(id_li(&topo.select_core_li(99, request)), [5, 0, 1]);

  assert!(topo.select_core_li(0, Placement::Auto).is_empty());
  let empty = MockTopo::with_cpu_li(Vec::new());
  assert!(empty.select_core_li(4, Placement::PerfCoreFirst).is_empty());
}

#[test]
fn topo_pin_roundtrip() {
  let topo = MockTopo::new();
  let first = topo.allowed_cpu_li()[0];
  let other = topo.allowed_cpu_li()[1];

  MockTopo::reset_pin();
  assert!(!MockTopo::pin_verify(first.id));
  MockTopo::pin_current(&first).expect("pin current core");
  assert!(MockTopo::pin_verify(first.id));
  assert!(!MockTopo::pin_verify(other.id));
  MockTopo::reset_pin();
  assert!(!MockTopo::pin_verify(first.id));
}

#[test]
fn wake_record_core_id() {
  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  wake.wake().expect("local wake");
  wake.wake_from_core(CoreId(3)).expect("core wake");
  let local = driver.local_wake();
  local.wake_from_core(CoreId(3)).expect("local core wake");

  assert_eq!(driver.take_wake_record(), (3, Some(CoreId(3))));
  assert_eq!(driver.take_wake_cnt(), 0);
}

#[test]
fn wake_park_cross_thread() {
  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let child_wake = wake.clone();
  let child = thread::spawn(move || {
    child_wake
      .wake_from_core(CoreId(7))
      .expect("cross-thread wake");
  });

  // An unpark stores a token even when it lands before the park, so the wait
  // below can never lose the wake-up.
  thread::park();
  child.join().expect("child thread");
  // A wake raised on another thread only unparks the owner; it records no core.
  assert_eq!(driver.take_wake_record(), (0, None));
}

#[test]
fn wake_entry_cleared_on_drop() {
  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  wake.wake().expect("first wake");
  assert_eq!(driver.take_wake_cnt(), 1);

  drop(driver);
  // The registry entry is gone, so a late wake must not resurrect it.
  wake.wake().expect("late wake");

  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("second driver");
  assert_eq!(driver.take_wake_record(), (0, None));
  wake.wake().expect("second wake");
  assert_eq!(driver.take_wake_cnt(), 1);
}

#[test]
fn driver_cfg_batch_submit() {
  let cfg = DriverCfg::new().with_submit_all(false).with_sq_cap(2);
  let (driver, _wake) = MockDriver::new(&cfg).expect("new driver");
  let (first, _second) = driver.tcp_pair().expect("tcp pair");

  let fut_a = driver.tcp_send(&first, b"a".to_vec());
  let fut_b = driver.tcp_send(&first, b"bb".to_vec());
  let fut_c = driver.tcp_send(&first, b"ccc".to_vec());

  assert_eq!(driver.flush_submit().expect("first flush"), 2);
  assert_eq!(driver.flush_submit().expect("second flush"), 1);
  assert_eq!(driver.flush_submit().expect("empty flush"), 0);
  assert_eq!(driver.now_ns(), 0);

  assert_eq!(driver.tick(), 3);
  let mut fut_a = pin!(fut_a);
  let mut fut_b = pin!(fut_b);
  let mut fut_c = pin!(fut_c);
  assert_eq!(ready_len(poll_once(fut_a.as_mut())), 1);
  assert_eq!(ready_len(poll_once(fut_b.as_mut())), 2);
  assert_eq!(ready_len(poll_once(fut_c.as_mut())), 3);

  let fut = driver.tcp_send(&first, b"dddd".to_vec());
  assert_eq!(
    driver
      .submit_wait(Some(Duration::from_millis(1)))
      .expect("submit"),
    1
  );
  assert_eq!(driver.now_ns(), 2 * NS_PER_MS);
  let mut fut = pin!(fut);
  assert_eq!(ready_len(poll_once(fut.as_mut())), 4);

  driver.reclaim_idle();
  assert_eq!(driver.live_slot_cnt(), 0);
  assert_eq!(
    driver.reclaim_idle_cnt(),
    usize::try_from(driver.chaos_stat().reclaim_page_cnt).expect("counter fits")
  );
}

#[test]
fn driver_rejects_invalid_cfg() {
  let bad_li = [
    DriverCfg::new().with_sq_cap(0),
    DriverCfg::new().with_cq_mult(0),
  ];
  for cfg in bad_li {
    let res_li = [
      MockDriver::new(&cfg).map(|_| ()),
      MockDriver::with_chaos(&cfg, ChaosCfg::default()).map(|_| ()),
      MockDriver::with_cap(&cfg, Cap::new(ReactorKind::Mock)).map(|_| ()),
    ];
    for res in res_li {
      let err = res.expect_err("invalid geometry must be rejected");
      assert_eq!(err.kind(), HioTraitErrorKind::InvalidInput);
    }
  }
  // The rejected builds leave no thread-local state behind: a valid build still
  // succeeds and reports a clean fabric.
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("valid driver after rejection");
  assert_eq!(driver.live_ep_cnt(), 0);
}

#[test]
fn clock_advance_and_tick() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  assert_eq!(driver.now_ns(), 0);
  driver.advance_clock(Duration::from_millis(7));
  assert_eq!(driver.now_ns(), 7 * NS_PER_MS);

  let mut clock = MockClock::new();
  assert_eq!(clock.now_ns(), 0);
  assert_eq!(clock.tick_cnt(), 0);
  clock.advance(Duration::from_millis(2));
  assert_eq!(clock.now_ns(), 2 * NS_PER_MS);
  clock.advance_ns(500);
  assert_eq!(clock.now_ns(), 2 * NS_PER_MS + 500);
  clock.step_tick(1_000);
  assert_eq!(clock.tick_cnt(), 1);
  assert_eq!(clock.now_ns(), 2 * NS_PER_MS + 1_500);

  let before = driver.now_ns();
  driver.submit_wait(None).expect("submit wait");
  assert_eq!(driver.now_ns(), before + NS_PER_MS);
}

#[test]
fn clock_trait_reports_driver_time() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  assert_eq!(Clock::now_ns(&driver), driver.now_ns());
  driver.advance_clock(Duration::from_millis(3));
  assert_eq!(Clock::now_ns(&driver), 3 * NS_PER_MS);
  assert_eq!(Clock::now_ns(&MockClock::new()), 0);
}

#[test]
fn sock_std_conversion_unsupported() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let err = driver
    .sock_from_std_tcp(std_tcp_stub())
    .expect_err("std TCP must be rejected");
  assert_eq!(err.kind(), ErrorKind::Unsupported);

  let err = driver
    .sock_from_std_udp(std_udp_stub())
    .expect_err("std UDP must be rejected");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

#[test]
fn sock_adopt_local_on_other_driver() {
  let (first, _wake) = MockDriver::new(&DriverCfg::new()).expect("first driver");
  let (second, _wake) = MockDriver::new(&DriverCfg::new()).expect("second driver");

  // A local handle owns no endpoint yet, so any driver may adopt it.
  let unbound = first
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open unbound");
  let sock = second
    .sock_adopt(unbound)
    .expect("local unbound adopts on another driver");
  second
    .tcp_bind(&sock, loopback(PORT_ANY))
    .expect("bind on adopting driver");
  assert_eq!(second.live_ep_cnt(), 1);
  assert_eq!(first.live_ep_cnt(), 0, "source fabric must stay empty");

  // A local handle that is never adopted owns no endpoint and drops silently.
  let idle = first
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open idle");
  drop(idle);

  let (listener, addr) = tcp_listener(&first);
  let client = open_sock(&first, SockType::Stream);
  block_on(&first, first.tcp_connect(&client, addr)).expect("connect");
  let (accepted, peer) = block_on(&first, first.tcp_accept_unbound(&listener)).expect("accept");
  assert_eq!(peer, first.tcp_local_addr(&client).expect("client address"));

  drop(accepted);
  let _ = first.tick();
  assert!(first.chaos_stat().orphan_drop_cnt > 0);
}

#[test]
fn accepted_unbound_dropped_off_thread_releases_endpoint() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (listener, addr) = tcp_listener(&driver);
  let client = open_sock(&driver, SockType::Stream);
  block_on(&driver, driver.tcp_connect(&client, addr)).expect("connect");
  let (accepted, _peer) = block_on(&driver, driver.tcp_accept_unbound(&listener)).expect("accept");
  let before = driver.chaos_stat().orphan_drop_cnt;

  // The handle is `Send`, so a plain move to another thread must still release
  // the accepted endpoint instead of leaving it in the fabric forever.
  thread::spawn(move || drop(accepted))
    .join()
    .expect("thread join");
  let _ = driver.tick();
  assert_eq!(
    driver.chaos_stat().orphan_drop_cnt,
    before + 1,
    "off-thread drop did not release the endpoint"
  );

  // The released endpoint is gone, which the peer observes as a broken pipe.
  let (res, _buf) = block_on(&driver, driver.tcp_send(&client, b"x".to_vec()));
  assert_eq!(
    res.expect_err("send to a released endpoint").kind(),
    ErrorKind::BrokenPipe
  );
}

#[test]
fn sock_adopt_local_from_other_thread() {
  let (first, _wake) = MockDriver::new(&DriverCfg::new()).expect("first driver");
  let unbound = first
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open unbound");
  thread::spawn(move || {
    let (other, _wake) = MockDriver::new(&DriverCfg::new()).expect("other driver");
    let sock = other
      .sock_adopt(unbound)
      .expect("local unbound adopts across threads");
    other
      .tcp_bind(&sock, loopback(PORT_ANY))
      .expect("bind on adopting driver");
    assert_eq!(other.live_ep_cnt(), 1);
  })
  .join()
  .expect("thread join");
  assert_eq!(first.live_ep_cnt(), 0, "source fabric must stay empty");
}

#[test]
fn sock_adopt_accepted_cross_driver_is_rejected() {
  let (first, _wake) = MockDriver::new(&DriverCfg::new()).expect("first driver");
  let (second, _wake) = MockDriver::new(&DriverCfg::new()).expect("second driver");
  let (listener, addr) = tcp_listener(&first);
  let client = open_sock(&first, SockType::Stream);
  block_on(&first, first.tcp_connect(&client, addr)).expect("connect");
  let (accepted, _peer) = block_on(&first, first.tcp_accept_unbound(&listener)).expect("accept");
  // An accepted handle carries an endpoint and pipe in the creating fabric.
  let err = second
    .sock_adopt(accepted)
    .expect_err("accepted handle stays on its driver");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

/// Complete one operation without letting its owner take the result.
fn abandon_completed(driver: &MockDriver, fut: impl Future) {
  let mut fut = pin!(fut);
  assert!(poll_once(fut.as_mut()).is_pending());
  assert_eq!(driver.tick(), 1);
}

#[test]
fn unclaimed_open_and_accept_release_their_handle() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  let path = Path::new("/unclaimed").into_path_view();
  let opt = OpenOpt::new().with_create(true).with_write(true);
  for _ in 0..3 {
    abandon_completed(&driver, driver.file_open(path, opt));
    block_on(&driver, driver.fs_unlink(path)).expect("unlink");
    assert_eq!(driver.inode_cnt(), 0);
    {
      let (listener, addr) = tcp_listener(&driver);
      let client = open_sock(&driver, SockType::Stream);
      block_on(&driver, driver.tcp_connect(&client, addr)).expect("connect");
      abandon_completed(&driver, driver.tcp_accept_unbound(&listener));
      assert_eq!(driver.live_ep_cnt(), 2);
    }
    {
      let listener = driver.uds_bind(path).expect("bind");
      driver.uds_listen(&listener, 8).expect("listen");
      let _client = block_on(&driver, driver.uds_connect(path)).expect("connect");
      abandon_completed(&driver, driver.uds_accept_unbound(&listener));
    }
    assert_eq!(driver.live_ep_cnt(), 0);
    assert_eq!(driver.live_slot_cnt(), 0);
  }
}

#[test]
fn tcp_listener_lifecycle() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (listener, addr) = tcp_listener(&driver);
  driver
    .tcp_set_nodelay(&listener, true)
    .expect("set nodelay");

  let client = open_sock(&driver, SockType::Stream);
  let (res, buf) = block_on(
    &driver,
    driver.tcp_connect_with(&client, addr, b"hello".to_vec()),
  );
  assert_eq!(res.expect("connect-with"), 5);
  assert_eq!(buf.as_slice(), b"hello");
  assert_eq!(driver.tcp_peer_addr(&client).expect("client peer"), addr);

  let (unbound, peer) = block_on(&driver, driver.tcp_accept_unbound(&listener)).expect("accept");
  assert_eq!(
    peer,
    driver.tcp_local_addr(&client).expect("client address")
  );
  let server = driver.sock_adopt(unbound).expect("adopt accepted");
  assert_eq!(
    driver.tcp_peer_addr(&server).expect("server peer"),
    driver.tcp_local_addr(&client).expect("client address")
  );

  let (res, buf) = block_on(&driver, driver.tcp_recv(&server, vec![0u8; 8]));
  assert_eq!(res.expect("recv"), 5);
  assert_eq!(&buf[..5], b"hello");
}

#[test]
fn accept_without_listen_reports_invalid_input() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let tcp = open_sock(&driver, SockType::Stream);
  driver
    .tcp_bind(&tcp, loopback(PORT_ANY))
    .expect("bind unlistened tcp socket");
  let err = block_on(&driver, driver.tcp_accept_unbound(&tcp))
    .expect_err("accept before listen completes with an error");
  assert_eq!(err.kind(), HioTraitErrorKind::InvalidInput);

  let uds = driver
    .uds_bind(Path::new("/hio_mock_uds_no_listen.sock").into_path_view())
    .expect("uds bind");
  let err = block_on(&driver, driver.uds_accept_unbound(&uds))
    .expect_err("uds accept before listen completes with an error");
  assert_eq!(err.kind(), HioTraitErrorKind::InvalidInput);
}

/// Closing a listener also releases the server endpoints still queued in its
/// backlog; otherwise their pipes stay live with no handle left to close them.
#[test]
fn listener_close_reclaims_queued_accept_backlog() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (listener, addr) = tcp_listener(&driver);
  let client_li: Vec<_> = (0..3)
    .map(|_| {
      let client = open_sock(&driver, SockType::Stream);
      block_on(&driver, driver.tcp_connect(&client, addr)).expect("connect");
      client
    })
    .collect();
  // Listener, three clients and one queued server endpoint per connection.
  assert_eq!(driver.live_ep_cnt(), 7);

  drop(listener);
  let _ = driver.tick();
  assert_eq!(
    driver.live_ep_cnt(),
    3,
    "closing the listener must only drop its backlog"
  );

  drop(client_li);
  let _ = driver.tick();
  assert_eq!(driver.live_ep_cnt(), 0);

  // The reclaimed pipes are reusable for a new listener and connection.
  let (listener, addr) = tcp_listener(&driver);
  let client = open_sock(&driver, SockType::Stream);
  block_on(&driver, driver.tcp_connect(&client, addr)).expect("reconnect");
  let (unbound, _peer) = block_on(&driver, driver.tcp_accept_unbound(&listener)).expect("accept");
  let server = driver.sock_adopt(unbound).expect("adopt accepted");
  let (res, _buf) = block_on(&driver, driver.tcp_send(&client, b"reuse".to_vec()));
  assert_eq!(res.expect("send"), 5);
  let (res, buf) = block_on(&driver, driver.tcp_recv(&server, vec![0u8; 8]));
  assert_eq!(res.expect("recv"), 5);
  assert_eq!(&buf[..5], b"reuse");
}

/// A stream write longer than the pipe takes what fits and reports the short
/// count, like a real socket, instead of parking for room that never appears.
#[test]
fn stream_write_over_pipe_cap_returns_short_counts() {
  const CAP: usize = 1024;
  let (driver, _wake) =
    MockDriver::with_chaos(&DriverCfg::new(), ChaosCfg::new(1).with_pipe_cap(CAP))
      .expect("new driver");
  let (tx, rx) = driver.tcp_pair().expect("tcp pair");
  let payload: Vec<u8> = (0..4 * CAP).map(|idx| idx as u8).collect();

  let (res, _buf) = block_on(&driver, driver.tcp_send(&tx, payload.clone()));
  assert_eq!(res.expect("short send"), CAP);
  let (res, got) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; CAP]));
  assert_eq!(res.expect("drain"), CAP);
  assert_eq!(&got[..CAP], &payload[..CAP]);

  // The scatter/gather path stops at the same high-water mark.
  let (res, _buf) = block_on(
    &driver,
    driver.tcp_send_vec(
      &tx,
      [payload[..CAP].to_vec(), payload[CAP..2 * CAP].to_vec()],
    ),
  );
  assert_eq!(res.expect("short vector send"), CAP);
  let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; CAP]));
  assert_eq!(res.expect("drain vector send"), CAP);

  let mut sent = 2 * CAP;
  while sent < payload.len() {
    let (res, _buf) = block_on(&driver, driver.tcp_send(&tx, payload[sent..].to_vec()));
    let n = res.expect("short send");
    assert!(n > 0 && n <= CAP, "short send returned {n}");
    let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; n]));
    assert_eq!(res.expect("drain"), n);
    sent += n;
  }
}

/// Send-file shares the short-write contract: it reports the bytes queued and
/// parks on the retry tick only while the pipe has no room at all.
#[test]
fn send_file_over_pipe_cap_returns_short_counts() {
  const CAP: usize = 1024;
  let (driver, _wake) =
    MockDriver::with_chaos(&DriverCfg::new(), ChaosCfg::new(2).with_pipe_cap(CAP))
      .expect("new driver");
  let (tx, rx) = driver.tcp_pair().expect("tcp pair");
  let payload: Vec<u8> = (0..4 * CAP).map(|idx| idx as u8).collect();

  let path = Path::new("/pipe-cap.bin");
  let file = block_on(
    &driver,
    driver.file_open(
      path.into_path_view(),
      OpenOpt::new()
        .with_read(true)
        .with_write(true)
        .with_create(true),
    ),
  )
  .expect("open");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, payload.clone(), 0));
  assert_eq!(res.expect("write"), payload.len());
  block_on(&driver, driver.file_close(file)).expect("close");
  let file = block_on(
    &driver,
    driver.file_open(path.into_path_view(), OpenOpt::new().with_read(true)),
  )
  .expect("reopen");

  // Fill the pipe first, so the first send-file has no room and must wait for
  // the retry tick instead of surfacing `WouldBlock`.
  let (res, _buf) = block_on(&driver, driver.tcp_send(&tx, vec![0u8; CAP]));
  assert_eq!(res.expect("fill"), CAP);
  let first = {
    let mut fut = pin!(driver.send_file_raw(&file, &tx, 0, payload.len() as u64));
    assert!(poll_once(fut.as_mut()).is_pending());
    let _ = driver.tick();
    assert!(poll_once(fut.as_mut()).is_pending());
    let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; CAP]));
    assert_eq!(res.expect("drain fill"), CAP);
    loop {
      match poll_once(fut.as_mut()) {
        Poll::Ready(res) => break res.expect("send file after drain"),
        Poll::Pending => {
          let _ = driver.tick();
        }
      }
    }
  };
  assert!(first > 0 && first <= CAP as u64);
  let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; first as usize]));
  assert_eq!(res.expect("drain send file"), first as usize);

  let mut off = first;
  while off < payload.len() as u64 {
    let n = block_on(
      &driver,
      driver.send_file_raw(&file, &tx, off, payload.len() as u64 - off),
    )
    .expect("short send file");
    assert!(n > 0 && n <= CAP as u64, "short send file returned {n}");
    let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; n as usize]));
    assert_eq!(res.expect("drain"), n as usize);
    off += n;
  }
}

#[test]
fn tcp_pair_transfer() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  assert_eq!(
    driver.tcp_peer_addr(&first).expect("first peer"),
    driver.tcp_local_addr(&second).expect("second local")
  );

  let (res, buf) = block_on(&driver, driver.tcp_send(&first, b"hello".to_vec()));
  assert_eq!(res.expect("send"), 5);
  assert_eq!(buf.as_slice(), b"hello");

  let (res, buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 8]));
  assert_eq!(res.expect("recv"), 5);
  assert_eq!(&buf[..5], b"hello");
}

#[test]
fn tcp_vec_and_zc_transfer() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");

  // A leading empty element exercises the `IoSliceRaw::EMPTY` slice guard.
  let src_li: [&[u8]; 3] = [&b""[..], &b"ab"[..], &b"cd"[..]];
  let (res, buf) = block_on(&driver, driver.tcp_send_vec(&first, src_li));
  assert_eq!(res.expect("send vec"), 4);
  assert_eq!(buf[0], b"");
  assert_eq!(buf[1], b"ab");
  assert_eq!(buf[2], b"cd");

  let (res, buf) = block_on(
    &driver,
    driver.tcp_recv_vec(&second, [vec![], vec![0u8; 2], vec![0u8; 2]]),
  );
  assert_eq!(res.expect("recv vec"), 4);
  assert_eq!(buf[0].as_slice(), b"");
  assert_eq!(buf[1].as_slice(), b"ab");
  assert_eq!(buf[2].as_slice(), b"cd");

  let (res, buf) = block_on(&driver, driver.tcp_send_zc(&first, b"zero".to_vec()));
  assert_eq!(res.expect("send zc"), 4);
  assert_eq!(buf.as_slice(), b"zero");
  let (res, buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 8]));
  assert_eq!(res.expect("recv zc"), 4);
  assert_eq!(&buf[..4], b"zero");
}

#[test]
fn buf_pool_rejects_zero_geometry() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let err = driver
    .buf_pool_new(0, 32)
    .err()
    .expect("zero capacity must fail");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver
    .buf_pool_new(1, 0)
    .err()
    .expect("zero length must fail");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let pool = driver.buf_pool_new(1, 32).expect("valid geometry");
  assert_eq!(pool.total_cap(), 1);
  assert_eq!(pool.buf_len(), 32);
}

#[test]
fn tcp_managed_pool_exhaustion() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  let pool = driver.buf_pool_new(1, 32).expect("buffer pool");

  let (res, _buf) = block_on(&driver, driver.tcp_send(&first, b"abc".to_vec()));
  res.expect("send");
  let buf = block_on(&driver, driver.tcp_recv_managed(&second, &pool)).expect("managed recv");
  assert_eq!(buf.as_slice(), b"abc");
  assert_eq!(buf.cap(), 32);
  drop(buf);
  assert_eq!(pool.free_cnt(), 1);

  let (res, _buf) = block_on(&driver, driver.tcp_send(&first, b"xyz".to_vec()));
  res.expect("send");
  let first_fut = driver.tcp_recv_managed(&second, &pool);
  let mut first_fut = Box::pin(first_fut);
  assert!(poll_once(first_fut.as_mut()).is_pending());
  assert_eq!(pool.free_cnt(), 0);

  let err =
    block_on(&driver, driver.tcp_recv_managed(&second, &pool)).expect_err("pool must be empty");
  assert!(is_enobufs(&err));
  assert!(driver.chaos_stat().enobufs_cnt > 0);

  drop(first_fut);
  let _ = driver.tick();
  let _ = driver.tick();
  assert_eq!(pool.free_cnt(), 1);
}

#[test]
fn tcp_vector_short_io_leaves_the_remainder() {
  let (driver, _wake) = MockDriver::with_chaos(
    &DriverCfg::new(),
    ChaosCfg::new(7)
      .with_short_io_pct(100)
      .with_short_max_len(3),
  )
  .expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  let payload = b"0123456789";

  // The fault is global, so the seed write is short as well and is retried until
  // the whole payload is queued.
  let mut sent = 0;
  while sent < payload.len() {
    let (res, _buf) = block_on(&driver, driver.tcp_send(&first, payload[sent..].to_vec()));
    sent += res.expect("seed send");
  }
  // A scatter receive is a transfer too: the short fault caps it below the
  // summed capacity and the rest stays in the stream ring.
  let (res, buf) = block_on(
    &driver,
    driver.tcp_recv_vec(&second, [vec![0u8; 4], vec![0u8; 6]]),
  );
  let n = res.expect("short recv vec");
  assert!((1..=3).contains(&n), "short vector read returned {n}");
  assert_eq!(buf[0].len() + buf[1].len(), n);
  let mut got: Vec<u8> = buf
    .iter()
    .flat_map(|part| part.as_slice())
    .copied()
    .collect();
  while got.len() < payload.len() {
    let want = payload.len() - got.len();
    let (res, rest) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; want]));
    let read = res.expect("follow-up read");
    assert!((1..=3).contains(&read));
    got.extend_from_slice(&rest[..read]);
  }
  assert_eq!(got, payload);

  // A gather write accepts only a short prefix of the vector.
  let (res, buf) = block_on(
    &driver,
    driver.tcp_send_vec(&first, [&b"abcdef"[..], &b"ghij"[..]]),
  );
  let n = res.expect("short send vec");
  assert!((1..=3).contains(&n), "short vector write returned {n}");
  assert_eq!(buf[0], b"abcdef");
  assert_eq!(buf[1], b"ghij");
  let mut echoed = Vec::with_capacity(n);
  while echoed.len() < n {
    let want = n - echoed.len();
    let (res, rest) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; want]));
    let read = res.expect("read back the short write");
    assert!((1..=3).contains(&read));
    echoed.extend_from_slice(&rest[..read]);
  }
  assert_eq!(echoed, &b"abcdefghij"[..n]);
  assert!(driver.chaos_stat().short_io_cnt >= 2);
}

#[test]
fn tcp_shutdown_and_close() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  block_on(&driver, driver.tcp_shutdown(&first, Shutdown::Write)).expect("shutdown");
  let (res, _buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 4]));
  assert_eq!(res.expect("recv after shutdown"), 0);

  let (first, second) = driver.tcp_pair().expect("second pair");
  block_on(&driver, driver.sock_close(first)).expect("close");
  let (res, _buf) = block_on(&driver, driver.tcp_send(&second, b"x".to_vec()));
  assert_eq!(
    res.expect_err("send to closed peer").kind(),
    ErrorKind::BrokenPipe
  );
}

/// Batch of datagrams sent together.
struct PktBatch {
  pkt_li: Vec<(Vec<u8>, SocketAddr)>,
}

// SAFETY: every datagram is decomposed with `IoBuf::into_raw`, its token stays in
// `Raw`, and `from_raw_batch` rebuilds the container from exactly those tokens.
unsafe impl UdpBatch for PktBatch {
  type Raw = Vec<(<Vec<u8> as IoBuf>::Raw, SocketAddr)>;

  fn batch_len(&self) -> usize {
    self.pkt_li.len()
  }

  fn batch_cap(&self) -> usize {
    self.pkt_li.capacity()
  }

  fn into_raw_batch(
    mut self,
    slice_li: &mut [IoSliceRaw],
    addr_li: &mut [SocketAddr],
  ) -> (Self::Raw, usize) {
    let limit = self.pkt_li.len().min(slice_li.len()).min(addr_li.len());
    let mut raw_li = Vec::with_capacity(limit);
    for (slot, (buf, addr)) in self.pkt_li.drain(..).enumerate() {
      if slot >= limit {
        drop(buf);
        continue;
      }
      let (raw, ptr, len) = buf.into_raw();
      raw_li.push((raw, addr));
      slice_li[slot] = IoSliceRaw { ptr, len };
      addr_li[slot] = addr;
    }
    (raw_li, limit)
  }

  unsafe fn from_raw_batch(raw: Self::Raw) -> Self {
    let pkt_li = raw
      .into_iter()
      .map(|(item, addr)| {
        // SAFETY: `item` came from one un-restored `into_raw` call.
        let buf = unsafe { <Vec<u8> as IoBuf>::from_raw(item) };
        (buf, addr)
      })
      .collect();
    Self { pkt_li }
  }
}

/// Batch of datagram slots filled by one receive.
struct PktBatchMut {
  slot_li: Vec<Vec<u8>>,
  meta_li: Vec<UdpPktMeta>,
}

// SAFETY: every slot is decomposed with `IoBufMut::into_raw_mut`, its token stays
// in `Raw`, `set_batch_len` keeps reported lengths inside each capacity, and
// `from_raw_mut_batch` rebuilds the container from exactly those tokens.
unsafe impl UdpBatchMut for PktBatchMut {
  type Raw = Vec<<Vec<u8> as IoBuf>::Raw>;

  fn batch_len(&self) -> usize {
    self.slot_li.len()
  }

  fn batch_cap(&self) -> usize {
    self.slot_li.capacity()
  }

  fn into_raw_mut_batch(mut self, slice_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    let limit = self.slot_li.len().min(slice_li.len());
    let mut raw_li = Vec::with_capacity(limit);
    for (slot, buf) in self.slot_li.drain(..).enumerate() {
      if slot >= limit {
        drop(buf);
        continue;
      }
      let (raw, ptr, len) = buf.into_raw_mut();
      raw_li.push(raw);
      slice_li[slot] = IoSliceMutRaw { ptr, len };
    }
    (raw_li, limit)
  }

  unsafe fn from_raw_mut_batch(raw: Self::Raw) -> Self {
    let slot_li = raw
      .into_iter()
      .map(|item| {
        // SAFETY: `item` came from one un-restored `into_raw_mut` call.
        unsafe { <Vec<u8> as IoBuf>::from_raw(item) }
      })
      .collect();
    Self {
      slot_li,
      meta_li: Vec::new(),
    }
  }

  unsafe fn set_batch_len(&mut self, meta_li: &[UdpPktMeta]) {
    for (slot, buf) in self.slot_li.iter_mut().enumerate() {
      let len = meta_li.get(slot).map_or(0, |meta| meta.len);
      // SAFETY: the caller guarantees each reported length fits the matching
      // slot capacity and that the bytes below it are initialized.
      unsafe { <Vec<u8> as SetLen>::set_len(buf, len) };
    }
    self.meta_li.clear();
    self.meta_li.extend_from_slice(meta_li);
  }
}

/// A zero-capacity receive is refused and leaves the datagram queued.
#[test]
fn udp_empty_cap_is_rejected_without_consuming() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, _client_addr) = udp_endpoint(&driver);
  for seq in [1u8, 2u8] {
    let (res, _) = block_on(&driver, driver.udp_send_to(&client, vec![seq], server_addr));
    assert_eq!(res.expect("udp send"), 1);
  }

  let (res, _buf) = block_on(&driver, driver.udp_recv_from(&server, Vec::<u8>::new()));
  assert_eq!(
    res.expect_err("an empty receive buffer must fail").kind(),
    ErrorKind::InvalidInput
  );

  let (res, _buf) = block_on(
    &driver,
    driver.udp_recv_meta_from(&server, Vec::<u8>::new()),
  );
  assert_eq!(
    res.expect_err("an empty metadata receive must fail").kind(),
    ErrorKind::InvalidInput
  );

  let err = driver
    .try_recv_from(&server, &mut [])
    .expect("a definite error, never WouldBlock")
    .expect_err("an empty try must fail before touching the queue");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let (res, buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0u8; 4]));
  let (len, _) = res.expect("the first datagram is still queued");
  assert_eq!((len, buf[0]), (1, 1));
  let (res, buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0u8; 4]));
  let (len, _) = res.expect("the second datagram is still queued");
  assert_eq!((len, buf[0]), (1, 2));
}

/// A batch with one empty used slot is refused and leaves every datagram queued.
///
/// The empty slot would consume a datagram without delivering it, so the whole
/// batch must fail before the queue is touched; both queued datagrams must
/// still be readable afterwards, in order.
#[test]
fn udp_batch_empty_slot_is_rejected_without_consuming() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, _client_addr) = udp_endpoint(&driver);
  for seq in [1u8, 2u8] {
    let (res, _) = block_on(&driver, driver.udp_send_to(&client, vec![seq], server_addr));
    assert_eq!(res.expect("udp send"), 1);
  }

  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 1], Vec::new()],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  let err = res.expect_err("a batch with an empty slot must fail before the queue");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(
    batch.slot_li.len(),
    2,
    "the refused batch is handed back whole"
  );

  let mut first = [0u8; 1];
  let mut second = [];
  let mut buf_li = [&mut first[..], &mut second[..]];
  let mut meta_li = [UdpPktMeta {
    addr: loopback(PORT_ANY),
    len: 0,
    gso_seg: 0,
    ecn: 0,
    truncated: false,
  }; 2];
  let err = driver
    .try_recv_batch(&server, &mut buf_li, &mut meta_li)
    .expect("a definite error, never WouldBlock")
    .expect_err("a batch with an empty slot must fail before the queue");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  // Neither refusal consumed a datagram: a well-formed batch sees both.
  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 1]; 2],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("both datagrams are still queued"), 2);
  assert_eq!(batch.slot_li[0][0], 1, "datagrams arrive in order");
  assert_eq!(batch.slot_li[1][0], 2, "datagrams arrive in order");
}

#[test]
fn udp_async_roundtrip() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, client_addr) = udp_endpoint(&driver);
  driver
    .udp_connect(&client, server_addr)
    .expect("udp connect");
  assert_eq!(driver.gso_max_seg(&client), 1472);
  driver.set_gro(&client, true).expect("set gro");
  driver.set_tos_ecn(&client, 1).expect("set tos");
  assert_eq!(
    driver.udp_local_addr(&server).expect("server local"),
    server_addr
  );

  let (res, buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"ping".to_vec(), server_addr),
  );
  assert_eq!(res.expect("udp send"), 4);
  assert_eq!(buf.as_slice(), b"ping");

  let (res, buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0u8; 16]));
  let (len, src) = res.expect("udp recv");
  assert_eq!(len, 4);
  assert_eq!(src, client_addr);
  assert_eq!(&buf[..4], b"ping");

  let batch = PktBatch {
    pkt_li: vec![(b"aa".to_vec(), server_addr), (b"bb".to_vec(), server_addr)],
  };
  let (res, _batch) = block_on(&driver, driver.udp_send_batch(&client, batch));
  assert_eq!(res.expect("udp send batch"), 2);

  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 16], vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("udp recv batch"), 2);
  assert_eq!(batch.meta_li[0].len, 2);
  assert_eq!(batch.slot_li[0].as_slice(), b"aa");
  assert_eq!(batch.slot_li[1].as_slice(), b"bb");

  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, b"gso-data".to_vec(), server_addr, 4),
  );
  assert_eq!(res.expect("udp gso"), 8);

  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 8], vec![0u8; 8]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("gso recv"), 2);
  assert_eq!(batch.meta_li[0].gso_seg, 4);
  assert_eq!(batch.slot_li[0].as_slice(), b"gso-");
  assert_eq!(batch.slot_li[1].as_slice(), b"data");
}

#[test]
fn udp_max_dgram_rejects_an_oversized_send() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, _client_addr) = udp_endpoint(&driver);
  driver.set_udp_max_dgram(4);

  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"12345".to_vec(), server_addr),
  );
  assert_eq!(
    res.expect_err("an oversized datagram is rejected").kind(),
    HioTraitErrorKind::MessageTooLong
  );
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"1234".to_vec(), server_addr),
  );
  assert_eq!(res.expect("a datagram at the limit passes"), 4);
  let (res, _buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0_u8; 8]));
  assert_eq!(res.expect("the bounded datagram arrives").0, 4);
}

#[test]
fn udp_connect_autobinds_and_receives_from_peer() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let client = open_sock(&driver, SockType::Dgram);

  // Kernel `connect(2)` allocates a loopback port on an unbound datagram socket.
  driver
    .udp_connect(&client, server_addr)
    .expect("udp connect");
  let local = driver
    .udp_local_addr(&client)
    .expect("a connected socket is bound");
  assert!(local.ip().is_loopback(), "autobind stays on loopback");
  assert_ne!(local.port(), 0, "autobind assigns a port");

  // A peer push reaches the connected socket without a prior send.
  driver
    .try_send_to(&server, b"hi", local)
    .expect("try send reports a result")
    .expect("try send");
  assert_eq!(driver.sock_fionread(&client).expect("fionread"), 2);
  let (res, buf) = block_on(&driver, driver.udp_recv_connected(&client, vec![0u8; 8]));
  assert_eq!(res.expect("connected recv"), 2);
  assert_eq!(&buf[..2], b"hi");
}

#[test]
fn udp_connect_rejects_a_mismatched_family() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let client = open_sock(&driver, SockType::Dgram);

  // The kernel validates the family before it autobinds, so the rejected
  // connect leaves the socket unbound.
  let err = driver
    .udp_connect(&client, SocketAddr::from((Ipv6Addr::LOCALHOST, 9)))
    .expect_err("a v4 socket cannot connect to v6");
  assert_eq!(err.kind(), HioTraitErrorKind::InvalidInput);
  assert_eq!(
    driver
      .udp_local_addr(&client)
      .expect_err("a rejected connect does not autobind")
      .kind(),
    ErrorKind::NotConnected
  );
  assert!(
    driver
      .try_send_connected(&client, b"x")
      .expect("try send reports a result")
      .is_err(),
    "the rejected connect records no peer"
  );

  driver
    .udp_connect(&client, loopback(9))
    .expect("a matching family connects");
  let local = driver
    .udp_local_addr(&client)
    .expect("a successful connect autobinds");
  assert!(local.ip().is_loopback());
  assert_ne!(local.port(), 0);
}

#[test]
fn udp_connect_keeps_queued_datagrams_and_filters_later_foreign_ones() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, client_addr) = udp_endpoint(&driver);
  let (other, other_addr) = udp_endpoint(&driver);

  // `connect(2)` keeps datagrams already queued, so the pre-connect `junk`
  // stays readable through every receive entry point.
  driver
    .try_send_to(&other, b"junk", client_addr)
    .expect("try send reports a result")
    .expect("try send");
  driver
    .udp_connect(&client, server_addr)
    .expect("udp connect");
  assert_eq!(
    driver.sock_fionread(&client).expect("fionread"),
    4,
    "the pre-connect datagram stays queued"
  );

  let mut first = [0u8; 8];
  let (got, sender) = {
    let mut buf_li: [&mut [u8]; 1] = [&mut first];
    let mut meta_li = [UdpPktMeta {
      addr: loopback(PORT_ANY),
      len: 0,
      gso_seg: 0,
      ecn: 0,
      truncated: false,
    }; 1];
    let cnt = driver
      .try_recv_batch(&client, &mut buf_li, &mut meta_li)
      .expect("batch reports a result")
      .expect("batch");
    (cnt, meta_li[0].addr)
  };
  assert_eq!(got, 1, "the pre-connect datagram is delivered");
  assert_eq!(&first[..4], b"junk");
  assert_eq!(sender, other_addr, "the sender is reported");

  driver
    .try_send_to(&server, b"pong", client_addr)
    .expect("try send reports a result")
    .expect("try send");
  let (res, buf) = block_on(&driver, driver.udp_recv_connected(&client, vec![0u8; 8]));
  assert_eq!(res.expect("connected recv"), 4);
  assert_eq!(&buf[..4], b"pong");

  driver
    .try_send_to(&server, b"yo", client_addr)
    .expect("try send reports a result")
    .expect("try send");
  let mut buf = [0u8; 8];
  assert_eq!(
    driver
      .try_recv_connected(&client, &mut buf)
      .expect("try recv reports a result")
      .expect("try recv"),
    2
  );
  assert_eq!(&buf[..2], b"yo");

  // A datagram from another sender that arrives after `connect` is filtered at
  // input, so no receive entry point observes it.
  driver
    .try_send_to(&other, b"late", client_addr)
    .expect("try send reports a result")
    .expect("try send");
  assert!(driver.try_recv_connected(&client, &mut buf).is_none());
  let mut late = [0u8; 8];
  let mut late_li: [&mut [u8]; 1] = [&mut late];
  let mut late_meta = [UdpPktMeta {
    addr: loopback(PORT_ANY),
    len: 0,
    gso_seg: 0,
    ecn: 0,
    truncated: false,
  }; 1];
  assert!(
    driver
      .try_recv_batch(&client, &mut late_li, &mut late_meta)
      .is_none(),
    "a batch on a connected socket sees no late foreign datagram"
  );
  assert_eq!(
    driver.sock_fionread(&client).expect("fionread"),
    0,
    "the filtered datagram never entered the queue"
  );

  driver
    .try_send_to(&server, b"ping", client_addr)
    .expect("try send reports a result")
    .expect("try send");
  let (res, buf) = block_on(&driver, driver.udp_recv_connected(&client, vec![0u8; 8]));
  assert_eq!(res.expect("connected recv after filter"), 4);
  assert_eq!(&buf[..4], b"ping");
}

#[test]
fn udp_batch_marks_a_trimmed_datagram() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, _client_addr) = udp_endpoint(&driver);
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"abcdef".to_vec(), server_addr),
  );
  res.expect("udp send");

  // A slot smaller than the datagram keeps the prefix the kernel could copy and
  // reports that the rest was trimmed.
  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 4]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("udp recv"), 1);
  assert_eq!(batch.slot_li[0].as_slice(), b"abcd");
  assert_eq!(batch.meta_li[0].len, 4);
  assert!(batch.meta_li[0].truncated);
}

#[test]
fn udp_single_recv_meta_matches_batch() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, client_addr) = udp_endpoint(&driver);
  driver.set_tos_ecn(&client, 2).expect("set tos");

  // A datagram larger than the destination is trimmed to its capacity: the
  // single-shot metadata must agree with the batch path.
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"abcdef".to_vec(), server_addr),
  );
  res.expect("udp send");
  let (res, buf) = block_on(&driver, driver.udp_recv_meta_from(&server, vec![0u8; 4]));
  let meta = res.expect("udp meta recv");
  assert_eq!(buf[..meta.len], b"abcd"[..]);
  assert_eq!(meta.len, 4);
  assert_eq!(meta.addr, client_addr);
  assert_eq!(meta.ecn, 2);
  assert_eq!(meta.gso_seg, 0);
  assert!(meta.truncated);

  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"abcdef".to_vec(), server_addr),
  );
  res.expect("udp resend");
  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 4]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("udp batch recv"), 1);
  assert_eq!(batch.meta_li[0].len, meta.len);
  assert_eq!(batch.meta_li[0].addr, meta.addr);
  assert_eq!(batch.meta_li[0].ecn, meta.ecn);
  assert_eq!(batch.meta_li[0].gso_seg, meta.gso_seg);
  assert_eq!(batch.meta_li[0].truncated, meta.truncated);

  // A coalesced send keeps its segment size through both receive paths.
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, b"gso-data".to_vec(), server_addr, 4),
  );
  res.expect("udp gso send");
  let (res, buf) = block_on(&driver, driver.udp_recv_meta_from(&server, vec![0u8; 8]));
  let gso = res.expect("gso meta recv");
  assert_eq!(buf[..gso.len], b"gso-"[..]);
  assert_eq!(gso.len, 4);
  assert_eq!(gso.gso_seg, 4);
  assert!(!gso.truncated);

  // A fresh coalesced send feeds the batch path so both paths see the same
  // segment layout.
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, b"gso-data".to_vec(), server_addr, 4),
  );
  res.expect("udp gso resend");
  let batch = PktBatchMut {
    slot_li: vec![vec![0u8; 8], vec![0u8; 8]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("gso batch recv"), 2);
  assert_eq!(batch.meta_li[0].gso_seg, gso.gso_seg);
  assert_eq!(batch.meta_li[0].len, gso.len);
  assert_eq!(batch.meta_li[0].truncated, gso.truncated);
}

#[test]
fn udp_managed_recv_sees_the_injected_exhaustion() {
  let (driver, _wake) =
    MockDriver::with_chaos(&DriverCfg::new(), ChaosCfg::new(11).with_enobufs_pct(100))
      .expect("new driver");
  let (server, _server_addr) = udp_endpoint(&driver);
  let pool = driver.buf_pool_new(2, 32).expect("buffer pool");

  // The default managed receive reaches the pool through `buf_acquire`, which
  // must apply the same exhaustion fault as the other managed paths.
  let err = block_on(&driver, driver.udp_recv_managed_from(&server, &pool))
    .expect_err("injected exhaustion must fail the managed receive");
  assert!(is_enobufs(&err));
  assert_eq!(driver.chaos_stat().enobufs_cnt, 1);
  assert_eq!(pool.free_cnt(), 2);
}

#[test]
fn udp_empty_batch_leaves_the_socket_unbound() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let sock = open_sock(&driver, SockType::Dgram);
  assert!(driver.udp_local_addr(&sock).is_err(), "opened unbound");

  let cnt = driver
    .try_send_batch(&sock, &[], &[])
    .expect("empty batch reports a result")
    .expect("empty batch");
  assert_eq!(cnt, 0);
  assert!(
    driver.udp_local_addr(&sock).is_err(),
    "try batch left it unbound"
  );

  let batch = PktBatch { pkt_li: Vec::new() };
  let (res, _batch) = block_on(&driver, driver.udp_send_batch(&sock, batch));
  assert_eq!(res.expect("empty async batch"), 0);
  assert!(
    driver.udp_local_addr(&sock).is_err(),
    "async batch left it unbound"
  );
}

#[test]
fn udp_try_roundtrip() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (server, server_addr) = udp_endpoint(&driver);
  let (client, _client_addr) = udp_endpoint(&driver);

  let mut buf = [0u8; 16];
  assert!(driver.try_recv_from(&server, &mut buf).is_none());

  let sent = driver
    .try_send_to(&client, b"xy", server_addr)
    .expect("try send reports a result")
    .expect("try send");
  assert_eq!(sent, 2);
  let (len, _src) = driver
    .try_recv_from(&server, &mut buf)
    .expect("try recv reports a result")
    .expect("try recv");
  assert_eq!(len, 2);
  assert_eq!(&buf[..2], b"xy");
  assert!(driver.try_recv_from(&server, &mut buf).is_none());

  driver
    .try_send_to(&client, b"a1", server_addr)
    .expect("try send")
    .expect("try send result");
  driver
    .try_send_to(&client, b"b2", server_addr)
    .expect("try send")
    .expect("try send result");

  let mut slot_a = [0u8; 8];
  let mut slot_b = [0u8; 8];
  let mut head_li: [&mut [u8]; 2] = [&mut slot_a, &mut slot_b];
  let mut meta_li = [UdpPktMeta {
    addr: loopback(PORT_ANY),
    len: 0,
    gso_seg: 0,
    ecn: 0,
    truncated: false,
  }; 2];
  let cnt = driver
    .try_recv_batch(&server, &mut head_li, &mut meta_li)
    .expect("try recv batch reports a result")
    .expect("try recv batch");
  assert_eq!(cnt, 2);
  assert_eq!(&slot_a[..2], b"a1");
  assert_eq!(&slot_b[..2], b"b2");

  let pkt_li: [&[u8]; 2] = [&b"aa"[..], &b"bb"[..]];
  let cnt = driver
    .try_send_batch(&client, &pkt_li, &[server_addr])
    .expect("broadcast reports a result")
    .expect("broadcast");
  assert_eq!(cnt, 2);
  let cnt = driver
    .try_send_batch(&client, &pkt_li, &[server_addr, server_addr])
    .expect("paired reports a result")
    .expect("paired");
  assert_eq!(cnt, 2);
  let err = driver
    .try_send_batch(&client, &pkt_li, &[])
    .expect("empty address list reports a result")
    .expect_err("an empty address list is rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let seg_li: [&[u8]; 2] = [&b"ab"[..], &b"cd"[..]];
  let bytes = driver
    .try_send_gso(&client, &seg_li, server_addr, 2)
    .expect("try gso reports a result")
    .expect("try gso");
  assert_eq!(bytes, 4);
}

#[test]
fn uds_stream_roundtrip() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/hio_mock_uds.sock");
  let listener = driver.uds_bind(path.into_path_view()).expect("uds bind");
  driver.uds_listen(&listener, 8).expect("uds listen");

  let client = block_on(&driver, driver.uds_connect(path.into_path_view())).expect("uds connect");
  let unbound = block_on(&driver, driver.uds_accept_unbound(&listener)).expect("uds accept");
  let server = driver.sock_adopt(unbound).expect("adopt accepted");

  let (res, buf) = block_on(&driver, driver.uds_send(&client, b"uds".to_vec()));
  assert_eq!(res.expect("uds send"), 3);
  assert_eq!(buf.as_slice(), b"uds");
  let (res, buf) = block_on(&driver, driver.uds_recv(&server, vec![0u8; 8]));
  assert_eq!(res.expect("uds recv"), 3);
  assert_eq!(&buf[..3], b"uds");

  block_on(&driver, driver.uds_shutdown(&client, Shutdown::Both)).expect("uds shutdown");
  let (res, _buf) = block_on(&driver, driver.uds_recv(&server, vec![0u8; 8]));
  assert_eq!(res.expect("recv after shutdown"), 0);
}

#[test]
fn uds_connect_drop_while_pending_releases_endpoint() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/hio_mock_uds_drop.sock");
  let listener = driver.uds_bind(path.into_path_view()).expect("uds bind");
  driver.uds_listen(&listener, 8).expect("uds listen");

  {
    let mut fut = pin!(driver.uds_connect(path.into_path_view()));
    assert!(poll_once(fut.as_mut()).is_pending());
  }
  let _ = driver.tick();

  let client =
    block_on(&driver, driver.uds_connect(path.into_path_view())).expect("uds connect after drop");
  let unbound = block_on(&driver, driver.uds_accept_unbound(&listener)).expect("uds accept");
  let server = driver.sock_adopt(unbound).expect("adopt accepted");
  let (res, buf) = block_on(&driver, driver.uds_send(&client, b"ok".to_vec()));
  assert_eq!(res.expect("uds send"), 2);
  assert_eq!(buf.as_slice(), b"ok");
  let (res, buf) = block_on(&driver, driver.uds_recv(&server, vec![0u8; 4]));
  assert_eq!(res.expect("uds recv"), 2);
  assert_eq!(&buf[..2], b"ok");
}

/// A connect future dropped before its first poll never opens an endpoint, so
/// the fabric table must stay empty instead of leaking the eager entry.
#[test]
fn uds_connect_drop_before_first_poll_keeps_endpoint_table_clean() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/hio_mock_uds_unpolled.sock");
  assert_eq!(driver.live_ep_cnt(), 0);

  drop(driver.uds_connect(path.into_path_view()));
  let _ = driver.tick();
  assert_eq!(driver.live_ep_cnt(), 0);

  // The driver stays fully usable afterwards.
  let listener = driver.uds_bind(path.into_path_view()).expect("uds bind");
  driver.uds_listen(&listener, 8).expect("uds listen");
  let client = block_on(&driver, driver.uds_connect(path.into_path_view())).expect("uds connect");
  // The listener, the client endpoint and the pending-server endpoint.
  assert_eq!(driver.live_ep_cnt(), 3);
  block_on(&driver, driver.uds_shutdown(&client, Shutdown::Both)).expect("uds shutdown");
}

#[test]
fn uds_pair_roundtrip() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let (first, second) = driver.uds_pair().expect("uds pair");
  let (res, _buf) = block_on(&driver, driver.uds_send(&first, b"pair".to_vec()));
  assert_eq!(res.expect("pair send"), 4);
  let (res, buf) = block_on(&driver, driver.uds_recv(&second, vec![0u8; 8]));
  assert_eq!(res.expect("pair recv"), 4);
  assert_eq!(&buf[..4], b"pair");
  block_on(&driver, driver.uds_shutdown(&first, Shutdown::Write)).expect("pair shutdown");
  let (res, _buf) = block_on(&driver, driver.uds_recv(&second, vec![0u8; 8]));
  assert_eq!(res.expect("pair recv after shutdown"), 0);
}

#[test]
fn fs_direct_gate() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  driver.set_direct_io(false);
  assert!(!driver.cap().direct_io);
  let path = Path::new("/direct.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true)
    .with_direct(true);
  let err =
    block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect_err("direct refused");
  assert_eq!(err.kind(), ErrorKind::Unsupported);

  driver.set_direct_io(true);
  assert!(driver.cap().direct_io);
  block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("direct accepted");
}

#[test]
fn set_cap_drives_the_file_and_signal_gates() {
  // A capability value without any optional bit must close both real gates.
  let (driver, _wake) =
    MockDriver::with_cap(&DriverCfg::new(), Cap::new(ReactorKind::Mock)).expect("mock driver");
  let path = Path::new("/gated.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true)
    .with_direct(true);
  let err = block_on(&driver, driver.file_open(path.into_path_view(), opt))
    .expect_err("direct open refused while the fs gate is closed");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
  let err = driver
    .signal_open(SignalSet::INTERRUPT)
    .err()
    .expect("signal watch refused while the signal gate is closed");
  assert_eq!(err.kind(), ErrorKind::Unsupported);

  // Replacing the capability must reopen the same gates, not just echo a field.
  driver.set_cap(<MockDriver as IoDriver>::CAP);
  block_on(&driver, driver.file_open(path.into_path_view(), opt))
    .expect("direct open accepted once the fs gate is reopened");
  drop(
    driver
      .signal_open(SignalSet::INTERRUPT)
      .expect("signal watch accepted once the signal gate is reopened"),
  );
  assert_eq!(driver.cap(), <MockDriver as IoDriver>::CAP);
}

#[test]
fn fs_file_lifecycle() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  block_on(
    &driver,
    driver.fs_mkdir(Path::new("/data").into_path_view()),
  )
  .expect("mkdir");
  block_on(
    &driver,
    driver.fs_mkdir_all(Path::new("/data/sub/deep").into_path_view()),
  )
  .expect("mkdir all");

  let path = Path::new("/data/sub/deep/file.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");

  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"hello".to_vec(), 0));
  assert_eq!(res.expect("write"), 5);
  let stat = block_on(&driver, driver.file_stat(&file)).expect("stat");
  assert_eq!(stat.size, 5);
  assert!(stat.is_file);
  assert!(!stat.is_dir);

  block_on(&driver, driver.file_sync(&file, SyncMode::Full)).expect("sync");
  block_on(&driver, driver.file_alloc(&file, 0, 4096)).expect("alloc");
  assert_eq!(
    block_on(&driver, driver.file_stat(&file))
      .expect("stat after alloc")
      .size,
    5
  );

  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 16], 0));
  assert_eq!(res.expect("read"), 5);
  assert_eq!(&buf[..5], b"hello");

  block_on(&driver, driver.file_set_len(&file, 8)).expect("set len");
  assert_eq!(
    block_on(&driver, driver.file_stat(&file))
      .expect("stat after set len")
      .size,
    8
  );
  block_on(&driver, driver.file_advise(&file, 0, 8, Advise::Sequential)).expect("advise");

  let err = block_on(
    &driver,
    driver.file_open(
      path.into_path_view(),
      OpenOpt::new().with_write(true).with_create_new(true),
    ),
  )
  .expect_err("existing file");
  assert_eq!(err.kind(), ErrorKind::AlreadyExists);

  block_on(&driver, driver.file_close(file)).expect("close");
  let err = block_on(
    &driver,
    driver.file_open(
      Path::new("/data/sub/deep/none.bin").into_path_view(),
      OpenOpt::new().with_read(true),
    ),
  )
  .expect_err("missing file");
  assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn fs_empty_write_keeps_size_and_mtime() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/empty.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"abc".to_vec(), 0));
  assert_eq!(res.expect("seed write"), 3);
  driver.advance_clock(Duration::from_millis(5));
  let before = block_on(&driver, driver.file_stat(&file)).expect("stat before");

  let (res, buf) = block_on(&driver, driver.file_write_at(&file, Vec::new(), 8));
  assert_eq!(res.expect("empty write"), 0);
  assert!(
    buf.is_empty(),
    "empty write hands the buffer back untouched"
  );
  let (res, _buf) = block_on(&driver, driver.file_writev_at(&file, [b"".as_slice()], 8));
  assert_eq!(res.expect("empty vector write"), 0);

  let after = block_on(&driver, driver.file_stat(&file)).expect("stat after");
  assert_eq!(after.size, 3, "an empty write must not extend the file");
  assert_eq!(after.mtime_ns, before.mtime_ns, "mtime must not move");
  assert_eq!(after.ctime_ns, before.ctime_ns, "ctime must not move");
  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 4], 0));
  assert_eq!(res.expect("read back"), 3);
  assert_eq!(&buf[..3], b"abc");

  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"z".to_vec(), 8));
  assert_eq!(res.expect("write past the tail"), 1);
  let stat = block_on(&driver, driver.file_stat(&file)).expect("stat after gap write");
  assert_eq!(stat.size, 9);
  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 9], 0));
  assert_eq!(res.expect("read gap"), 9);
  assert_eq!(&buf[..3], b"abc");
  assert!(
    buf[3..8].iter().all(|&byte| byte == 0),
    "gap is zero filled"
  );
  assert_eq!(buf[8], b'z');
}

#[test]
fn fs_length_overflow_is_rejected() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/limit.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"abc".to_vec(), 0));
  assert_eq!(res.expect("seed write"), 3);
  driver.advance_clock(Duration::from_millis(5));
  let before = block_on(&driver, driver.file_stat(&file)).expect("stat before");

  let over = (isize::MAX as u64) + 1;
  let err = block_on(&driver, driver.file_set_len(&file, over)).expect_err("set len over");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = block_on(&driver, driver.file_alloc(&file, 0, over)).expect_err("alloc over");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let (res, buf) = block_on(
    &driver,
    driver.file_write_at(&file, b"x".to_vec(), isize::MAX as u64),
  );
  let err = res.expect_err("write over");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(buf, b"x".to_vec(), "rejected write hands the buffer back");
  let (res, _buf) = block_on(
    &driver,
    driver.file_writev_at(&file, [b"x".as_slice()], isize::MAX as u64),
  );
  let err = res.expect_err("vector write over");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let after = block_on(&driver, driver.file_stat(&file)).expect("stat after");
  assert_eq!(after.size, 3, "rejected writes must not change the size");
  assert_eq!(after.mtime_ns, before.mtime_ns, "mtime must not move");
  assert_eq!(after.ctime_ns, before.ctime_ns, "ctime must not move");
  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 4], 0));
  assert_eq!(res.expect("read back"), 3);
  assert_eq!(&buf[..3], b"abc");

  block_on(&driver, driver.file_alloc(&file, 0, 8192)).expect("alloc in range");
  assert_eq!(
    block_on(&driver, driver.file_stat(&file))
      .expect("stat after alloc")
      .size,
    3,
    "preallocation may not change the file length"
  );
}

#[test]
fn fs_append_truncate() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/append.log");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true)
    .with_append(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open append");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"ab".to_vec(), 0));
  assert_eq!(res.expect("first append"), 2);
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"cd".to_vec(), 0));
  assert_eq!(res.expect("second append"), 2);
  assert_eq!(
    block_on(&driver, driver.file_stat(&file))
      .expect("stat")
      .size,
    4
  );
  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 8], 0));
  assert_eq!(res.expect("read"), 4);
  assert_eq!(&buf[..4], b"abcd");
  block_on(&driver, driver.file_close(file)).expect("close append");

  let opt = OpenOpt::new().with_write(true).with_truncate(true);
  let file =
    block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open truncate");
  assert_eq!(
    block_on(&driver, driver.file_stat(&file))
      .expect("stat")
      .size,
    0
  );
  let err = block_on(
    &driver,
    driver.file_open(
      path.into_path_view(),
      OpenOpt::new().with_write(true).with_create_new(true),
    ),
  )
  .expect_err("existing file");
  assert_eq!(err.kind(), ErrorKind::AlreadyExists);
  block_on(&driver, driver.file_close(file)).expect("close truncate");
}

#[test]
fn fs_dir_lifecycle() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  block_on(
    &driver,
    driver.fs_mkdir(Path::new("/list").into_path_view()),
  )
  .expect("mkdir");
  let err = block_on(
    &driver,
    driver.fs_mkdir(Path::new("/list").into_path_view()),
  )
  .expect_err("duplicate dir");
  assert_eq!(err.kind(), ErrorKind::AlreadyExists);

  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  for name in ["z.txt", "a.txt", "m.txt"] {
    let path = Path::new("/list").join(name);
    let file =
      block_on(&driver, driver.file_open((&path).into_path_view(), opt)).expect("create entry");
    block_on(&driver, driver.file_close(file)).expect("close entry");
  }

  let entry_li = block_on(
    &driver,
    driver.fs_read_dir(Path::new("/list").into_path_view()),
  )
  .expect("read dir");
  let name_li: Vec<&str> = entry_li
    .iter()
    .map(|entry| entry.name_str().expect("utf-8 name"))
    .collect();
  assert_eq!(name_li, ["a.txt", "m.txt", "z.txt"]);

  block_on(
    &driver,
    driver.fs_rename(
      Path::new("/list/a.txt").into_path_view(),
      Path::new("/list/b.txt").into_path_view(),
    ),
  )
  .expect("rename");
  block_on(
    &driver,
    driver.fs_sync_dir(Path::new("/list").into_path_view()),
  )
  .expect("sync dir");
  let entry_li = block_on(
    &driver,
    driver.fs_read_dir(Path::new("/list").into_path_view()),
  )
  .expect("read dir");
  let name_li: Vec<&str> = entry_li
    .iter()
    .map(|entry| entry.name_str().expect("utf-8 name"))
    .collect();
  assert_eq!(name_li, ["b.txt", "m.txt", "z.txt"]);

  let err = block_on(
    &driver,
    driver.fs_rmdir(Path::new("/list").into_path_view()),
  )
  .expect_err("non-empty dir");
  assert_eq!(err.kind(), ErrorKind::DirectoryNotEmpty);

  block_on(
    &driver,
    driver.fs_unlink(Path::new("/list/b.txt").into_path_view()),
  )
  .expect("unlink");
  let err = block_on(
    &driver,
    driver.fs_unlink(Path::new("/list/b.txt").into_path_view()),
  )
  .expect_err("unlink twice");
  assert_eq!(err.kind(), ErrorKind::NotFound);
  block_on(
    &driver,
    driver.fs_unlink(Path::new("/list/m.txt").into_path_view()),
  )
  .expect("unlink");
  block_on(
    &driver,
    driver.fs_unlink(Path::new("/list/z.txt").into_path_view()),
  )
  .expect("unlink");
  block_on(
    &driver,
    driver.fs_rmdir(Path::new("/list").into_path_view()),
  )
  .expect("rmdir");

  let stat = block_on(&driver, driver.fs_stat(Path::new("/data").into_path_view()))
    .expect_err("missing dir");
  assert_eq!(stat.kind(), ErrorKind::NotFound);
  block_on(
    &driver,
    driver.fs_mkdir(Path::new("/data").into_path_view()),
  )
  .expect("mkdir");
  let stat =
    block_on(&driver, driver.fs_stat(Path::new("/data").into_path_view())).expect("dir stat");
  assert!(stat.is_dir);
  assert!(!stat.is_file);
}

#[test]
fn fs_rename_preserves_hard_links_to_the_same_file() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("driver");
  block_on(&driver, async {
    let src = Path::new("/src").into_path_view();
    let opt = OpenOpt::new().with_write(true).with_create(true);
    let file = driver.file_open(src, opt).await.expect("open");
    let (res, _) = driver.file_write_at(&file, b"keep".as_slice(), 0).await;
    assert_eq!(res.expect("write"), 4);
    let ino = driver.file_stat(&file).await.expect("stat").ino;
    driver.file_close(file).await.expect("close");
    driver
      .fs_mkdir(Path::new("/dir").into_path_view())
      .await
      .expect("mkdir");

    for name in ["/alias", "/dir/alias"] {
      let dst = Path::new(name).into_path_view();
      driver.fs_hard_link(src, dst).await.expect("link");
      driver.fs_rename(src, dst).await.expect("rename alias");
      for path in [src, dst] {
        let stat = driver.fs_stat(path).await.expect("both names remain");
        assert_eq!((stat.ino, stat.nlink), (ino, 2));
        let file = driver
          .file_open(path, OpenOpt::new().with_read(true))
          .await
          .expect("open alias");
        let (res, data) = driver.file_read_at(&file, vec![0; 4], 0).await;
        assert_eq!(res.expect("read"), 4);
        assert_eq!(data, b"keep");
        driver.file_close(file).await.expect("close alias");
      }
      driver.fs_unlink(dst).await.expect("unlink alias");
    }
    let dst = Path::new("/other").into_path_view();
    let other = driver.file_open(dst, opt).await.expect("other");
    driver.file_close(other).await.expect("close other");
    driver.fs_rename(src, dst).await.expect("replace");
    assert_eq!(
      driver.fs_stat(src).await.expect_err("moved").kind(),
      ErrorKind::NotFound
    );
    assert_eq!(driver.fs_stat(dst).await.expect("replaced").ino, ino);
    assert_eq!(driver.inode_cnt(), 1);
  });
}

#[test]
fn fs_rename_same_path_requires_existing_source() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");

  // A same-path rename of a missing node must report `NotFound` just like the
  // host `rename(2)`, not silently succeed before the existence check.
  let err = block_on(
    &driver,
    driver.fs_rename(
      Path::new("/missing").into_path_view(),
      Path::new("/missing").into_path_view(),
    ),
  )
  .expect_err("same-path rename of a missing source");
  assert_eq!(err.kind(), ErrorKind::NotFound);

  // An existing file keeps its content and size across a same-path rename.
  let file = block_on(
    &driver,
    driver.file_open(
      Path::new("/same.txt").into_path_view(),
      OpenOpt::new()
        .with_read(true)
        .with_write(true)
        .with_create(true),
    ),
  )
  .expect("open file");
  let (n, _) = block_on(&driver, driver.file_write_at(&file, b"keep".to_vec(), 0));
  assert_eq!(n.expect("write"), 4);
  block_on(
    &driver,
    driver.fs_rename(
      Path::new("/same.txt").into_path_view(),
      Path::new("/same.txt").into_path_view(),
    ),
  )
  .expect("same-path rename of a file");
  let st = block_on(
    &driver,
    driver.fs_stat(Path::new("/same.txt").into_path_view()),
  )
  .expect("stat file");
  assert_eq!(st.size, 4);
  let (n, back) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 8], 0));
  assert_eq!(n.expect("read"), 4);
  assert_eq!(back.as_slice(), b"keep");

  // An existing directory stays in place and remains a directory.
  block_on(
    &driver,
    driver.fs_mkdir(Path::new("/same_dir").into_path_view()),
  )
  .expect("mkdir");
  block_on(
    &driver,
    driver.fs_rename(
      Path::new("/same_dir").into_path_view(),
      Path::new("/same_dir").into_path_view(),
    ),
  )
  .expect("same-path rename of a directory");
  let st = block_on(
    &driver,
    driver.fs_stat(Path::new("/same_dir").into_path_view()),
  )
  .expect("stat dir");
  assert!(st.is_dir);

  block_on(&driver, driver.file_close(file)).expect("close file");
}

#[test]
fn send_file_to_sock() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/payload.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"payload".to_vec(), 0));
  assert_eq!(res.expect("write"), 7);
  block_on(&driver, driver.file_close(file)).expect("close");

  // Reopen for reading so the send-file path only sees a read handle.
  let file = block_on(
    &driver,
    driver.file_open(path.into_path_view(), OpenOpt::new().with_read(true)),
  )
  .expect("reopen");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  let sent = block_on(&driver, driver.send_file_raw(&file, &first, 0, 7)).expect("send file");
  assert_eq!(sent, 7);

  let (res, buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 16]));
  assert_eq!(res.expect("recv payload"), 7);
  assert_eq!(&buf[..7], b"payload");
}

/// A `send_file` length above the host address space is a caller error, never a
/// silently shortened transfer.
///
/// Only a 32-bit host can express a `u64` that does not fit `usize`, so this
/// case exists for 32-bit targets only and the 64-bit suite stays unchanged.
#[cfg(target_pointer_width = "32")]
#[test]
fn send_file_rejects_len_beyond_address_space() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/oversize.bin");
  let file = block_on(
    &driver,
    driver.file_open(
      path.into_path_view(),
      OpenOpt::new()
        .with_read(true)
        .with_write(true)
        .with_create(true),
    ),
  )
  .expect("open");
  let (first, _second) = driver.tcp_pair().expect("tcp pair");
  let err = block_on(&driver, driver.send_file_raw(&file, &first, 0, u64::MAX))
    .expect_err("a length beyond usize::MAX must fail");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

#[test]
fn fs_handle_slots_are_reused() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/reuse.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  // One live handle keeps the inode from being freed between cycles.
  let keep = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open keep");
  // One warmup cycle grows the table to its steady size.
  let warm = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open warmup");
  block_on(&driver, driver.file_close(warm)).expect("close warmup");
  let base = driver.handle_table_len();
  for _ in 0..1_000 {
    let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");
    block_on(&driver, driver.file_close(file)).expect("close");
  }
  assert_eq!(
    driver.handle_table_len(),
    base,
    "closed handle slots are reused"
  );
  block_on(&driver, driver.file_close(keep)).expect("close keep");
}

#[test]
fn fs_unlink_keeps_open_inode_until_last_close() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/gone.bin");
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(&driver, driver.file_open(path.into_path_view(), opt)).expect("open");
  let (res, _buf) = block_on(&driver, driver.file_write_at(&file, b"data".to_vec(), 0));
  res.expect("write");
  let inodes = driver.inode_cnt();

  block_on(&driver, driver.fs_unlink(path.into_path_view())).expect("unlink");
  let err = block_on(
    &driver,
    driver.file_open(path.into_path_view(), OpenOpt::new().with_read(true)),
  )
  .expect_err("unlinked path is gone");
  assert_eq!(err.kind(), ErrorKind::NotFound);

  // POSIX keeps the inode and its data alive through the open handle.
  let (res, buf) = block_on(&driver, driver.file_read_at(&file, vec![0u8; 8], 0));
  assert_eq!(res.expect("read after unlink"), 4);
  assert_eq!(&buf[..4], b"data");
  assert_eq!(driver.inode_cnt(), inodes, "inode survives while open");

  block_on(&driver, driver.file_close(file)).expect("close");
  assert_eq!(
    driver.inode_cnt(),
    inodes - 1,
    "last close frees the unlinked inode"
  );
}

#[test]
fn stream_bind_conflict_uses_wildcard_matching() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let wild = open_sock(&driver, SockType::Stream);
  driver
    .tcp_bind(&wild, SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT_ANY)))
    .expect("bind wildcard");
  let port = driver
    .tcp_local_addr(&wild)
    .expect("wildcard address")
    .port();
  let lo = open_sock(&driver, SockType::Stream);
  let err = driver
    .tcp_bind(&lo, loopback(port))
    .expect_err("wildcard covers loopback");
  assert_eq!(err.kind(), ErrorKind::AddrInUse);

  // Both sides opting into reuse lets the overlapping bind succeed.
  let (reuse, _wake) = MockDriver::new(&DriverCfg::new()).expect("reuse driver");
  let cfg = SockCfg::new().with_reuse_addr(true);
  let first = {
    let unbound = reuse
      .sock_open(Domain::V4, SockType::Stream, &cfg)
      .expect("open");
    reuse.sock_adopt(unbound).expect("adopt")
  };
  reuse
    .tcp_bind(&first, SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT_ANY)))
    .expect("bind wildcard with reuse");
  let port = reuse.tcp_local_addr(&first).expect("reuse address").port();
  let second = {
    let unbound = reuse
      .sock_open(Domain::V4, SockType::Stream, &cfg)
      .expect("open");
    reuse.sock_adopt(unbound).expect("adopt")
  };
  reuse
    .tcp_bind(&second, loopback(port))
    .expect("overlapping bind with reuse on both sides");
}

/// A wildcard listener has no address of its own: the accepted socket and the
/// client peer view report the concrete address the client dialed.
#[test]
fn wildcard_accept_reports_dialed_local_addr() {
  const PORT: u16 = 12_345;
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let listener = open_sock(&driver, SockType::Stream);
  driver
    .tcp_bind(&listener, SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)))
    .expect("bind wildcard");
  driver.tcp_listen(&listener, 8).expect("listen");

  let client = open_sock(&driver, SockType::Stream);
  block_on(&driver, driver.tcp_connect(&client, loopback(PORT))).expect("connect");
  let (unbound, _peer) = block_on(&driver, driver.tcp_accept_unbound(&listener)).expect("accept");
  let accepted = driver.sock_adopt(unbound).expect("adopt accepted");

  assert_eq!(
    driver.tcp_local_addr(&accepted).expect("accepted local"),
    loopback(PORT)
  );
  assert_eq!(
    driver.tcp_peer_addr(&client).expect("client peer"),
    loopback(PORT)
  );
}

/// The ephemeral range is finite, so a full range must fail instead of handing
/// out a port the fabric never bound.
#[test]
#[cfg_attr(miri, ignore = "25k sockets are too slow under Miri")]
fn ephemeral_port_exhaustion_reports_addr_in_use() {
  // Ports 40000..=65535, one per `:0` bind.
  const PORT_CNT: usize = u16::MAX as usize - 40_000 + 1;
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let mut sock_li = Vec::with_capacity(PORT_CNT);
  for _ in 0..PORT_CNT {
    let sock = open_sock(&driver, SockType::Stream);
    driver
      .tcp_bind(&sock, loopback(PORT_ANY))
      .expect("bind ephemeral");
    sock_li.push(sock);
  }
  // The range is walked to its end: the last successful bind took the top port.
  assert_eq!(
    driver
      .tcp_local_addr(sock_li.last().expect("one successful bind"))
      .expect("last local")
      .port(),
    u16::MAX
  );

  let extra = open_sock(&driver, SockType::Stream);
  let err = driver
    .tcp_bind(&extra, loopback(PORT_ANY))
    .expect_err("ephemeral range is full");
  assert_eq!(err.kind(), ErrorKind::AddrInUse);
  assert_eq!(
    driver
      .tcp_local_addr(&extra)
      .expect_err("a refused bind records no address")
      .kind(),
    ErrorKind::NotConnected
  );
}

#[test]
fn udp_bind_conflict_uses_wildcard_matching() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let wild = open_sock(&driver, SockType::Dgram);
  driver
    .udp_bind(&wild, SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT_ANY)))
    .expect("bind wildcard");
  let port = driver
    .udp_local_addr(&wild)
    .expect("wildcard address")
    .port();
  let lo = open_sock(&driver, SockType::Dgram);
  let err = driver
    .udp_bind(&lo, loopback(port))
    .expect_err("wildcard covers loopback");
  assert_eq!(err.kind(), ErrorKind::AddrInUse);
}

#[test]
fn reorder_completes_every_ready_candidate() {
  let chaos = ChaosCfg::new(1).with_reorder_pct(100);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  let mut a = pin!(driver.tcp_send(&first, b"a".to_vec()));
  let mut b = pin!(driver.tcp_send(&first, b"b".to_vec()));
  assert!(matches!(poll_once(a.as_mut()), Poll::Pending));
  assert!(matches!(poll_once(b.as_mut()), Poll::Pending));

  assert_eq!(
    driver.tick(),
    2,
    "reordering must not defer a ready candidate"
  );
  assert!(matches!(poll_once(a.as_mut()), Poll::Ready((Ok(1), _))));
  assert!(matches!(poll_once(b.as_mut()), Poll::Ready((Ok(1), _))));
  assert!(driver.chaos_stat().reorder_cnt > 0);

  // Both bytes reached the peer.
  let (res, buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 4]));
  assert_eq!(res.expect("recv"), 2);
  let mut got = buf[..2].to_vec();
  got.sort_unstable();
  assert_eq!(got, b"ab", "completion order must not drop a payload");
}

#[test]
fn reorder_completes_dropped_inflight_future_once() {
  let chaos = ChaosCfg::new(7).with_reorder_pct(100);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("new driver");
  let (first, second) = driver.tcp_pair().expect("tcp pair");
  let mut a = pin!(driver.tcp_send(&first, b"a".to_vec()));
  {
    let mut b = pin!(driver.tcp_send(&first, b"b".to_vec()));
    assert!(matches!(poll_once(a.as_mut()), Poll::Pending));
    assert!(matches!(poll_once(b.as_mut()), Poll::Pending));
  }

  // Dropping an in-flight future must cancel exactly its own operation while
  // the reordered completion still finishes every other ready candidate once.
  assert_eq!(
    driver.tick(),
    2,
    "live and cancelled ops each complete once"
  );
  assert_eq!(driver.chaos_stat().complete_cnt, 2);
  assert!(matches!(poll_once(a.as_mut()), Poll::Ready((Ok(1), _))));
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "every slot was released exactly once"
  );

  // The cancelled send never wrote its byte.
  let (res, buf) = block_on(&driver, driver.tcp_recv(&second, vec![0u8; 4]));
  assert_eq!(res.expect("recv"), 1);
  assert_eq!(&buf[..1], b"a");
}

/// A full pipe defers every stream write to a later retry tick. Reporting no
/// completion for those retries keeps the step's completion count honest, even
/// when reordering re-pops the deferred candidate in the same pass.
#[test]
fn wouldblock_retry_does_not_count_as_completion() {
  const CAP: usize = 4;
  let chaos = ChaosCfg::new(3).with_pipe_cap(CAP).with_reorder_pct(100);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("new driver");
  let (tx, rx) = driver.tcp_pair().expect("tcp pair");

  // Fill the pipe, so every later write parks on its retry tick.
  let (res, _buf) = block_on(&driver, driver.tcp_send(&tx, vec![0u8; CAP]));
  assert_eq!(res.expect("fill"), CAP);
  let before = driver.chaos_stat().complete_cnt;

  let mut first = pin!(driver.tcp_send(&tx, vec![1u8; 2 * CAP]));
  let mut second = pin!(driver.tcp_send(&tx, vec![2u8; 2 * CAP]));
  let mut blocked = pin!(driver.tcp_recv(&tx, vec![0u8; CAP]));
  assert!(poll_once(first.as_mut()).is_pending());
  assert!(poll_once(second.as_mut()).is_pending());
  assert!(poll_once(blocked.as_mut()).is_pending());

  // Full-pipe retries must not report a completion nor inflate the counter.
  assert_eq!(driver.tick(), 0, "a WouldBlock retry is not a completion");
  assert_eq!(driver.tick(), 0, "the retry backoff must survive reorder");
  assert_eq!(driver.chaos_stat().complete_cnt, before);

  // Draining the pipe lets both writes finish on their next retry tick.
  let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; CAP]));
  assert_eq!(res.expect("drain"), CAP);
  let mut drain_cnt = 1;
  let mut first_done = false;
  let mut second_done = false;
  for _ in 0..4 {
    let _ = driver.tick();
    if !first_done && let Poll::Ready((res, _)) = poll_once(first.as_mut()) {
      assert_eq!(res.expect("first send"), CAP);
      first_done = true;
    }
    if !second_done && let Poll::Ready((res, _)) = poll_once(second.as_mut()) {
      assert_eq!(res.expect("second send"), CAP);
      second_done = true;
    }
    if first_done && second_done {
      break;
    }
    // Free the room the first retry used so the other one can progress too.
    let (res, _buf) = block_on(&driver, driver.tcp_recv(&rx, vec![0u8; CAP]));
    assert_eq!(res.expect("drain retry"), CAP);
    drain_cnt += 1;
  }
  assert!(
    first_done && second_done,
    "drained pipe must complete both writes"
  );
  // Only the two writes joined the drains in completing.
  assert_eq!(driver.chaos_stat().complete_cnt, before + 2 + drain_cnt);
}

/// A bound UDS endpoint that never called `uds_listen` refuses connections and
/// leaves no client or server endpoint behind.
#[test]
fn uds_connect_requires_listening_endpoint() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("new driver");
  let path = Path::new("/hio_mock_uds_requires_listen.sock");
  let listener = driver.uds_bind(path.into_path_view()).expect("uds bind");
  assert_eq!(driver.live_ep_cnt(), 1, "bind creates one endpoint");

  let err = block_on(&driver, driver.uds_connect(path.into_path_view()))
    .expect_err("connect to an unlistened uds endpoint must fail");
  assert_eq!(err.kind(), ErrorKind::ConnectionRefused);
  assert_eq!(
    driver.live_ep_cnt(),
    1,
    "a refused connect must not leave a client endpoint behind"
  );

  // Once the endpoint listens, the same path connects and accepts normally.
  driver.uds_listen(&listener, 8).expect("uds listen");
  let client = block_on(&driver, driver.uds_connect(path.into_path_view())).expect("uds connect");
  let unbound = block_on(&driver, driver.uds_accept_unbound(&listener)).expect("uds accept");
  let server = driver.sock_adopt(unbound).expect("adopt accepted");
  let (res, _buf) = block_on(&driver, driver.uds_send(&client, b"ok".to_vec()));
  assert_eq!(res.expect("uds send"), 2);
  let (res, buf) = block_on(&driver, driver.uds_recv(&server, vec![0u8; 4]));
  assert_eq!(res.expect("uds recv"), 2);
  assert_eq!(&buf[..2], b"ok");
}
