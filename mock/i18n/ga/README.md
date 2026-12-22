# hio_mock

Soláthraíonn cúltaca anóise chinniúnaigh hio instéalladh lochtanna in-atáirgthe, córas comhad agus líonra atá go hiomlán sa chuimhne, agus clog a chuirtear ar aghaidh de láimh do lúb imeachtaí aonchroí. Reáchtálann sé cur isteach, críochnú, cealú agus athghabháil na n-oibríochtaí críochnú-bhunaithe ar aon lúb tástála amháin, ionas gur féidir cosáin na nialaschóipeála, léasú maolán agus athghabháil leathanach a fhíorú arís is arís eile gan fíor-eithne.

## Measúnú feidhmíochta

${ ./bench.md }

## Príomhghnéithe

- Ionadaíocht easramaíochta aonchúil: Cuimhneoidh gach oibríocht ar an treoróir ar an snáithe céanna, agus ionadaítear críochnú mí-ordaithe, aistrithe gairide, eascairí uaillte uaillte agus críochnuithe moillithe de réir na síle.
- Tábla slóide leathánaithe: Glacann `PagedSlab` 64 slóid in aghaidh an leatháin 4KB; scaoiltear leatháin iomlán folamh de réir leibhéil mheánghluaiseachta easponantúil ag am áirí tréimhsiúil nó áirí láimhe; ardóidh an t-áirí `gen_floor`, ní bhreathnaíonn críochnuithe moillithe ar shlóid athúsáidte.
- Nialaschóipeáil dhá chéim: faigheann `tcp_send_zc` críochnú ina bhfuil `MORE` ar dtús, agus fanann an maolán i seilbh na heithne; ní dhúisíonn `NOTIF` an tasc agus ní thugann sé an maolán céanna ar ais go dtí ina dhiaidh sin. Nuair a scartar an tasc, fágann comhartha `hio_slab::RawGuard` an úinéireacht sa sliotán, agus ní scaoiltear é go dtagann an fógra.
- Ailíniú cumas: ní dhearbhaíonn `cap()` ach cumais atá curtha i bhfeidhm go fíor. Níl tuairisceoir TLS eithne ag an líonra cuimhne, mar sin tá `ktls` bréagach.
- Cúlra in-almhainne glan: stóráiltear crann na gcomhadlann agus ábhar na gcomhad ag `MockFs`, agus nascann `MockNet` deiridh srutha trí bhucla beart; tacaíonn pacaí sonraí le seoladh agus glacadh toirte, díluchtú roinnte, seoladh agus glacadh ceangailte (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL agus bits fógra sáraithe soiléireachta.
- Ionstráil comharthaí in-mheamh: úsáideann `SignalState` liosta saorshaobh chun éisteacht `MockSignal` a choinneáil; dhéanann `inject_signal` agus `inject_signal_err` seachadta luachánach agus éifeachtaí de réir léaráid bhuipic an chomhartha, gan cailliúint tionscail idir `await` leanúnacha, gan gá glaocha córais ná ordúcháin adamacha.
- Cloc láimhe: Ní léann `MockClock` am an chórais oibriúcháin, aistrítear í trí na céimeanna sa lúb tástála, agus bogann an treoróir milliméadair amháin chun tosaigh gach céim.
- Síl aththáithnithe: Cruthaíonn síl `ChaosCfg` chéanna an tsraith easramaíochta chéanna, is féidir athruithe na n-uimhriteoirí agus na leathanach slóide a chur i gcomparáid céim ar chéim.

## Eagraíocht na gcomhad

| Comhad                   | Innéacs                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Aschairt mhódúl; baintear gach idirghníomhaíocht phoiblí ó fhréamh an phacáiste.                                 |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` agus sruthanna randamacha.                              |
| `src/clock.rs`           | `MockClock` agus tairiseach nanaiméad in aghaidh an mhilliméadair.                                               |
| `src/wake.rs`            | `MockWake`, clárú aigéaduithe áitiúil snáithe agus uimhir an treoróir.                                           |
| `src/signal.rs`          | `SignalState`, `MockSignal` agus liosta saorshaobh chomharthaí.                                |
| `src/topo.rs`            | `MockTopo` agus eagraíocht 12 phróiseáilí seasmhach.                                                             |
| `src/fs/`                | Crann comhadlann in-almhainne glan `MockFs` agus láimhseálaithe `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Cur i bhfeidhm in-almhainne `FsExtDriver` agus `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` agus `MockUnboundSock`.                                   |
| `src/net_ext.rs`         | Leasú, breathnú agus pacaí sonraí hasháilte `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Similiú `ProcSpawnDriver`, `ShmDriver` agus `TtyDriver`, chomh maith le `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Similiú `MountWatchDriver`, `WatchDriver` agus `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` agus comhairimh chur isteach lochtanna leathnaithe.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ciú oibríochtaí agus tascanna asincrónacha éagsúla.                        |
| `examples/mock_chaos.rs` | Taispeántas iomlán: toipeolaíocht, seiftiú gan cóip, cealaigh, comhaid, uaillte uaillte, áirí leathán agus cloc. |

## Úsáid agus idirghníomhaíocht

```rust
//! Tiomáin an cúltaca anóise chinniúnaigh ar snáithe amháin: déan iniúchadh ar an topóil ionsamhlaithe, seol le nialaschóipeáil dhá chéim,
//! cealaigh an future fad atá an maolán fós i seilbh na heithne, sruthaigh comhad ionsamhlaithe chuig soicéad ionsamhlaithe,
//! léasaigh maoláin ghlactha bainistithe agus déan leathanaigh shliotán 4KB a chrapadh.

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

/// Síol don sruth lochtanna in-atáirgthe.
const SEED: u64 = 0x5eed_cafe;
/// Ualach do thaispeántas na nialaschóipeála.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Ualach a scríobhtar chuig an gcomhad ionsamhlaithe.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Ualach a chuirtear isteach sa ghlacadh bainistithe.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Líon na nanashoicindí i milleasoicind ionsamhlaithe.
const NS_PER_MS: u64 = 1_000_000;
/// Líon na sliotán a chuirtear isteach i dtaispeántas crapadh leathanach, níos mó ná dhá leathanach 4KB.
const BURST_CNT: usize = 130;

/// Déan `fut` a pholláil idir céimeanna na lúibe go dtí go gcríochnaíonn sé.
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

/// Priontáil topóil 12 LAP agus dhá nód, mar aon le socrú croí amháin.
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

/// Déan seoladh nialaschóipeála dhá chéim agus tabhair an maolán céanna ar ais.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // An chéad chéim: seachadann an eithne `MORE` agus coinníonn sí an maolán.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // An dara céim: dúisíonn `NOTIF` an future agus tugann sé an maolán céanna ar ais.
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

/// Scartaigh an future nialaschóipeála fad atá an maolán fós i seilbh na heithne.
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

  // Tá an future imithe, ach tá an maolán fós i seilbh an tsliotáin.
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

/// Scríobh chuig comhad ionsamhlaithe, forchoimeád spás agus sruthaigh é chuig soicéad ionsamhlaithe.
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

/// Léasaigh maolán glactha bainistithe agus fulaing díomhaoiniú insteallta.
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

/// Líon roinnt leathanach sliotán, agus ansin tabhair leathanaigh díomhaoin ar ais don leithdhálaí.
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
  // Fan go dtagann críochnuithe déanacha do leathanaigh athghafa agus go scartar iad.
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

/// Léigh dhá chlog agus bog am an tiománaí ar aghaidh de láimh.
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

/// Priontáil na cuntair a bhailíonn inneall an anóis.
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

Feictear léirithe iomlán inrithe in [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Idirghníomhaíocht

### Treoróir agus áit

`MockPlatform` a athraíonn `Platform`: aigheann `probe_topo` `MockTopo`, aigheann `new_driver` an treoróir agus láimhse aigéaduithe; is iad `MockTopo`, `MockWake` agus `MockDriver` na cineálacha comhmaite `Topo`, `Wake` agus `Driver` faoina n-ord.

Coimeád `MockDriver` staid an lúib tástála iomláin; ní féidir é a úsáid ach ar an snáithe a d'fhág é.

- `new` / `with_chaos`: cruthaíonn sé tiománaí ciúin de réir `DriverCfg`, nó le socrú caoiseach follasach; in éineacht leis an mbeirt, faightear `Rc<Self>` agus `MockWake` ar ais. Diúltaítear do gheoiméadracht `DriverCfg` neamhdhleathach le `InvalidInput` sula gcláraítear aon staid tiománaí.
- `tick`: iompocann an chuar sealógaisteach isteach sa liosta in aghaidh agus aistríonn céim amháin, aigheann líon na n-oibríochtaí a críochnaíodh sa chéim seo.
- `advance_clock` / `now_ns`: aistrigh nó léigh an t-am simplithe.
- `chaos_stat`: faigh snáip sa choinseal na n-uimhriteoirí.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: líon na dslóide in aghaidh, líon na leathanach 4KB, bonn an ghineail agus líon iomlán leathanach áirithe.
- `raw_wait_slot_cnt`: líon na sliotán fanachta réidh bhunúsach; más nialas é, léiríonn sé nach bhfuil aon sliotán caillte.
- `tcp_pair` / `uds_pair`: cruthaíonn páirce foirtreama sreabhach ceangailte.
- `set_direct_io`: roghnaíonn sé an nglactar le hoscailt gan mhaolú.
- `take_wake_cnt` / `take_wake_record`: léigh agus nialaigh an t-áit aigéaduithe áitiúil; aigheann an dara ceann freisin an croí as a dtagann an clárú is déanaí trí `wake_from_core` ar an snáithe uile.
- A athraíonn `Clock`: aigheann `now_ns` ar an gcloc simplithe.
- Ag cur `IoDriver` i bhfeidhm: bogann `flush_submit` an ciú stáitseála, ní bhogann `submit_wait` ar aghaidh ach céim fhíorúil amháin agus déanann sé neamhshuim de `timeout`, athghabhann `reclaim_idle` leathanaigh díomhaoin láithreach, agus tugann `local_wake` hanla dúisithe ar ais a thagraíonn don lúb seo. Ní pháirceálann mock fíor-shnáithe: baineann staid an líonra agus na gcomhad leis an snáithe úinéireachta, agus níl aon fhoinse sheachtrach idir an dá chéim a d'fhéadfadh oibríocht a chríochnú; ní dhéanann dúiseacht iargúlta ach `unpark` ar an snáithe úinéireachta, agus caithfear an snáithe a pháirceáil go fíor chun é sin a bhreathnú. Chuirfeadh fíor-bhlocáil an chinniúnacht ar neamhní agus chuirfeadh sí cosc ar Miri é a sheiceáil, mar sin éilíonn séimeantaic na feithimh ar an ngláontóir an críochnú a pholláil agus bogadh ar aghaidh arís, agus níor cheart í a thuiscint de réir shéimeantaic bhlocálach `submit_wait` sa chroí.
- A athraíonn `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` agus `FsDriver` ag an am céanna, cuimhníonn iarratais comhaid agus soicéid isteach sa liosta in aghaidh chéanna.

### Socrú easramaíochta agus comhaireamh

Curann `ChaosCfg` síos ar rátaí easramaíochta; giorraítear réimseanna céatadáin go 100 nuair a shocraítear iad trí mhodhanna `with_*`.

- `seed`: síl sreafa nasúnda aththáithnithe.
- `reorder_pct`: céatadán críochnuithe mí-ordaithe.
- `short_io_pct`: céatadán aistrithe a ghearrtar.
- `short_max_len`: uasfhad aistrithe gairid in báith.
- `enobufs_pct`: céatadán teip allóchaithe buaicinn uaillte.
- `zc_notif_delay_max`: líon uasta beatanna moill roimh fhógraí gan chóipeáil; cinntíonn an cineál go bhfuil sé neamh-nialasach.
- `stale_cqe_pct`: céatadán críochnuithe moillithe a fhágann.
- `reclaim_every_tick`: gach méid meastánacha a áirítear leatháin in-úsáid, nialas le dúchas.
- `new`: socrú ciúin, gan easramaíocht a ionadú; coibhéiseach `Default` le `new(0)`.
- `stress`: socrú ardleibhéil, mí-ordú 40%, aistrithe gairide 35%, uasteorainn aistrithe gairid 64 báit, eascairí 15%, moilliú fiosraithe 3 mheastán, moilliú 30%, áirí gach 16 mheastán.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: gníomhnaíonn gach ceann an réimse comhfhreagrach.

Coinníonn `ChaosStat` cuntair: is é `submit_cnt` líon na n-oibríochtaí curtha isteach, `complete_cnt` líon na gcríochnuithe, `reorder_cnt` líon na n-athorduithe, `short_io_cnt` líon na n-aistrithe gearra, `enobufs_cnt` líon na n-imeachtaí díomhaoinithe (áirítear díomhaoiniú linne agus díomhaoiniú insteallta), `zc_more_cnt` líon na gcéad críochnuithe le `MORE`, `zc_notif_cnt` líon na gcríochnuithe fógra, `cancel_cnt` líon na dtascanna ar siúl a scartar, `orphan_drop_cnt` líon na sliotán dílleachta a scaoiltear (áirítear sliotáin dílleachta a scaoiltear ag críochnú agus críochphointí gan uchtú a scaoiltear nuair a dhíothaítear iad ar snáithe ar bith), `stale_cqe_injected_cnt` líon na gcríochnuithe déanacha a instéallaíodh, `stale_cqe_ignored_cnt` líon na gcríochnuithe déanacha a scartar, agus `reclaim_page_cnt` líon na leathanach a athghabhadh.

Déanann `is_enobufs` a chinneadh an earráid í atá insteallta mar dhíomhaoiniú: tá sí rangaithe mar `OutOfMemory`, agus tá a cód córais cothrom leis an marc instéallta `105`. Ní dhéanann luach na hearráide aon leithdháileadh, agus tugann díomhaoiniú linne agus díomhaoiniú insteallta an earráid chéanna ar ais.

### Toipeolaíocht

Similiúnn `MockTopo` 2 nód in-rochtana chuimhne neamhchomhsheasmhaigh, tá 2 chúil féideiríochta agus 2 chúil inbhiaíochta ag gach nód, tá 2 dhuine ceangailte cothrom ag gach cúil féideiríochta, 12 phróiseáilí leabhartha go hiomlán.

- `new` / `with_cpu_li` / `Default`: tógann eagraíocht bhonn, nó eagraíocht de réir liosta na gpróiseálí a thugann an glaoicéir.
- `reset_pin`: smaoiníonn an clárú ceangail chúil don snáithe reatha.
- `Topology`: aigheann `probe` an eagraíocht sheasmhach, aigheann `allowed_cpu_li` liosta na gpróiseálí, cláróidh `pin_current` an t-úsáideoir reatha, deimhneoidh `pin_verify` an clárú.

### Aigéadú

Is láimhse aigéaduithe idirshnáitheach é `MockWake`, a athraíonn `RemoteWake`.

- `wake` / `wake_from_core`: cuimhneoidh gach ceann ar an snáithe uile, aigheann `wake_from_core` an croí as a dtagann sé freisin; ar shnáithe eile ní ghlaoitear `Thread::unpark` ach gach ceann, gan an chlárú a athscríobh.
- Ní dhéanfar an eilimint chláraithe a athbhunú d'aigéadú a shiombhlaíonn tar éis an treoróir a dhíghníomhachtú; ní choinnítear an chlárú áitiúil snáithe.
- Léigh `MockDriver::take_wake_record` agus nialaigh an t-uimhreoir agus an croí as a dtagann is déanaí; aigheann `take_wake_cnt` an t-uimhreoir amháin, nialaíonn sé an chlárú céanna.

### Cloc

Is cloc aonfheiceach í `MockClock` nach léann am an chórais oibriúcháin.

- `new`: fanann ag an am nialas.
- `now_ns` / `tick_cnt`: líon nanaiméad reatha agus líon na gcéimeanna a d'fheidhmiú.
- `advance` / `advance_ns`: aistrigh de réir earráid ama nó líon nanaiméad, suimiú le saturach.
- `step_tick`: aistrigh an líon nanaiméad a thugtar agus cuir ceimhne amháin leis an líon céimeanna.
- `Clock::now_ns`: ainm céanna leis an modh inbhraite, aigheann an léite céanna.

### Córas comhaid

Is tairseach amháin sa chuimhne í `MockFs` taobh thiar de `FsDriver`: is é `/` an comhordanach fréamh, roinntear cosáin de réir `/` agus `\` agus díghníomhachtú `.` agus `..`, tugtar láimhse amháin do gach comhad oscailte, aicheadh liosta chomhordanach de réir ainm. Is láimhse uimhrithe é `MockFile`, a athraíonn `Debug`.

- Ag an oscailt, seiceáiltear `direct`, `create`, `create_new` agus `truncate`; caithfidh an bealach tuismitheach a bheith ina fhilleadh. Nuair a bhuaitear ar ainm atá in úsáid cheana (lena n-áirítear naisc shimplíneacha crochta) le cruthú eisiach, fheictear `AlreadyExists` ar ais, agus ní leanfar naisc ag an gcodán deireanach.
- Le hoscailt cur-leis amháin, faightear cead scríbhneoireachta; scríobhtar i gcónaí ag deireadh an chomhaid. I gcás comhad nua, úsáidtear na bithe ceadaithe a chuir an glaoiche isteach; ní chuirtear umask an óstáin i bhfeidhm, agus ní athraítear ceadanna atá ann cheana nuair a osclaítear arís.
- Seiceáiltear ceadanna do léamh agus do scríobh de réir an mhodh a bhí in éaga ag an oscailt; scríobhtar cur-leis ag deireadh an chomhaid; má dhéantar scríobh nach nialasach, leathnaítear an comhad le nialas; má dhéantar scríobh nialasach, fheictear nialas ar ais agus ní athraítear an fhad ná an stampáil ama; ní dhéanann `file_alloc` ach cumas a choinneáil; athraíonn `file_set_len` an fhad; diúltaítear do fhaid a sháraíonn an spás seolta, agus má theipeann ar an gcoinneáil, fheictear easnamh ar fhíomhar ar ais.
- Coinníonn na láimhseálacha bunúsacha cláraithe an modh oscailte agus an inode mar a bhí siad beo ag an gcéad chláráil; is féidir iad a thógáil thar a gcéile uair amháin amháin, agus scaoileann an dúnadh tar éis an tógáil an tagairt bhunaidh.
- Cuimsíonn oibríochtaí comhordanach cruthú, cruthú uathathcháineach, scrios comhad, scrios comhordanach folamh, athainmniú, comhordanach comhordanach agus liostáil; ní féidir an comhordanach fréamh a scrios nó a athainmniú, ní féidir le hathainmniú an comhordanach a bhog isteach ina chrios féin.
- Nach cosán bailí UTF-8, aschreapadh raon sa spás seice, comhordanach neamhfolamh srl. — gach ceann máipítear chuig `io::ErrorKind` comhfhreagrach.

Is é `MockFile` an cineál comhcheangailte `File` ag `FsDriver`, agus áirítear ar a mhodhanna `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, chomh maith le `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Léann `send_file_raw` i `SendFileDriver` earrán shonraithe ó chomhad simplithe agus scríobhann sé ar fhoirtream sreabha, aigheann líon na mbáith a chuirfear.

### Púic uaillte agus soicéid

Cruthaítear `MockBufPool` de `NetDriver::buf_pool_new`, coimeádann sé líon seasmhach blocanna nialaithe.

- `total_cap` / `buf_len` / `free_cnt`: líon iomlán blocanna, líon báith in aghaidh an bhlóic agus líon saor reatha.
- Tuairiscítear `ENOBUFS` má theipeann ar bhloc a fháil, agus téann díomhaoiniú insteallta chuig an earráid chéanna freisin; roinneann `buf_acquire` agus gach cosán glactha bainistithe an comhaireamh instéallta céanna, mar sin tá díomhaoiniú linne i nglacadh pacáistí UDP bainistithe le feiceáil sa mock chomh maith.
- Is bloc uaillte é `MockManagedBuf`: aigheann `as_slice` réamhghhiall nialaithe, aigheann `cap` suime iomlán an bhlóic, a athraíonn `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` agus `SetLen`; nuair a dhíghníomhachtú, aigheann an bloic ar ais don phuic.

Is hanla soicéid atá cláraithe leis an tiománaí é `MockSock`. Is hanla é `MockUnboundSock` a osclaíonn an tiománaí ach nár tugadh don lúb imeachtaí go fóil; seiceálann `sock_adopt` an tiománaí agus an snáithe úinéireachta, agus tuairiscítear `Unsupported` do hanlaí coimhthíocha; nuair a dhíothaítear hanla a glactar leis ach nach n-uchtaítear, cibé ar an snáithe seo nó ar snáithe eile, scríobhtar uimhir an chríochphointe chuig ciú scaoilte comhroinnte an tiománaí, agus scaoileann an tiománaí é ag an gcéad chéim eile, rud a chomhlíonann conartha `Send` agus úinéireachta líneach `UnboundSock`.

Áirítear modhanna `NetDriver`: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` agus `sock_close`; aigheann an dá mhodh a ghlacann soicéid ón leabharlann chaighdeánach `Unsupported`.

Clúdaíonn `TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`; déanann `tcp_connect_with` nascadh ar dtús agus ansin seolann sé an bhufair. I gcás nasc a ghlactar le héisteacht uilechomharba, úsáidtear spriocghluaiseacht an ghlaithe mar sheoladh áitiúil; má thiteann na portanna sealadacha in ídithe, fheictear `AddrInUse` ar an nascadh. Má dhéantar glacadh ar shocaid srutha ar nach raibh glaoichte `listen`, críochnófar é le `InvalidInput`.

Clúdaíonn `UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` agus `udp_send_gso`, chomh maith le `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` agus `try_send_gso` neamh-bhlocálacha. Comhroinneann `udp_recv_meta_from` agus an mbealach toirte an mhetashonraí céanna: ní sháraíonn `len` acmhainn an bhufair glactha, comharthaíonn `truncated` gur gearradh an paca sonraí, agus coinnítear méid na sraitheanna agus bits ECN mar atá; faigheann `udp_recv_managed_from` réamhshocraithe bloic trí `buf_acquire`, agus comhroinneann sé an t-íoschur isteach éinighthe le bloic riartha eile. Is é 1472 baitéan an t-íosmhéid roinnte réamhshocraithe, agus leithdháiltear portanna sealadacha na bpacaithe ó 50000 ar aghaidh; nuair a ídíonn siad, tuairiscítear `AddrInUse` ag an gceangal.

Cuimsíonn `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`; aicheadh liosta éisteachta cosán go gceanglaítear cosán amháin uair amháin; úsáidtear seice neamhshonraithe don seice áitiúil.

### Leathnú Samhlaíochta Chaos

- `ExtChaosCfg` agus `ExtChaosStat`: ionstráil fhilltigh éisteachta eite (`watch_overflow_pct`), tréimhsí ordnóireachta (`watch_reorder_pct`), coinbhliúchadha claonacha báite (`lock_conflict_pct`), teorainn ceithre sábhálaithe UDS (`handle_quota_cap`) agus gearradh comhaid rialaithe (`cmsg_trunc_pct`).
- Clúdach conradh: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inód, naisc chrua, naisc bhoga, claonacha raon, tarchomharthaí agus léamh/scribhníocht veicteireach), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` agus `TtyDriver`, gach ceann acu ar veicre aschór gan ghlaocha córais agus oiriúnaithe do cheachtanna géireacha Miri.
- Láimhseálaithe comhfhreagracha: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; tugann `MockDriver::proc_record` ar ais `MockSpawnRecord` don pid sin, agus taifeadann sé an clár, na paraiméadair, an timpeallacht, an fillteán oibre, na láimhseálaithe a tionscnaíodh, na comharthaí a seoladh agus an staid fionraí.

## Mionsonraí an mheastóireachta ar fheidhmíocht

${ ./bench/detail.md }
