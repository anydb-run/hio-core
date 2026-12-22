# hio_mock

Afturburður ákvæmds kaos hio veitir einkernu atburðahlýri endurtekna skemmdauppsetningu, hreint minnisskrákerfi og netkerfi, auk handvirkrar tímarammar. Hún setur framlag, ljúktun, hliðráðning og endurnýtingu ljúktunar aðgerða í sömu prófhlýr, svo leiðir eins og núl-afrit, búffuleiga og síðugrip séu endurprufanlegar endurlagið án raunverulegrar kjarna.

## Afkostaprófun

${ ./bench.md }

## Helstu eiginleikar

- Einskjarna bilunarinndæling: öllum aðgerðum er raðað á biðröð hjá rekill sama þráðs og samkvæmt sáðgildi er dælt inn fullgildingum í ruglaðri röð, stuttum flutningum, þurrkun stýrðra biðminna og fullgildingum sem koma of seint.
- Síðubundin raufatafla: `PagedSlab` rúmar 64 raufir í gangi á 4KB síðum og síður sem eru alveg auðar eru sleppt við reglubundna eða handvirka endurheimt samkvæmt vatnshæð sem byggir á veldisvægu hreyfimeðaltali. Endurheimt hækkar `gen_floor` svo fullgildingar sem koma of seint nái ekki í endurnýttar raufir.
- Tvílfasa núl-afrit: `tcp_send_zc` fær fyrst ljúktun með `MORE`, búffan er enn í höndum kjarna, svo vaknar hlutverk við `NOTIF` og sömu búffan er endurgreidd; þegar hlutverkið er fælt, heldur `hio_slab::RawGuard` merki eignarrétti í slóðinni og frágreið á sér aðeins þegar tilkynning kemur.
- Samræmi getna: `cap()` lýsir eingöngu eigum raunverulegrar framkvæmdar; minnis netkerfi hefur enginn kjarna TLS lýsara, þar af leiðir að `ktls` er falskt.
- Hrein minnisbakhliða: `MockFs` geymir möpputré og innihald skráa, `MockNet` tengir streymispunkta með bytuhringi; pökkunum er hægt að senda og móta í hópum, losa í köflum, senda og móta í tengingu (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), ásamt TTL og skýrum umferðarþrengingarmerkjum.
- Minnisstaða-skynjainnsprytning: `SignalState` notar slóttfrjálslista til að viðhalda vöktun á `MockSignal`, `inject_signal` og `inject_signal_err` fastgripa sendi og göll samkvæmt skynjabítamynstri, enginn atburður tapast milli samfelldra `await`, enginn kerfiskall né atómskipun nauðsynleg.
- Handvirk klukka: `MockClock` les ekki stýrikerfatímann heldur færir prófunarlykkjan hana áfram skref fyrir skref og rekillinn færir hana alltaf um eina millisekúndu í hverju skrefi.
- Endurtekning með sáðgildi: sama `ChaosCfg`-sáðgildi framleiðir sömu bilunarrunu og hægt er að bera saman breytingar á teljurum og raufasíðum í hverri keyrslu.

## Skráaskipan

| Skrá                     | Innihald                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Einingaútflutningar; öll opinber viðmót eru flutt inn úr rót pakkans.                                    |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` og tilviljunarstraumur.                              |
| `src/clock.rs`           | `MockClock` og nánósekúndufasti fyrir hverja millisekúndu.                                               |
| `src/wake.rs`            | `MockWake`, þráðabundin vakningarskráning og númer rekils.                                               |
| `src/signal.rs`          | `SignalState`, `MockSignal` og skynjaskýta-frjálslista.                                |
| `src/topo.rs`            | `MockTopo` og föst skipan með 12 örgjörvum.                                                              |
| `src/fs/`                | Hreint minnismöpputré hjá `MockFs` og `MockFile` höndlur.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Minnisútfærslur `FsExtDriver` og `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` og `MockUnboundSock`.                             |
| `src/net_ext.rs`         | Stillingar, eftirlit og dreifing pakkna hjá `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Hermdarútfærslur `ProcSpawnDriver`, `ShmDriver` og `TtyDriver`, ásamt `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Hermdarútfærslur `MountWatchDriver`, `WatchDriver` og `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` og teljarar fyrir útvíklaða villuútfellingu.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, aðgerðaröð og ýmsar skemmtar hlutverk.                        |
| `examples/mock_chaos.rs` | Heil kynning: nettopologíu, núllafritun, afturköllun, skrár, leigð biðminni, endurheimt síðna og klukka. |

## Notkun og viðmót

```rust
//! Keyra ákveðinn kaos afturburður á einþráðum: skoða hermaða topólógíu, senda með tvílfasa núl-afrit,
//! hliðræða framtíð þegar kjarni heldur enn búffu, streyma hermað skjal í hermaða hylki,
//! leiga stofnaða móttakabúffu og minnka 4KB slóðarsíður.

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

