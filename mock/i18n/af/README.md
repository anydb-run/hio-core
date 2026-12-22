# hio_mock

hio se deterministiese chaos-ontwerp, wat vir 'n enkelpool-gebeurtenislus herproduceerbare foutinginspuiting, 'n suiwer geheue-bestandstelsel en -netwerk, en 'n handmatig gevorderde klok verskaf. Dit plaas die indiening, voltooiing, kansellasie en herwinning van voltooi-tipe operasies in dieselfde toetslus, sodat paaie soos nul-kopie, buffergering en bladsyherwinning herhaaldelik geverifieer kan word sonder 'n werklike kern.

## Prestasie-evaluasie

${ ./bench.md }

## Kernkenmerke

- Enkeldraade foutinskasie: Alle operasies word in die ry gestel op dieselfde draad se bestuurder, en volgens 'n saad word ongeordende voltooie, kort-oordragte, beheerde buffertekort en vertraagde voltooie ingekas.
- Geblaasde slot-tabel: `PagedSlab` gebruik 4KB bladsye wat 64 in-verblyf slots huisves; volledig leë bladsye word vrygestel tydens periodieke of handmatige herwinning, volgens 'n eksponensiële bewegende gemiddelde vlak; herwinning verhoog `gen_floor`, sodat vertraagde voltooie nie hergebruikte slots tref nie.
- Twee-fase nul-kopie: `tcp_send_zc` ontvang eers 'n voltooiing met `MORE`; die buffer word steeds deur die kern gehou; daarna wek `NOTIF` die taak wakker en gee dieselfde blok terug; wanneer die taak verwerp word, bly die `hio_slab::RawGuard`-teiken se eienaarskap in die gegat, en vrystelling kom slegs wanneer die kennisgewing aankom.
- Vermoë-uitlyn: `cap()` verklaar slegs die vermoëns van werklike implementasies; die geheuinetwerk het geen kern-TLS-beskrywers nie, dus is `ktls` vals.
- Suiwer in-geheue-agterkant: `MockFs` stoor die gidsboom en lêerinhoud, `MockNet` koppel stroomeindpunte met 'n bytering; datapakkette ondersteun massaversending en -ontvangst, segmenteerde offload, gevestigde versending en ontvangs (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL en eksplisiete kongestienotifikasiebitte.
- In-geheue-sinaalinjasie: `SignalState` handhaaf `MockSignal`-bewaking met 'n vryelyste van slotte; `inject_signal` en `inject_signal_err` klem oorlewering en foute vas volgens die siniaal-bitkaart. Geen gebeurtenisse word verlore tussen aaneenlopende `await`-aanroepe nie, sonder stelselaanroepe of atomaire opdragte.
- Handmatige horlosie: `MockClock` lees nie stelseltyd nie; die toetslus vorder dit stap-vir-stap, en die bestuurder beweeg vir elke stap 'n fikse millisekonde vorentoe.
- Saad-herhaalbaarheid: Dieselfde `ChaosCfg`-saad produseer dieselfde foutreeks, en tellers en slot-bladsyveranderinge kan stap-vir-stap vergelyk word.

## Lêerindeling

| Lêer                     | Inhoud                                                                                                    |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Modulus-eksporte; alle openbare interfasies word vanaf die pakketswortel geïmport.                        |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` en toevallige strome.                              |
| `src/clock.rs`           | `MockClock` en die nanosekonde-konstante per millisekonde.                                                |
| `src/wake.rs`            | `MockWake`, draadlokale opwekregistrasie en bestuurder-nummer.                                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` en die vryelyste van signaalslotte.                                |
| `src/topo.rs`            | `MockTopo` en die vaste 12-verwerker-onderskrywing.                                                       |
| `src/fs/`                | `MockFs` suiwer in-geheue-gidsboom en `MockFile`-handvatsels.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver`- en `FsBulkDirDriver`-geheue-implementasies.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` en `MockUnboundSock`.                              |
| `src/net_ext.rs`         | `NetExtDriver` se tuning, bespieding en gehashte datapakkette.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`-, `ShmDriver`- en `TtyDriver`-simulasies, asook `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`-, `WatchDriver`- en `UdsHandlePassDriver`-simulasies. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` en uitgebreide foutinjeksietellers.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operasiekogte en verskeie asinkrone take.                        |
| `examples/mock_chaos.rs` | Volledige demo: topologie, nul-kopie, kansellasie, lêers, gehuurde buffers, bladsyherwinning en horlosie. |

