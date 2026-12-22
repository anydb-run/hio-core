# hio_mock

Cefndir caotig dewisol hio, sy'n darparu mewnosod methiant adnabyddadwy, system ffeiliau a rhwydwaith mewn gofod pur, a chloc sydd yn cael ei symud yn llaw, ar gyfer cylch digwyddiadau un-cerrynt. Mae'n trefnu cyflwyno, gorffenedig, canslo a chymeryd gweithrediadau gorffenedig mewn un cylch prawf unigol, gan roi llwybrau heb gopi, gorchymwysu buffer a chymeryd tudalen i gael eu dilysuo'n brawf heb gronfyn go iawn.

## Mesuriad Perfformiad

${ ./bench.md }

## Nodweddau craidd

- Mewnsod gwall craidd-sengl: Mae pob gweithred ar y gweithlín un yn cael ei chwedlanu ar y gyrrwr; yn ôl y grib, mae cwblhau anraddol, trosglwyddiadau byr, methu byffer gweddi a chwblhau argeiddig yn cael eu mewnosod.
- Tafle slot tudalennog: Mae `PagedSlab` yn dal 64 slot ar gael mewn tudalennau 4KB; mae tudalennau yn hollol wag yn cael eu rhyddhau ar lefel cyfartaledd symudol esbonyddol ar ailgallu cyfnodol neu ddwlesol; mae ailgallu'n codi `gen_floor`, nid yw cwblhau argeiddig yn taro slot ailgymeredig.
- Dau gyfnod heb gopi: mae `tcp_send_zc` yn derbyn gorffenedig gyda `MORE` yn gyntaf, mae'r buffer yn parhau i gael ei gadw gan y cronfyn, yna mae `NOTIF` yn deffro'r tasg ac yn dychwelyd yr un bloc; pan gaiff y tasg ei chael i ffwrdd, mae tocyn `hio_slab::RawGuard` yn gadael perchnogaeth yn y slot, a chaiff ei rhyddhau pan fydd y hysbysiad yn cyrraedd.
- Cydbwyso gallu: dim ond gallu gweithredol y mae `cap()` yn datgan, nid oes disgrifiwr TLS cronfyn mewn rhwydwaith mewn gofod, felly mae `ktls` yn ffug.
- Pur-ffin cefndir: mae `MockFs` yn cadw'r goeden gyfeiriadur a chynnwys y ffeiliau; mae `MockNet` yn cysylltu terfynolion llif trwy gylch bytedau. Mae datganiadau data yn cefnodi anfon a derbyn ar y cyd, gollwng segmentaidd, anfon a derbyn ar gysylltiadau (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL a phaddonau hysbysiad cyngestion eglur.
- Injeccio signalau mewnol: mae `SignalState` yn cadw monitor `MockSignal` drwy rhestr rhydd slotiau, ac mae `inject_signal` a `inject_signal_err` yn llythio gwythiadau a gwallau yn ôl map gwybodaeth signal; nid yw digwyddiadau yn cael eu colli rhwng `await` cynllunol, dim galwydd system na chyfeiriadau atomig yn rhaid.
- Cloc llaw: Nid yw `MockClock` yn darllen amser y gweithrediad; mae'n cael ei simud gam wrth gam gan y cylch prawf, a mae'r gyrrwr yn symud un milieiliad ymlaen bob gam.
- Ailgyfatebydd grib: Mae grib `ChaosCfg` yr un fath yn cynhyrchu'r un drefn o wallau, ac mae newidiadau cyfrifwyr a chodi tudalennau slots yn cael eu cymharu gam wrth gam.

## Dosbarthiad ffeiliau

