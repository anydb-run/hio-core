# hio_mock

Az hio determinisztikus kaosz-hátvégét egyetlen magos eseményköri ciklusnak ismétlődő hibalétrehozást, tisztán memóriás fájlrendszert és hálózati réteget, valamint kézi haladású órást biztosít. A befejezést alapú műveletek beküldését, teljesítését, megszakítását és visszaszerzését egyetlen tesztciklusba tömöríti, így a másolásmentes adatátvitel, a pufferbérlet és az oldal-visszaszerzés útvonalait is valós mag nélkül, ismétlődően ellenőrizhetővé teszi.

## Teljesítményértékelés

${ ./bench.md }

## Fő jellemzők

- Magennyel hibabefolyás: minden művelet azon a szálon vezérelt sorban áll, az átadott számok alapján rendezetlen befejezést, rövid átvitelt, gondozott gőzsír kiégést és későbbi befejezést hoz létre.
- Lapszakasz-táblázat: a `PagedSlab` 4 KB-os lapokat használva 64 útközbeni szlotot tart, a teljesen üres lapokat az exponenciális mozgóátlagos szint alapján a ciklikus vagy kézi visszavonás során szabadítja fel; a visszavonás emelkedik a `gen_floor`, a későbbi befejezések nem találnak visszahasznált szlotot.
- Kétlépcsős másolásmentes adatátvitel: a `tcp_send_zc` először `MORE` jelzésű befejezést kap, ekkor a puffert a mag tartja, majd a `NOTIF` ébreszti a feladatot és ugyanazt a blokkot adja vissza; ha a feladatot eldobják, az `hio_slab::RawGuard` jeton a tulajdont a foglalatban hagyja, és csak értesítéskor szabadít fel.
- Képesség-aligazítás: a `cap()` csak a valós megvalósítás képességeit nyilatkoztatja ki; a memóriahálózatnak nincs mag-szintű TLS-leírója, ezért a `ktls` hamis.
- Pusztamemóriás háttérrendszer: a `MockFs` a könyvtárfát és a fájlok tartalmát tárolja, a `MockNet` bájtkörrel köti össze a stream végpontjait; a datagrammok támogatják a tömeges küldést-fogadást, a szakaszos offloadot, a csatlakozásos küldést-fogadást (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), valamint a TTL-t és az explicit torlódásértesítési bitet.
- Memóriahelyzetbeli szignálbeágyazás: a `SignalState` csatorna-szabadlistát használ a `MockSignal` figyelés fenntartásához; az `inject_signal` és az `inject_signal_err` a szignálbitmaska alapján rögzíti a szállításokat és a hibákat. Az egymást követő `await`-ek között nem marad esemény ki, nincs szükség sem rendszerhívásra, sem atomi utasításra.
- Kézi időegység: a `MockClock` nem olvassa az operációs rendszer időjét, a teszthurón lépésről lépésre halad előre, a vezérlő minden lépésben stabilan 1 milliszekundumot halad előre.
- Megrendezhető szám: az ugyanaz `ChaosCfg` szám ugyanazt a hibasorozatot hoz létre, a számlálók és a szlot-lapok változásai sorban meg lehet összehasonlítani.

## Fájlfelábra

| Fájl                     | Tartalom                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Csoportexport, a nyilvános interfészek mind a csomaggyökérből importáltak.                               |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` és véletlen sorok.                    |
| `src/clock.rs`           | `MockClock` és a milliszekundumnak megfelelő nanoszekundum-konstans.                                     |
| `src/wake.rs`            | `MockWake`, a szál lokális ébresztés-regisztráció és a vezérlő száma.                                    |
| `src/signal.rs`          | `SignalState`, `MockSignal` és a szignálcsatorna-szabadlista.                                |
| `src/topo.rs`            | `MockTopo` és a rögzített 12 processzoros felábra.                                                       |
| `src/fs/`                | A `MockFs` pusztamemóriás könyvtárfája és a `MockFile` kezelők.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Az `FsExtDriver` és az `FsBulkDirDriver` memóriabeli megvalósításai.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` és `MockUnboundSock`.                             |
| `src/net_ext.rs`         | A `NetExtDriver` finomhangolása, puskálása és szórásos datagramm-kezelése.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | A `ProcSpawnDriver`, a `ShmDriver` és a `TtyDriver` szimulációi, valamint a `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | A `MountWatchDriver`, a `WatchDriver` és az `UdsHandlePassDriver` szimulációi. |
| `src/ext.rs`             | Az `ExtChaosCfg`, az `ExtChaosStat` és a bővítményes hiba-beültetési számlálók.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, műveleti sor és különféle aszinkron feladatok. |
| `examples/mock_chaos.rs` | Teljes bemutató: felábra, nullás másolás, megszüntetés, fájl, gőzsírbérlés, lapvisszavonás és időegység. |

## Használat és interfész

```rust
//! Determinisztikus kaosz-hátvég hajtása egyetlen szálban: szimulált topológia felderítése, kétlépcsős másolásmentes küldés,
//! future megszakítása, amíg a puffert a mag tartja, szimulált fájl áramoltatása szimulált szocketbe,
//! kezelt fogadó puffer bérlet és 4 KB-os foglalat-oldalak zsugorítása.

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