## Gebruik en interfasie

```rust
//! Dui die deterministiese chaos-ontwerp aan op 'n enkele draad: verken die gesimuleerde topologie, stuur met twee-fase nul-kopie,
//! kanselleer 'n future terwyl die kern steeds die buffer hou, stuur 'n gesimuleerde lêer stroomend na 'n gesimuleerde sokkel,
//! huur 'n bestuurde ontvangbuffer en krimp 4KB gegatbladsye.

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

/// Saad van die herproduceerbare foutingstroom.
const SEED: u64 = 0x5eed_cafe;
/// Die las van die nul-kopie-demonstrasie.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Die las wat na die gesimuleerde lêer geskryf word.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Die las wat na die bestuurde ontvang geplaas word.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanosekondes vir 'n gesimuleerde millisekonde.
const NS_PER_MS: u64 = 1_000_000;
/// Aantal gegats wat in die bladsykrimping-demonstrasie ingedien word, oor twee 4KB bladsye.
const BURST_CNT: usize = 130;

/// Polg `fut` tussen lus-stappe totdat dit voltooi is.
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

/// Wys 'n topologie met 12 CPU's en twee knoepe, plus een kernplassering.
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

/// Voer 'n twee-fase nul-kopie-uitsending uit en gee dieselfde buffer terug.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Eerste fase: kern lewer `MORE` af en behou die buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Tweede fase: `NOTIF` wek die future wakker en gee dieselfde buffer terug.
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

/// Werp die nul-kopie future weg terwyl die kern steeds die buffer hou.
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

  // Die future is weg, maar die gegat hou steeds die buffer.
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

/// Skryf na 'n gesimuleerde lêer, reserveer ruimte en stuur dit stroomend na 'n gesimuleerde sokkel.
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

/// Huur 'n bestuurde ontvangbuffer en tolereer ingesputte uitsputting.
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

/// Vul verskeie gegatbladsye vol en gee dan vrye bladsye terug aan die toewyser.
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
  // Wag tot die verlate voltooiing van herwonne bladsye aankom en verwerp word.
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

/// Lees twee horlosies en vorder die bestuurder-tyd handmatig.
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

/// Wys die tellers wat die chaos-enjin versamel.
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

Volledige uitvoerbare demonstrasie: sien [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfasie

### Bestuurder en platform

`MockPlatform` implementeer `Platform`: `probe_topo` retourneer `MockTopo`, `new_driver` retourneer die bestuurder en die opwek-handvatsel; die geassosieerde tipes `Topo`, `Wake` en `Driver` is onderskeidelik `MockTopo`, `MockWake` en `MockDriver`.

`MockDriver` hou die volledige toetslus se toestand vas en kan slegs op die draad gebruik word waarop dit geskep is.

- `new` / `with_chaos`: Skep 'n kalm drywer volgens `DriverCfg`, of met 'n eksplisiete chaotiese konfigurasie; albei lewer `Rc<Self>` en `MockWake` terug. Ongeldige `DriverCfg`-geometrie word reeds as `InvalidInput` geweier voordat enige drywerstatus geregistreer word.
- `tick`: skuif die voorlopige ry na die in-verblyf-lis en vorder een stap vorentoe; retourneer die aantal operasies wat in hierdie stap voltooi is.
- `advance_clock` / `now_ns`: handmatig vorder of lees die gesimuleerde tyd.
- `chaos_stat`: haal 'n skootfoto van die tellers op.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: in-verblyf slots, 4KB bladsygetal, generasievloer en kumulatiewe herwonne bladsye.
- `raw_wait_slot_cnt`: Aantal oorspronklike gereedheidswaggleuwe; nul beteken dat geen gleuwe gelek is nie.
- `tcp_pair` / `uds_pair`: skep 'n paar geslote stroom-eindpunte.
- `set_direct_io`: kies of bufferlose oopmaak aanvaar word.
- `take_wake_cnt` / `take_wake_record`: lees en nul die plaaslike opwekrekord; die laasgenoemde retourneer ook die mees onlangse bronkern wat op die eierdraad via `wake_from_core` geregistreer is.
- Implementeer `Clock`: `now_ns` stuur deur na die gesimuleerde horlosie.
- Implementeer `IoDriver`: `flush_submit` skuif die voorlopige kogte oor, `submit_wait` vorder slegs een virtuele stap en negeer `timeout`, `reclaim_idle` herwin vrye bladsye onmiddellik, `local_wake` gee 'n wekhandel terug wat na hierdie lus wys. Mock park nie werklike draade nie: netwerk- en lêerstata is aan die eienaardraad geheg, en tussen twee stappe is daar geen eksterne bron wat 'n operasie kan voltooi nie; 'n verre weking slegs `unpark` die eienaardraad, en werklike park is nodig om dit te waarnem. Werklike blokkering sou ook determinisme breek en Miri van inspeksie weerhou, dus vereis die wag-semantiek dat die aanroeper voltooiing polg en weer vorder; dit kan nie as die kern se `submit_wait`-blokkerende semantiek verstaan word nie.
- Implementeer ook `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` en `FsDriver`, en plaas lêer- en sokket-aansoeke in dieselfde in-verblyf-lis.

### Chaos-instelling en tellers

`ChaosCfg` beskryf foutkoerse; persentasievelds word via `with_*`-metodes by 100 afgesny wanneer ingestel.

- `seed`: die saad vir die herhaalbare ewekansige stroom.
- `reorder_pct`: persentasie van ongeordende voltooie.
- `short_io_pct`: persentasie van afgesnipperde oordragte.
- `short_max_len`: maksimum tekengetal vir kort oordragte.
- `enobufs_pct`: persentasie van beheerde buffer-toewysings wat misluk.
- `zc_notif_delay_max`: maksimum aantal vertragingstikse voor die nul-kopie-notifikasie; die tipe waarborg nie-nul.
- `stale_cqe_pct`: persentasie van vertraagde voltooie wat agterbly.
- `reclaim_every_tick`: hoeveel tikke tussen herwinnings van idle bladsye; nul beteken af.
- `new`: kalme instelling, geen foutinskasie nie; `Default` is gelykstaande aan `new(0)`.
- `stress`: hoë-intensiteit instelling, ongeordendheid 40%, kort oordragte 35%, kort-oordrag-pek 64 teken, uitskakeling 15%, kennisgewing-vertraging 3 tikke, vertraagdheid 30%, herwinning elke 16 tikke.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: oor skryf die ooreenstemmende veld vir elkeen.

`ChaosStat` stoor tellers: `submit_cnt` aantal indienings, `complete_cnt` aantal voltooings, `reorder_cnt` aantal oordrang, `short_io_cnt` aantal kort oordragte, `enobufs_cnt` aantal uitsputtings (pool-uitsputting en ingesputte uitsputting word albei getel), `zc_more_cnt` aantal eerste voltooings met `MORE`, `zc_notif_cnt` aantal kennisgewingsvoltooings, `cancel_cnt` aantal verwerpte uitstaande take, `orphan_drop_cnt` aantal vrygestelde wees-gegate (wees-gegate wat by voltooiing vrygestel word en ongegagde eindpunte wat by enige draad se dekonstruksie vrygestel word word albei getel), `stale_cqe_injected_cnt` aantal ingesputte verlate voltooings, `stale_cqe_ignored_cnt` aantal verwerpte verlate voltooings, `reclaim_page_cnt` aantal herwonne bladsye.

`is_enobufs` bepaal of 'n fouting 'n ingesputte uitsputting is: geklassifiseer as `OutOfMemory`, en die sisteeskoele is gelyk aan die inspuitingsteken `105`. Foutingwaardes is nul-toewysing; pool-uitsputting en ingesputte uitsputting gee dieselfde fout terug.

### Topologie

`MockTopo` simuleer 2 nie-geuniformeerde geheertoegang-knope, elk met 2 prestatiekerns en 2 doeltreffendheidskerns; elke prestatiekern het 2 oordraad-broers, in totaal 12 logiese verwerkers.

- `new` / `with_cpu_li` / `Default`: konstrueer die verstek-onderskrywing, of konstrueer volgens die aanroeper se verskafde verwerkerlys.
- `reset_pin`: skrap die huidige draad se kernbindingsrekord.
- `Topology`: `probe` retourneer die vaste onderskrywing, `allowed_cpu_li` gee die verwerkerlys, `pin_current` registreer die huidige verwerker, `pin_verify` verifieer die rekord.

### Opwek

`MockWake` is 'n oordraad-opwek-handvatsel wat `RemoteWake` implementeer.

- `wake` / `wake_from_core`: op die eierdraad word die teller opgetel, en `wake_from_core` registreer ook die bronkern; op 'n ander draad roep beide slegs `Thread::unpark` en skryf nie die registrasietabel oor nie.
- Opwakkings wat ná die bestuurder se destruksie aankom, herstel nie registrasietempe nie; die draadlokale registrasietabel bly nie agter nie.
- `MockDriver::take_wake_record` lees en nul die teller en die mees onlangse bronkern; `take_wake_cnt` retourneer slegs die teller en nul dieselfde rekord ook.

### Horlosie

`MockClock` is 'n monotoon horlosie wat die bedryfstelseltyd nie lees nie.

- `new`: begin by tyd nul.
- `now_ns` / `tick_cnt`: huidige nanosekondes en aantal uitgevoerde stappe.
- `advance` / `advance_ns`: vorder met 'n tydsinterval of nanosekondetel, met versadigende optelling.
- `step_tick`: vorder die opgegewe nanosekondetel en verhoog die staptelling met een.
- `Clock::now_ns`: dieselfde naam as die inwendige metode; stuur deur na dieselfde lesing.

### Lêerstelsel

`MockFs` is die suiwer geheubasede implementasie agter `FsDriver`: die wortelgids is `/`, paaie word op `/` en `\` opgeskeur en `.` en `..` word opgelos, elke oop lêer het 'n handvatsel, en gidslyste word per naam gesorteer. `MockFile` is 'n genommerde handvatsel wat `Debug` implementeer.

- Wanneer oopgemaak word, word `direct`, `create`, `create_new` en `truncate` gekontroleer; die ouerpad moet 'n gids wees. Eksklusiewe skepping wat op 'n reeds besette naam (insluitend 'n hangende simboolskakel) afloop, gee `AlreadyExists` terug en volg nie die finale skakel nie.
- Net byvoeglike oopmaak verkry skryfregte; skryfwerk vind altyd aan die einde van die lêer plaas. Nuwe lêers gebruik die regtebits wat deur die oproeper oorgedra word, en die gasheer se umask word nie toegepas nie; heroopmaak verander nie reeds bestaande regte nie.
- Lees- en skryfregte word volgens die oopmaakmodus gekontroleer; byvoeglike skryfwerk vind aan die einde van die lêer plaas. Nie-leë skryfwerk brei die lêer met nulle uit; leë skryfwerk gee nul terug sonder om die lengte of tydstempel te verander. `file_alloc` reserveer slegs kapasiteit; `file_set_len` pas die lengte aan. Lengtes wat die adresruimte oorskry, word geweier, en 'n mislukte reservering lewer `OutOfMemory` terug.
- Die geregistreerde oorspronklike handvatsel behou die oopmaakmodus en inode van die registrasietyd, en kan slegs een keer oorgeneem word; die sluiting ná oorneem vry die oorspronklike verwysing.
- Gidsoperasies sluit in skep, rekursiewe skep, lêer-verwyder, leë gids-verwyder, hernoem, gids-sinchroniseer en oplys; die wortelgids kan nie verwyder of hernoem word nie, en 'n gids kan nie in sy eie onderboom geskuif word nie.
- Paaie wat nie geldige UTF-8 is, bereik wat die adresruimte oorloop, nie-leë gidse en derglike gevalle word na die ooreenstemmende `io::ErrorKind` gekaarte.

Die geassosieerde tipe `File` van `FsDriver` is `MockFile`; metodes sluit in `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, as `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver` se `send_file_raw` lees 'n opgegewe bereik uit die gesimuleerde lêer en skryf dit na die stroom-eindpunt, en retourneer die werklike tekengetal.