| Ffeil                    | Cynnwys                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Allwadau meudraidd; mae pob rhyngwyneb cyhoeddus yn cael ei fewnforio o wreidd y pac.            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` a llif ar hap.                              |
| `src/clock.rs`           | `MockClock` a chysonyn nionilltrefi fesul milieiliad.                                            |
| `src/wake.rs`            | `MockWake`, cofrestru gwaith gweithlín-leol a rhif y gyrrwr.                                     |
| `src/signal.rs`          | `SignalState`, `MockSignal` a rhestr rhydd slotiau signal.                                |
| `src/topo.rs`            | `MockTopo` a chyfluniad 12 proseswr sefydlog.                                                    |
| `src/fs/`                | Goeden gyfeiriadur pur-ffin `MockFs` a chlytiau `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Gweithredwyr pur-ffin ar gyfer `FsExtDriver` a `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` a `MockUnboundSock`.                      |
| `src/net_ext.rs`         | Optimeiddio, archwilio a datganiadau data gwasgaredig ar gyfer `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Efelychiadau `ProcSpawnDriver`, `ShmDriver` a `TtyDriver`, ynghyd â `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Efelychiadau `MountWatchDriver`, `WatchDriver` a `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` a chyfrifwyr mewnosod diffygion estynedig.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ciw gweithrediadau a thasgau asyncron o wahan rhywogaethau.                        |
| `examples/mock_chaos.rs` | Arddangos llawn: topleg, copi-gwall, canslo, ffeiliau, anghofr byffer, ailgallu tudalen a chloc. |

## Defnydd a rhyngwynebau

