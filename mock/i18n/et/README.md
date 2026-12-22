# hio_mock

hio deterministlik kaos-tagaplaat pakub ühtlefilise sündmustsüklile korduvate rikete sissetoomist, puhtalt mälus olevat failisüsteemi ja võrgu ning käsitsi edasi lükatavat kella. See koondab lõputüüpi operatsioonide esitamise, lõpetamise, tühistamise ja tagasusaamise ühte testimisringi, võimaldades nullkoopia, puusturi laenu ja lehe tagasusaamise teid korduvalt valideerida ilma reaalse tuumaeta.

## Jõudluse hindamine

${ ./bench.md }

## Põhijooned

- Ühetuumaline rikkeinjektsioon: kõik operatsioonid järjestatakse sama lõime draiveris; seemne järgi injekteeritakse vales järjekorras lõpetamisi, lühiedastusi, hallatavate puhvrite ammendumist ja hilinenud lõpetamisi.
- Leheküljestatud pesatabel: `PagedSlab` mahutab 4 KB lehele 64 töös olevat pesa; täiesti tühjad lehed vabastatakse perioodilisel või käsitsi toimival taaskasutamisel eksponentsiaalse libiseva keskmise veetaseme järgi; taaskasutamine tõstab `gen_floor` väärtust ja hilinenud lõpetamised ei taba taaskasutatud pesa.
- Kahetappiline nullkoopia: `tcp_send_zc` saab esmalt `MORE`-lõpetuse, puuster on endiselt tuuma käes, seejärel `NOTIF` ärkab üles ja tagastab sama plokk; kui ülesanne heidetakse, jätab `hio_slab::RawGuard` lipu omavõime pesasse, vabastus toimub alles teate saabumisel.
- Võimekonna sobitamine: `cap()` deklareerib ainult tegeliku implementatsiooni võimed; mäluvõrgul puudub tuuma TLS-deskriptor, mistõttu `ktls` on väär.
- Puhtalt mälupõhine tagaosa: `MockFs` hoiab kataloogiput ja failisisusid, `MockNet` ühendab voogude otspunktid baitiringiga; andmepakettide korral on toetatud massiivne saatmine ja vastuvõtt, fragmentide offloading, ühendatud olekus saatmine ja vastuvõtt (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ning selge ülekoormuse märguannetav bit.
- Mälupõhine signaalide süstimine: `SignalState` haldab `MockSignal` kuulajaid pesade vabaloendi abil, `inject_signal` ja `inject_signal_err` salvestavad signaalide bitikaardi alusel edastused ja tõrked riividesse, järjestikuste `await`-de vahel ei lähe ühtki sündmust kaotsi ning süsteemikõnesid ega aatomilisi käske pole vaja.
- Käsitsi kell: `MockClock` ei loe operatsioonisüsteemi aega; testitsükkel liigutab seda sammhaaval ja draiver liigub igal sammul kindlalt ühe millisekundi edasi.
- Seemne reprodutseeritavus: sama `ChaosCfg` seeme tekitab sama rikkejada; loendureid ja pesalehtede muutusi saab samm-sammult võrrelda.

## Failide paigutus

| Fail                     | Sisu                                                                                                              |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moodulite eksport; avalikud liidesed imporditakse kõik paketi juurest.                                            |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ja juhuslik voog.                              |
| `src/clock.rs`           | `MockClock` ja nanosekundite konstant millisekundi kohta.                                                         |
| `src/wake.rs`            | `MockWake`, lõimekohalik äratuste register ja draiveri number.                                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` ja signaalipesade vabaloend.                                |
| `src/topo.rs`            | `MockTopo` ja fikseeritud 12 protsessori paigutus.                                                                |
| `src/fs/`                | `MockFs` – puhtalt mälupõhine kataloogipuu ja `MockFile` käepidemed.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` ja `FsBulkDirDriver` mälurakendused.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ja `MockUnboundSock`.                                      |
| `src/net_ext.rs`         | `NetExtDriver` seadistamine, pealtkuulamine ja hajutatud andmepakettid.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` ja `TtyDriver` emulatsioonid ning `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` ja `UdsHandlePassDriver` emulatsioonid. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` ja laiendatud tõrkeinjektsiooni loendurid.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operatsioonide järjekord ja eri liigi asünkroonsete ülesannete.                        |
| `examples/mock_chaos.rs` | Täielik demo: topoloogia, nullkopeerimine, tühistamine, failid, laenatud puhvrid, lehtede taaskasutamine ja kell. |

## Kasutamine ja liidesed

```rust
//! Ühel lõngal deterministlikku kaos-tagaplaati käitamine: simuleeritud topoloogia avastamine, kahetappilise nullkoopia saatmine,
//! future tühistamine, kuni tuum hoiab puusturit, simuleeritud faili vooluviimis simuleeritud sokkile,
//! haldatava vastuvõtupuusturi laenamine ja 4KB pesalehtede kokkutõmbamine.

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

/// Korduva rikete voogu seemne.
const SEED: u64 = 0x5eed_cafe;
/// Nullkoopia demole koormus.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simuleeritud faili kirjutamise koormus.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Haldatava vastuvõtu saatmise koormus.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Ühe simuleeritud millisekundi nanosekundid.
const NS_PER_MS: u64 = 1_000_000;
/// Lehtede kokkutõmbamise demole esitatud pesade arv, üle kahe 4KB lehe.
const BURST_CNT: usize = 130;

/// Polli `fut` sammu vahel ringi lõpetamiseni.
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

/// Prindi 12 protsessori ja kahe sõlmega topoloogia ning üks tuuma paigutus.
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

/// Teo kahetappilist nullkoopia saatmist ja tagasta sama puuster plokk.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Esimene faas: tuum edastab `MORE` ja hoiab puusturit.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Teine faas: `NOTIF` ärkab future ja tagastab sama puuster plokk.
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

/// Kõrvale lüka nullkoopia future, kuni tuum hoiab puusturit.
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

  // Future on kadunud, kuid pesa hoiab endiselt puusturit.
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

/// Kirjuta simuleeritud faili, kinnita ruumi ja voolu seda simuleeritud sokkile.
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

/// Laena haldatavat vastuvõtupuusturit ja talita sisetoodud puudumist.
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

/// Täida mitu pesalehte, seejäli tagasta vabad lehed allocatorile.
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
  // Oota tagasivõetud lehe hilinenud lõpetust ja heita see kõrvale.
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

/// Loes kaks kella ja lükka käsitsi draiveri aega edasi.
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

/// Prindi kaose mootori kogutud loeturid.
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

Täieliku töötava näidise leiate siit: [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Liidesed

### Draiver ja platvorm

`MockPlatform` rakendab `Platform`i: `probe_topo` tagastab `MockTopo`, `new_driver` tagastab draiveri ja äratuse käepideme; seotud tüübid `Topo`, `Wake` ja `Driver` on vastavalt `MockTopo`, `MockWake` ja `MockDriver`.

`MockDriver` hoiab kogu testitsükli olekut ja seda tohib kasutada ainult lõimes, kus see loodi.

- `new` / `with_chaos`: loob `DriverCfg` järgi rahuliku draiveri või lisab selge kaosekonfiguratsiooni; mõlemad tagastavad `Rc<Self>` ja `MockWake`. Kehtetu `DriverCfg` lükatakse veaga `InvalidInput` tagasi enne mis tahes draiveri staatuse registreerimist.
- `tick`: suunab staging-järjekorra töös olevasse loendisse ja teeb ühe sammu edasi, tagastades selles sammus lõpetatud operatsioonide arvu.
- `advance_clock` / `now_ns`: käsitsi edasiliigutamine või simuleeritud aja lugemine.
- `chaos_stat`: hangib loendurite hetktõmmise.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: töös olevate pesade arv, 4 KB lehtede arv, generatsiooni algus ja taaskasutatud lehtede koguarv.
- `raw_wait_slot_cnt`: algsete valmisoleku ooteslottide arv; null tähendab, et sloteid ei lekita.
- `tcp_pair` / `uds_pair`: loob paari ühendatud voo otspunkte.
- `set_direct_io`: valib, kas aktsepteerida puustuteta avamine.
- `take_wake_cnt` / `take_wake_record`: loeb ja nullib kohaliku äratustekirje; viimane tagastab ühtlasi viimase omanikulõimes `wake_from_core` kaudu registreeritud allikatuuma.
- Rakendab `Clock`: `now_ns` edastatakse simuleeritud kellale.
- Implement `IoDriver`: `flush_submit` liigutab ajutise järjekorda, `submit_wait` lükatab ainult ühe virtuaalse sammu edasi ja eirab `timeout`i, `reclaim_idle` tagastab kohe vabad lehed, `local_wake` tagastab ärkumise käepiiru, mis viitab sellele sündmustsüklile. Mock ei parginda reaalseid lõngi: võrgu ja failide olek kuulub omaniku lõnga, kahe sammu vahel puudub välisallikas, mis saaks operatsiooni lõpetada; kaugärkumine teeb ainult `unpark` omaniku lõngale, ja vaid reaalse parkimise korral on see vaadeldav. Reaalne blokeerumine rikaks determinismi ja muudab Miri kontrollimise võimatuks, seetõttu ootuse semantika nõuab, et kutsuja polli lõpetust ja lükkaks uuesti edasi, mitte ei saa mõista tuuma `submit_wait` blokeerimissemantikat.
- Rakendab ühtlasi `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ja `FsDriver`, paigutades faili- ja soklipäringud samasse töös olevasse loendisse.

### Kaoskonfiguratsioon ja loendurid

`ChaosCfg` kirjeldab rikkemäärasid; protsendiväljad kärbitakse 100-ni, kui need seatakse `with_*` meetoditega.

- `seed`: reprodutseeritava juhusliku voo seeme.
- `reorder_pct`: vales järjekorras lõpetamiste protsent.
- `short_io_pct`: lühendatud ülekannete protsent.
- `short_max_len`: lühikeste ülekannete maksimaalne baitide arv.
- `enobufs_pct`: hallatavate puhvrite eraldamise ebaõnnestumiste protsent.
- `zc_notif_delay_max`: nullkoopieateatuse eel lubatud maksimaalne viivituse takt; tüüp tagab, et väärtus ei ole null.
- `stale_cqe_pct`: hilinenud lõpetamiste allesjätmise protsent.
- `reclaim_every_tick`: mitme takti tagant vabad lehed taaskasutatakse; null tähendab väljas.
- `new`: rahulik konfiguratsioon, rikkeid ei injekteerita; `Default` on samaväärne `new(0)`-ga.
- `stress`: kõrge intensiivsusega konfiguratsioon, vales järjekorras 40%, lühiedastus 35%, lühiedastuse ülemmäär 64 baiti, ammendumine 15%, teatise viivitus 3 takti, hilinenud 30%, taaskasutus iga 16 takti järel.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: kirjutavad ükshaaval üle vastavad väljad.

`ChaosStat` hoiab loureid: `submit_cnt` esitamiste arv, `complete_cnt` lõpetuste arv, `reorder_cnt` ristsortimiste arv, `short_io_cnt` lühikeste edastuste arv, `enobufs_cnt` puudumiste arv (nii pooli puudumine kui sisetoodud puudumine), `zc_more_cnt` esialgsete lõpetuste arv `MORE`-ga, `zc_notif_cnt` teatiste lõpetuste arv, `cancel_cnt` lennuküsimuses olevate ülesannete heitmine, `orphan_drop_cnt` vabastatud lapsekaotanud pesade arv (lapsekaotanud pesade vabastamised lõpetamisel ja kasutusele võtmata lõpp-punktide vabastamised mis tahes lõngal), `stale_cqe_injected_cnt` sisetoodud hilinenud lõpetuste arv, `stale_cqe_ignored_cnt` kõrvale heidetud hilinenud lõpetuste arv, `reclaim_page_cnt` tagasivõetud lehtede arv.

`is_enobufs` määrab, kas viga on sisetoodud puudumine: klassifitseeritakse kui `OutOfMemory` ja süsteemi kood võrdub sisetoomise märgiga `105`. Vigaväärtus on null-eraldus, nii pooli puudumine kui sisetoodud puudumine tagastavad sama vea.

### Topoloogia

`MockTopo` simuleerib 2 mitteühtse mälupöördega sõlme; igas sõlmes on 2 jõudlustuuma ja 2 energiatõhusat tuuma, igal jõudlustuumal on 2 hüperlõimega sõsartuuma, kokku 12 loogilist protsessorit.

- `new` / `with_cpu_li` / `Default`: loob vaikimisi paigutuse või loob selle kutsuja antud protsessoriloendi järgi.
- `reset_pin`: tühjendab praeguse lõime tuumakinnistuse kirje.
- `Topology`: `probe` tagastab fikseeritud paigutuse, `allowed_cpu_li` annab protsessorite loendi, `pin_current` registreerib praeguse protsessori, `pin_verify` kontrollib kirjet.

### Äratamine

`MockWake` on lõimedevaheline äratuse käepide ja rakendab `RemoteWake`.

- `wake` / `wake_from_core`: omanikulõimes suurendavad loendurit; `wake_from_core` registreerib lisaks allikatuuma. Muus lõimes kutsuvad mõlemad ainult `Thread::unpark` ega kirjuta registrit üle.
- Pärast draiveri hävitamist saabunud äratused ei loo registrikirjeid uuesti; lõimekohalik registritabel ei jää kuhjuma.
- `MockDriver::take_wake_record` loeb ja nullib loenduri ning viimase allikatuuma; `take_wake_cnt` tagastab ainult loenduri ja nullib samuti selle kirje.

### Kell

`MockClock` on monotoonne kell, mis ei loe operatsioonisüsteemi aega.

- `new`: jääb nulli.
- `now_ns` / `tick_cnt`: praegune nanosekundite arv ja sooritatud sammude arv.
- `advance` / `advance_ns`: liigutab edasi ajavahemiku või nanosekundite arvu võrra, küllastuva liitmisega.
- `step_tick`: liigutab etteantud nanosekundite võrra edasi ja suurendab sammude arvu ühe võrra.
- `Clock::now_ns`: sama nimega kui omane meetod, edastab sama näidu.

### Failisüsteem

`MockFs` on `FsDriver`i taga olev puhtalt mälupõhine teostus: juurkataloog on `/`, teed tükeldatakse `/` ja `\` järgi ning `.` ja `..` lahendatakse; igal avatud failil on oma käepide, kataloogiloend on nime järgi sorteeritud. `MockFile` on nummerdatud käepide, mis rakendab `Debug`i.

- avamisel kontrollitakse `direct`, `create`, `create_new` ja `truncate`; emapaa peab olema kataloog; eksklusiivse loomise korral tagastatakse juba hõivatud nime (sealhulgas rippuva sümboolse linna) puhul `AlreadyExists` ning lõpusegmendi linki ei järgita.
- ainult lisamiseks avamine annab kirjutamisõiguse, kirjutamine toimub alati faili lõppu; uue faili loomisel kasutatakse kutsejõudja edastatud õigusbiteid, võõrustaja umaski ei rakendata; uuesti avamine olemasolevaid õigusi ei muuda.
- lugemise ja kirjutamise korral kontrollitakse õigusi avamisel määratud režiimi järgi; lisamiskirjutamine toimub faili lõppu; mittetühja kirjutisi korral laiendatakse faili nullidega; tühja kirjutisi korral tagastatakse null, pikkus ja ajatempel jäävad muutumatuks; `file_alloc` ainult broneerib mahutavust; `file_set_len` muudab pikkust; avaruust ületav pikkus lükatakse tagasi ja broneerimise ebaõnnestumisel tagastatakse mäluotsa viga.
- registreeritud algne käepide säilitab registreerimise hetke avamisrežiimi ja inode elu; teda saab üle võtta ainult üks kord ning üle võtmise järel toimuv sulgemine vabastab algse viite.
- Kataloogioperaatorid hõlmavad loomist, rekursiivset loomist, faili kustutamist, tühja kataloogi kustutamist, ümbernimetamist, kataloogi sünkroonimist ja loetlemist; juurkataloogi ei saa kustutada ega ümber nimetada ning ümbernimetamisega ei tohi kataloogi viia selle enda alampuusse.
- Juhtumeid, nagu tee ei ole kehtiv UTF-8, vahemik ületab aadressiruumi või kataloog ei ole tühi, vastendatakse vastavate `io::ErrorKind` väärtustega.

`FsDriver` assotsieeritud tüüp `File` on `MockFile`, meetodid hõlmavad `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`i `send_file_raw` loeb simuleeritud failist määratud vahemiku ja kirjutab selle voo otspunkti, tagastades tegeliku baitide arvu.

### Puhvrite pool ja soklid

`MockBufPool` luuakse `NetDriver::buf_pool_new` abil ja hoiab fikseeritud arvu nulliga initsialiseeritud puhvritükke.

- `total_cap` / `buf_len` / `free_cnt`: tükkide koguarv, tüki suurus baitides ja praegune vabade arv.
- Bloki kättesaamise ebaõnnestumine teeb vea `ENOBUFS`, sisetoodud puudumine jõuab samale veale; `buf_acquire` ja kõik haldatavad vastuvõtu teed jagavad sama sisetoomise louret, seetõttu UDP haldatava andmepaki pooli puudumine on mockus samuti nähtav.
- `MockManagedBuf` on välja laenatud tükk: `as_slice` annab initsialiseeritud eesliite, `cap` annab kogu tüki mahu; rakendab `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ja `SetLen`; hävitamisel tagastatakse tükk pooli.

`MockSock` on draiveril registreeritud sokikäepiir. `MockUnboundSock` on draiveri poolt avatud, kuid sündmustsüklile veel edasi antud käepiir; `sock_adopt` kontrollib draiverit ja omaniku lõnga, võõras käepiir teeb vea `Unsupported`; vastu võetud, kuid kasutusele võtmata käepiir kirjutab lõpp-punkti numbri draiveri jagatud vabastamise järjekorda, sõltumata sellest, kas see toimuks käesoleval või teisel lõngal, draiver vabastab järgmisel sammul, vastavalt `UnboundSock` `Send` ja lineaarse omavõime leppele.

`NetDriver`i meetodid on `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`; kaks standardteegi soklist ülevõtmise meetodit tagastavad `Unsupported`.

`TcpDriver` katte `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`; `tcp_connect_with` ühendab esmalt ja saadab seejärel puhvri. Wildcard-kuulamisega vastu võetud ühenduste kohalikuks aadressiks kasutatakse kliendi väljakutse sihtkohta; ajutiste portide otsasaamisel teatab sidumine veast `AddrInUse`. Kui `listen`-it pole kutsutud, lõpetatakse accept voolu soketi peal veaga `InvalidInput`.

`UdpDriver` hõlmab funktsioone `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ja `udp_send_gso`, lisaks mittetõkestavad `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ja `try_send_gso`. `udp_recv_meta_from` ja massiivne teekond jagavad sama metaandmete komplekti: `len` ei ületa vastuvõtupuhvri mahtu, `truncated` märgib, et andmepakett kärbiti, ning fragmendi suurused ja ECN-bitid säilitatakse muutumatuna; vaikimisi võtab `udp_recv_managed_from` `buf_acquire` abil plokki, mis jagab teiste hallatavate plokkidega sama otsasaamisinjektsiooni. Vaikimisi on fragmendi koormus 1472 baiti, andmepakettidele eraldatakse ajutisi sadamaid alates 50000 ning nende otsasaamisel teatatakse sidumisel veast `AddrInUse`.

`UdsDriver` hõlmab järgmisi: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; teede kuulamistabel tagab, et sama teed saab siduda ainult üks kord; kohalikku aadressi tähistab määramata aadress.

### Laiendatud kaosesimulatsioon

- `ExtChaosCfg` ja `ExtChaosStat`: süstivad vastavalt kataloogi jälgimise ülevoolu (`watch_overflow_pct`), sündmuste ümberjärjestamist (`watch_reorder_pct`), baidilukkude konflikte (`lock_conflict_pct`), UDS-i pidemete kvoodi ülempiiri (`handle_quota_cap`) ja juhtsõnumite kärpimist (`cmsg_trunc_pct`).
- Hõlmatud lepingud: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode’id, kõvad lingid, sümboolsed lingid, vahemikulukud, ajatemplid ning vektorlugemine ja -kirjutamine), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ja `TtyDriver`; kõik säilitavad ühetuumalise töö ilma süsteemikõnedeta ning on kohandatud Miri rangetele kontrollidele.
- Vastavad käepidemed: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` tagastab antud pid-i kohta `MockSpawnRecord`, mis salvestab programmi, parameetrid, keskkonna, töökausta, päritud käepidemed, juba edastatud signaalid ja peatatud oleku.

## Jõudluse hindamise üksikasjad

${ ./bench/detail.md }