/// Ismétlődő hibasor magja.
const SEED: u64 = 0x5eed_cafe;
/// Másolásmentes demonstráció terhelése.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Szimulált fájlba írandó terhelés.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Kezelt fogadóba küldendő terhelés.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Egy szimulált milliszekundum nanoszekundumban mért értéke.
const NS_PER_MS: u64 = 1_000_000;
/// Az oldalzsugorítás demonstrációjában beküldött foglalatok száma, több mint két 4 KB-os oldal.
const BURST_CNT: usize = 130;

/// A cikluslépések között `fut` pollolása, amíg le nem fejeződik.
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

/// 12 CPU-s, két csomppontos topológia és egy magelhelyezés kiírása.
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

/// Kétlépcsős másolásmentes küldés végrehajtása és ugyanaz a puffer visszatérése.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Első fázis: a mag `MORE`-t ad ki és a puffert megtartja.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Második fázis: a `NOTIF` ébreszti a future-t és visszaadja ugyanazt a puffert.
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

/// Másolásmentes future eldobása, amíg a puffert a mag tartja.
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

  // A future eltűnt, de a foglalat a puffert még tartja.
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

/// Szimulált fájlba írás, terület foglalása és a tartalom áramoltatása szimulált szocketbe.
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

/// Kezelt fogadó puffer bérlete beöltött kimerültség megengedéssel.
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

/// Néhány foglalat-oldal feltöltése, majd az inaktív oldalak visszaadása a memóriaosztónak.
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
  // Várás a visszaszerzett oldal késő befejezésének megérkeztéséig, majd eldobja.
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

/// Két óra elolvasása és a meghajtó idő kézi előrehaladtatása.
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

/// A kaosz-motor által gyűjtött számlálók kiírása.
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