### Bufferpool en sokkette

`MockBufPool` word deur `NetDriver::buf_pool_new` geskep en bewaar 'n vaste aantal nul-inisialisere blokke.

- `total_cap` / `buf_len` / `free_cnt`: totale blokke, tekengetal per blok en huidige beskikbare getal.
- 'n Mislukte blok-opeis rapporteer `ENOBUFS`; ingesputte uitsputting lei ook na dieselfde fout; `buf_acquire` en alle bestuurde-ontpaaie deel dieselfde inspuitingteller, dus is pool-uitsputting van UDP-bestuurde ontvang ook in mock sigbaar.
- `MockManagedBuf` is 'n uitgelente blok: `as_slice` gee die geïnisiëerde voorvoegsel, `cap` gee die volledige blok-kapasiteit; `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` en `SetLen` word geïmplementeer. By afloop word die blok aan die pool teruggegee.

`MockSock` is 'n sokkelhandel wat by die bestuurder geregistreer is. `MockUnboundSock` is 'n handel wat die bestuurder oopgemaak het maar nog nie aan die gebeurtenislus oorhandig het nie; `sock_adopt` bemark die bestuurder en eienaardraad, en 'n buitenlandse handel rapporteer `Unsupported`; 'n aanvaarde maar nie-gegagde handel skryf, ongeag of dit in hierdie draad of in 'n ander draad dekonstrueer word, die eindpunt-nommer in die bestuurder se gedeelde vrygafkogte, wat die bestuurder in die volgende stap vrystel, in ooreenstemming met `UnboundSock` se `Send` en lineêre-eienaarskap-ooreenkoms.

