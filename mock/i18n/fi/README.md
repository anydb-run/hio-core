# hio_mock

hion deterministinen kaaosbackendi tarjoaa yksiydiniseen tapahtuskiertoon toistettavan vikojen injektointia, pelkän muistin tiedostojärjestelmän ja -verkon sekä käsin etenevän kellon. Se sijoittaa valmistumistyyppisten operaatioiden lähettämisen, valmistumisen, peruutuksen ja palautuksen samaan testikiertoon, jotta nollakopiointi, puskurivuokraus ja sivupalautus -näkymät voidaan todennella toistuvasti ilman oikeaa ydintä.

## Suorituskyvyn arviointi

${ ./bench.md }

## Keskeiset ominaisuudet

- Yksiydinen vikainjektio: kaikki operaatiot jonotetaan saman säieteen driveriin, ja siemenestä generoidaan sekava valmiiksi saaminen, lyhyt siirto, hallinnoitujen puferien loppu ja myöhästynyt valmiiksi saaminen.
- Sivuttu slottaulu: `PagedSlab` käyttää 4 kB:n sivuja 64 käynnissä olevan slotin tallentamiseen. Täysin tyhjät sivut vapautetaan jaksotetussa tai manuaalisessa tilauksessa, ja vesiraja perustuu eksponentiaaliseen liukuvasti keskiarvoon. Tilaus nostaa `gen_floor`-arvoa, jolloin myöhästynyt valmiiksi saaminen ei osu uudelleenkäytettyyn slotiin.
- Kaksivaiheinen nollakopiointi: `tcp_send_zc` vastaanottaa ensin `MORE`-valmistumisen, puskuri on edelleen ytimen hallinnassa, minkä jälkeen `NOTIF` herättää tehtävän ja palauttaa saman lohkun; kun tehtävä hylätään, `hio_slab::RawGuard`-tokeni jättää omistuksen pesään, ja vapautus tapahtuvain, kun ilmoitus saapuu.
- Kykyjen vastaisuus: `cap()` ilmoittaa vain oikean toteuman kykyt; muistiverkossa ei ole ytimen TLS-tunnistetta, joten `ktls` on toka.
- Pelkkä muistipohjainen taustajärjestelmä: `MockFs` tallentaa hakemistopuun ja tiedostojen sisällön, `MockNet` yhdistää virtapäätyt bittirenkaalla; datagrammat tukevat erillislähetystä ja -vastaanottoa, segmenttien purkamista, yhdistettyjä lähetys- ja vastaanottooperaatioita (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL-arvoa sekä eksplisiittisen ruuhkailmoituksen.
- Muistipohjainen signaalien injektointi: `SignalState` ylläpitää `MockSignal`-kuuntelijoita slottien vapaalistalla, ja `inject_signal` sekä `inject_signal_err` salpaavat toimitukset ja viat signaalibittikartan mukaan; tapahtumia ei katoa peräkkäisten `await`-odotusten välissä, eikä järjestelmäkutsuja tai atomisia käskyjä tarvita.
- Manuaalinen kello: `MockClock` ei lue käyttöjärjestelmän aikaa; testisilmu edistää sitä askeleittain, ja kullakin askeleella kello etenee täsmälleen millisekunnin.
- Siementä toistettavuus: sama `ChaosCfg`-siemen tuottaa saman vikajärjestyksen, ja laskureiden sekä slottisivujen muutosten voi vertailla askeleittain.

## Tiedostorakenne

| Tiedosto                 | Sisältö                                                                                           |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Moduulien vienti; kaikki julkiset rajapinnat importoidaan pakkausrakista.                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ja satunnaiset virrat.                              |
| `src/clock.rs`           | `MockClock` ja millisekunnin nanosekuntivakio.                                                    |
| `src/wake.rs`            | `MockWake`, säiellokaalinen herätysrekisteröinti ja driverin numero.                              |
| `src/signal.rs`          | `SignalState`, `MockSignal` ja signaalislottien vapaa lista.                                |
| `src/topo.rs`            | `MockTopo` ja kiinteä 12 prosessorin topologia.                                                   |
| `src/fs/`                | `MockFs`: pelkkä muistipohjainen hakemistopuu ja `MockFile`-kahvat.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver`- ja `FsBulkDirDriver`-muistitoteutukset.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ja `MockUnboundSock`.                      |
| `src/net_ext.rs`         | `NetExtDriver`: säätö, luotaus ja hajautetut datagrammat.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`-, `ShmDriver`- ja `TtyDriver`-simuloinnit sekä `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`-, `WatchDriver`- ja `UdsHandlePassDriver`-simuloinnit. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` sekä laajennettujen vikainjektioitten laskurit.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, operaatioponnit ja erilaiset asynkroniset tehtävät.                        |
| `examples/mock_chaos.rs` | Täysi demo: topologia, zero-copy, peruutus, tiedostot, vuokraamat puferit, sivun tilaus ja kello. |

## Käyttö ja rajapinnat

```rust
//! Kaaosbackendin ajaminen yksikannalla: simuloitun topologian paljastus, kaksivaiheinen nollakopiointi-lähetys,
//! Tulevaisuuden peruutus kun ydin hallitsee edelleen puskeria, simuloitujen tiedostojen virtauksen syöttäminen simuloituihin soketteihin,
//! Hallinnoitujen vastaanotopuskereiden vuokraus ja 4 KB pesäsivujen supistaminen.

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

/// Toistettavan vikavirran siemen.
const SEED: u64 = 0x5eed_cafe;
/// Nollakopioinnin demonstraation kuormitus.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Simuloituun tiedostoon kirjoitettavan kuormituksen.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Hallinnoituun vastaanottoon syötettävän kuormituksen.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Simuloitun millisekunnan nanosekunnit.
const NS_PER_MS: u64 = 1_000_000;
/// Sivusupistuksen demonstraation lähettämät pesien määrä, ylittäen kaksi 4 KB sivua.
const BURST_CNT: usize = 130;

/// `fut`:n pyytely kierrosaskeleiden välillä, kunnes valmiuteen.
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

/// Tulostaa 12 CPU:n ja kahden solmun topologia sekä kerran ydinsijoittelu.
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

/// Suorittaa kaksivaiheisen nollakopiointi-lähetyksen ja palauttaa saman puskurilohkon.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Ensimmäinen vaihe: ydin toimittaa `MORE`:n ja säilyttää puskurin.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Toinen vaihe: `NOTIF` herättää tulevaisuuden ja palauttaa saman puskurilohkon.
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

/// Hylkää nollakopiointi-tulevaisuuden, kun ydin hallitsee edelleen puskeria.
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

  // Tulevaisuus on poissa, mutta pesä hallitsee edelleen puskeria.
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

/// Kirjoittaa simuloituun tiedostoon, varaa tilaa ja syöttää sen virtana simuloituun sokettiin.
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

/// Vuokraa hallinnoitujen vastaanotopuskereita ja sietää injektoitua puutteellisuutta.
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

/// Täyttää useita pesäsivuja ja palauttaa tyhjät sivut allokaattorille.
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
  // Odottaa palautetun sivun myöhästyneen valmistumisen saapumista ja hylkäämistä.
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

/// Lukkaa kaksi kelloa ja etenee ajon aikaa käsin.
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

/// Tulostaa kaaosmoottorin keräämät laskurit.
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

Täydellinen toimiva esittely on osoitteessa [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Rajapinnat

### Driver ja alusta

`MockPlatform` implementoi `Platform`-rajapinnan: `probe_topo` palauttaa `MockTopo`n, `new_driver` palauttaa driverin ja herätyskäsikkeen; assosiaattityypit `Topo`, `Wake` ja `Driver` ovat vastaisesti `MockTopo`, `MockWake` ja `MockDriver`.

`MockDriver` pitää koko testisilmun tilan, ja sitä voidaan käyttää vain luoneessaan säietehtävässä.

- `new` / `with_chaos`: Luo rauhallinen ohjain `DriverCfg`-konfiguraation mukaisesti tai ekspliisillä kaoottisella asetuksella; molemmat palauttavat `Rc<Self>` ja `MockWake`. Epäkelvollinen `DriverCfg` hylätään virheellä `InvalidInput` jo ennen minkään ohjaimen tilan rekisteröintiä.
- `tick`: siirtää väliaikaisen jonon käynnissä olevaan listaan ja edistää yhden askeleen, palauttaen askeleella valmiiksi saaneiden operaatioiden määrän.
- `advance_clock` / `now_ns`: edistäyksen manuaalinen toimittaminen tai simuloitavan ajan lukeminen.
- `chaos_stat`: hakee laskureiden otoskohdan.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: käynnissä olevien slotien määrä, 4 kB:n sivujen määrä, generaation alaosa ja kumulatiivisesti tilattujen sivujen määrä.
- `raw_wait_slot_cnt`: Alkuperäisten valmiusjonosyöksyjen lukumäärä; nolla tarkoittaa, ettei syöksyjä ole vuodossa.
- `tcp_pair` / `uds_pair`: luo yhden kytketyn stream-loppupisteparin.
- `set_direct_io`: valitsee, hyväksytäänkö puskuroitamaton avaus.
- `take_wake_cnt` / `take_wake_record`: lukee ja nollaa säiellokaalisen herätysrekisterin; jälkimmäinen palauttaa samalla viimeisimmän omistajan säietehtävässä `wake_from_core`-menetelmällä rekisteröidyn lähtöydin.
- Implementoi `Clock`: `now_ns` ohjataan simuloituun kelloon.
- `IoDriver`n toteutus: `flush_submit` siirtää väliaikaisjonon, `submit_wait` etenee vain yhdellä virtuaalisella askeleella ja ohittaa `timeout`:n, `reclaim_idle` palauttaa välittömästi tyhjät sivut, `local_wake` palauttaa tämän kierron osoittavan herätyskäsitteen. Mock ei suorita `park`-kyselyä oikealla kappaleella: verkkotila ja tiedostotila kuuluvat omistuskappaleelle, ja kahden askeleen välillä ei ole ulkoista lähdettä, joka voisi suorittaa operaation; kaukoherätys suoritetaan vain `unpark`-käskyllä omistuskappaletta, ja todellisen parkin havaitsemiseen tarvitaan oikea park. Oikea estyminen rikkoisi myös determinismiä ja estäisi Miriltä tarkistuksen, joten odotussemantiikka vaatii kutsujan pyytelymään valmiuden ja eteneämään uudelleen; sitä ei saa tulkita ytimen `submit_wait`n estäväksi semantiikaksi.
- Implementoi myös `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ja `FsDriver`, sijoittaen tiedosto- ja sokettipyyntöjä samaan käynnissä olevaan listaan.

### Kaaosasetukset ja laskurit

`ChaosCfg` kuvaa vikojen esiintymistiheyttä; prosenttialueet leikataan 100:een `with_*`-menetöillä asetettaessa.

- `seed`: toistettavan satunnaisvirran siemen.
- `reorder_pct`: valmiiksi saamisten sekavien järjestyksten prosenttiosuus.
- `short_io_pct`: siirtojen katkaisujen prosenttiosuus.
- `short_max_len`: lyhyiden siirtojen enimmäispituus tavuina.
- `enobufs_pct`: hallinnoitujen puferien allokaation epäonnistumisten prosenttiosuus.
- `zc_notif_delay_max`: nollakopioinnin ilmoitusta edeltävä enimmäisviive tahtisykleinä; tyyppi takaa, että arvo ei ole nolla.
- `stale_cqe_pct`: myöhästynyttä valmiiksi saamista jättävien operaatioiden prosenttiosuus.
- `reclaim_every_tick`: kuinka monen askeleen välein tyhjät sivut tilataan; nolla sammuttaa.
- `new`: rauhallinen asetukset ilman vikoja; `Default` vastaa `new(0)`:tä.
- `stress`: korkeajännitteiset asetukset: 40 % sekaannus, 35 % lyhyet siirrot, 64 tavua enimmäislyhyt, 15 % lopetus, 3 askeleen viive, 30 % myöhästymis, tilaus joka 16. askel.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: yksittäisen kentän ylivirtaus vastaavalle kentälle.

`ChaosStat` säilyttää laskureita: `submit_cnt` lähetykset, `complete_cnt` valmistumiset, `reorder_cnt` järjestyshäiriöt, `short_io_cnt` lyhyet siirrot, `enobufs_cnt` vaurioiden määrä (sekä poolivaurio että injekoitu vaurio lasketaan), `zc_more_cnt` `MORE`n ensimmäiset valmistumiset, `zc_notif_cnt` ilmoituspohjaiset valmistumiset, `cancel_cnt` lennossa hylätyt tehtävät, `orphan_drop_cnt` vapautetut orvat pesät (sekä valmiuuden yhteydessä vapautetut orvat pesät että minkä tahansa kappaleen purkuvaiheessa vapautetut huomaamattomat päätepisteet lasketaan), `stale_cqe_injected_cnt` injekoidut myöhästyneet valmistumiset, `stale_cqe_ignored_cnt` hylätyt myöhästyneet valmistumiset, `reclaim_page_cnt` palautetut sivut.

`is_enobufs` tarkistaa, onko virhe injekoitu vaurio: luokitellaan `OutOfMemoryksi` ja järjestelmäkoodi on injekoidun merkin `105` yhtäsuuri. Virheta ei allokaata mitään; poolivaurio ja injekoitu vaurio palauttavat saman virheen.

### Topologia

`MockTopo` simuloi 2 NUMA-solmua, joista jokaisessa on 2 suorituskykyydintä ja 2 tehokykyydintä, jokaisella suorituskykyydillä 2 hyperthread-kahleisveljestä, yhteensä 12 logiista prosessoria.

- `new` / `with_cpu_li` / `Default`: luo oletuslogiikan tai kutsujan antaman prosessorilistan perusteella.
- `reset_pin`: tyhjennää nykyisen säieteen ydinliittymän rekisteröinnin.
- `Topology`: `probe` palauttaa kiinteän logiikan, `allowed_cpu_li` antaa prosessorilistan, `pin_current` rekisteröi nykyisen prosessorin, `pin_verify` tarkistaa rekisteröinnin.

### Herätys

`MockWake` on säienvälisen herättämisen käsike, joka implementoi `RemoteWake`.

- `wake` / `wake_from_core`: omistavassa säietehtävässä kerrytetään laskuri, ja `wake_from_core` rekisteröi myös lähtöydin; toisessa säietehtävässä molemmat kutsuvat vain `Thread::unpark` eivätkä muuta rekisteröitä.
- Driverin tuhoutumisen jälkeen saapuvat herätykset eivät luo uusia rekisteröintejä; säiellokaalinen rekisteröinti ei karkaa.
- `MockDriver::take_wake_record` lukee ja nollaa laskurit sekä viimeisimmän lähtöydin; `take_wake_cnt` palauttaa vain laskurin ja nollaa samoin rekisteröinnin.

### Kello

`MockClock` on monotoninen kello, joka ei lue käyttöjärjestelmän aikaa.

- `new`: pysähtyy nolla-ajankohdassa.
- `now_ns` / `tick_cnt`: nykyinen nanosekuntimäärä ja suoritettujen askelten määrä.
- `advance` / `advance_ns`: edistäyminen aikavälillä tai nanosekunteina, kyllästymislasku.
- `step_tick`: edistäyminen annetun nanosekuntimäärän ja askeltilannen kerrytys.
- `Clock::now_ns`: samanniminen perusmenetelmä, ohjataan samaan lukemiseen.

### Tiedostojärjestelmä

`MockFs` on `FsDriver`in takana oleva pelkkä muistipohjainen toteutus: juuri on `/`, polut jaetaan `/`- ja `\`-merkeillä ja `.` ja `..` poistetaan, jokainen avattu tiedosto vastaa käsikettä, ja hakemistoluettelo on nimien mukaisessa järjestyksessä. `MockFile` on numeroitu käsike, joka implementoi `Debug`.

- Avauksen yhteydessä tarkistetaan `direct`, `create`, `create_new` ja `truncate`; emopolkun on oltava hakemisto. Eksklusiivinen luonti palauttaa virheen `AlreadyExists`, jos nimi on jo varattu (mukaan lukien roikkuvat symboliset linkit), eikä se seuraa loppuosan linkkiä.
- Pelkkä lisäysavaus antaa kirjoitusoikeuden, ja kirjoitukset sijoittuvat aina tiedoston loppuun; uusia tiedostoja luotaessa käytetään kutsumapuolen antamia käyttöoikeusbittejä eikä isäntäjärjestelmän umaskia; uudelleenavaus ei muuta olemassa olevia käyttöoikeuksia.
- Luku- ja kirjoitusoikeudet tarkistetaan avauksen yhteydessä määritetyn tilan mukaan; lisäyskirjoitukset sijoittuvat tiedoston loppuun; ei-tyhjät kirjoitukset laajentavat tiedoston nollilla; tyhjä kirjoitus palauttaa nollan, eikä pituutta tai aikaleimaa muuteta; `file_alloc` varaa vain kapasiteettia; `file_set_len` säätää pituutta; osoitetilan ylittävä pituus hylätään, ja varauksen epäonnistuminen palauttaa muistivirheen.
- Rekisteröidyt alkuperäiset käsittelyt säilyttävät rekisteröintihetken avaustilan ja inode:n elinkaaren; niitä voidaan ottaa haltuun vain kerran, ja haltuunoton jälkeinen sulkeminen vapauttaa alkuperäisen viittauksen.
- Hakemisto-operaatiot kattavat luomisen, rekursiivisen luomisen, tiedoston poiston, tyhjän hakemiston poiston, uudelleen nimeämisen, hakemiston synkronoinnin ja luettelon; juurihakemistoa ei voi poistaa eikä uudelleen nimetä, eikä hakemistoa voi siirtää oman alipuun sisään.
- Polku ei ole validia UTF-8:tä, alue ylittää osoiteavaruuden, tai hakemisto ei ole tyhjä – nämä karttuvat vastaaviin `io::ErrorKind`-arvoihin.

`FsDriver`n assosioitu tyyppi `File` on `MockFile`; metodit sisältävät `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`in `send_file_raw` lukee simuloitua tiedostoa annetulta väliltä ja kirjoittaa stream-loppupisteeseen, palauttaen todellisen tavumäärän.

### Puferipooli ja soketit

`MockBufPool` luodaan `NetDriver::buf_pool_new`:llä ja tallentaa kiinteän määrän nollatavoitettuja lohkoja.

- `total_cap` / `buf_len` / `free_cnt`: lohkojen kokonaismäärä, tavut per lohko ja nykyiset vapaat lohkot.
- Lohkohaun epäonnistuminen tuottaa `ENOBUFS`:n; injekoitu vaurio johtaa samaan virheeseen; `buf_acquire` ja kaikki hallinnoitujen vastaanottojen polut jakavat saman injekoidun laskurin, joten UDP:n hallinnoitujen pakettien poolivaurio on samalla näkyvissä mockissa.
- `MockManagedBuf` on vuokrattu lohko: `as_slice` antaa alustettu etuliide, `cap` koko lohkon kapasiteetin; implementoi `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ja `SetLen`; tuhoamisessa lohko palautetaan pooliin.

`MockSock` on ajuriin rekisteröity soketti-käsitte. `MockUnboundSock` on käsitte, jonka ajuri on avannut mutta ei ole vielä antanut tapahtuskiertoon; `sock_adopt` tarkistaa ajurin ja omistuskappaleen, ulkopuolinen käsitte tuottaa `Unsupported`:n; hyväksytty mutta huomaamaton käsitte kirjoittaa päätepisteen tunnisteen ajurin jaetun vapautusjonoon, jolloin ajuri vapauttaa sen seuraavassa askelessa, mikä täyttää `UnboundSock`n `Send`- ja lineaarisen omistussopimuksen.

`NetDriver`in menetelmät ovat `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`; kaksi standardikokkasin perusteltua menetelmää palauttaa `Unsupported`.

`TcpDriver` korvaa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`; `tcp_connect_with` muodostaa yhteyden ensin ja lähettää sitten puskurin. Wildcard-kuuntelun hyväksymät yhteydet käyttävät paikallisena osoitteena asiakkaan dialauksen kohdetta; kun tilapäiset portit ovat loppuneet, sitominen palauttaa virheen `AddrInUse`. Accept-toimintojen suorittaminen virtasoketilla, jolle `listen`ia ei ole kutsuttu, päättyy virheeseen `InvalidInput`.

`UdpDriver` korvaa `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ja `udp_send_gso`; lisäksi tarjolla ovat epäblokoivat `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ja `try_send_gso`. `udp_recv_meta_from` ja erillislähetysreitti raportoivat samat metatiedot: `len` ei ylitä vastaanottopuskurin kapasiteettia, `truncated` merkitsee datagramman lyhentämistä, ja segmenttikoko sekä ECN-bitit säilyvät ennallaan; oletusarvoinen `udp_recv_managed_from` hakee lohkon `buf_acquire`-toiminnolla, ja se jakaa loppuun mennessä muun hallitun lohkojen haun. Oletussegmentin kuormakoko on 1472 tavua, datagrammojen tilapäiset portit allokoidaan numerosta 50000; porttien loputtua sitominen raportoi virheen `AddrInUse`.

`UdsDriver` kattaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; polkurekisteri varmistaa, että sama polku sidotaan vain kerran, ja paikallinen osoite ilmaistaan määrittämättömällä osoitteella.

### Chaossimulaation laajentaminen

- `ExtChaosCfg` ja `ExtChaosStat`: injeektoivat kansionvalvontavirheet (`watch_overflow_pct`), sekaisinjäsennystä (`watch_reorder_pct`), tavulukittien konfliktit (`lock_conflict_pct`), UDS-kahvojen kiintiörajan (`handle_quota_cap`) ja ohjausviestin katkelman (`cmsg_trunc_pct`).
- Kattavuussopimus: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, kovavalinnaiset, symboliset valinnaiset, välikoodilukit, aikaleimat ja vektorin luku- ja kirjoitusoperaatiot), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ja `TtyDriver`; kaikki pysyvät ydinnopeudella ilman järjestelmä- ja atomikauppoja ja soveltuvat Mirin tiukoihin tarkistuksiin.
- Vastaavat kahvat: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` palauttaa kyseisen prosessin tunnuksen `MockSpawnRecord`-tietueen, johon kirjataan ohjelma, parametrit, ympäristö, työhakemisto, perityt kahvat, toimitetut signaalit ja keskeytystila.

## Suorituskyvyn arvioinnin tiedot

${ ./bench/detail.md }