A teljes, futtatható bemutató: [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfész

### Vezérlő és platform

A `MockPlatform` megvalósítja a `Platform`-ot: a `probe_topo` a `MockTopo`-t adja vissza, a `new_driver` a vezérlőt és az ébresztési kezelőt; a kapcsolódó típusok `Topo`, `Wake` és `Driver` a `MockTopo`, `MockWake` és `MockDriver`.

A `MockDriver` a teljes teszthurón állapotát tartja, csak azon a szálon használható, ahol meg lett hozva létre.

- `new` / `with_chaos`: `DriverCfg` alapján létrehoz egy nyugalmas illesztőprogramot, vagy egy kifejezett káoszbeállítású változatot; mindkettő `Rc<Self>`-et és `MockWake`-t ad vissza. Érvénytelen `DriverCfg` geometria még az illesztőprogram-állapot regisztrálása előtt `InvalidInput` hibával elutasításra kerül.
- `tick`: az átállási sor minden elemét az útközbeni listába helyezi és lépést halad előre, visszaadja az előrehaladás során befejezett műveletek számát.
- `advance_clock` / `now_ns`: kézzel előrehaladás vagy a szimulált idő lekérdezése.
- `chaos_stat`: a számláló gyorskép visszaszerzése.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: útközbeni szlotok száma, 4 KB-os lapok száma, generációs alapot és halmozottan visszavont lapok száma.
- `raw_wait_slot_cnt`: az eredeti, készenléti várakozási rések száma; a nulla azt jelenti, hogy nincs résszivárgás.
- `tcp_pair` / `uds_pair`: csatlakozott folyamatos végpontok párjának létrehozása.
- `set_direct_io`: választás, hogy a puffertelen megnyitást elfogadjuk-e.
- `take_wake_cnt` / `take_wake_record`: a lokális ébresztési regisztráció leolvasása és nullázása; az utóbbi ugyanis azt is visszaadja, hogy a tulajdonosszálon legutóbb mely forrásmagot regisztrált a `wake_from_core` által.
- Megvalósítja a `Clock`: a `now_ns` a szimulált időegységre irányít.
- Az `IoDriver` megvalósítása: a `flush_submit` áthelyezi az átmeneti műveleti sorban álló elemeket, a `submit_wait` csak egy virtuális lépést haladít előre és a `timeout`-ot figyelmen kívül hagyja, a `reclaim_idle` azonnal visszaszerzi az inaktív oldalakat, a `local_wake` a jelenlegi ciklusra mutató ébresztési kezelőt ad vissza. A mock nem parkol valódi szálakat: a hálózati és fájli állapot mind a tulajdonos szálhoz tartozik, két lépés között nincs külső forrás, amely műveleteket fejezhetne be; a távoli ébresztés csak `unpark`-ot hajt végre a tulajdonos szálra – valódi parkolás nélkül nem figyelhető meg. A valódi blokkolás a determinisztikus jelleg romlása mellett a Miri statikus ellenőrzését is lehetetlenné tenné, ezért a várakozási szemantika a hívó pollolását és ismételt előrehaladtatását követeli, nem a mag `submit_wait` blokkolási szemantikáját követi.
- Ugyanakkor megvalósítja a `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` és `FsDriver`-t, a fájl- és csatlókéréseket a jelen útközbeni listába helyezi.

### Káoszkonfiguráció és számolás

A `ChaosCfg` a hibaáratelet meghatározza, a százalékos mezők beállítása a `with_*` metódusokon keresztül 100-ra vágja.

- `seed`: a megrendezhető véletlenszerű folyam száma.
- `reorder_pct`: a rendezetlen befejezések százaléka.
- `short_io_pct`: a lecsapott átvitek százaléka.
- `short_max_len`: a rövid átvitelek maximális bájtszáma.
- `enobufs_pct`: a gondozott gőzsír felosztási hibák százaléka.
- `zc_notif_delay_max`: a nullamásolásos értesítés előtti maximális késleltetési ütemek száma; a típus garantálja, hogy nem nulla.
- `stale_cqe_pct`: a későbbi befejezések meghagyásának százaléka.
- `reclaim_every_tick`: hány lépésenként szabadítja fel a szabad lapokat, null érték kikapcsol.
- `new`: csendes konfiguráció, nincs hibabefolyás; a `Default` egyenértékű a `new(0)`.
- `stress`: magas intenzitású konfiguráció, rendezetlen 40%, rövid átvitel 35%, rövid átvitel 64 bájt, kiégés 15%, értesítési késleltetés 3 lépés, későbbi 30%, minden 16 lépésben visszavonás.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: tétel szerint lefedi a megfelelő mezőket.

A `ChaosStat` számlálókat tárol: `submit_cnt` beküldési szám, `complete_cnt` teljesítési szám, `reorder_cnt` sorrendeltváltozási szám, `short_io_cnt` rövid adatátviteli szám, `enobufs_cnt` kimerülési szám (a medence kimerülése és a beöltött kimerültség egyaránt beszámít), `zc_more_cnt` `MORE`-rel ellátott első befejezési szám, `zc_notif_cnt` értesítési befejezési szám, `cancel_cnt` úton lévő eldobott feladatok száma, `orphan_drop_cnt` felszabadított szülőtlen foglalatok száma (a teljesítéskor felszabadított szülőtlen foglalatok és bármely szál szétesésekor felszabadított nem átvett végpontok egyaránt beszámítanak), `stale_cqe_injected_cnt` beöltött késő befejezések száma, `stale_cqe_ignored_cnt` eldobott késő befejezések száma, `reclaim_page_cnt` visszaszerzett oldalak száma.

Az `is_enobufs` azt vizsgálja, hogy a hiba beöltött kimerültség-e: az `OutOfMemory` osztályba tartozik, és a rendszerkód a `105` beöltött jelzéssel megegyezik. A hibaérték nulla-allokációs, a medence kimerülése és a beöltött kimerültség ugyanazt a hibát adja vissza.

### Felábra

A `MockTopo` 2 nem egységes memóriahozzáférésű csomópontot szimulál, minden csomópont 2 teljesítménymaggal és 2 energiahatékonyságú maggal rendelkezik, minden teljesítménymag 2 hyper-threading testvért tart, összesen 12 logikai processzor.

- `new` / `with_cpu_li` / `Default`: a szokásos felábra létrehozása, vagy a meghívó által megadott processzorlista alapján.
- `reset_pin`: a jelen szál magkötési regisztrációjának ürítése.
- `Topology`: a `probe` rögzített felábrat ad vissza, az `allowed_cpu_li` a processzorlistát adja meg, a `pin_current` a jelen processzort regisztrálja, a `pin_verify` ellenőrzi a regisztrációt.

### Ébresztés

A `MockWake` átsáli ébresztési kezelő, megvalósítja a `RemoteWake`.

- `wake` / `wake_from_core`: a tulajdonosszálon összegződik a számláló, a `wake_from_core` még a forrásmagot is regisztrálja; más szálokon mindkettő csak a `Thread::unpark`-ot hívja meg, nem módosítja a regisztrációs táblát.
- A vezérlő felbontása után érkező ébresztések nem hoznak létre új regisztrációs bejegyzést, a szál lokális regisztrációs tábla nem marad át.
- A `MockDriver::take_wake_record` leolvassa és nullázza a számlálót és a legutóbbi forrásmagot; a `take_wake_cnt` csak a számlálót adja vissza, szintén nullázza ezt a regisztrációt.

### Időegység

A `MockClock` az operációs rendszer időjét nem olvassa monoton időegység.

- `new`: a nulla időponton áll.
- `now_ns` / `tick_cnt`: a jelen nanoszekundum és a végrehajtott lépések száma.
- `advance` / `advance_ns`: időintervallum vagy nanoszekundum szerint előrehalad, saturált összeadás.
- `step_tick`: a megadott nanoszekundum előrehaladása és a lépésszám eggyel növelése.
- `Clock::now_ns`: ugyanazzal a névvel rendelkezik, mint a saját metódus, az ugyanaz mérőszámra irányít.

### Fájlrendszer

A `MockFs` a `FsDriver` mögött teljesen memóriában megvalósít: a gyökérkönyvtár `/`, az útvonal a `/` és `\` alapján választódik és a `.` és `..` alapján feloldódik, minden nyitott fájl egy kezelőhöz köt, a könyvtárlista név szerint van rendezve. A `MockFile` számozott kezelő, megvalósítja a `Debug`.

- Nytáskor a `direct`, a `create`, a `create_new` és a `truncate` ellenőrzésre kerül; a szülőútvonalnak könyvtárnak kell lennie. A kizárólagos létrehozás a már foglalt nevek (beleértve a lógó szimbolikus linkeket is) esetében `AlreadyExists` hibát ad vissza, és a végpontban lévő szimbolikus linket nem követi.
- A kizárólag hozzáadással történő megnyitás már írási jogosultságot biztosít, az írás mindig a fájl végén történik; az új fájl a hívó által megadott jogosultsági biteket használja, a gazdagép umask-ja nem alkalmazott; az újranyitás nem módosítja a meglévő jogosultságokat.
- Olvasási és írási jogosultság a megnyitáskori mód alapján ellenőrizve; a hozzáadással történő írás a fájl végén történik; a nem üres írás nullával bővíti a fájlt; az üres írás nullát ad vissza, a hossz és az időbélyeg változatlan; a `file_alloc` csak kapacitást foglal le; a `file_set_len` módosítja a hosszot; a címtér határát meghaladó hossz elutasításra kerül, a lefoglalás sikertelensége pedig „memória hiánya" hibát ad vissza.
- A regisztrált eredeti kezelők megőrzik a regisztráláskori megnyitási módjukat és az inode élettartamát; csak egyszer vehetők át, az átadás utáni bezárás felszabadítja az eredeti hivatkozást.
- A könyvtári műveletek lefedik a létrehozást, a rekurzív létrehozást, a fájl törlését, az üres könyvtár törlését, az átnevezést, a könyvtár összehangolását és a felsorolást; a gyökérkönyvtár nem törölhető és nem átnevezhető, az átnevezés nem helyezheti a könyvtárt a saját alszerkőjébe.
- Az útvonal nem megfelelő UTF-8, a tartomány az címtér kiszárítása, a nem üres könyvtár stb. a megfelelő `io::ErrorKind`-re átmappolodik.

Az `FsDriver` `File` asszociált típusa a `MockFile`, módszerei: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

A `SendFileDriver` `send_file_raw` metódusa a megadott tartományt olvassa a szimulált fájlból és írja a folyamatos végpontra, visszaadja az valós bájtszámot.

### Gőzsírtálca és csatló

A `MockBufPool` a `NetDriver::buf_pool_new` által hoz létre, rögzített számú nullázott blokkot tart.

- `total_cap` / `buf_len` / `free_cnt`: a blokkok teljes száma, minden blokk bájtszáma és a jelenlegi szabad száma.
- A blokkfoglalás sikertelensége `ENOBUFS` hibát ad; a beöltött kimerültség is ugyanerre a hibára vezet. A `buf_acquire` és az összes kezelt fogadási útvonal közös beöltött hibaszámlálót használ, ezért a UDP kezelt fogadás medencekimerülése a mock-ban egyaránt látható.
- A `MockManagedBuf` bérelt blokk: a `as_slice` a kezdeményezett előtagot adja meg, a `cap` a teljes blokk kapacitását adja meg, megvalósítja a `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` és `SetLen`; a felbontáskor visszaadja a blokkot a tálcához.

A `MockSock` a meghajtóra regisztrált szocket-kezelő. A `MockUnboundSock` a meghajtó által megnyitott, de még nem átadott eseményköri ciklusnak való kezelő; a `sock_adopt` a meghajtót és a tulajdonos szálát ellenőrzi, idegen kezelőnél `Unsupported` hibát jelez. Az elfogadott, de nem átvett kezelő szétesése – legyen a jelenlegi vagy bármely más szál – a végpont azonosítóját a meghajtó közös felszabadítási sorába írja, és a meghajtó következő lépése szabadítja fel, ami megfelel az `UnboundSock` `Send` és lineáris tulajdonjogi szerződésének.

A `NetDriver` metódusai között szerepel a `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` és `sock_close`, a két standard könyvtári csatlóból átvételező metódus visszaadja a `Unsupported`.

A `TcpDriver` felülírja a `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown` műveleteket; a `tcp_connect_with` előbb csatlakozik, majd elküldi a puffer tartalmát. A wildcardos figyelés által elfogadott kapcsolatok helyi címe a kliens által célzott cím; ha elfogynak az ideiglenes portok, a kötés `AddrInUse` hibát jelez. A `listen` nélküli stream-socketen végrehajtott accept `InvalidInput` hibával fejeződik be.

A `UdpDriver` felülírja az `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` és `udp_send_gso` függvényeket; emellett rendelkezésre áll a nem blokkoló `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` és `try_send_gso`. Az `udp_recv_meta_from` és a tömeges útvonal ugyanazt a metainformációt jelenti: a `len` nem haladja meg a fogadó puffer kapacitását, a `truncated` jelzi, hogy a datagrammot le kellett vágni, a szakaszméretek és az ECN-bitek változatlanul megmaradnak; az alapértelmezett `udp_recv_managed_from` a `buf_acquire` segítségével kér blokkot, és a többi felügyelt blokkk

A `UdsDriver` lefedi a `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown`; az útvonal-figyelési táblázat biztosítja, hogy az ugyanaz útvonal csak egyszer köthető, a lokális címet a megadhatatlan cím jelenti.

### Kiterjesztett kaoszszimuláció

- `ExtChaosCfg` és `ExtChaosStat`: külön-külön beágyaznak könyvtárfigyelő túlfolyást (`watch_overflow_pct`), sorrendzavart (`watch_reorder_pct`), bájt-zárolási konfliktust (`lock_conflict_pct`), UDS-kezelő-kvótahatárt (`handle_quota_cap`) és vezérlőüzenet-truncálást (`cmsg_trunc_pct`).
- Lefedettségi szerződések: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, keménylinke, szoftlinke, tartományi zárolás, időbélyeg és vektoros olvasás-írás), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` és `TtyDriver`, mindegyik egymagos, rendszerhívás nélkül, és Miri szigorú ellenőrzéshez igazítva.
- A megfelelő leírók: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; a `MockDriver::proc_record` az adott pid-hez tartozó `MockSpawnRecord` értéket adja vissza, amely rögzíti a programot, az argumentumokat, a környezetet, a munkakönyvtárat, az örökölt leírókat, a már kézbesített szignálokat és a felfüggesztési állapotot

## Teljesítményértékelés részletei

${ ./bench/detail.md }
