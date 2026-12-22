# hio_mock

hio deterministinis chaoso backendas, viengrūdžio įvykių ciklo aplinkai suteikiantis atkartojamą klaidų injekciją, gryną atminties failų sistemą ir tinklą bei rankiniu būdu varomą laikrodį. Jis užbaigimo tipo operacijų pateikimą, užbaigimą, atšaukimą ir atgaivinimą sutelkia viename testavimo cikle, lemdamas, kad nulinio kopijavimo, buferių išdavimo ir puslapių atgaivinimo keliai galėtų būti kartotinai patikrinti be realaus branduolio.

## Atlikimo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Vieno branduolio gedimų injekcija: visos operacijos toje pačioje gijoje variklyje tvarkomos eilėje, pagal sėją injekuojamas sutrikdytos tvarkos užbaigimas, trumpi perdavimai, pavaldžių buferių išnaudojimas ir vėluojantys užbaigimai.
- Puslapiuojama slotelių lentelė: `PagedSlab` 4 KB puslapyje talpina 64 veikiamuosius slotelius; pilnai tuščius puslapius, pasiekus eksponentinio slenkamojo vidurkio vandens lygį, išleidžiama cikliame arba rankiniame atkūrimo metu; atkūrimas pakelia `gen_floor`, vėluojantys užbaigimai nepateikia į persinaudotus slotelius.
- Dviem etapais vykdomas nulinis kopijavimas: `tcp_send_zc` pirmiausia gauna `MORE` žymeną turintį užbaigimą, buferį vis dar laikantį branduolį, o vėliau `NOTIF` budina užduotį ir grąžina tą pačią sritį; kai užduotis atmetama, `hio_slab::RawGuard` žetonas nuosavybę palieka lizde, o atleidimas įvyksta tik pasiekus pranešimui.
- Gebėjimų derinimas: `cap()` deklaruoja tik tikrojo įgyvendinimo gebėjimus, atminties tinklas neturi branduolio TLS deskriptorių, todėl `ktls` yra `false`.
- Grynai atminties tipo galinė dalis: `MockFs` išsaugo katalogų medį ir failų turinį, o `MockNet` sujungia srautų galines taškus baitų žiedu; duomenų paketai palaiko masinį siuntimą ir priėmimą, segmentuotą iškrovimą, ryšio būsenos siuntimą bei priėmimą (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL ir aiškius perkrovos pranešimo bitus.
- Atmintinio lygio signalo injektavimas: `SignalState` su laisvų slotų sąrašu palaiko `MockSignal` stebėjimą, o `inject_signal` ir `inject_signal_err` pagal signalo bitų paveikslėlį laikina siuntimą ir klaidas; tarp nuolatinių `await` įvykiai neprarandami, todėl sistemos kvietimų ir atominių instrukcij nereikia.
- Rankinis laikrodis: `MockClock` neskaito operacinės sistemos laiko, jį varo testo ciklas žingsniais, kiekvienas žingsnis prideda fiksuotą milisekundę.
- Pakartojama sėja: ta pati `ChaosCfg` sėja sukuria tą pačią gedimų sekvenciją, skaitiklių ir slotelių puslapių pokyčius galima palyginti žingsnis po žingsnio.

## Failų išdėstymas

| Failas                   | Turinys                                                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulių eksportas, viešos sąsajos importuojamos iš pakuotės šaknies.                                                                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ir atsitiktiniai srautai.                              |
| `src/clock.rs`           | `MockClock` ir milisekundes išreiškta nanosekundžių konstanta.                                                                             |
| `src/wake.rs`            | `MockWake`, gijos lokalias žadėjimo registras ir variklio numeris.                                                                         |
| `src/signal.rs`          | `SignalState`, `MockSignal` ir signalo slotų laisvas sąrašas.                                |
| `src/topo.rs`            | `MockTopo` ir fiksuota 12 procesorių išdėstymo topologija.                                                                                 |
| `src/fs/`                | `MockFs` grynai atminties tipo katalogų medis ir `MockFile` rankenos.                                     |
| `src/fs_ext.rs`, `src/fs_bulk.rs` | `FsExtDriver` ir `FsBulkDirDriver` įgyvendinimas atmintyje.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ir `MockUnboundSock`.                                                               |
| `src/net_ext.rs`         | `NetExtDriver` derinimas, stebėjimas ir maišiniai duomenų paketai.                                      |
| `src/proc.rs`, `src/shm.rs`, `src/tty.rs` | `ProcSpawnDriver`, `ShmDriver` ir `TtyDriver` imitacija, taip pat `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`, `src/watch.rs`, `src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver` ir `UdsHandlePassDriver` imitacija. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` ir išplėstinių klaidų suleidimo skaitikliai.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operacijų eilė ir įvairios asinchroninės užduotys.                        |
| `examples/mock_chaos.rs` | Pilnas demonstracinis pavyzdys: topologija, nulinis kopijavimas, atšaukimas, failai, paskolinti buferiai, puslapių atkūrimas ir laikrodis. |

## Naudojimas ir sąsaja

```rust
//! Viengrade vežiantis deterministinio chaoso backendą: aptinka simuliuotą topologiją, siunčia dviem etapais nulinio kopijavimo siuntimą,
//! atšaukia future, kol branduolys vis dar laiko buferį, simuliuoto failo srautą siunčia į simuliuotą socket,
//! išduoda valdomą gavimo buferį ir susiaurina 4KB puslapio sritį.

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

/// Atkartojamo klaidų srauto sėkla.
const SEED: u64 = 0x5eed_cafe;
/// Nulinio kopijavimo demonstracijos krūvis.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Įrašymo į simuliuotą failą krūvis.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Į valdomą gavimą siunčiamas krūvis.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanosekundžių skaičius simuliuojamai milisekundei.
const NS_PER_MS: u64 = 1_000_000;
/// Puslapio susiaurėjimo demonstracijoje pateiktas sričių skaičius, viršijantis du 4KB puslapius.
const BURST_CNT: usize = 130;

/// Tarp ciklo žingsnių užklausia `fut`, kol jis baigiamas.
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

/// Išspausdina 12 CPU, dviejų mazgų topologiją ir vieną branduolio įvedimą.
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

/// Įgyvendina dviem etapais nulinio kopijavimo siuntimą ir grąžina tą pačią buferio sritį.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Pirmasis etapas: branduolys pristato `MORE` ir išlaiko buferį.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Antrasis etapas: `NOTIF` budina future ir grąžina tą pačią buferio sritį.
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

/// Metamas nulinio kopijavimo future, kol branduolys vis dar laiko buferį.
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

  // Future jau panaikintas, bet lizdas vis dar laiko buferį.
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

/// Įrašo į simuliuotą failą, rezervuoja vietą ir srautiniu būdu siunčia į simuliuotą socket.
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

/// Išduoda valdomą gavimo buferį ir toleruoja injektuotą išeikvojimą.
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

/// Užpildo keletą puslapio sričių, tada laisvus puslapius atiduoda skirstikliui.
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
  // Laukia, kol atgaivinto puslapio vėluojantis užbaigimas pasiekia ir yra atmetamas.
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

/// Skaito du laikus ir rankiniu būdu judina variklio laiką.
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

/// Išspausdina chaoso variklio surinktus skaitiklius.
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

Visą veikiančią demonstraciją žr. [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Sąsaja

### Variklis ir platforma

`MockPlatform` įgyvendina `Platform`: `probe_topo` grąžina `MockTopo`, `new_driver` grąžina variklį ir žadėjimo rankenėlę; susietieji tipai `Topo`, `Wake` ir `Driver` yra atitinkamai `MockTopo`, `MockWake` ir `MockDriver`.

`MockDriver` laiko visą testo ciklo būseną, gali būti naudojama tik toje gijoje, kurioje buvo sukurta.

- `new` / `with_chaos`: pagal `DriverCfg` sukuria ramų vairuotoją arba su aiškiai nurodyta chaoso konfigūracija; abu atvejais grąžina `Rc<Self>` ir `MockWake`. Neteisinga `DriverCfg` geometrija atmetama su `InvalidInput` dar prieš registruojant bet kokią vairuotojo būseną.
- `tick`: perkelia laikinąją eilę į veikiamųjų sąrašą ir sužengia vienu žingsniu, grąžina šiame žingsnyje užbaigto operacijų skaičių.
- `advance_clock` / `now_ns`: rankiniu būdu pastumti arba perskaityti simuliacijos laiką.
- `chaos_stat`: gauti skaitiklių snapą.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: veikiamųjų slotelių skaičius, 4 KB puslapių skaičius, kartos pradžia ir kumuliatyvus atkurtų puslapių skaičius.
- `raw_wait_slot_cnt`: pradinis paruošties laukimo lizdų skaičius; nulis reiškia, kad lizdų nutekėjimo nėra.
- `tcp_pair` / `uds_pair`: sukurti porą sujungtų srautinių galų.
- `set_direct_io`: parenka, ar priimti nebuferizuotą atidarymą.
- `take_wake_cnt` / `take_wake_record`: perskaityti ir nulinti vietinį žadėjimo registrą; antrasis taip pat grąžina paskutinį savininko gijoje per `wake_from_core` registruotą šaltinio branduolį.
- Įgyvendina `Clock`: `now_ns` nukreipia į simuliacijos laikrodį.
- `IoDriver` įgyvendinimas: `flush_submit` perslenkia persidengiančiąją eilę, `submit_wait` tik vienu virtualiu žingsniu ir ignoruoja `timeout`, `reclaim_idle` iškart atgaivina laisvus puslapius, `local_wake` grąžina įvykymo rankenėlę, rodančią į šį ciklą. mock neįsitraukia realių gijų: tinklo ir failų būsena priklauso savininko gijai, tarp dviejų žingsnių nėra išorinio šaltinio, galinčio užbaigti operacijas; nuotolinis budinimas tik `unpark`-ina savininko giją, stebėti galima tik realiai įsitraukus. Tikslus blokas taip pat sulaužytų determiniškumą ir nelemtų Miri tikrinimui, todėl laukimo semantika reikalauja, kad kviečiantis patikrintų užbaigimą ir vėl judintų, o ne suprantama pagal branduolio `submit_wait` blokuosios semantiką.
- Taip pat įgyvendina `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ir `FsDriver`, failų ir lizdų prašymus įdeda į tą patį veikiamųjų sąrašą.

### Chaos konfigūracija ir skaitikliai

`ChaosCfg` apibūdina gedimų dažnį; procentiniai laukai nustatomi per `with_*` metodus ir apkarponami iki 100.

- `seed`: pakartojamos atsitiktinės srovės sėja.
- `reorder_pct`: sutrikdytos tvarkos užbaigimų procentas.
- `short_io_pct`: supaprastintų perdavimų procentas.
- `short_max_len`: trumpo perdavimo didžiausias bajtų skaičius.
- `enobufs_pct`: pavaldžių buferių priskyrimo nepaklusio procentas.
- `zc_notif_delay_max`: didžiausias delsos ciklų skaičius prieš nulinio kopijavimo pranešimą; tipo garantija – nulinė reikšmė negalima.
- `stale_cqe_pct`: paliekamų vėluojančių užbaigimų procentas.
- `reclaim_every_tick`: kiek žingsnių atkūrimo laisvus puslapius, nulis reiškia išjungti.
- `new`: rami konfigūracija, gedimų neinjekuoja; `Default` ekvivalentu `new(0)`.
- `stress`: didelio intensyvo konfigūracija – 40 % sutrikdyta tvarka, 35 % trumpi perdavimai, 64 bajtų trumpo perdavimo viršijimas, 15 % išnaudojimas, 3 žingsnių pranešimo užlaikymas, 30 % vėluojantys, atkūrimas kas 16 žingsnių.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: atskirai persvarsto atitinkamus laukus.

`ChaosStat` saugo skaitiklius: `submit_cnt` pateikimų skaičius, `complete_cnt` užbaigimų skaičius, `reorder_cnt` neeilinio tvarka skaičius, `short_io_cnt` trumpų perdavimų skaičius, `enobufs_cnt` išeikvojimo skaičius (skaičiuojamas tiek base išeikvojimas, tiek injektuotas išeikvojimas), `zc_more_cnt` pirmųjų `MORE` užbaigimų skaičius, `zc_notif_cnt` pranešimų užbaigimų skaičius, `cancel_cnt` takančiųjų užduočių atmetimo skaičius, `orphan_drop_cnt` atmetų sirovių lizdų skaičius (sirovi lizdai, atmetami užbaigus, ir neįsiėmto galų, atmetami bet kurios gijai išgaivinant, skaičiuojami), `stale_cqe_injected_cnt` injektuotų vėluojančių užbaigimų skaičius, `stale_cqe_ignored_cnt` atmetų vėluojančių užbaigimų skaičius, `reclaim_page_cnt` atgaivintų puslapių skaičius.

`is_enobufs` nustato, ar klaida yra injektuotas išeikvojimas: klasifikuojama kaip `OutOfMemory`, o sistemos kodas lygus injekcijos ženkliui `105`. Klaidos reikšmė priskiriama be išsklaidymo; base ir injektuoto išeikvojimo atveju grąžinama ta pati klaida.

### Topologija

`MockTopo` simuliuoja 2 ne vieningo atminties prieigos mazgus, kiekvienas mazgas turi 2 našumo branduolius ir 2 energijos efektyvumo branduolius, kiekvienas našumo branduolys turi 2 supergijų bičus, iš viso 12 loginių procesorių.

- `new` / `with_cpu_li` / `Default`: sukonstruojama numatytoji išdėstymo topologija arba pagal kviečiantį pateiktą procesorių sąrašą.
- `reset_pin`: išvaloma esamos gijos branduolio rišimo registras.
- `Topology`: `probe` grąžina fiksuotą išdėstymo topologiją, `allowed_cpu_li` pateikia procesorių sąrašą, `pin_current` užregistruoja esamą procesorių, `pin_verify` patikrina registrą.

### Žadėjimas

`MockWake` yra tarp gijų žadėjimo rankenėlė, įgyvendina `RemoteWake`.

- `wake` / `wake_from_core`: savininko gijoje prideda skaitiklį, `wake_from_core` taip pat užregistruoja šaltinio branduolį; kitoje gijoje abu tik paskambina `Thread::unpark`, registrą nepakeičia.
- Po variklio panaikinimo atvykę žadėjimai neatsistato registrą, gijos lokalias registras nelieka.
- `MockDriver::take_wake_record` perskaito ir nulinu skaitiklį bei paskutinį šaltinio branduolį; `take_wake_cnt` grąžina tik skaitiklį, taip pat nulinu šį registrą.

### Laikrodis

`MockClock` yra monotoniškas laikrodis, neskaitantis operacinės sistemos laiko.

- `new`: sustingsta ties nuliniu laiku.
- `now_ns` / `tick_cnt`: esamų nanosekundžių skaičius ir atliktų žingsnių skaičius.
- `advance` / `advance_ns`: pastumti pagal laiko intervalą arba nanosekundžių skaičių, prisotintoji sudėtis.
- `step_tick`: pastumti nurodytą nanosekundžių skaičių ir prideda vieną žingsnį.
- `Clock::now_ns`: tokiu pat pavadinimu kaip ir intrinis metodas, nukreipia į tą pačią skaitymą.

### Failų sistema

`MockFs` yra `FsDriver` už galą stovinti grynamečio įgyvendinimas: šaknis yra `/`, keliai dalijami pagal `/` ir `\` ir panaikinami `.` ir `..`, kiekvienas atidarytas failas atitinka rankenėlę, katalogų sąrašas rūšiuojamas pagal pavadinimą. `MockFile` yra numeruota rankenėlė, įgyvendina `Debug`.

- atidarant tikrinami `direct`, `create`, `create_new` ir `truncate`; tėvų kelias turi būti katalogas, o bandant išskirtinai sukurti jau užimta pavadinimą (įskaitant pakibusias simbolines nuorodas) grąžinama `AlreadyExists`, be to, galinė nuoroda nesekama.
- atidarant tik papildymui rašymo teisė suteikiama iš karto, o duomenys visada rašomi failo gale; kuriant naują failą naudojami kviestojo perduoti prieigos teisių bitai, netaikoma sistemos umask, o atidarant iš naujo esamos teisės nekeičiamos.
- skaitymo ir rašymo teisės tikrinamos pagal atidarymo režimą; rašant papildymu duomenys įrašomi failo gale; nulinio ilgio rašymas failą išplečia nuliais; tuščias rašymas grąžina nulį, o failo dydis ir laiko žyma lieka nepakitę; `file_alloc` tik rezervuoja talpą; `file_set_len` keičia failo ilgį; ilgis, viršijantis adresavimo erdvę, atmetamas, o nepavykus rezervuoti grąžinama nepakankama atmintis.
- užregistruoti pradiniai desktoriai išsaugo atidarymo režimą ir išlieka, kol veikiamas jų inode; juos galima perimti tik vieną kartą, o perėmus ir uždarius atleidžiama pradinė nuoroda.
- Katalogų operacijos apima sukūrimą, rekursyvų sukūrimą, failo šalinimą, tuščio katalogo šalinimą, pavadinimo keitimą, katalogo sinchronizavimą ir sąrašo gavimą; šaknies katalogo šalinti ar pervadinti negalima, pavadinimo keitimas negali perkelti katalogo į savo pačios pa medį.
- Jei kelias nėra legalus UTF-8, diapazonas peržengia adresų erdvę, katalogas netuščias – atitinkamai atvaizduojami `io::ErrorKind`.

`FsDriver` susijusios rūšies `File` yra `MockFile`, metodai apima `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` bei `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` `send_file_raw` iš simuliuoto failo perskaito nurodytą diapazoną ir įrašo į srautinį galą, grąžina faktinį bajtų skaičių.

### Buferių baseinas ir lizdai

`MockBufPool` sukuriamas per `NetDriver::buf_pool_new`, saugo fiksuotą skaičių nulinio iniciavimo blokų.

- `total_cap` / `buf_len` / `free_cnt`: blokų bendras skaičius, blokų bajtų skaičius ir dabartinių laisvųjų skaičius.
- Blokų priskyrimo klaida praneša `ENOBUFS`, injektuotas išeikvojimas taip pat veda į tą pačią klaidą; `buf_acquire` ir kiekviena valdomo gavimo kelias dalijasi ta pačia injekcijos skaitikliais, todėl UDP valdomo gavimo base išeikvojimas mock'e taip pat matomas.
- `MockManagedBuf` yra paskolintas blokas: `as_slice` pateikia inicializuotą priešakį, `cap` pateikia viso bloko talpą, įgyvendina `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ir `SetLen`; dekonstruodama grąžina bloką į baseiną.

`MockSock` – į variklį registruota socket rankenėlė. `MockUnboundSock` – variklio atidaryta, bet dar įvykių ciklui neatiduota rankenėlė; `sock_adopt` tikrina variklį ir savininko giją, svetimų rankenėlių atveju pranešama apie `Unsupported`; priimtos, bet neįsiestos rankenėlės, nesvarbu ar išgaivintos šioje ar kitoje gijoje, galų numerį įrašo į variklio bendrą atidavimų eilę, o variklis atleidžia jį kitame žingsnyje, atitinkamai `UnboundSock` `Send` ir linijinės nuosavybės kontraktui.

`NetDriver` metodai: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ir `sock_close`; du iš standartinės bibliotekos lizdų perėmimo metodai grąžina `Unsupported`.

`TcpDriver` perrašo `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`; `tcp_connect_with` pirmiausia užmezga ryšį, o tada siunčia buferį. Universaliam klausymuisi priimami ryšiai naudoja kaip vietinį adresą kliento inicijuoto jungimosi tikslą, o laikiniems uostams išnaudotus susiejimas atmeta `AddrInUse`. `accept` srauto sokete, kuriame nesukviesta `listen`, baigiasi su `InvalidInput`.

`UdpDriver` perrašo `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ir `udp_send_gso`; be to, pateikia neblokuojančias funkcijas `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ir `try_send_gso`. `udp_recv_meta_from` ir paketinio apdorojimo keliai praneša tuos pačius metaduomenis: `len` neviršija priėmimo buferio talpos, `truncated` žymi, kad datagrama buvo apkirpta, o segmentų dydis ir ECN bitai išlieka nepakitę; numatytoji funkcija `udp_recv_managed_from` gauna blokus per `buf_acquire` ir su kitomis valdomomis blokų gavimo operacijomis dalijasi išsekimo inicijavimo mechanizmu. Numatytoji segmento naudingoji apkrova yra 1472 baitai, datagramų laikinieji prievadai skiriami nuo 50000, o jiems išsekus susiejimas praneša apie klaidą `AddrInUse`.

`UdsDriver` apima `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`; kelio priėmimo lentelė užtikrina, kad tas pats kelias gali būti prijungtas tik kartą, vietinis adresas naudojamas nepriekštas adresas.

### Išplėstinis chaoso simulavimas

- `ExtChaosCfg` ir `ExtChaosStat`: atskirai injekuoja katalogo stebėjimo perteklį (`watch_overflow_pct`), tvarkos sutrikdymą (`watch_reorder_pct`), bytų blokavimo konfliktą (`lock_conflict_pct`), UDS įrankio kvotos maximumą (`handle_quota_cap`) ir valdymo žinuties přerovny (`cmsg_trunc_pct`).
- Koveruojantys kontraktai: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, kietų jungčių, minkštų jungčių, rėmų blokavimo, laiko žymės ir vektorų skaitymo bei rašymo), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ir `TtyDriver`, visi išlaiko vieno branduolio būklę be sistemos kvietimų ir yra pritaikyti griežtoms Miri patikroms.
- Atitinkamos rankenos: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` grąžina šiam pid priklausantį `MockSpawnRecord`, kuriame įrašyta programa, argumentai, aplinka, darbinis katalogas, paveldėtos rankenos, pristatyti signalai ir sustabdymo būsena.

## Vertinimo detalos

${ ./bench/detail.md }