/// Sæð fyrir endurtekanlegri skemmdastraum.
const SEED: u64 = 0x5eed_cafe;
/// Aðhögur fyrir núl-afrit sýni.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Aðhögur fyrir hermaða skjala skrifa.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Aðhögur fyrir stofnaða móttöku.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nánósíunum í einni hermaðri millisekúndu.
const NS_PER_MS: u64 = 1_000_000;
/// Fjöldi slóða sem framlagðir eru í síðuminnkunar sýni, yfir tveimur 4KB síðum.
const BURST_CNT: usize = 130;

/// Skoða `fut` milli skrefa í hlýr, þar til ljúktun.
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

/// Prenta topólógíu með 12 CPU og tveimur hnútum ásamt einni kjarna staðsetningu.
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

/// Keyra tvílfasa núl-afrit sendingu og skila sömu búffu.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Fyrsti fasinn: kjarni sendir `MORE` og heldur búffu.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Annar fasinn: `NOTIF` vaknar framtíð og skilar sömu búffu.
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

/// Fæla núl-afrit framtíð þegar kjarni heldur enn búffu.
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

  // Framtíð er horfin, en slóðin heldur enn búffu.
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

/// Skrífa í hermað skjal, tryggja rými og streyma það í hermaða hylki.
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

/// Leiga stofnaða móttakabúffu og þola innsetta uppþeningu.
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

/// Fylla nokkrar slóðarsíður og endurgreiða lausar síður til skráningaraðila.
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
  // Bíða eftir seinni ljúktun við endurnýttar síður og fæla hana.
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

/// Lesa tveggja tímaramma og handvirkt kveikja forritartíma.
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

/// Prenta talur sem kaos vélin safnaði.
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

