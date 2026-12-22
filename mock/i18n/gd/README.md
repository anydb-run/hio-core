# hio_mock

Cùl-bhalla còis co-dhèanta aig hio, a bheir seachad cur a-steach mearachd ath-rinneil, siostam-faidhlichean is lìonra a-staigh cuimhne a-mhàin, is uairear ri adhartachadh làimhe, airson cuairt-tarbhais aon-chridhe. Tha e a' cur seachad, crìochnachadh, cur às, is tuairneag obraichean crìochnaichte anns an aon chuairt-deuchaidh, gus am faodar slighean còipeadh-falamh, iasgadh cuibhean, is tuairneag duilleag a dhearbhadh a-rithist gun chridhe fìor.

## Mèid-dèalanachd

${ ./bench.md }

## Feartan bunasach

- In-stealladh meallaidh aon chridhe: tha gach obrach ann an ciadail air an draibhear san aon thrèad, a' cur a-steach crìochnachadh air a mheasgachadh, seirbheis ghearr, cur às chur ri buaidheag leasach is crìochnachadh gu ìle, a' leantainn an siol.
- Taobh slocan phàigh: Tha `PagedSlab` a' cumail 64 sloc ann an slighe ann an duilleag 4KB; thèid duilleagan gu lèir falamh a leigeal a-mach aig ìre meadhan gluasaid easponantail nuair a nì thu ath-ghabhail cearcallach no làimhe; bidh ath-ghabhail a' togail `gen_floor`, chan urrainn do chrìochnachadh gu ìle buaidh a dhèanamh air slocan ath-chleachdte.
- Dà-ghnè còipeadh-falamh: bidh `tcp_send_zc` a' faighinn crìochnachadh le `MORE` an toiseach, tha a' chuibheann fhathast air a ghleidheadh leis a' chridhe, an uair sin a' tighinn aig `NOTIF` gus an tasg a dhìon agus a' cur a' chuibhean san aon bhlòc; nuair a thèid an tasg a leaghadh, bheir comharra `hio_slab::RawGuard` eulaich an sloc, agus cha tèid an leigeil ma-thì ach nuair a ruigeas an tuairneag.
- Cothlamachd cumhachdan: chan eil `cap()` a' sealladh ach cumhachdan an turais fìor, chan eil mìneachadh TLS aig cridhe a' lìonra cuimhne, mar sin tha `ktls` meur.
- Drom-chumhaich muin cuimhne: `MockFs` a' stòradh crann-dasgaidh is susbaint facsa, `MockNet` a' ceangal puingean-sruth le fàinne bhaitean, taic le slighean dàta airson cur/fhaighinn bacadh, luathachadh gearraidh, cur/fhaighinn ceangailte (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL is bit a' cur a bholadh cunntais chun an aghaidh.
- Còradh comharran ann an staid-chuimhne: bidh `SignalState` a' cumail faireachdainn `MockSignal` tro liosta-saor nan slocan, bidh `inject_signal` agus `inject_signal_err` a' ghabhail lìbhrigidh is teàrlamhan a rèir mapa-bhìtean nan comharran, chan fhalbh earrach eadar `await`an leantainneach, chan fheumar gearran siostam no stiùiridhean atomach.
- Uair a' ghualainn làimhe: chan eil `MockClock` a' leughàm uair an siostam-obrachaidh, tha an loop-deuchaidh a' tasgladh aig gach ceum, tha an draibhear a' tasgladh aon fhhiolm aig gach ceum gu seasmhach.
- Ath-aithris le sìol: bheir an aon sìol `ChaosCfg` an aon sreath mheallaidh, faodaidh atharrachaidh nan cunntairean is duilleagan slocan a chur an coimeas aon air aon.

## Càirdeachd faidhlichean

| Faidhle                  | Susbaint                                                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Eadar-bhuidhinn mhòdhan; tha na h-eadar-ghnàthan foillteach uile air an cur a-steach bho mheadhan a' phacaid.                      |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` is sruth air thuaigh.                              |
| `src/clock.rs`           | `MockClock` is mion-chunnt nan nanosecundeann gach fiolm.                                                                          |
| `src/wake.rs`            | `MockWake`, clàradh còiseachd thrèad-mheadhanaich is àireamh an draibhair.                                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` agus liosta-saor nan slocan-comharran.                                |
| `src/topo.rs`            | `MockTopo` is càirdeachd 12 phròiseasair seasmhach.                                                                                |
| `src/fs/` | Crann-dasgaidh muin cuimhne `MockFs` is cnap `MockFile`. |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | Cruinneachadh muin cuimhne airson `FsExtDriver` is `FsBulkDirDriver`. |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` is `MockUnboundSock`.                                                       |
| `src/net_ext.rs` | Giorrachadh, faicneachd, is slighean dàta sgapte airson `NetExtDriver`. |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | Seòrsachan `ProcSpawnDriver`, `ShmDriver` is `TtyDriver`, a-rèir `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | Seòrsachan `MountWatchDriver`, `WatchDriver` is `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` agus cunntan faillteachaidh leudachaidh.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, cuairt-obrach is diofar tasgan asynchroneach.                        |
| `examples/mock_chaos.rs` | Taisbeanadh slàn: càirdeachd, copaidh niallach, cur às, faidhlichean, buaidheag leasach, ath-ghabhail phàigh is uair a' ghualainn. |

## Cleachdadh is eadar-ghnàth

```rust
//! A' stiùireadh cùl-bhalla còis co-dhèanta air loidhne aon: a' lorg mion-chumaidh, a' cur le dà-ghnè còipeadh-falamh,
//! a' cur às do `future` fhad 's a tha am cridhe fhathast a' gleidheadh a' chuibhean, a' cur faidhle mìomail gu sruthadh don sòcaid mìomail,
//! a' iasgadh cuibhean gabhail farpaisgach is a' cur a-mach sloc duilleag 4KB.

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

/// Sìol sreath mearachd ath-rinneil.
const SEED: u64 = 0x5eed_cafe;
/// Teud sealltainn còipeadh-falamh.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Teud sgrìobhadh do fhaidhle mìomail.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Teud a chur do ghabhal farpaisgach.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Àireamh nanoidil airson milimeataidh mìomail aon.
const NS_PER_MS: u64 = 1_000_000;
/// Àireamh nan sloca a chaidh a sheachad anns an t-sealltain duilleag a-mhach, thar dà dhuilleag 4KB.
const BURST_CNT: usize = 130;

/// A' solnadh `fut` eadar ceumannan na cuairte, gu bheil e crìochnaichte.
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

/// A' sgaoileadh mion-chumaidh 12 CPU, dà nòd, is suidheachadh crios aon turas.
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

/// A' ruith cur dà-ghnè còipeadh-falamh agus a' till a' chuibhean san aon bhlòc.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // A' chiad àrd: bidh am cridhe a' cur `MORE` agus a' gleidheadh a' chuibhean.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // An dara h-àrd: bidh `NOTIF` a' dìon `future` agus a' till a' chuibhean san aon bhlòc.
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

/// A leaghadh `future` còipeadh-falamh fhad 's a tha am cridhe fhathast a' gleidheadh a' chuibhean.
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

  // Tha an `future` air falbh, ach tha an sloc fhathast a' gleidheadh a' chuibhean.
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

/// A sgrìobhadh do fhaidhle mìomail, a' glèidheadh spàs, agus a' cur e gu sruthadh don sòcaid mìomail.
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

/// A' iasgadh cuibhean gabhail farpaisgach is a' gabhail ri crìonadh cur a-steach.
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

/// A lìonadh grunn duilleag sloc, an uair sin a' till duilleag saor ris an roinniche.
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
  // A' feuchtainn ri crìochnachadh mu thràth duilleag a thuairneagadh a ruighinn agus a leaghadh.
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

/// A' leughadh dà uairear is a' stiùireadh ùine an draibhear gu làimh.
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

/// A' sgaoileadh cunntairean a chruinnich innle còis.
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

Tha sealladh iomlan a dh'fhaodar a ruith ri fhaicinn aig [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Eadar-ghnàth

### Draibhear is platal

Tha `MockPlatform` a' cur an gnìomh `Platform`: bidh `probe_topo` a' tilgeil air ais `MockTopo`, bidh `new_driver` a' tilgeil air ais an draibhear is làmh còiseachaidh; tha na seòrsaichean co-cheangailte `Topo`, `Wake` is `Driver` nan `MockTopo`, `MockWake` is `MockDriver` fa leth.

Tha `MockDriver` a' cumail staid an loop-deuchaidh gu lèir; chan urrainn e a chleachdadh ach san thrèad a chruthaich e.

- `new` / `with_chaos`: Cruthaich dràibhear sàmhach a rèir `DriverCfg`, no le rèiteachadh chaos soilleir; tillearn an dà chuid `Rc<Self>` is `MockWake`. Ma tha geoimeatraidh `DriverCfg` mì-laghail, tèid a dhiùltadh le `InvalidInput` mus tèil staid dràibhear sam bith a chlàradh.
- `tick`: a' cur a' chiadail a chaidh a chumail a-steach do liosta nan obrach ann an slighe is a' tasgladh ceum, a' tilgeil air ais àireamh nan obrach a chaidh a chrìochnachadh sa cheum.
- `advance_clock` / `now_ns`: a' tasgladh no a' leughàm uair a' mhodhail le làimh.
- `chaos_stat`: a' tilgeil air ais dealbh nan cunntairean.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: àireamh nan slocan ann an slighe, àireamh nan duilleagan 4KB, tòisich nan còd is àireamh chruinneachail nan duilleagan air an cur air ais.
- `raw_wait_slot_cnt`: Àireamh nan slotan feitheamh deiseil thùsail; ma tha e neoni, chan eil slotan air leigeil ma sgaoil.
- `tcp_pair` / `uds_pair`: a' cruthachadh paidhir cheàrran sruth ceangailte.
- `set_direct_io`: a taghadh an gabh fosgladh gun chuibheann no nach.
- `take_wake_cnt` / `take_wake_record`: a' leughàm is a' cur air cùl clàr còiseachaidh mheadhanaich; bidh an tè mu dheireadh a' tilgeil air ais cuideachd a' chridhe-tùis as ùire a chaidh a chlàradh san thrèad-uasal tro `wake_from_core`.
- A' cur an gnìomh `Clock`: bidh `now_ns` a' seachnadh gu uair a' mhodhail.
- A' cur an gnìomh `IoDriver`: bidh `flush_submit` a' gluasad cuairt-fiosrachaidh, bidh `submit_wait` a' stiùireadh ceum viorail aon a-mhàin is a' toirt sùbailte `timeout`, bidh `reclaim_idle` a' thuairneag duilleag saor sa bhad, bidh `local_wake` a' tilleadh cleachdair dìon a chomarraich air a' chuairt seo. Chan eil mock a' cur loidhne fìor gu sgaoil: tha staid lìonra is faidhlichean gu lèir an urras ris an t-loidhne-uidhir; eadar dà chum, chan eil tùs taobh a-muigh a' comas a chrìochnachadh obrach; bidh dìon toisich a' cur `unpark` air an loidhne-uidhir a-mhàin, feumar sgaoil fìor gus a chomharrachadh. Bidh stad fìor cuideachd a' briseadh co-dhèantachd is Miri a' cur bacadh air sgrùdadh, mar sin feumaidh cànanan feitheachais air an gairmiche crìochnachadh a sholnadh is a-rithist a stiùireadh; chan urrainn a thuigsinn mar chànanan stad `submit_wait` a' chridhe.
- A' cur an gnìomh `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` is `FsDriver` aig an aon àm, a' cur iarrtasan faidhlich is socaid a-steach don aon liosta ann an slighe.

### Càirdeachd is cunntairean chaos

Tha `ChaosCfg` a' mìneachd ìre mheallaidh; bidh raointean sgàthanan a' gearradh gu 100 nuair a thathar gan suidheachadh tro dhòighean `with_*`.

- `seed`: sìol sruth ionnsaich ath-aithriseach.
- `reorder_pct`: sgàthan crìochnachaidh air a mheasgachadh.
- `short_io_pct`: sgàthan seirbheis air a gearradh.
- `short_max_len`: àireamh as motha de bhitean seirbheis ghearr.
- `enobufs_pct`: sgàthan teagamh sònrachaidh buaidheag leasach.
- `zc_notif_delay_max`: An àireamh as motha de thiceadan dàil mus tèid brath còipeachaidh neadaich; tha an seòrsa a' gealltainn nach eil e neada.
- `stale_cqe_pct`: sgàthan crìochnachaidh gu ìle a chaidh a dh'fhàgail.
- `reclaim_every_tick`: gach ùine biadag is ath-ghabhail duilleagan anamh; niallas a' ciallachd dhùn.
- `new`: càirdeachd ciar, gun mhealladh; tha `Default` co-ionann ri `new(0)`.
- `stress`: càirdeachd àrd, 40% air a mheasgachadh, 35% seirbheis ghearr, 64 byte sgaoil seirbheis ghearr, 15% cur às, 3 biadagan cùlaibh dhearbhadh, 30% gu ìle, ath-ghabhail gach 16 biadag.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: a' còmhdach gach raon fa leth.

`ChaosStat` a' glèidheadh cunntairean: `submit_cnt` àireamh sheachad, `complete_cnt` àireamh chrìochnachaidh, `reorder_cnt` àireamh chasail, `short_io_cnt` àireamh ghearr-tharraidh, `enobufs_cnt` àireamh crìonaidh (tha crìonadh puil is crìonadh cur a-steach air an àireamhan), `zc_more_cnt` àireamh a' chiad chrìochnachaidh le `MORE`, `zc_notif_cnt` àireamh chrìochnachadh tuairneag, `cancel_cnt` àireamh tasgan ann an dràsta air an leaghadh, `orphan_drop_cnt` àireamh slòca air an leigeil ma-thì (tha slòca air an leigeil ma-thì nuair a thig crìochnachadh agus puingeann air an leigeil ma-thì nuair a sgiobhas loidhne sam bith air an leigeil ma-thì), `stale_cqe_injected_cnt` àireamh crìochnachadh mu thràth air a cur a-steach, `stale_cqe_ignored_cnt` àireamh crìochnachadh mu thràth air an leaghadh, `reclaim_page_cnt` àireamh duilleag air a thuairneagadh.

`is_enobufs` a' toirt a-mach an e crìonadh cur a-steach a th' anns a' mhearachd: air a roinn mar `OutOfMemory`, is tha co-dhiarradh an t-siostaim co-ionann ris an comharra cur a-steach `105`. Chan eil luach mearachd a' dèanamh roinn; bheir crìonadh puil is crìonadh cur a-steach an aon mhearachd ma-thì.

### Càirdeachd

Tha `MockTopo` a' modalachadh 2 nod chunntadh cuimhne neo-chòrr, tha 2 chrìdh choileanta is 2 chrìdh èifeachd aig gach nod, tha 2 bhràthair cèithir-trèid aig gach cridhe coileanta, 12 phròiseasair lochdach gu tur.

- `new` / `with_cpu_li` / `Default`: a' togail càirdeachd àbhaisteach, no a rèir liosta phròiseasair a bheir an neach-chuir a-steach.
- `reset_pin`: a fhalamhachadh clàradh ceangail chridhe an thrèid a th' ann an-dràsta.
- `Topology`: bidh `probe` a' tilgeil air ais càirdeachd sheasmhach, bidh `allowed_cpu_li` a' toirt liosta phròiseasair, bidh `pin_current` a' clàradh a' phròiseasair a th' ann an-dràsta, bidh `pin_verify` a' dèanamh deuchainn an clàraich.

### Còiseachd

Tha `MockWake` na làmh còiseachaidh trasna thrèidean, a' cur an gnìomh `RemoteWake`.

- `wake` / `wake_from_core`: a' cur ris an àireamh san thrèad-uasal, bidh `wake_from_core` a' clàradh a' chridhe-tùis cuideachd; san thrèad eile bidh an dà chuid a' gairm `Thread::unpark` a-mhàin, chan eil iad ag ath-sgrìobhadh a' chlàraich.
- Chan eil còiseachd a thigich às deidh an draibhear a leòlachadh a' togail clàradh a-rithist; chan eil an clàr thrèad-mheadhanaich a fuireach.
- Bidh `MockDriver::take_wake_record` a' leughàm is a' cur air cùl àireamh is a' chridhe-tùis as ùire; bidh `take_wake_cnt` a' tilgeil air ais an àireamh a-mhàin, ach bidh e cuideachd a' cur air cùl an clàraich sin.

### Uair a' ghualainn

Tha `MockClock` na uair a' ghualainn aon-ùine nach eil a' leughàm uair an siostam-obrachaidh.

- `new`: a' stad aig niallas.
- `now_ns` / `tick_cnt`: àireamh nanosecundeann an-dràsta is àireamh cheuman a chaidh a chur an gnìomh.
- `advance` / `advance_ns`: a' tasgladh a rèir eadar-ama no àireamh nanosecundeann, a' cur ris gu sàthach.
- `step_tick`: a' tasgladh nanosecundeann sònraichte is a' cur ceum ris an àireamh cheuman.
- `Clock::now_ns`: le ainm co-ionann ris an dòigh fhèin, a' seachnadh gu an aon leughadh.

### Siostam faidhlichean

Tha `MockFs` na chuir an gnìomh cuimhne glan taobh a-muigh `FsDriver`: 's e `/` an còd-fhrèamh, bidh slighean air an gearradh a rèir `/` is `\` agus air an sèideadh `.` is `..`, bidh làmh aig gach faidhle fosgaile, bidh liosta chòd air an rèiteachadh a rèir ainm. Tha `MockFile` na làmh àireamaichte, a' cur an gnìomh `Debug`.

- Nuair a thèil fhosgladh, sgrùdaich `direct`, `create`, `create_new` is `truncate`; feumaidh an t-slighe phàrant a bhith na fhòtac. Ma thachras cruthachadh sònraichte ri ainm a tha mar-thà an sàs (a' gabhail a-steach ceanglaichean comharra crochte), tillear `AlreadyExists`, agus cha leantar an ceangal aig deireadh na slighe.
- Ma thèil fhosgladh airson a bharrachadh a-mhàin, gheibhear cead sgrìobhaidh; bidh sgrìobhaidhean an-còmhnaidh a' tighinn aig deireadh a' fhacail. Airson facal ùr, cleachdar na bitichean cead a chuir an gairmiche a-steach, gun umask an t-siostaim a chur an sàs; ma thèil an facal fhosgladh a-rithist, cha tèil a cheadan a bh ann mu thràth atharrachadh.
- Sgrùdaich ceadan leughaidh is sgrìobhaidh a rèir an mhodh a bha ann nuair a fhosgail; bidh sgrìobhadh a bharrachaidh a' tighinn aig deireadh a' fhacail; bidh sgrìobhadh nach eil falamh a' leudachadh a' fhacail gu neoni; ma tha an sgrìobhadh falamh, tillear neoni, le fad is stamp-ama gun atharrachadh; chan eil `file_alloc` ach a' glèidheadh comas; bidh `file_set_len` a' cur an fhad; tèil fad a tha a' dol thairis air an raon-seòlaidh a dhiùltadh, agus ma dh'fhàilligeadh glèidheadh, tillear "cuimhne gun leud".
- Cumaidh an làimhseachan tùsail a chaidh a chlàradh modh an fhosglaidh is beò-shas an inode bho àm a' chlàraidh; chan fhaodar a ghabhail thairis ach aon turas, agus nuair a dh'fhaodaidh e a bhith air a dhùnadh às dèidh gabhail thairis, thèil an t-iomradh tùsail a leigeil ma sgaoil.
- Tha obrachan còd a' còmhdach cruthachaidh, cruthachadh ath-thachdail, toirt air falbh faidhlichean, toirt air falbh còd falamh, ath-ainmeachadh, cothromachadh còd is liostadh; chan urrainn don chòd-fhrèamh a bhith air a thoirt air falbh no air a ath-ainmeachadh, chan urrainn dha ath-ainmeachadh gluasad còd a-steach don fhreumh fhèin.
- Bidh slighe neo-laghail UTF-8, sgaoileadh a bharrachd air an t-spas-seòlaidh, còd neo-fhalamh, msaa air an càradh gu `io::ErrorKind` iomchaid.

Is e `MockFile` eòin-chòmhla `File` aig `FsDriver`, 's e `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, cuideachd `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` na modhan.

Bidh `send_file_raw` aig `SendFileDriver` a' leughàm raon sònraichte bho fhaidhle mheadhail is a' sgrìobhadh gu ceàrr sruth, a' tilgeil air ais àireamh nan bit air an sgrìobhadh.

### Puill bhuaidheag is socaid

Tha `MockBufPool` air a chruthachadh le `NetDriver::buf_pool_new`, a' cumail àireamh sheasmhach de bhlocaan air an toiseachadh gu niallas.

- `total_cap` / `buf_len` / `free_cnt`: àireamh iomlan nan blocaan, àireamh bit gach bloca is àireamh anamh an-dràsta.
- Nuair a dh'fhaillig iad a' faighinn bhlòc, is e `ENOBUFS` an mhearachd; bidh crìonadh cur a-steach a' ruighinn an aon mhearachd; tha `buf_acquire` is gach slighe gabhail farpaisgach a' roinn an aon chunntair cur a-steach, mar sin tha crìonadh puil gabhail paca-dàta farpaisgach a' faicinn ann am mock cuideachd.
- Tha `MockManagedBuf` na bhlòc leasach: bidh `as_slice` a' toirt ro-rinn a chaidh a thogail, bidh `cap` a' toirt comas a' bhloca gu lèir, a' cur an gnìomh `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` is `SetLen`; aig an sèanachadh bidh e a' toirt air ais a' bhloca don phuill.

Is e làimh-sgrìobh sòcaid air a chlàradh leis an draibhear `MockSock`. Is e `MockUnboundSock` làimh-sgrìobh a dh'fhuair an draibhear fhosgladh ach nach deach a thoirt don chuairt-tarbhais fhathast; bidh `sock_adopt` a' dearbhadh an draibhear is an loidhne-uidhir, bidh làimh-sgrìobh eachdraidh a' cur `Unsupported`; bidh puingeann air an gabhail ach nach deach a chlàradh, cho m' anns an loidhne seo no ann an loidhne eile a chaidh a sgiobh, a' sgrìobhadh àireamh a' phuingeain gu cuairt-fiosrachaidh leigeil an draibhear, agus bidh an draibhear ga leigeil anns a' cheum eile, a' coinneal cànanan `Send` is eulaich-sreathach `UnboundSock`.

Tha na dòighean aig `NetDriver` nan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` is `sock_close`; bidh an dà dhòigh a ghabhail socaid bhon stàrd-lìbrir a' tilgeil air ais `Unsupported`.

Bidh `TcpDriver` a' cur an àite `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`; bidh `tcp_connect_with` an toiseach a' ceangal agus an uair sin a' cur a' bhufaair. Airson ceanglaichean a ghabhas a chluaiseachadh le port coitcheann, cleachdar an t-amas a thaghadh leis an neach-dèiligidh mar an t-seòladh ionadail; nuair a bhios na portaichean sealach air an cleachdadh suas, tillear `AddrInUse` aig àm a' cheangail. Ma thèil `accept` a chur an gnìomh air socaid srutha nach deach `listen` a ghairm air, crìochnaichidh e le `InvalidInput`.

Tha `UdpDriver` a' sàrachadh `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` agus `udp_send_gso`; tha na h-obraichean neo-bhadhadh `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` agus `try_send_gso` aige cuideachd. Tha `udp_recv_meta_from` agus slighe na bhatara a' toirt seachad an aon mhèta-dàta: chan eil `len` nas motha na comas a' bhùfair-gabhail, comharraicheas `truncated` gun deach am pacaet a ghearradh, agus glèidhear meud nam mìrean agus bits ECN mar a tha iad; bidh `udp_recv_managed_from` àbhaisteach a' faighinn blocaichean tro `buf_acquire`, a' co-roinn an stòir-crìonadh le ghabhail-blocaichean fo stiùir eile. Is e 1472 bait a' chuideam roinneil àbhaisteach; thèid port sealach a' phacaet a sònrachadh bho 50000, agus nuair a thèid an stòr a-mach, cuiridh am bannair `AddrInUse`.

Tha `UdsDriver` a' còmhdach `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`; bidh clàr nasla slighe a' dèanamh cinnteach gu bheil an aon slighe gan ceangal aon uair a-mhàin; bidh seòladh mheadhanaich air a riochdachadh le seòladh neo-shonraichte.

### Simhulation Chaos Leudaichte

- `ExtChaosCfg` agus `ExtChaosStat`: còradh leathad faireachdainn catadair (`watch_overflow_pct`), ath-òrdachadh (`watch_reorder_pct`), còmhrag sgeilg-bite (`lock_conflict_pct`), ceàrr quota làimhse UDS (`handle_quota_cap`) is gearradh teachdaireachd-smachd (`cmsg_trunc_pct`).
- Cunntas clòimh: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ceangal-dur, ceangal-bochd, sgeilg-raoin, comharra-ùine is leughadh/sgrìobhadh beactair), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` is `TtyDriver`, uile a' cumail aon-chridhe gun ghearran siostam agus a' freagairt ris an sgrùdadh teann Miri.
- Na làimhseadairean co-fhreagarrach: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; tha `MockDriver::proc_record` a' tilleadh `MockSpawnRecord` airson a' phid seo, a' clàradh a' phrògram, na paramadairean, an àrainneachd, an raon-obrach, na làimhseadairean a chaidh a thogail, na comharran a chaidh a chur agus an staid chumail.

## Mion-mheas dèalanachd

${ ./bench/detail.md }