```rust
//! Ar ymddiriedolaeth un-wif ar y cefndir caotig dewisol: dadansoddi topoleg simwleiddiedig, defnyddio anfon dau gyfnod heb gopi,
//! canslo'r dyfodol tra bod y cronfyn yn dal y buffer, llifo ffeil simwleiddiedig i sgit simwleiddiedig,
//! gorchymwysu buffer derbyn gweithredig a lleihau tudalen slot 4KB.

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

/// Hefen llif methiant adnabyddadwy.
const SEED: u64 = 0x5eed_cafe;
/// Cais ar gyfer dangos heb gopi.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Cais ar gyfer ysgrifennu i ffeil simwleiddiedig.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Cais ar gyfer derbyn gweithredig.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nifer nanosecondau mewn milieiliad simwleiddiedig.
const NS_PER_MS: u64 = 1_000_000;
/// Nifer slotiau a gyflwynwyd yn y dangos lleihau tudalen, dros ddau dudalen 4KB.
const BURST_CNT: usize = 130;

/// Poll `fut` rhwng camau'r cylch, hyd nes iddo orffen.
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

/// Argraffu topoleg 12 CPU, dau nod, a chyflwyno craidd unwaith.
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

/// Gweithredu anfon dau gyfnod heb gopi a dychwelyd yr un buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Cam cyntaf: mae'r cronfyn yn cyflwyno `MORE` ac yn cadw'r buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Cam ail: mae `NOTIF` yn deffro'r dyfodol ac yn dychwelyd yr un buffer.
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

/// Caewch y dyfodol heb gopi tra bod y cronfyn yn dal y buffer.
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

  // Mae'r dyfodol wedi diflannu, ond mae'r slot yn dal y buffer.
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

/// Ysgrifennu i ffeil simwleiddiedig, arallu gofod, ac llifo i sgit simwleiddiedig.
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

/// Gorchymwysu buffer derbyn gweithredig a gwrthsefyll methiant a mewnosodwyd.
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

/// Llenu sawl tudalen slot, yna dychwelyd tudalennau gwag i'r dosbarthwr.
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
  // Aros am gorffenedig diweddar cymeryd tudalen i gyrraedd a'i chael i ffwrdd.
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

/// Darllenau ddau gloc a symud amser y gyrrwr yn llaw.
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

/// Argraffu cyfrifwyr a gasglwyd gan y peiriant caotig.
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

Gweler [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) am ddangosiad llawn gweithredol.

## Rhyngwynebau

### Gyrrwr a phlatform

Mae `MockPlatform` yn gweithredu `Platform`: mae `probe_topo` yn dychwelyd `MockTopo`, mae `new_driver` yn dychwelyd y gyrrwr a llaw gwaith; y mathau cysylltiedig `Topo`, `Wake` a `Driver` yw `MockTopo`, `MockWake` a `MockDriver` yn y drefn hynny.

Mae `MockDriver` yn dal cyflwr y cylch prawf cyfan, ac yn cael ei ddefnyddio ar y gweithlín sy'n ei greu yn unig.

- `new` / `with_chaos`: creu gyriant tawel yn ôl `DriverCfg`, neu gyda chynllun cyfnewid penodol; mae'r ddau yn dychwelyd `Rc<Self>` a `MockWake`. Wrth geisio cofrestru `DriverCfg` geomedrig anghyfreithlon, gwrthodir ag `InvalidInput` cyn cofrestru unrhyw gyflwr gyriant.
- `tick`: Symud y rhestr atgoflogi i'r rhestr ar gael a simud un gam; dychwelyd nifer y gweithrediad a chwyblhawyd ar gam hwn.
- `advance_clock` / `now_ns`: Simud neu darllen amser amrywiol yn ddrudol.
- `chaos_stat`: Casglu llun o'r cyfrifwyr.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Nifer slots ar gael, nifer tudalennau 4KB, llawr cod a chyfanswm tudalennau wedi'u hailgallu.
- `raw_wait_slot_cnt`: nifer y slotiau aros-parod gwreiddiol; sero yn golygu nad oes unrhyw leciadau slot.
- `tcp_pair` / `uds_pair`: Creu pâr o bwyntiau terfyn llif a gysylltodd.
- `set_direct_io`: dewis a dderbynnir agor heb buffer.
- `take_wake_cnt` / `take_wake_record`: Darllen a phwythio'r cofnod gwaith lleol; mae'r olaf yn dychwelyd hefyd y craidd ffynhonnell diweddaaf a gofrestrwyd gan `wake_from_core` ar y gweithlín berchen.
- Gweithredu `Clock`: Mae `now_ns` yn cyflwyno i'r cloc amrywiol.
- Gweithredu `IoDriver`: mae `flush_submit` yn symud y ciw storio dros dro, mae `submit_wait` yn symud cam rhithinol unigol ac yn anwybydd `timeout`, mae `reclaim_idle` yn cymeryd tudalennau gwag yn syth, mae `local_wake` yn dychwelyd llais deffro sy'n pwyntio at y cylch presennol. Nid yw'r simwleiddiad yn parcio gweithlenni go iawn: mae cyflwr rhwydwaith a ffeiliau'n perthyn i'r gweithlen enilltiraeth, nid oes ffynhonnell allanol rhwng dau gam gallwn orffen gweithrediad; mae deffro pell yn `unpark` y gweithlen enilltiraeth yn unig, ac mae'n rhaid parcio go iawn i'w ganfod. Bydd blocio go iawn hefyd yn torri dewisolrwydd ac yn rhwystro i Miri archwilio, felly mae semeg y gofod yn rhaid i'r cyfweldwr bolen gorffenedig a symud eto, ac ni ellir ei ddeall fel semeg blocio `submit_wait` y cronfyn.
- Gweithredu `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` a `FsDriver` hefyd, gan roi caeadau ffeil a sbotcyn mewn yr un rhestr ar gael.

### Lluniadau caos a chyfrifwyr

Mae `ChaosCfg` yn disgrifio cyfradd wallau; mae meudrau canrannol yn cael eu torri i 100 wrth eu gosod drwy ddulliau `with_*`.

- `seed`: Grib nwyddiant ar hap ailgyfatebydd.
- `reorder_pct`: Canran o gwblhau ar drefn anraddol.
- `short_io_pct`: Canran o drosglwyddiadau wedi'u torri yn fyrr.
- `short_max_len`: Mwyafswm octied drosglwyddiad byr.
- `enobufs_pct`: Canran o fethiannau gorchymhwyg byffer gweddi.
- `zc_notif_delay_max`: nifer uchaf y cyfnodau oedi cyn hysbysiad sero-lipio; gwarantir gan y math nad yw'n sero.
- `stale_cqe_pct`: Canran o gwblhau argeiddig a adawyd.
- `reclaim_every_tick`: Nifer tiwt rhwng ailgallu tudalennau anghael; sero yn golygu cau.
- `new`: Lluniad tawdd, dim mewnsod gwall; mae `Default` yn gymharu â `new(0)`.
- `stress`: Lluniad eithaf uchel — anraddol 40%, trosglwyddiad byr 35%, uchafbod byr 64 octied, gwall byffer 15%, oedi hysbyseb 3 tiwt, argeiddig 30%, ailgallu bob 16 tiwt.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Cynnyddu meudrau cyfatebol un wrth un.

Mae `ChaosStat` yn cadw cyfrifwyr: `submit_cnt` nifer cyflwyno, `complete_cnt` nifer gorffenedig, `reorder_cnt` nifer anhrefn, `short_io_cnt` nifer trosglwyddo byr, `enobufs_cnt` nifer methiant (methiant poel a methiant a mewnosodwyd, y ddau'n gyfrif), `zc_more_cnt` nifer cyntaf gorffenedig gyda `MORE`, `zc_notif_cnt` nifer gorffenedig hysbysu, `cancel_cnt` nifer tasgau ar y ffordd a gael eu cael i ffwrdd, `orphan_drop_cnt` nifer slotiau gwynion a gael eu rhyddhau (slotiau gwynion a gael eu rhyddhau ar orffen a phennau heb eu hynfydd a gael eu rhyddhau ar ddileu unrhyw weithlen, y ddau'n gyfrif), `stale_cqe_injected_cnt` nifer gorffenedig diweddar a mewnosodwyd, `stale_cqe_ignored_cnt` nifer gorffenedig diweddar a gael eu cael i ffwrdd, `reclaim_page_cnt` nifer tudalennau cymeryd.

Mae `is_enobufs` yn penderfynu a yw gwall mewn methiant a mewnosodwyd: dosbarthu fel `OutOfMemory`, a chod system yn hafal i arnod mewnosod `105`. Nid yw gwerth y gwall yn rhwyddhau, mae methiant poel a methiant a mewnosodwyd yn dychwelyd yr un gwall.

### Topleg

Mae `MockTopo` yn effro 2 nodyn gwrando atgof anghymeredig; mae pob nodyn â 2 graidd perfformiad a 2 graidd effithrwydd; mae pob craidd perfformiad â 2 frawd hyberthred; cyfanswm 12 proseswr rhyngweithiol.

- `new` / `with_cpu_li` / `Default`: Cyflwyno cyfluniad rhagosodol, neu gyflwyno yn ôl rhestr proseswyr a roddwyd gan y galw.
- `reset_pin`: Clirio cofnod rhyngwyneb y graidd ar y gweithlín gyfredol.
- `Topology`: Mae `probe` yn dychwelyd y cyfluniad sefydlog, mae `allowed_cpu_li` yn rhoi rhestr proseswyr, mae `pin_current` yn cofnodi'r proseswr cyfredol, mae `pin_verify` yn gwirio'r cofnod.

### Gwaith

Mae `MockWake` yn llaw gwaith rhwng gweithllinynnau, yn gweithredu `RemoteWake`.

- `wake` / `wake_from_core`: Ar y gweithlín berchen, yn ychwanegu i'r cyfrif; mae `wake_from_core` hefyd yn cofnodi'r craidd ffynhonnell; ar weithlín arall, mae'r ddau yn galw `Thread::unpark` yn unig, heb newid y cofrestr.
- Nid yw gwaith sy'n cyrraedd ar ôl dinistrio'r gyrrwr yn ailgyflwyno elfen gofrestru, ac nid yw'r cofrestr gweithlín-leol yn aros.
- Mae `MockDriver::take_wake_record` yn darllen ac yn pwythio'r cyfrif a'r craidd ffynhonnell diweddaaf; mae `take_wake_cnt` yn dychwelyd y cyfrif yn unig, yn pwythio'r un cofnod hefyd.

### Cloc

Mae `MockClock` yn gloc monotonig nad yw'n darllen amser y gweithrediad.

- `new`: Sefyll ar amser sero.
- `now_ns` / `tick_cnt`: Nifer y nionilltrefi cyfredol a nifer y camau a wnaethpwyd.
- `advance` / `advance_ns`: Simud yn ôl cyfnod amser neu nifer nionilltrefi, yn ychwanegu gyda goraidd.
- `step_tick`: Simud nifer penodol o nionilltrefi ac ychwanegu un i'r nifer camau.
- `Clock::now_ns`: Enw unigryw unigol, yn cyflwyno i'r un darllen.

### System ffeil

Mae `MockFs` yn weithrediad atgof pur y tu ôl i `FsDriver`: mae'r gwreidd yn `/`, mae llwybrau yn cael eu hanfodoli yn ôl `/` a `\` ac yn datrys `.` a `..`; mae pob ffeil agored yn cyfateb â llaw; mae rhestr cyfeiriad wedi'i threfn trwy enw. Mae `MockFile` yn law niferol sy'n gweithredu `Debug`.

- Ar agor, gwiriwch `direct`, `create`, `create_new` a `truncate`; rhaid i'r llwybr rhiant fod yn gyfeiriadur; os cyrhaeddir enw sydd eisoes yn cael ei ddefnyddio (gan gynnwys dolenni symbolig sy'n hongian) wrth greu unigol, dychwelir `AlreadyExists`, ac ni ddilyner dolenni penodol.
- Ar agor ar gyfer ychwanegu yn unig, caiff hawliau ysgrifennu; mae ysgrifennu bob amser yn mynd i ben y ffeil; ar ffeiliau newydd, defnyddir y byciau hawliau a drosglwyddir gan y galw, ni chaiff umask y gwesteiwr ei gymhwyso, ac ni chaiff hawliau presennol eu newid wrth agor eto.
- Gwiriwn hawliau darllen ac ysgrifennu yn ôl y modd agor; mae ysgrifennu ychwanegol yn mynd i ben y ffeil; mae ysgrifennu nad yw'n wag yn ymestyn y ffeil i sero; mae ysgrifennu gwag yn dychwelyd sero, heb newid hyd na thimstamp; mae `file_alloc` yn ymdrefnu capasiti yn unig; mae `file_set_len` yn addasu'r hyd; gwrthodir hyd sy'n fwy na'r gofod cyfeiriad, ac os metha ymdrefnu, dychwelir diffyg cof.
- Mae'r cliniau gwreiddiol a gofrestrir yn cadw'r modd agor a bywyd yr inode ar adeg cofrestru; dim ond unwaith y gellir eu hael; ar ôl eu hael, mae cau'n rhyddhau'r cyfeiriad gwreiddiol.
- Mae gweithrediadau cyfeiriad yn cwmpasu creu, creu rhifrol, dileu ffeil, dileu cyfeiriad gwag, enwi'n newid, sync cyfeiriad a rhestru; ni ellir dileu neu enwi'n newid y gwreidd, ac ni ellir symud cyfeiriad i mewn i'w dail gyda'i hun.
- Llwybr heb fod yn UTF-8 dilys, ymestyn gorauw gofod cyfeiriadau, cyfeiriad heb fod yn wag, ac achosion eraill yn cael eu mapio i'r `io::ErrorKind` cyfatebol.

Mae math cysylltedig `File` `FsDriver` yn `MockFile`, mae'r moddau yn cynnwys `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, yn ogystal â `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Mae `send_file_raw` `SendFileDriver` yn darllen rhiant penodol o ffeil amrywiol ac yn ysgrifennu i bwynt terfyn llif, yn dychwelyd nifer octied go iawn.

### Poel byffer a sbotcyn

Mae `MockBufPool` yn cael ei greu gan `NetDriver::buf_pool_new`, yn cadw nifer sefydlog o ddalennau sero.

- `total_cap` / `buf_len` / `free_cnt`: Cyfanswm nifer y dalennau, nifer octied fesul dalen a nifer yr anghael cyfredol.
- Mae methiant cymeryd bloc yn adrodd `ENOBUFS`, mae mewnosod methiant hefyd yn mynd i'r un gwall; mae `buf_acquire` a phob llwybr derbyn gweithredig yn rhannu'r un cyfrif mewnosod, felly mae methiant poel derbyn gweithredig UDP yn weladwy yn yr un modd yn y simwleiddiad.
- Mae `MockManagedBuf` yn dalen wedi'i anghofr: mae `as_slice` yn rhoi'r blaenrhan wedi'i ddechrau, mae `cap` yn rhoi cynhwysedd y dalen gyfan, gweithredu `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` a `SetLen`; wrth ddadlwytho, mae'n dychwelyd y dalen i'r poel.

Mae `MockSock` yn handl sgit wedi'i gofrestru ar y gyrrwr. Mae `MockUnboundSock` yn handl a agorwyd gan y gyrrwr ond heb ei roddi eto i'r cylch digwyddiadau; mae `sock_adopt` yn gwirio'r gyrrwr a'r gweithlen enilltiraeth, mae handl allanol yn adrodd `Unsupported`; handl derbynion heb eu hynfydd, p'un a ddilêir yn y gweithlen bresennol neu yn weithlen arall, yn ysgrifennu rhif y pen i gylch rhyddhau cyffredin y gyrrwr, gan i'r gyrrwr eu rhyddhau yn y cam nesaf, yn cyfateb i gontractau `Send` a pherchnogaeth linellol `UnboundSock`.

Dulliau `NetDriver` yn cynnwys `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`; mae'r ddau ddull sy'n gychwyn o sbotcyn y gweithrediad yn dychwelyd `Unsupported`.

Mae `TcpDriver` yn gorchuddio `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`; mae `tcp_connect_with` yn cysylltu yn gyntaf ac yna'n anfon y byffer. Defnyddir targed galwad y cleient fel cyfeiriad lleol ar gyfer cysylltiadau a dderbynnir gan wrando cyffredinol; pan fydd portau dros dro yn cael eu harwain, mae rhwymo'n dychwelyd `AddrInUse`. Os ceir `accept` ar soced llif heb alw `listen`, cwblhir ag `InvalidInput`.

Mae `UdpDriver` yn cynnwys `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` a `udp_send_gso`; yn ogystal mae'r fersiynau heb aros: `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` a `try_send_gso`. Mae `udp_recv_meta_from` a'r llwybr grŵp yn adrodd yr un metaddata: nid yw `len` yn fwy na gallu byffer derbyn, mae `truncated` yn nodi bod y datganiad wedi cael ei dorri, ac mae maint segmentau a baddonau ECN yn cael eu cadw'n wreiddiol; mae'r `udp_recv_managed_from` rhagosol yn cymryd blociau drwy `buf_acquire`, yn rhannu mewnosod gwaethwrdd â bloccio rhedol eraill. Yn rhagosol mae llwyth segmentu yn 1472 bait; mae portau dros dro datganiadau'n cael eu neilltuo o 50000 ymlaen, ac pan fyddant wedi dod i ben mae mewnblaniadu yn adrodd `AddrInUse`.

Mae `UdsDriver` yn cwmpasu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`; mae rhestr porth ffordd yn sicrhau bod un llwybr yn cael ei bori yn unig unwaith; mae'r cyfeiriad lleol yn defnyddio cyfeiriad heb ei bennu.

### Estyn simuladeg caos

- `ExtChaosCfg` a `ExtChaosStat`: yn injeccio gorymdaith monitor catelog (`watch_overflow_pct`), triglos trefn (`watch_reorder_pct`), gwrthdrau bloc bythyn (`lock_conflict_pct`), ceifn uchaf gweinydd UDS (`handle_quota_cap`) a thoriad negeseun reoli (`cmsg_trunc_pct`).
- Amgylchedd contract: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, rhwymau caled, rhwymau meddal, blociau ystod, tsonnau amser a darllen/cofio gweiddiors), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` a `TtyDriver`, i gyd yn cadw un-cryn dim galwydd system ac yn addasu i brofion llym Miri.
- Clytiau cyfatebol: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; mae `MockDriver::proc_record` yn dychwelyd `MockSpawnRecord` ar gyfer y pid perthnasol, gan gofnodi'r rhaglen, y paramedrau, yr amgylchedd, cyfeiriadur gweithio, clytiau a etifeddwyd, signalau a anfonwyd a chyflwr aros.

## Manylebau Mesuriad Perfformiad

${ ./bench/detail.md }
