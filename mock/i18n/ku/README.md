# hio_mock

Piştgira kaosê ya diyarker a hio ji bo xeleka bûyerên yek-daxl veqebirkina faîlê ya dubarebar, pergala pergalê û tora tena-bîrê, û saeta bi dest pêşxistinekî peyda dike. Ew kirîna, temamkirina, betalkirina û vegerandina karûbarên temamker di heman xeleka testê de dihêle, da ku rêyên bê-kopî, kirîna buferê û vegerandina rûpelê bêyî kerna rastî carina weşahandin.

## Nirxandina lezûnê

${ ./bench.md }

## Taybetmendiyên Sereke

- Veguhastina texmînê ya kernekî yekane: hemû karûbar li ser rêza hilberînê ya heman xêzê rêzdî dibin, li gorî tohmê dawîbûna derbasî, veguhastina kurt, qelsîbûna buffer-a birêdar û dawîbûna dereng têne veguhandin.
- Tabloya slotên parçe: `PagedSlab` bi rûpelên 4KB 64 slotên kar-derbasî li xwe digire; rûpelên tevahî vala li gorî astên moving average-ê yê eksponensiyel dema vebervekirina perîodîk an ji dest serber didin; vebervekirin `gen_floor` bilind dike, dawîbûna dereng li ser slotê dubare bikaranînê nayê lûtikandin.
- Bê-kopîya du-qonaxî: `tcp_send_zc` pêşî temamkirineke bi `MORE` werdigire, bufer hîn jî ji hêla kerna ve tê dayîn, paşê `NOTIF` karê biser dibire û heman blokekî dide veger. Dema kar tê avêtin, tîma `hio_slab::RawGuard` xwedîtiyê di slotê de dihêle, agahdarî tê û dide berdan.
- Hemanbûna karîgeriyê: `cap()` tenê karîgeriyên rastî yên pêkanînê rave dike, tora bîrê ne xaneya kerna TLS heye, lewma `ktls` nepênî ye.
- Paşxaneya tenê di bîrê de: `MockFs` dara peldankan û naveroka pelan diparêze; `MockNet` bi xelekeke byteyan dawiyên herikînê girêdide. Datagram piştgirî didin şandin û wergirtina komî, berdana parçeyan, şandin û wergirtina bi girêdayî (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL û bitên ragihandina tengavbûna eşkerekirî.
- Înjeksiyona sînyalan di rewşa bîrê de: `SignalState` bi lîsteya azad a slotan guhêdana `MockSignal` dihundirîne, `inject_signal` û `inject_signal_err` li gorî nîqaşa sînyalan ragihandin û astengiyan digirin, di navbera `await`ên li dû hev de bûyer windahî nabin, bêyî bîjeya sîstem û fermûyên atomîk.
- Saeta ji dest: `MockClock` dema sîstema karûbaran naxwîne, ji alî test-loopê ve gav bi gav pêşve diherike, her gava hilberînê bi rêkûpêk mîlîsaniyekê pêşve diherike.
- Vegerandina bi tohmê: heman tohmê `ChaosCfg` heman rêza texmînê çêdike, guherînên hejmarer û rûpelê slotan dikarin gav bi gav bên berhevkirin.

## Rêzkirinê Dosyan

| Dosya                    | Naver                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Bexşandina modulan, hemû navbera hawar ji kokê pakeyê têne bexşandin.                                |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` û rahiya rastîn.                              |
| `src/clock.rs`           | `MockClock` û negatîfê nanosecondê her mîlîsanîye.                                                   |
| `src/wake.rs`            | `MockWake`, tomarkirina vekirandinê ya xêza-cihê û hejmarê hilberînê.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` û lîsteya azad a slotên sînyalê.                                |
| `src/topo.rs`            | `MockTopo` û rêzkirina 12 prosesorên sabit.                                                          |
| `src/fs/`                | Dara peldankan a tenê di bîrê de ya `MockFs` û desteyên `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Pêkanîna di bîrê de ya `FsExtDriver` û `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` û `MockUnboundSock`.                          |
| `src/net_ext.rs`         | Rêzkirin, nêrîn û hashkirina datagraman a `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Simulasyona `ProcSpawnDriver`, `ShmDriver` û `TtyDriver`, herwiha `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Simulasyona `MountWatchDriver`, `WatchDriver` û `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` û jimartinên têxistina xerabiyên berfirehkirî.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, rêza karûbaran û karûbarên asînkron ên her cûreyî.                        |
| `examples/mock_chaos.rs` | Nîşandanê tevahî: topology, zero-copy, betalkirin, pel, buffer-a kirî, vebervekirina rûpelan û saet. |

## Bikaranîn û Navber

```rust
//! Xebata piştgira kaosê ya diyarker li ser hêla yek-xeletîn: topolojiya mîmûnî kontrol bike, bi bê-kopîya du-qonaxî şandin,
//! dema kerna hîn buferê di dest de be future betal bike, pelê mîmûnî bi rêyê bîşkîne nav soketa mîmûnî,
//! buferê werandina bûyî kirî bike û rûpelên slotê 4KB biçûk bike.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its scenario report to stdout"
)]