`NetDriver` se metodes sluit `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close` in; die twee metodes wat standaardlibsoskette oorneem, retourneer `Unsupported`.

`TcpDriver` dek `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`; `tcp_connect_with` verbind eers en stuur dan die buffer. Verbindings wat deur 'n wildkaart-luister aanvaar word, gebruik die kliënt se bestemmingsadres as die plaaslike adres; wanneer tydelike poorte uitgeput is, lewer die binding `AddrInUse` terug. `accept` op 'n stroomsocket waarvoor `listen` nie aangeroep is nie, voltooi met `InvalidInput`.

`UdpDriver` dekk `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` en `udp_send_gso`, asook nie-blokkerende `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` en `try_send_gso`. `udp_recv_meta_from` en die massapad rapporteer dieselfde metadata: `len` oorskry nie die ontvangbuffer se kapasiteit nie, `truncated` merk dat die datapakket afgesny is, segmentgrootte en ECN-bitte word ongewysig behou; die verstek `udp_recv_managed_from` verkry blokke via `buf_acquire` en deel die uitputtingsinjeksie met ander bestuurde blokvrae. Die verstek-segmentlading is 1472 grepe; datapakket-tydpoorte word vanaf 50000 toegeken, en wanneer uitgeput, meld die binding `AddrInUse`.

`UdsDriver` bedek `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`; die pad-luistertabel verseker dat 'n pad slegs een keer verbind kan word, en die plaaslike adres word as die ongemaakkte adres voorgestel.

### Uitgebreide chaos-simulasie

- `ExtChaosCfg` en `ExtChaosStat`: injekteer respektiewelik gelysener-bewaking-oorvloeien (`watch_overflow_pct`), out-van-volgorde (`watch_reorder_pct`), byteslot-konflikte (`lock_conflict_pct`), UDS-handeling-kwota-bo-grens (`handle_quota_cap`) en beheelberig-afkap (`cmsg_trunc_pct`).
- Dekkingskontrakte: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, harde skakels, sagte skakels, bereikslote, tydstempels en vektor-lees/skryf), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` en `TtyDriver`, almal behou enkelkern sonder stelselaanroepe en is kompatibel met Miri se streng kontroles.
- Ooreenstemmende handvatsels: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` gee die `MockSpawnRecord` vir daardie pid terug, wat die program, parameters, omgewing, werkkatalogus, oorgelewerde handvatsels, afgelewerde seine en opgeskorte status aanteken.

## Prestasie-evaluasie besonderhede

${ ./bench/detail.md }
