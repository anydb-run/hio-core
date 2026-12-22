# hio_mock

Ang deterministikong kaos-backend ng hio, na nagbibigay ng makapagtikim na fault injection, purong-inaang filesystem at network, at manual na clock para sa single-core event loop. Tinutulak nito ang pagsusumite, pagkumpleto, pagkansela, at pagbuhol ng mga operasyong nagtatapos sa iisang test loop, upang ang mga daanan ng zero-copy, pag-utang ng buffer, at pagbuhol ng pahina ay maaaring paulit-ulit na ma-verify nang walang totoo na kernel.

## Pagsusuri ng Pagganap

${ ./bench.md }

## Pangunahing mga Tampok

- Single-core fault injection: lahat ng operasyon ay naka-queue sa driver ng iisang thread, at ayon sa seed ay nag-i-inject ng out-of-order completions, short transfers, managed buffer exhaustion, at late completions.
- Paged slot table: ang `PagedSlab` ay naglalaman ng 64 na in-flight slot sa 4KB page; ang ganap na walang laman na page ay pinapakawalan sa periodic o manual reclamation ayon sa exponential moving average waterline; ang reclamation ay nagtataas ng `gen_floor`, kaya ang mga late completion ay hindi tumatama sa mga na-reuse na slot.
- Dalawang-yahang zero-copy: tinatanggap muna ng `tcp_send_zc` ang pagkumpleto na may `MORE`, at ang buffer ay hinarap pa rin ng kernel; katapos, ang `NOTIF` ang nakakaigsi sa task at bumabawi ng iisang blok; kapag tinapon ang task, ang `hio_slab::RawGuard` token ay nilalagay ang ownership sa slot, at kapag dumarating ang abiso, nililabas.
- Pagganap na nakasundo: ang `cap()` ay nagdedeklar lamang ng kakayahan ng totoong implementation; walang kernel TLS descriptor ang in-memory network, kaya't `false` ang `ktls`.
- Backend na purong nasa memorya: Iniimbak ng `MockFs` ang directory tree at nilalaman ng mga file, ikinokonekta ng `MockNet` ang mga stream endpoint gamit ang byte ring, at sinusuportahan ng mga datagram ang batch na pagpapadala at pagtanggap, segmentation offload, connected na pagpapadala at pagtanggap (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL, at mga bit ng explicit congestion notification.
- Pag-inject ng signal sa memorya: ginagamit ng `SignalState` ang slot free list upang pangangasiwanan ang pag-monitor ng `MockSignal`, at ang `inject_signal` at `inject_signal_err` ay latched ang delivery at fault ayon sa signal bitmap; walang nawawastong event sa pagitan ng magkaugnay na `await`, at hindi kailangan ng system call at atomic instruction.
- Manual clock: ang `MockClock` ay hindi nagbabasa ng oras ng operating system; ito ay pinapausad ng test loop nang hakbang-hakbang, at ang driver ay umuusad nang eksaktong isang millisecond bawat hakbang.
- Reproducible ang seed: ang magkaparehong seed ng `ChaosCfg` ay gumagawa ng magkaparehong fault sequence; ang mga pagbabago sa counter at slot page ay maihahambing bawat hakbang.

## Layout ng File

| File                     | Nilalaman                                                                                             |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Mga module export; ang lahat ng public interface ay ini-import mula sa package root.                  |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` at random stream.                              |
| `src/clock.rs`           | `MockClock` at ang nanosecond constant bawat millisecond.                                             |
| `src/wake.rs`            | `MockWake`, thread-local wake registration, at driver ID.                                             |
| `src/signal.rs`          | `SignalState`, `MockSignal`, at slot free list ng signal.                                |
| `src/topo.rs`            | `MockTopo` at ang fixed na 12-processor layout.                                                       |
| `src/fs/`                | Purong in-memory na directory tree ng `MockFs` at mga handle ng `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Mga in-memory na implementasyon ng `FsExtDriver` at `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock`, at `MockUnboundSock`.                         |
| `src/net_ext.rs`         | Pag-tune, pag-peek, at pag-hash ng datagram para sa `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Mga simulasyon ng `ProcSpawnDriver`, `ShmDriver`, at `TtyDriver`, pati na rin ang `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Mga simulasyon ng `MountWatchDriver`, `WatchDriver`, at `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat`, at mga counter ng fault injection para sa mga extension.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operation queue at iba't ibang asynchronous task.                        |
| `examples/mock_chaos.rs` | Kumpletong demo: topology, zero-copy, cancellation, file, buffer leasing, page reclamation, at clock. |

## Paggamit at Interface

```rust
//! Ikinikilos ang deterministikong kaos-backend sa isang thread: pumipili ng simulated topology, gumagamit ng dalawang-yahang zero-copy send,
//! nakakakansela ng future habang hinarap pa ng kernel ang buffer, inuusad ang simulated file patai sa simulated socket,
//! nag-utang ng managed receive buffer at inuubos ang 4KB slot page.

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

/// Seed ng makapagtikim na fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload ng zero-copy demo.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload na isusulat sa simulated file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload na ipapasok sa managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Bilang ng nanosecond para sa isang simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Bilang ng slot na na-submit sa page shrink demo, lalampas sa dalawang 4KB page.
const BURST_CNT: usize = 130;

/// Pinupulag ang `fut` sa pagitan ng bawat loop step hanggang kumpleto.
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

/// Ipinapakita ang topology ng 12 CPU, 2 node, at isang core placement.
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

/// Ginagawang dalawang-yahang zero-copy send at bumabawi ng iisang buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Unang yain: ini-deliver ng kernel ang `MORE` at pinapanatili ang buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Ikalawang yain: iniiwan ng `NOTIF` ang future at bumabawi ng iisang buffer.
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

/// Tinatapon ang zero-copy future habang hinarap pa ng kernel ang buffer.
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

  // Walang future na, pero hinarap pa rin ng slot ang buffer.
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

/// Isinusulat sa simulated file, pinapalit ang space, at inuusad patai sa simulated socket.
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

/// Nag-utang ng managed receive buffer at tumatanggap ng injected exhaustion.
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

/// Pinupuno ang ilang slot page, tapos ibinalik ang idle page sa allocator.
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
  // Hinaharap ang na-arrival na late completion ng reclaimed page na tinatapon.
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

/// Binabasa ang dalawang clock at manu-manong inilakad ang driver time.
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

/// Ipinapakita ang mga counter na na-kolektahin ng chaos engine.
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

Tingnan ang [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) para sa kumpletong demo na maaaring patakbuhin.

## Interface

### Driver at Platform

Nag-implement ang `MockPlatform` ng `Platform`: ang `probe_topo` ay nagbabalik ng `MockTopo`, ang `new_driver` ay nagbabalik ng driver at wake handle; ang mga associated type na `Topo`, `Wake`, at `Driver` ay `MockTopo`, `MockWake`, at `MockDriver` ayon sa pagkakasunod.

Ang `MockDriver` ang may hawak ng state ng buong test loop; magagamit lamang ito sa thread na gumawa nito.

- `new` / `with_chaos`: Ayon sa `DriverCfg`, lumilikha ng isang payapang driver, o may kasamang hayagang pagsasaayos ng chaos; parehong nagbabalik ng `Rc<Self>` at `MockWake`. Ang hindi balidong geometriya ng `DriverCfg` ay agad na tinatanggihan bilang `InvalidInput` bago pa man mairehistro ang anumang estado ng driver.
- `tick`: inililipat ang staged queue papunta sa in-flight list at sumusulong ng isang hakbang, at ibinabalik ang bilang ng mga operasyong natapos sa hakbang na ito.
- `advance_clock` / `now_ns`: manu-manong pagsulong o pagbasa ng simulated time.
- `chaos_stat`: kukunin ang snapshot ng mga counter.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: bilang ng in-flight slot, bilang ng 4KB page, generation floor, at cumulative reclaimed page count.
- `raw_wait_slot_cnt`: Oras na bilang ng mga ready na wait slot; kung zero, nangangahulugang walang slot na nalilikas.
- `tcp_pair` / `uds_pair`: gumagawa ng pares ng konektadong stream endpoint.
- `set_direct_io`: pumili kung tinatanggap ang unbuffered open.
- `take_wake_cnt` / `take_wake_record`: binabasa at ini-reset sa zero ang local wake record; ibinabalik din ng huli ang pinakahuling source core na nairehistro sa owner thread gamit ang `wake_from_core`.
- Nag-implement ng `Clock`: ang `now_ns` ay ipinapasa sa simulated clock.
- Implementation ng `IoDriver`: inilalipat ng `flush_submit` ang staging queue, ang `submit_wait` ay pinag-aangat ng isang virtual step at pinag-aabangan ang `timeout`, inuubos agad ng `reclaim_idle` ang mga idle page, ibinalik ng `local_wake` ang wake handle na nakatutukoy sa loop na ito. Huwag ng mock mag-park ng totoo na thread: ang network at file states ay kabilang sa owner thread, sa pagitan ng dalawang step walang panlabas na pinagmumulan na makakamumpletuhin ang operasyon; ang remote wake ay `unpark` lamang ang owner thread, kailangan ng totoo na park upang mabuhay. Ang totoo na blocking ay susabayan din ang determinism at lalagayan ang Miri na hindi ma-check, kaya ang wait semantics ay kailangan ng tawag ng caller na mag-poll ng completion at mag-advance ulit, hindi maunawaan gamit ang blocking semantics ng kernel `submit_wait`.
- Sabay ding nag-implement ng `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, at `FsDriver`, at inilalagay ang file at socket request sa iisang in-flight list.

### Chaos Configuration at mga Counter

Ang `ChaosCfg` ay naglalarawan ng fault rates; ang mga percent field ay naka-clamp sa 100 kapag itinakda sa pamamagitan ng `with_*` na mga method.

- `seed`: seed ng reproducible random stream.
- `reorder_pct`: porsyento ng out-of-order completion.
- `short_io_pct`: porsyento ng short transfer.
- `short_max_len`: maximum na bytes ng short transfer.
- `enobufs_pct`: porsyento ng nabigong managed buffer allocation.
- `zc_notif_delay_max`: Pinakamataas na bilang ng delay tick bago ang zero-copy notification, na ginagarantiyahan ng tipo na hindi zero.
- `stale_cqe_pct`: porsyento ng mga late completion na iniiwan.
- `reclaim_every_tick`: tuwing ilang tick nire-reclaim ang idle page; ang zero ay nagsasara nito.
- `new`: calm configuration na walang fault injection; ang `Default` ay katumbas ng `new(0)`.
- `stress`: high-intensity configuration; 40% out-of-order, 35% short transfer, 64-byte na short transfer limit, 15% exhaustion, 3-tick notification delay, 30% late, at reclamation tuwing 16 tick.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ine-override nang isa-isa ang kaukulang field.

`ChaosStat` ay nagpapatag ng mga counter: `submit_cnt` bilang ng submit, `complete_cnt` bilang ng complete, `reorder_cnt` bilang ng reorder, `short_io_cnt` bilang ng maikling transfer, `enobufs_cnt` bilang ng exhaustion (sowang pool exhaustion at injected exhaustion ay binibilang), `zc_more_cnt` bilang ng unang completion na may `MORE`, `zc_notif_cnt` bilang ng notification completion, `cancel_cnt` bilang ng in-flight task na tinapon, `orphan_drop_cnt` bilang ng orphan slot na nilabas (sowang orphan slot na inilabas sa completion at unadopted endpoint na inilabas sa destructor ng anumang thread ay binibilang), `stale_cqe_injected_cnt` bilang ng injected late completion, `stale_cqe_ignored_cnt` bilang ng tinapon na late completion, `reclaim_page_cnt` bilang ng reclaimed page.

`is_enobufs` ay humuhusga kung ang error ay injected exhaustion: inaklasipiko bilang `OutOfMemory`, at ang system code ay pantay sa injected marker `105`. Zero allocation ang error value; ang pool exhaustion at injected exhaustion ay bumubalik ng iisang error.

### Topology

Ang `MockTopo` ay nag-simulate ng 2 NUMA node; bawat node ay may 2 performance core at 2 efficiency core, at bawat performance core ay may 2 hyperthread sibling, kaya 12 logical processor sa kabuuan.

- `new` / `with_cpu_li` / `Default`: gumagawa ng default layout, o gumagawa ayon sa processor list na ibinigay ng caller.
- `reset_pin`: nililinis ang CPU pinning record ng kasalukuyang thread.
- `Topology`: ang `probe` ay nagbabalik ng fixed layout, ang `allowed_cpu_li` ay nagbibigay ng processor list, ang `pin_current` ay nagtatala ng kasalukuyang processor, at ang `pin_verify` ay nagbe-verify ng record.

### Wakeup

Ang `MockWake` ay cross-thread wake handle at nag-implement ng `RemoteWake`.

- `wake` / `wake_from_core`: nagdadagdag ng counter sa owner thread; ang `wake_from_core` ay nagtatala rin ng source core; sa ibang thread, parehong tumatawag lamang ng `Thread::unpark` at hindi nire-rewrite ang registration table.
- Ang wakeup na dumarating pagkatapos ma-destroy ang driver ay hindi muling gumagawa ng registration entry; hindi nanatili ang thread-local registration table.
- Binabasa at ini-reset sa zero ng `MockDriver::take_wake_record` ang counter at pinakabagong source core; ang `take_wake_cnt` ay ibinabalik lamang ang counter, at ini-reset din sa zero ang record na iyon.

### Clock

Ang `MockClock` ay monotonic clock na hindi nagbabasa ng operating system time.

- `new`: nananatili sa zero time.
- `now_ns` / `tick_cnt`: kasalukuyang bilang ng nanosecond at bilang ng nagawang hakbang.
- `advance` / `advance_ns`: sumusulong ayon sa time interval o nanosecond count, na may saturating addition.
- `step_tick`: isinusulong ang ibinigay na nanosecond count at dinadagdagan ng isa ang step count.
- `Clock::now_ns`: kaparehong pangalan ng inherent method, at ipinapasa sa parehong reading.

### Filesystem

Ang `MockFs` ay pure in-memory implementation sa likod ng `FsDriver`: ang root directory ay `/`; hinahati ang path ayon sa `/` at `\` at nire-resolve ang `.` at `..`; bawat bukas na file ay may katumbas na isang handle; ang directory list ay pinagso-sort ayon sa pangalan. Ang `MockFile` ay handle na may numero at nag-implement ng `Debug`.

- Kapag binubuksan, sinusuri ang `direct`, `create`, `create_new`, at `truncate`; dapat ay isang direktoryo ang parent path. Kung ang exclusive na paglikha ay makatagpo ng pangalang ginagamit na (kasama ang mga dangling na symbolic link), magbabalik ito ng `AlreadyExists`, at hindi susundan ang huling link.
- Ang pagbubukas sa append mode lamang ay nagbibigay na ng pahintulot sa pagsulat, at ang lahat ng pagsulat ay laging mapupunta sa dulo ng file. Ang mga bagong file ay gumagamit ng permission bits na ipinasa ng tumatawag, hindi inilalapat ang umask ng host, at ang muling pagbubukas ay hindi nagbabago sa umiiral na mga pahintulot.
- Ang mga pahintulot sa pagbasa at pagsulat ay sinusuri ayon sa mode noong binuksan; ang pagsulat sa append mode ay mapupunta sa dulo ng file; ang hindi walang laman na pagsulat ay mag-e-expand ng file gamit ang zero; ang walang laman na pagsulat ay magbabalik ng zero, habang hindi babaguhin ang haba at timestamp; ang `file_alloc` ay magrereserba lamang ng kapasidad; ang `file_set_len` ay mag-a-adjust ng haba; ang haba na lampas sa address space ay tatanggihan, at ang pagkabigo sa reserba ay magbabalik ng out-of-memory.
- Ang mga narehistrong raw handle ay mananatili sa open mode at buhay na inode noong irehistro, at maaari lamang kunin nang isang beses. Ang pagsasara pagkatapos makuha ay magpapalaya sa orihinal na reference.
- Saklaw ng directory operations ang paggawa, recursive na paggawa, pagtanggal ng file, pagtanggal ng walang lamang directory, pag-rename, directory sync, at pag-list; hindi matatanggal o mare-rename ang root directory; hindi maisasalin ng rename ang isang directory papunta sa sarili nitong subtree.
- Ang mga kaso tulad ng path na hindi valid na UTF-8, overflow ng range sa address space, at hindi walang laman na directory ay napa-map sa kaukulang `io::ErrorKind`.

Ang associated type `File` ng `FsDriver` ay `MockFile`; mga method ay kasama ang `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Ang `send_file_raw` ng `SendFileDriver` ay nagbabasa ng tinukoy na range mula sa simulated file at nagsusulat sa stream endpoint, at ibinabalik ang aktwal na bilang ng byte.

### Buffer Pool at Socket

Ang `MockBufPool` ay ginagawa ng `NetDriver::buf_pool_new` at nag-iimbak ng fixed na bilang ng zero-initialized na block.

- `total_cap` / `buf_len` / `free_cnt`: kabuuang bilang ng block, bytes bawat block, at kasalukuyang bilang ng libre.
- Ang block fetch failure ay nag-uulat ng `ENOBUFS`; ang injected exhaustion ay dumadaloy sa iisang error; ang `buf_acquire` at bawat managed receive path ay may kasamang injection count, kaya ang UDP managed receive pool exhaustion sa mock ay makikita rin.
- Ang `MockManagedBuf` ay isang leased block: ibinibigay ng `as_slice` ang na-initialize na prefix, ibinibigay ng `cap` ang buong block capacity, at nag-implement ito ng `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, at `SetLen`; kapag na-destruct, ibinabalik ang block sa pool.

Ang `MockSock` ay isang socket handle na naka-register sa driver. Ang `MockUnboundSock` ay handle na binuksan ng driver pero hindi pa isinaup sa event loop; pinipili ng `sock_adopt` ang driver at owner thread, ang panlabas na handle ay nag-uulat ng `Unsupported`; ang tinanggap pero hindi pa inadopt na handle, anuman ang thread sa destructor, isinusulat ang endpoint number sa shared free queue ng driver, ibinubuga ng next step ng driver, sumusunod sa `Send` at linear ownership contract ng `UnboundSock`.

Kasama sa mga method ng `NetDriver` ang `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, at `sock_close`; ang dalawang method na nag-a-adopt mula sa standard library socket ay nagbabalik ng `Unsupported`.

Ang `TcpDriver` ay nag-o-override sa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, at `tcp_shutdown`; ang `tcp_connect_with` ay kumokonekta muna bago ipadala ang buffer. Ang mga koneksyong tinanggap mula sa wildcard listening ay ginagamit ang target ng client dial bilang lokal na address; kapag naubos na ang mga temporary port, ang binding ay magbabalik ng `AddrInUse`. Ang pag-execute ng accept sa isang stream socket na hindi tumawag ng `listen` ay makakamit bilang `InvalidInput`.

Sinasaklaw ng `UdpDriver` ang `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch`, at `udp_send_gso`, bukod pa sa mga nonblocking na `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch`, at `try_send_gso`. Nag-uulat ang `udp_recv_meta_from` at mga batch path ng iisang metadata: hindi hihigit ang `len` sa kapasidad ng receive buffer, minamarkahan ng `truncated` ang pinutol na datagram, at pinananatili nang walang pagbabago ang segment size at mga ECN bit; kumukuha ng buffer ang default na `udp_recv_managed_from` sa pamamagitan ng `buf_acquire`, at pinaghahatian nito at ng iba pang managed na pagkuha ng buffer ang exhaustion injection. Ang default na segment payload ay 1472 byte, inilalaan ang mga ephemeral port ng datagram simula sa 50000, at kapag naubos ang mga ito, nagbabalik ang bind ng `AddrInUse`.

Saklaw ng `UdsDriver` ang `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, at `uds_shutdown`; sinisiguro ng path listen table na ang isang path ay maaaring i-bind nang isang beses lamang; ang local address ay kinakatawan ng unspecified address.

### Pagpapalawak ng Chaos Simulation

- `ExtChaosCfg` at `ExtChaosStat`: inihuhukay ang directory watch overflow (`watch_overflow_pct`), out-of-order (`watch_reorder_pct`), byte lock conflict (`lock_conflict_pct`), UDS handle quota cap (`handle_quota_cap`), at control message truncation (`cmsg_trunc_pct`).
- Coverage contract: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, hard link, soft link, range lock, timestamp at vector read/write), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` at `TtyDriver` — lahat ay nasa single-core, walang system call, at naaangkop sa strict check ng Miri.
- Mga kaukulang handle: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; nagbabalik ang `MockDriver::proc_record` ng `MockSpawnRecord` para sa pid na iyon, na nagtatala ng programa, mga argumento, environment, working directory, mga na-inherit na handle, mga naipadalang signal, at pending na estado.

## Detalye ng Pagsusuri ng Pagganap

${ ./bench/detail.md }