use core::num::NonZeroU32;
use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IntoPathView, IoDriver, NetDriver, OpenOpt, Placement,
  Platform, SendFileDriver, TcpDriver, Topology,
};

/// Tohma rahiya faîlê ya dubarebar.
const SEED: u64 = 0x5eed_cafe;
/// Bihêrzariya demostasyona bê-kopî.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Bihêrzariya nivîsînê nav pelê mîmûnî.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Bihêrzariya şandinê bo werandina bûyî.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Hejara nêyerosan ji bo mileyroyekî mîmûnî.
const NS_PER_MS: u64 = 1_000_000;
/// Hejara slotan di demostasyona biçûkkirina rûpelan de, ji du rûpelên 4KB zêdetir.
const BURST_CNT: usize = 130;

/// Di navbeynaviya pêşveketina xelekê de `fut` pirsîn bike heta temamkirinê.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Topolojiya 12 CPU, du xal û carekî danîna daxlê çap bike.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Bê-kopîya du-qonaxî ya şandinê biceribîne û heman buferê dide veger.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Qonaxa yekem: kerna `MORE` dide û buferê diparêze.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Qonaxa duyem: `NOTIF` future biser dibire û heman buferê dide veger.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Dema kerna hîn buferê di dest de be futureya bê-kopî bike qet.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // future qet bûye, lê slot hîn buferê di dest de ye.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Nav pelê mîmûnî binivîse, cihê bigire û bi rêyê bîşkîne nav soketa mîmûnî.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(
    driver,
    driver.file_open(Path::new("/mock.bin").into_path_view(), opt),
  )
  .expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Buferê werandina bûyî kirî bike û qutbûna veqebirkî qebûl bike.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Çend rûpelên slotê bi tije bike, paşê rûpelên vala bide veger dabeşker.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Temamkirina derêketî ya vegerandina rûpelan bike û qet bibe.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Du saetan bixwîne û dema driverê bi dest pêşde bike.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Hejmarokên ku motorê kaosê kom kirine çap bike.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(NonZeroU32::new(2).unwrap())
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

