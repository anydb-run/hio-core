# hio_mock

Kiti cha msongamano wa uamuzi cha hio, kikiweka kuingiza hitilafu inayorudishika, mfumo wa faili wa kumbukumbu tu na mtandao, pamoja na saa inayopandishwa kwa mkono kwa mzunguko wa tukio la kiini kimoja cha CPU. Hupaka kuwasilishwa, kukamilishwa, kutakishwa na kurejeshwa kwa vitendo vya kukamilisha katika mzunguko mmoja wa kupima, ili njia kama zero-copy, kukodisha bufaa na urejeshaji wa kurasa ziwezi kuthibitishwa tena tena bila kiini halisi cha mfumo.

## Uthibitisho wa Ufanisi

${ ./bench.md }

## Sifa za Kimsingi

- Uingizaji wa majanga ya kiini kimoja: vitendo vyote vinajaribidiwa kwenye driver ya thread moja, vikiingizwa kwa mpangilio usio sahihi, usafirishaji mfupi, uhabifu wa buffer ya usimamizi na ukamilisho usio wakati wake kulingana na tochi.
- Jedwali la vipumu vya kurasa: `PagedSlab` inashikilia vipumu 64 vya msafiri kwenye kurasa za 4KB; kurasa tupu kwa mtiririko wa wastani wa kigeo cha msoguo hurejeshwa wakati wa urejeshaji wa mzunguko au urejeshaji wa mkono; urejeshaji huongeza `gen_floor`, hivyo ukamilisho usio wakati wake hautagusa kipumu kilichorejeshwa tena.
- Zero-copy ya awamu mbili: `tcp_send_zc` hurasimu kamilisho lenye `MORE` kwa kwanza, bufaa bado linashikiliwa na kiini cha mfumo, kisha `NOTIF` ndiyo huleta kazi na kurudisha kiunga chochote; wakati kazi inapovunwa, tokeni ya `hio_slab::RawGuard` huhifadhi uwananchi kwenye sakafu, taarifa inapofika ndipo inapotolewa.
- Ulinganishaji wa uwezo: `cap()` hudai uwezo wa utezaji halisi tu, mtandao wa kumbukumbu haina taswira ya TLS ya kiini cha mfumo, hivyo `ktls` ni ucheche.
- Backend ya kumbukumbu pekee: `MockFs` huhifadhi mti wa direktori na maudhui ya faili, `MockNet` inatumia pete ya baiti kushirikisha ncha za mtiririko; ripoti zinasisitizia kupokea na kutuma kwa mkusanyiko, kutolea kwa sehemu, kupokea na kutuma kwa muunganisho (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL na biti za taarifa ya msongoano wazi.
- Uingizaji wa ishara katika kumbukumbu: `SignalState` hudumia wasikilizaji wa `MockSignal` kwa kutumia orodha huru ya nafasi, `inject_signal` na `inject_signal_err` huhifadhi uwasilishaji na hitilafu zinazosubiri kulingana na ramani ya biti za ishara, matukio hayapotezi kati ya `await` zinazofuatana, bila kuhitaji simu za mfumo wala maagizo ya atomiki.
- Saa ya mkono: `MockClock` haijui saa ya mfumo wa uendeshaji, bali mzunguko wa jaribio unaikosukua kwa hatua, driver kila hatua inakosa milisecondi moja.
- Tochi inayojipakana: tochi ileile ya `ChaosCfg` hutengeneza mfuatano mmoja wa majanga, na mabadiliko ya hesabu na vipumu vya kurasa yanaweza kulinganishwa hatua kwa hatua.

## Mpangilio wa Faili

| Faili                    | Maudhui                                                                                                     |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Ununuzi wa moduli, vifaa vya njia zote vinavyotumika hutolewa kutoka kaskani ya pakeji.                     |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` na mtiririko wa nasibu.                              |
| `src/clock.rs`           | `MockClock` na kiwango thabiti cha nanosекundi kwa kila milisecondi.                                        |
| `src/wake.rs`            | `MockWake`, usajili wa uwasilishaji wa ndani ya thread na namba ya driver.                                  |
| `src/signal.rs`          | `SignalState`, `MockSignal` na orodha huru ya nafasi za ishara.                                |
| `src/topo.rs`            | `MockTopo` na mpangilio thabiti wa vichungu 12.                                                             |
| `src/fs/`                | Mti wa direktori wa kumbukumbu pekee wa `MockFs` na vidhibiti vya `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Utekelezaji wa kumbukumbu wa `FsExtDriver` na `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` na `MockUnboundSock`.                                |
| `src/net_ext.rs`         | Usawazi, uchambuzi na ripoti za hashi za `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Uigaji wa `ProcSpawnDriver`, `ShmDriver` na `TtyDriver`, pamoja na `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Uigaji wa `MountWatchDriver`, `WatchDriver` na `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` na hesabu za kuingiza hitilafu za ziada.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, mstari wa vitendo na kazi mbalimbasi za async.                        |
| `examples/mock_chaos.rs` | Onyesho kamili: topolojia, kufyonza sifuri, ukaguzi, faili, ukopaji wa buffer, urejeshaji wa kurasa na saa. |

## Matumizi na Vifaa

```rust
//! Kutendaza kitu cha msongamano wa uamuzi kwenye kiini kimoja: kugundua topolojia ya kigeuzi, kutuma kwa zero-copy ya awamu mbili,
//! kutakisha future wakati kiini cha mfumo bado linashikilia bufaa, kutuma faili ya kigeuzi kwenye socket ya kigeuzi kwa mtiririko,
//! kukodisha bufaa ya kupokea ilishushwa na kupunguza kurasa ya sakafu ya 4KB.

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

/// Ziwa la mtiririko wa hitilafu inayorudishika.
const SEED: u64 = 0x5eed_cafe;
/// Mzigo wa maonyesho ya zero-copy.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Mzigo wa kuandika faili ya kigeuzi.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Mzigo wa kutuma kupokea ilishushwa.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Idadi ya nanosekunde kwa millisekunde moja ya kigeuzi.
const NS_PER_MS: u64 = 1_000_000;
/// Idadi ya sakafu zilizomwasilishwa katika maonyesho ya kupunguza kurasa, zikienda zaidi ya kurasa mbili za 4KB.
const BURST_CNT: usize = 130;

/// Kupimba `fut` kati ya hatua za mzunguko, mpaka ikamilike.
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

/// Kuonyesha topolojia ya vichwa 12 na nodi mbili pamoja na uwekaji wa kiini mara moja.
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

/// Kufanya kutuma kwa zero-copy ya awamu mbili na kurudisha bufaa ile ile.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Awamu ya kwanza: kiini cha mfumo linatumia `MORE` na linahifadhi bufaa.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Awamu ya pili: `NOTIF` huleta future na kurudisha bufaa ile ile.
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

/// Kunukuta future ya zero-copy wakati kiini cha mfumo bado linashikilia bufaa.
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

  // Future imepatikana, lakini sakafu bado inashikilia bufaa.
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

/// Kuandika faili ya kigeuzi, kuhifadhi nafasi na kuituma kwenye socket ya kigeuzi kwa mtiririko.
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

/// Kukodisha bufaa ya kupokea ilishushwa na kupata utulivu wa ukwisho ulioingizwa.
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

/// Kununua sakafu kadhaa, kisha kurudisha kurasa tupu kwa mkusanyiko.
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
  // Kusubiri kamilisho lihalifu la kurasa iliyorejeshwa lifike na lunukute.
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

/// Kusoma saa mbili na kupandisha muda wa drive kwa mkono.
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

/// Kuonyesha hesabu zilizokusanywa na injini ya msongamano.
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

Onyesho kamili linaloweza kutekelezwa lipo hapa [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Vifaa

### Driver na Jukwaa

`MockPlatform` inatekeleza `Platform`: `probe_topo` hurujisha `MockTopo`, `new_driver` hurujisha driver na kizima cha uwasilishaji; aintu zilizounganishwa `Topo`, `Wake` na `Driver` zinatobora `MockTopo`, `MockWake` na `MockDriver`.

`MockDriver` inashikilia hali ya mzunguko mzima wa jaribio, na hutumika thread iliyounda tu.

- `new` / `with_chaos` hunda draja tulivu kulingana na `DriverCfg`, au hiungeze usanifu dhahiri wa vurugu; zote hurejesha `Rc<Self>` na `MockWake`. Jiometri isiyo halali ya `DriverCfg` hukanushwa kwa `InvalidInput` kabla hata hali yoyote ya draja haijarejeshwa.
- `tick`: huingiza mfululizo uliosindikiza kwenye orodha ya msafiri na kuendelea hatua moja, hurujisha idadi ya vitendo vilivyokamilika kwenye hatua hiyo.
- `advance_clock` / `now_ns`: kusukua kwa mkono au kusoma muda wa uchanganuzi.
- `chaos_stat`: kupata picha ya hesabu.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: idadi ya vipumu vya msafiri, idadi ya kurasa za 4KB, mwanzo wa mnyingere na jumla ya kurasa zilizorejeshwa.
- `raw_wait_slot_cnt` ni idadi ya awali ya nafasi za kusubiri tayari; sifuri inamaanisha hakuna nafasi zilizobaki.
- `tcp_pair` / `uds_pair`: kuunda jozi ya ncha za mtiririko zilizounganiwa.
- `set_direct_io`: kuchagua kama kutegemea kufungua bila bufaa.
- `take_wake_cnt` / `take_wake_record`: kusoma na kufuta rekodi ya uwasilishaji wa ndani; ile ya baadhi hurujisha pia kiini cha asili ambacho kilisajiliwa mara ya mwisho kwenye thread ya mwenyeji kupitia `wake_from_core`.
- Kutekeleza `Clock`: `now_ns` inatuma kwenye saa ya uchanganuzi.
- Utezaji wa `IoDriver`: `flush_submit` husogea mstari wa kupaza, `submit_wait` husonga hatua moja ya utaratibu tu na kuangalisha `timeout`, `reclaim_idle` hurejesha kurasa tupu mara moja, `local_wake` hurudisha mkono wa kuleta unaoelekea mzunguko huu. Mock haipaki kiini halisi: hali ya mtandao na faili zote ziko mwenyeji kiini chenye uwananchi, kati ya hatua mbili hakuna chanzo cha nje kinachoweza kukamilisha vitendo; kuleta kutoka mbali kinatuma tu `unpark` kiini chenye uwananchi, lazima paki halisi ili kuangalia. Kukata halilinganishwa huangua uamuzi na kuzuia Miri kuthibiti, hivyo sema ya kusubiri inahitaji mwatumiaji kupimba kamilisho na kupandisha tena, si kufahamu kama sema ya `submit_wait` ya kiini cha mfumo.
- Pia inatekeleza `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` na `FsDriver`, kuingiza maombi ya faili na socketi kwenye orodha ileile ya msafiri.

### Mpangilio wa Chaos na Hesabu

`ChaosCfg` inaeleza kiwango cha majanga, sehemu za asiliera zinazosajiliwa kwa njia za `with_*` zinakawekwa hadi 100.

- `seed`: tochi ya mtiririko wa nasibu unaojipakana.
- `reorder_pct`: asiliera ya ukamilisho usio sahihi mpangilio.
- `short_io_pct`: asiliera ya usafirishaji uliokatwa nusu.
- `short_max_len`: neno kubwa la bayeti la usafirishaji mfupi.
- `enobufs_pct`: asiliera ya kushindwa kugawa buffer ya usimamizi.
- `zc_notif_delay_max`: idadi kubwa zaidi ya vipindi vya ucheleweshaji kabla ya taarifa ya zero-copy; aina inahakikisha kuwa si sifuri.
- `stale_cqe_pct`: asiliera ya kukosa ukamilisho usio wakati wake.
- `reclaim_every_tick`: kila pigo ngapi urejeshaji wa kurasa zilizonisishwa hufanyika, sifuri inamaanisha kufungwa.
- `new`: mpangilio tulivu, hakuna majanga yanayoingizwa; `Default` inalingana na `new(0)`.
- `stress`: mpangilio wa nguvu kali, mpangilio usio sahihi 40%, usafirishaji mfupi 35%, kikomo cha usafirishaji mfupi bayeti 64, uhabifu 15%, uongeshelezi wa taarifa pigo 3, ukiusho 30%, urejeshaji kila pigo 16.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: kufuta sehemu inayolingana moja kwa moja.

`ChaosStat` huhifadhi hesabu: `submit_cnt` idadi ya kuwasilisha, `complete_cnt` idadi ya kukamilisha, `reorder_cnt` idadi ya mpangilio, `short_io_cnt` idadi ya usafirishaji mfupi, `enobufs_cnt` idadi ya ukwisho (ukwisho wa pozi na ukwisho ulioingizwa wote hujumuishwa), `zc_more_cnt` idadi ya kamilisho la kwanza lenye `MORE`, `zc_notif_cnt` idadi ya kamilisho la taarifa, `cancel_cnt` idadi ya kazi za njiani zilizonukuliwa, `orphan_drop_cnt` idadi ya sakafu za kinyume zilizotolewa (sakafu za kinyume zilizotolewa wakati wa kamilisho na vipindi visivyomshughulikia vilivyoondolewa wakati ya kuondoa mstari wowote zote hujumuishwa), `stale_cqe_injected_cnt` idadi ya kamilisho lihalifu linaloingizwa, `stale_cqe_ignored_cnt` idadi ya kamilisho lihalifu linaloangaliwa, `reclaim_page_cnt` idadi ya kurasa zilizorejeshwa.

`is_enobufs` hatafutua hitilafu ni ukwisho ulioingizwa: hulinganishwa kama `OutOfMemory`, na namba ya mfumo ni sawa na alama ya kuingiza `105`. Thamani ya hitilafu haiheshi kumbukumbu, ukwisho wa pozi na ukwisho ulioingizwa hurudisha hitilafu ile ile.

### Topolojia

`MockTopo` inafafanua nyanzo 2 za onyeshefu ya kumbukumbu zisizolingana, kila nyanzo ikiwa na kiini 2 vya ufanisi na kiini 2 vya ufanisi wa nishati, kila kiini cha ufanisi kikiwa na wakati 2 wa usongo wa jumla, vichungu 12 vya kihisabati jumla.

- `new` / `with_cpu_li` / `Default`: kunda mpangilio wa chaguo-msingi, au kupatiwa kulingana na orodha ya vichungu inayotolewa na aliyewasilisha.
- `reset_pin`: kufuta rekodi ya kuumba kiini ya thread ya sasa.
- `Topology`: `probe` hurujisha mpangilio thabiti, `allowed_cpu_li` hutoa orodha ya vichungu, `pin_current` hunukuu kiini cha sasa, `pin_verify` hukagua nukuu.

### Uwasilishaji

`MockWake` ni kizima cha uwasilishaji kinachofanya kazi kati ya thread, kinatekeleza `RemoteWake`.

- `wake` / `wake_from_core`: kwenye thread ya mwenyeji huzidisha hesabu, `wake_from_core` pia hunukuu kiini cha asili; kwenye thread nyingine zote zinaingia `Thread::unpark` tu, haziandiki tena jedwali la usajili.
- Uwasilishaji unafika baada ya driver kuondolewa hauzindua tena sehemu ya usajili, jedwali la usajili la ndani ya thread halisubiri.
- `MockDriver::take_wake_record` husoma na kufuta hesabu na kiini cha asili cha mwisho; `take_wake_cnt` hurujisha hesabu tu, pia hufuta rekodi hiyo.

### Saa

`MockClock` ni saa ya uongozo inayokosa saa ya mfumo wa uendeshaji.

- `new`: inasimama sifuri.
- `now_ns` / `tick_cnt`: namba ya nanosекundi ya sasa na idadi ya hatua zilizofanyika.
- `advance` / `advance_ns`: kuendelea kwa masafa ya muda au namba ya nanosекundi, kuongezeka kwa ukwangu.
- `step_tick`: kuendelea kwa nanosекundi zilizotolewa na kuingiza mstari mmoja.
- `Clock::now_ns`: inakutana na jina la njia ya asili, inatuma kwenye ukweli ileile.

### Mfumo wa Faili

`MockFs` ni utendaji wa kumbukumbu tu nyuma ya `FsDriver`: kaski chini ni `/`, njia zinakatwa kwa `/` na `\` na kutafakari `.` na `..`, kila faili lililofunguliwa linalingana na kizima kimoja, orodha ya maktaba inakaribishwa kwa jina. `MockFile` ni kizima chenye namba, kinatekeleza `Debug`.

- Wakati wa kufungua, `direct`, `create`, `create_new` na `truncate` huchunguzwa; njia ya baba lazima iwe saraka. Uundaji wa pekee unapokutana na jina linalotumika tayari (huku ukijumuisha viungo vya ishara vilivyosalia), hurejesha `AlreadyExists`, na haifuati kiungo cha sehemu ya mwisho.
- Kufungua kwa kuongeza pekee kunatoa ruhusa za uandishi, na uandishi daima hufanyika mwishoni mwa faili; faili mpya hutumia biti za ruhusa zilizotolewa na mwaitaji bila kutumia umask ya mwenyeji, na kufungua tena hakubadili ruhusa zilizokuwapo.
- Kusoma na kuandika huchunguzwa kulingana na hali ya ufunguzi; uandishi wa kuongeza hufanyika mwishoni mwa faili; uandishi usio tupu hupanua faili kwa sifuri; uandishi tupu hurejesha sifuri, urefu na muhuri wa wakati hubaki vilevile; `file_alloc` huchagua nafasi tu; `file_set_len` hubadilisha urefu; urefu uliozidi nafasi ya anwani hukataliwa, na kushindwa kukagua nafasi hurejesha kukosa kumbukumbu.
- Vifungo vya awali vilivyorejeshwa hubaki katika hali ya ufunguzaji na inode iliyokuwa hai wakati wa urejeshaji; vinaweza kuchukuliwa mara moja tu, na kufungwa baada ya kuchukuliwa kunatoa rejea ya awali.
- Vitendo vya maktaba vinafanya uundaji, uundaji wa urefu, kufuta faili, kufuta kitabu tupu, kubadilisha jina, ushirikiano wa kitabu na orodha; kaski chini hakiwezi kufutwa wala kubadilishwa jina, kubadilisha jina hakiwezi kufuta kitabu kwenye mti wake mwenyewe.
- Njia si UTF-8 thibiti, ukinosho wa eneo la eneo, kitabu si tupu, na hali nyingine zinazingatiwa kwenye `io::ErrorKind` inayolingana.

Aina ya mguzo ya `FsDriver` `File` ni `MockFile`, mifumo ni pamoja na `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, pamoja na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` ya `SendFileDriver` husoma eneo lilotajwa kutoka kwenye faili ya uchanganuzi na kuandika kwenye ncha ya mtiririko, hurujisha namba halisi ya bayeti.

### Tanki ya Buffer na Socketi

`MockBufPool` huundwa na `NetDriver::buf_pool_new`, huhifadhi idadi thabiti ya vitu vilivyowekwa sifuri.

- `total_cap` / `buf_len` / `free_cnt`: jumla ya vitu, bayeti kwa kila kigae na idadi ya hapo sasa isiyo na utumizi.
- Kushindwa kupata kundi huonyesha `ENOBUFS`, ukwisho ulioingizwa unapita kwenye hitilafu ile ile; `buf_acquire` na njia zote za kupokea ilishushwa zinashiriki hesabu ile ile ya kuingiza, hivyo ukwisho wa pozi ya kupokea kwa UDP kwa kushusha unaweza kuangaliwa pia katika mock.
- `MockManagedBuf` ni kigae kilichokopiwa: `as_slice` hutoa maeneo ya kwanza yaliyoandaliwa, `cap` hutoa uwezo wa kigae kikamilifu, kinatekeleza `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` na `SetLen`; wakati wa kufungwa hurejesha kigae kwenye tanki.

`MockSock` ni mkono wa socket uliosajiliwa kwenye drive. `MockUnboundSock` ni mkono uliofunguliwa na drive bado haujapewa mzunguko wa tukio; `sock_adopt` hulinganisha drive na kiini chenye uwananchi, mkono wa nje huonyesha `Unsupported`; mipaka iliyowasilishwa bado haijulikani, chini ya kiini chenye uwananchi au kiini kingine chochote cha kuondoa, idadi ya kipindi huandikwa kwenye mstari wa pamoja wa kutolea wa drive, drive haitolea katika hatua ifuatayo, kufuata `UnboundSock` ya `Send` na mkataba wa uwananchi wa mstari.

Njia za `NetDriver` ni `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` na `sock_close`, njia mbili za kuchukua socketi kutoka kwenye maktaba ya kawaida hurujisha `Unsupported`.

`TcpDriver` hujaza `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`; `tcp_connect_with` huanza kwa kuunganisha kisha hutuma bufa. Uunganishaji unaokubaliwa kutoka kusikiliza kwa alama ya jumla hutumia lengo la mteja kama anwani ya ndani; port za muda zinapokwisha, uunganishaji hurejesha `AddrInUse`. Kufanya `accept` kwenye soketi ya mtiririko isiyotumia `listen` hukamilika kwa `InvalidInput`.

`UdpDriver` inavunja `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` na `udp_send_gso`; pia kuna `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` na `try_send_gso` zisizozuia. `udp_recv_meta_from` na njia ya mkusanyiko hutoa data meta ileile: `len` haiizidi uwezo wa kiolezo cha kupokea, `truncated` huashiria kwamba ripoti imekatwa, ukubwa wa sehemu na biti za ECN zimehifadhiwa kama zilivyo; `udp_recv_managed_from` ya chaguo-msingi huchukua vizuizi kwa `buf_acquire` na kushiriki uingizaji wa kutokuwa na kiungo na matumizi mengine ya vizuizi vilivyodhibitiwa. Mzigo wa chaguo-msingi wa sehemu ni baiti 1472, porti za muda za ripoti huanzishwa kutoka 50000, na zikishika uunganisho hutoa `AddrInUse`.

`UdsDriver` inasoma `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`; jedwali la kusikiliza la njia huhakikisha njia ileile inaweza kuuwa tu mara moja, eneo la ndani linakubaliwa kwa eneo lisilotajwa.

### Kupanua uigaji wa machafuko

- `ExtChaosCfg` na `ExtChaosStat`: hutumika kuingiza kufurika kwa ufuatiliaji wa saraka (`watch_overflow_pct`), kubadilishwa kwa mpangilio (`watch_reorder_pct`), migogoro ya kufuli za baiti (`lock_conflict_pct`), kikomo cha juu cha mgawanyo wa vishikio vya UDS (`handle_quota_cap`) na kukatwa kwa ujumbe wa udhibiti (`cmsg_trunc_pct`).
- Mkataba wa chanjo: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, viungo ngumu, viungo laini, kufuli za masafa, alama za muda na usomaji na uandishi wa vekta), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` na `TtyDriver`; zote zinaendeshwa kwenye kiini kimoja bila simu za mfumo na zimerekebishwa kuzingatia ukaguzi mkali wa Miri.
- Vidhibiti vinavyolingana: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` hurejesha `MockSpawnRecord` ya pid hiyo, ikirekodi programu, vigezo, mazingira, direktori ya kazi, vidhibiti vilivyorithiwa, ishara zilizotumwa na hali ya kusimamishwa.

## Uthibitisho wa Ufanisi kwa Undani

${ ./bench/detail.md }