Fullnægjandi, keyrsluhæft sýnishorn má finna í [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Viðmót

### Rekill og vettvangur

`MockPlatform` útfærir `Platform`: `probe_topo` skilar `MockTopo` og `new_driver` skilar rekill og vakningarhandle. Tengdu gerðirnar `Topo`, `Wake` og `Driver` eru í sömu röð `MockTopo`, `MockWake` og `MockDriver`.

`MockDriver` á allt ástand prófunarlykkjunnar og má aðeins nota á þeim þræði sem bjó hann til.

- `new` / `with_chaos`: Býr til rólegt drif samkvæmt `DriverCfg`, eða drif með skýrri óreiðustillingu; hvorug skilar `Rc<Self>` og `MockWake`. Ógild `DriverCfg`-geometría er hafnað sem `InvalidInput` áður en nokkur drifastaða er skráð.
- `tick`: færir undirbúningsbiðröðina yfir á lista yfir aðgerðir í gangi og færir keyrsluna um eitt skref. Skilar fjölda aðgerða sem lauk í skrefinu.
- `advance_clock` / `now_ns`: færa hermdan tíma handvirkt áfram eða lesa hann.
- `chaos_stat`: sækir skyndimynd af teljurunum.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: fjöldi raufa í gangi, fjöldi 4KB síðna, neðri mörk kynslóðarnúmera og heildarfjöldi endurheimttra síðna.
- `raw_wait_slot_cnt`: Fjöldi upprunalegra biðbása fyrir tilbúna stöðu; núll þýðir að engir básar leki.
- `tcp_pair` / `uds_pair`: búa til par af tengdum straumsendapunktum.
- `set_direct_io`: velur hvort óskriftar opnun séu samþykktar.
- `take_wake_cnt` / `take_wake_record`: lesa og núllstilla staðbundna vakningarskráningu. Síðarnefnda aðferðin skilar einnig upprunakjarna síðustu skráningar sem átti sér stað á eigandabráðnum með `wake_from_core`.
- Útfærir `Clock`: `now_ns` vísa áfram til hermdrar klukku.
- Keyra `IoDriver`: `flush_submit` flytur biðlistann, `submit_wait` keyra einn skuggskref og hunsa `timeout`, `reclaim_idle` endurnýtur lausar síður strax, `local_wake` skilar vakningarmarka sem vísa í þessa hlýr. Hermaður parkar ekki raunverulega þráða: net- og skjalastarfa tilheyra eigandathráð og þar er engin ytri heimild sem getur klárað aðgerðir milli tveggja skrefa; fjarlæg vakning `unpark` eigandathráð bara, raunveruleg park er nauðsynleg til að sjá. Raunveruleg bið eyðileggur einnig ákvæmð og gerir Miri ófær um skoðun, svo bíðstærð krefst afkallara sem skoðar ljúktun og keyrir aftur, ekki í samræmi við kjarna `submit_wait` bíðstærð.
- Útfærir einnig `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` og `FsDriver` og raðar skráa- og sokkulbeiðnum á sama lista yfir aðgerðir í gangi.

### Ringulreiðastillingar og talningar

`ChaosCfg` lýsir bilunartíðnum og prósentureitir eru takmarkaðir við 100 þegar þeim er stillt með `with_*`-aðferðum.

- `seed`: sáðgildi fyrir endurteknanlegan handahófsstraum.
- `reorder_pct`: hlutfall fullgildinga sem berast úr röð.
- `short_io_pct`: hlutfall flutninga sem er stytt.
- `short_max_len`: hámarksfjöldi bæta í stuttum flutningum.
- `enobufs_pct`: hlutfall misheppnaðra úthlutana á stýrðum biðminnum.
- `zc_notif_delay_max`: Mesti fjöldi taktmæla fyrir töfina áður en núllafritunartilkynning; gerðin tryggir að gildið sé ekki núll.
- `stale_cqe_pct`: hlutfall sem skilur eftir fullgildingar sem koma of seint.
- `reclaim_every_tick`: hversu oft, mælt í tikkum, auðar síður eru endurheimtar. Núll slekkur á þessu.
- `new`: róleg stilling án bilunarinndælingar. `Default` jafngildir `new(0)`.
- `stress`: öflug álagsstilling með 40% rugli í röð, 35% stuttum flutningum, 64 bæta hámarki fyrir stutta flutninga, 15% þurrkun, 3 tikka seinkun tilkynninga, 30% fullgildingum sem koma of seint og endurheimt á 16 tikka fresti.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: yfirskrifa sinn reit hver.

`ChaosStat` geymir teljara: `submit_cnt` er fjöldi framlagninga, `complete_cnt` fjöldi lokaðra aðgerða, `reorder_cnt` fjöldi umröðana, `short_io_cnt` fjöldi stuttra flutninga, `enobufs_cnt` fjöldi uppþornana (bæði uppþornun minnislaugar og innsett uppþornun teljast með), `zc_more_cnt` fjöldi fyrstu loka með `MORE`, `zc_notif_cnt` fjöldi loka vegna tilkynninga, `cancel_cnt` fjöldi fargaðra verkefna á leiðinni, `orphan_drop_cnt` fjöldi frelsaðra munaðarlausra sæta (bæði munaðarlaus sæti sem frelsuð eru við lok og óættleiddir endapunktar sem frelsast þegar þeim er eytt í hvaða þræði sem er, teljast með), `stale_cqe_injected_cnt` fjöldi innsettra seinkaðra loka, `stale_cqe_ignored_cnt` fjöldi fargaðra seinkaðra loka, `reclaim_page_cnt` fjöldi endurheimttra síðna.

`is_enobufs` ákvarðar hvort villun sé innsett uppþening: flokkuð sem `OutOfMemory`, og kerfiskóða jafnt og `105` merki. Villun verður án skráningar, pool- og innsett uppþeninga skila sömu villu.

### Topologíu

`MockTopo` hermir eftir 2 NUMA-hnútum, hver með 2 afkastakjörnum og 2 orkunýtniskjörnum, hver afkastakjarni hefur 2 ofurþráðasystkini og samtals eru 12 rökréttir örgjörvar.

- `new` / `with_cpu_li` / `Default`: byggja sjálfgefna skipan eða skipan samkvæmt lista yfir örgjörva sem kallandi gefur upp.
- `reset_pin`: hreinsar skráningu á kjarnabindingu núverandi þráðar.
- `Topology`: `probe` skilar fastri skipan, `allowed_cpu_li` gefur lista yfir örgjörva, `pin_current` skráir núverandi örgjörva og `pin_verify` athugar skráninguna.

### Vakning

`MockWake` er vakningarhandle milli þráða sem útfærir `RemoteWake`.

- `wake` / `wake_from_core`: auka talninguna á eigandabráðnum og `wake_from_core` skráir einnig upprunakjarna. Á öðrum þráðum kalla báðar aðeins á `Thread::unpark` og breyta ekki skráningunni.
- Vakningar sem berast eftir að rekill hefur verið eytt endurskapa ekki skráningu og þráðabundin skráningin situr ekki eftir.
- `MockDriver::take_wake_record` les og núllstillir talninguna og síðasta upprunakjarna. `take_wake_cnt` skilar aðeins talningunni en núllstillir einnig skráninguna.

### Klukka

`MockClock` er einhliða klukka sem les ekki stýrikerfatímann.

- `new`: stöðvast á núllstöðu.
- `now_ns` / `tick_cnt`: núverandi nánósekúndufjöldi og fjöldi framkvæmdra skrefa.
- `advance` / `advance_ns`: færa klukkuna áfram eftir tímabili eða nánósekúndufjölda með mettunarsamlagningu.
- `step_tick`: færir klukkuna um tilgreindan nánósekúndufjölda og hækkar skrefafjöldann um eitt.
- `Clock::now_ns`: hefur sama nafn og aðferð gerðarinnar sjálfrar og vísa á sömu lestriniðurstöðu.

### Skráakerfi

`MockFs` er útfærsla eingöngu í minni á bak við `FsDriver`: rótarmappan er `/`, slóðum er skipt eftir `/` og `\` og `.` og `..` eru leyst, hver opin skrá samsvarar einu handle og mappulistar eru raðaðir eftir nafni. `MockFile` er handle með númeri og útfærir `Debug`.

- Við opnun eru `direct`, `create`, `create_new` og `truncate` athugað; foreldravegurinn verður að vera möppu. Einstök myndun sem kemur í þegar notað nafn (lausir táknhleikir innifaldir) skilar `AlreadyExists`, og fylgir ekki hlekk í enda slóðarinnar.
- Opnun með einungis viðbót gefur skrifleyfi; skrift fara alltaf í enda skráarinnar. Ný skrá notar leyfisbíta sem kallandinn sendir inn, án þess að beita umask hýsis, og enduropnun breytir ekki fyrirliggjandi leyfum.
- Lestrar- og skrifleyfi eru athugað samkvæmt opnunarmynstri; skrift með viðbót fara í enda skráarinnar; ótóm skrift stækkar skrá með núllum; tóm skrift skilar núlli án þess að breyta lengd eða tímastimpli; `file_alloc` áskilur aðeins pláss; `file_set_len` stillir lengd; lengd sem fer út fyrir adressarýmið er hafnað, og mistök við áskorun skila minnisskort.
- Skráð upprunalegt handfang varðveitir opnunarmynstrið og inode-lífið frá skráningu; það getur aðeins verið yfirtekið einu sinni, og lokun eftir yfirtekt losar upprunalega tilvísun.
- Mappuaðgerðir ná yfir sköpun, endurkvæma sköpun, eyðingu skráa, eyðingu auðra mappa, endurnefningu, samstillingu mappa og upptalningu. Ekki er hægt að eyða né endurnefna rótarmöppuna og endurnefning getur ekki fært möppu inn í sitt eigið undirtré.
- Slóðir sem eru ekki gilt UTF-8, bil sem flæða yfir vistfangsrýmið, mappur sem eru ekki auðar og aðrar slíkar aðstæður varpast í samsvarandi `io::ErrorKind`.

Samtengjandi gerð `File` í `FsDriver` er `MockFile`; aðgerðir eru `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` hjá `SendFileDriver` les tilgreint bil úr hermdri skrá og skrifar það á straumsendapunkt og skilar raunverulegum bætafjölda.

### Biðminnissöfn og soklar

`MockBufPool` er búið til með `NetDriver::buf_pool_new` og geymir fastan fjölda núllfrumstilltra búta.

- `total_cap` / `buf_len` / `free_cnt`: heildarfjöldi búta, bætafjöldi í hverjum bút og núverandi fjöldi lausra búta.
- Gat skilað `ENOBUFS` í misheppnaðri búffuuppsögn, innsett uppþening tekur sömu villu; `buf_acquire` og hver stofnuð móttöku leið deila sömu innsetningartalningu, þannig að UDP stofnuð móttöku pool-uppþening er einnig sýnileg í hermaðum.
- `MockManagedBuf` er leigður bútur: `as_slice` gefur frumstilltan fyrri hluta, `cap` gefur getu heilags búts og búturinn útfærir `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` og `SetLen`. Við eyðingu er búturinn skilað safninu.

`MockSock` er sökkulhandfang sem skráð er hjá reklinum. `MockUnboundSock` er handfang sem rekllinn hefur opnað en hefur ekki enn verið afhent atburðarlykkjunni; `sock_adopt` athugar reklinn og eigandaþráðinn og fyrir handföng annars staðar að er skilað `Unsupported`; samþykkt en óættleidd handföng, hvort sem þeim er eytt í þessum þræði eða öðrum, skrifa númer endapunktsins í sameiginlegu frelsunarbiðröð rekilsins, sem frelsar þau í næsta skrefi, í samræmi við samning `UnboundSock` um `Send` og línulegt eignarhald.

Aðferðir `NetDriver` eru `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`. Aðferðirnar tvær sem taka við sokkum staðalsafnsins skila `Unsupported`.

`TcpDriver` yfirskiptir `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`; `tcp_connect_with` tengist fyrst og sendir síðan buffert. Tengingar samþykktar frá villimynstruðu hlustun eiga miðlæga adressu sem markmið viðmóts viðskiptavins; þegar tímabundnar hafnir taka enda skilar bindingu `AddrInUse`. `accept` á straumhlaup sem ekki hefur kallað `listen` lýkur með `InvalidInput`.

`UdpDriver` yfirskiptir `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` og `udp_send_gso`, auk óhindrandi `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` og `try_send_gso`. `udp_recv_meta_from` og hópferillinn skila sömu upplýsingum: `len` fer ekki yfir rúmd móttökubuffursins, `truncated` merkir að pakkinn hafi verið skorið niður, og stakastærð og ECN-bítar eru varðveittir óbreyttir; sjálfgefin `udp_recv_managed_from` sækir blokk með `buf_acquire` og deilir henni með öðrum stýrðum blokkasökkum þegar þær taka enda. Sjálfgefin stakastærð er 1472 bitar, tímabundnar hafnir pakkna eru úthlutaðar frá 50000 og þegar þær taka enda gefur bindingin frá sér `AddrInUse`.

`UdsDriver` nær yfir `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`. Hlustunartafla slóða tryggir að sömu slóð megi aðeins binda einu sinni og staðbundin vistföng eru táknuð með ótilgreindu vistfangi.

### Aukin óstöðugleikasimulering

- `ExtChaosCfg` og `ExtChaosStat`: innsprýta aðskildri geymsluvöktunaryfirfellingu (`watch_overflow_pct`), röðbrotum (`watch_reorder_pct`), bítalássdeilingum (`lock_conflict_pct`), UDS-vistmörkum (`handle_quota_cap`) og stýrismeðskiptakorti (`cmsg_trunc_pct`).
- Samningsþekkt: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, harðsamhengi, mjúksamhengi, svæðislás, tímafrámerking og vektaraskrift/-las), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` og `TtyDriver`, allir viðhalda einum kjarna án kerfiskalla og uppfylla stranga Miri-skrýtingu.
- Samsvarandi höndlur: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` skilar `MockSpawnRecord` fyrir þetta pid og skráir forrit, rök, umhverfisstillingar, vinnslumöppu, erfða höndlur, send merki og biðstöðu.

## Nánari afkostaprófun

${ ./bench/detail.md }