Nîşandana temam a xebatbar bibîne: [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Navber

### Hilberîn û Platform

`MockPlatform` `Platform` dihêle: `probe_topo` `MockTopo` vedigerîne, `new_driver` hilberîn û destê vekirandinê vedigerîne; cureyên girêdayî `Topo`, `Wake` û `Driver` bi rêzê `MockTopo`, `MockWake` û `MockDriver` in.

`MockDriver` rewşa hemû test-loopê li xwe digire, tenê li ser xêza ku wê çêkiriye dikare were bikaranîn.

- `new` / `with_chaos`: Li gorî `DriverCfg` driveyekî aram diafirîne, an jî bi konfîgurasyoneke eşkere ya kaosê re; her du jî `Rc<Self>` û `MockWake` vedigerînin. Geometriya `DriverCfg`-ê ya neqanûnî, berî ku rewşa driveyekê were qeydkirin, bi `InvalidInput` tê redkirin.
- `tick`: rêza parastî li lîsteya kar-derbasî vediguherîne û gava yekê pêşve diherîne, hejmara karûbarên dawîbûyî yên vê gavê vedigerîne.
- `advance_clock` / `now_ns`: dema simulasyonê ji dest pêşve diherîne an dixwîne.
- `chaos_stat`: mîna hejmareran vedigerîne.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: hejmara slotên kar-derbasî, hejmara rûpelên 4KB, destpêka nifşê û hejmara kumulatîf a rûpelên vebervekirî.
- `raw_wait_slot_cnt`: Hejmara resen a şikafên bendewariyê yên amade ye; sifir tê wateya ku tu şikaf venemanîne.
- `tcp_pair` / `uds_pair`: cûteyek xalên torê yên girêdayî çêdike.
- `set_direct_io`: hilbijêrin ka vekirina bê-bufer tê qebûlkirin an na.
- `take_wake_cnt` / `take_wake_record`: tomarkirina vekirandinê ya xêza-cihê dixwîne û sifir dike; ya duyemîn hûn çavkaniya dawî ya hilberînê ya li ser xêza xwedî ji `wake_from_core` tomarkirî jî vedigerîne.
- `Clock` dihêle: `now_ns` ber bi saeta simulasyonê ve derbas dike.
- Pêkanîna `IoDriver`: `flush_submit` rêza destpêkê diguherîne, `submit_wait` tenê yek gava mîmûnî pêşde dike û `timeout`ê bi qet dike, `reclaim_idle` rûpelên bêkar bi awayekî rast veger dide, `local_wake` mijoya biserbûnê ya xeleka wê vedide. Mock hêla rastîn napark: rewşa tor û pergalê ji xwedî-hêlê ye, di navbeynavî du gav de çavkaniya derve tune ye ku karûbarê temam bike; biserbûna dûr tenê `unpark` li xwedî-hêlê dike, divê parkkirina rastîn ji bo dîtinê hebe. Girtina rastîn jî diyarkerîyê ditirîne û Miri ji bo kontrolê nekar be, lewma semantiya çavdêrî divê bangkar temamkirinê bipirse û dîsa pêşde bide, ne bi semantiya girtinê ya `submit_wait` kerna tê fêmkirin.
- Dema heman demê `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` û `FsDriver` dihêlin, daxwaza pelan û soketan di heman lîsteya kar-derbasî de rêzdî dike.

### Mîna Kaos û Hejmarer

`ChaosCfg` rêjeya texmînê diyar dike; qada rêjeyan dema bi rêbazên `with_*` bên danîn heta 100 tên hemberkirin.

- `seed`: tohmê herika rasthatinî ya vegerandî.
- `reorder_pct`: rêjeya derbasbûna dawîbûnê.
- `short_io_pct`: rêjeya qutbûna veguhastinê.
- `short_max_len`: hejmara mezin a byteyên veguhastina kurt.
- `enobufs_pct`: rêjeya şerpeyîya dabeşkirina buffer-a birêdar.
- `zc_notif_delay_max`: Hejmara herî zêde ya pûlanên derengmayînê berî ragihandina bê-kopîkirinê; cureyê wê garantî dike ku ne sifir be.
- `stale_cqe_pct`: rêjeya dawîbûnên dereng bimayî.
- `reclaim_every_tick`: çend gavan carî rûpelên bêkar vebervekin, sifir tê girtin.
- `new`: mîna aram, texmînan neguhêre; `Default` wek `new(0)` ye.
- `stress`: mîna hêzdar, derbasbûn 40%, veguhastina kurt 35%, sînorê veguhastina kurt 64 byte, qelsîbûn 15%, derengîya agahînameyê 3 gav, dereng 30%, her 16 gavan vebervekirin.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: bi yekî yekî qada têkildar dagirtin.

`ChaosStat` hejmarokan diparêze: `submit_cnt` hejara kirînan, `complete_cnt` hejara temamkirinan, `reorder_cnt` hejara bê-dînamê, `short_io_cnt` hejara veguhastinên kurt, `enobufs_cnt` hejara qutbûnan (qutbûna kumpelê û qutbûna veqebirkî her du têne hesibandin), `zc_more_cnt` hejara temamkirinên pêşîn bi `MORE`, `zc_notif_cnt` hejara temamkirinên agahdarîyê, `cancel_cnt` hejara karûbarên di nav de ku qet kirine, `orphan_drop_cnt` hejara slotên bê-xwedî yên berdayî (slotên bê-xwedî yên di temamkirinê de berdayî û xalên bê-xwedî yên di her hêlê de di dema analîzê de berdayî her du têne hesibandin), `stale_cqe_injected_cnt` hejara temamkirinên derêketî yên veqebirkî, `stale_cqe_ignored_cnt` hejara temamkirinên derêketî yên qetkirî, `reclaim_page_cnt` hejara rûpelên vegerdayî.

`is_enobufs` dîtin bike ka faîl qutbûna veqebirkî ye an na: wek `OutOfMemory` hate dabeşkirin, û kodê sîstemê wek nîşana veqebirkî `105` ye. Nirxa faîlê bê-allokasyonê ye, qutbûna kumpelê û qutbûna veqebirkî heman faîlê vedigerîne.

### Topology

`MockTopo` 2 nûsên bîrê-ne-heman-destgirî simule dike; her nûsek 2 prosesorên performans û 2 prosesorên aramhêl hebûn, her prosesorê performansê bi 2 biraştên hyperthread, bi tevahî 12 prosesorên lojîkî.

- `new` / `with_cpu_li` / `Default`: rêzkirina bingehîn çêdike, an li gorî lîsteya prosesorên ji alî bixwîner ve hatiye dayîn çêdike.
- `reset_pin`: tomarkirina girêdana prosesorê ya xêza nûn de paşde dike.
- `Topology`: `probe` rêzkirina sabît vedigerîne, `allowed_cpu_li` lîsteya prosesoran dide, `pin_current` prosesorê niha tomarkirî dike, `pin_verify` tomarkirinê kontrol dike.

### Vekirandin

`MockWake` destê vekirandinê ya di navbera xêzan de ye, `RemoteWake` dihêle.

- `wake` / `wake_from_core`: li ser xêza xwedî hejmarer zêde dike, `wake_from_core` hûn çavkaniya hilberînê jî tomarkirî dike; li ser xêzek din her du tenê `Thread::unpark` werdigirin, tomarkirina xêza-cihê nayê guhertin.
- Vekirandinên piştî hilweşîna hilberînê nayên dubare tomarkirin; tabloya vekirandinê ya xêza-cihê nayê mamdekirin.
- `MockDriver::take_wake_record` hejmarer û çavkaniya dawî ya hilberînê dixwîne û sifir dike; `take_wake_cnt` tenê hejmarer vedigerîne, her wiha vê tomarkirinê sifir dike.

### Saet

`MockClock` saeta monoton e ku dema sîstema karûbaran naxwîne.

- `new`: li dema sifir disekine.
- `now_ns` / `tick_cnt`: nanosecondên niha û hejmara gavan êrê çalakbûyî.
- `advance` / `advance_ns`: li gorî navbêna demê an hejmara nanosecanan pêşve diherike, bi komkirina saturasyon.
- `step_tick`: hejmara nanosecan a dayî pêşve diherîne û hejmarê gavan yek zêde dike.
- `Clock::now_ns`: wekî rêbaza xwe navê wek hev e, ber heman xwendinê ve derbas dike.

### Sîstema Pelan

`MockFs` bernameya bi bîrê tenê ya li dû `FsDriver` e: kokê peldank `/` e, rêzik bi `/` û `\` tên dabeşkirin û `.` û `..` tên jêbirin, her pelê vebûyî bi destekî têkildar e, lîsteya peldank bi navî re rêz dike. `MockFile` destekî bi hejmarê ye, `Debug` dihêle.

- Dema vekirinê `direct`、`create`、`create_new` û `truncate` tên kontrolkirin; rêya dê divê peldanek be. Di afirandina bi destê tenê de, heke navekî jixwe bi kar be (tevî girêdanên sembolîk ên belengaz), `AlreadyExists` tê vegerandin û girêdanên dawiya navê nayên şopandin.
- Bi tenê vekirina bi modê zêdekirinê destûra nivîsandinê tê bidestxistin, û nivîsandin her tim li dawiya pelê pêk tê; ji bo pelên nû bitên destûrê yên aliyê bangker radest kiriya tên bikaranîn, umask-a hostê nayê sepandin, û vekirina ji nû ve destûrên heyî naguherîne.
- Xwendin û nivîsandin li gorî moda vekirinê destûran tên kontrolkirin; nivîsandina bi modê zêdekirinê li dawiya pelê pêk tê; nivîsandina nevala pelê bi sifir berfireh dike; nivîsandina vala sifir vedigerîne, dirêjahî û demnîşan naguhere; `file_alloc` tenê kapasîteyê veqetîne; `file_set_len` dirêjahiyê diguherîne; dirêjahiyên derveyî qada adresê tên redkirin, û têkçûna veqetandinê kêmbûna bîranînê vedigerîne.
- Handleyên resen ên qeydkirî modê vekirinê yê dema qeydkirinê û zindîbûna inodeyê diparêzin; tenê carekê dikarin bên derbasbûn, û girtina piştî derbasbûnê referansa berê berdidin.
- Karûbarên peldank çêkirin, çêkirina recursive, jêbirina pelan, jêbirina peldank vala, navandin, synchronîzekirina peldank û lîsteyê vedigire; kokê peldank nayê jêbirin an navandin, navandin nayê ku peldank di bin-darê xwe de bike.
- Rêza ne-UTF-8-a serkeftî, derbaza navbera bîrê, peldank ne-vala û rewşên din wekî `io::ErrorKind`-a têkildar tên veguhertin.

Tîpa girêdayî `File` ya `FsDriver` wek `MockFile` e, rêyên wê `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` dihewînin.

`send_file_raw` ya `SendFileDriver` navbera destpêkê ya dayî ji pella simulasyonê dixwîne û dike ser xala torê, hejmara rastîn a byteyan vedigerîne.

### Kûpa Buffer û Soketan

`MockBufPool` ji alî `NetDriver::buf_pool_new` ve tê çêkirin, hejmarek sabît a blokên sifirkirî dihêle.

- `total_cap` / `buf_len` / `free_cnt`: hejmara blokên tevahî, hejmara byteyan a her blok û hejmara niha ya bêkar.
- Qebûnkirina blokekê faîla `ENOBUFS` nîşan dide, qutbûna veqebirkî jî heman faîlê dike; `buf_acquire` û rêyên werandina bûyî heman hejmara veqebirkî parve dikin, lewma qutbûna kumpelê ya werandina UDP ya bûyî di mock de jî tê dîtin.
- `MockManagedBuf` bloka kirî ye: `as_slice` pêşîya sereke ya sêwirandî dide, `cap` qabiliyeta tevahî ya blokê dide; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` û `SetLen` dihêlin; dema hilweşînê bloka kûpa vedidê.

`MockSock` mijoka soketa li ser driverê qeydkirî ye. `MockUnboundSock` mijoyek e ku driverê vekirîye lê hîn nê xeleka bûyeran daye; `sock_adopt` driver û xwedî-hêlê kontrol dike, mijoyên derve `Unsupported` nîşan didin; mijoyên qebûlkirî lê bê-xwedî, di heman hêlê de an hêla din de di dema analîzê de, hejmara xalê li ser rêza berdana parve ya driverê dinivîsin, driver di gava xwe ya piştre berê dide, li gorî `Send` û serkeftina xwedîtiya xêzikî ya `UnboundSock`.

Rêbazên `NetDriver` hûn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` û `sock_close`; rêbazên du yên ji soketa stdlibê girtin `Unsupported` vedigerîne.

`TcpDriver` fonksiyonên `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` û `tcp_shutdown` vedigire; `tcp_connect_with` pêşî girêdanê pêk tîne, paşê bufferê dişîne. Girêdanên ku bi guhdarîkirina wildcard tên qebûlkirin, armanca dial-up a xerîwar wekî adresa herêmî bi kar tînin; dema portên demkî biqedînin, bindkirin `AddrInUse` dipêşkeve. `accept` li ser soketeke herikînê ku `listen` lê nehatiye bangkirin, bi `InvalidInput` bi dawî dibe.

`UdpDriver` fonksiyonên `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` û `udp_send_gso` vedigire; herwiha fonksiyonên ne-blokker ên `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` û `try_send_gso` hene. `udp_recv_meta_from` û rêyên komî heman metadanayê ragihînin: `len` ji kapasîteya tampona wergirtinê zêdetir nabe, `truncated` nîşan dide ku datagram hatiye kurtkirin, mezinahiya parçeyan û bitên ECN bi awayê xwe tên parastin; `udp_recv_managed_from` ya standard bi `buf_acquire` blok distîne û têxistina qutbûnê bi blokên din ên rêvebirî re parve dike. Navekî standard ê parçeyan 1472 byte ye; portên demkî yên datagraman ji 50000 tên belavkirin û dema biqedînin, di girêdanê de `AddrInUse` tê ragihandin.

`UdsDriver` hûn `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` vedigire; tabloya guhdarîkirina rêzikê piştrast dike ku heman rêzik tenê carek tê guhdarîkirin, navbêna cihî bi navbêna ne-destnîşankirî tê nîşandan.

### Sîmulasyona firehkirî ya koseyê

- `ExtChaosCfg` û `ExtChaosStat`: bi awayekî cuda qirêjiya guhêdana gotaran (`watch_overflow_pct`), nerêzkirî (`watch_reorder_pct`), têkiliya kilîdê baytî (`lock_conflict_pct`), sînorê kouta handleyên UDS (`handle_quota_cap`) û qutkirina peyama kontrolê (`cmsg_trunc_pct`) di nav de injekt dikin.
- Mîmardariya girtinê: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, girêdana hişk, girêdana nerm, kilîda rêyê, nîşana demê û xwendin û nivîsandina vektorî), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` û `TtyDriver`, hemû li ser hêza yekane bê bîjeya sîstem in û li gorî lêkolînên hişyar a Miri hevseng in.
- Desteyên têkildar: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ji bo vê pidê `MockSpawnRecord` vedigire, ku bername, parametre, hawîrdor, peldanka kar, desteyên mîrasgirtî, sinyalên hatine belavkirin û rewşa rawestandî tomar dike.

## Fîrîka nirxandina lezûnê

${ ./bench/detail.md }
