# hio_mock

hio-ի դետերմինիստիկ քաոսային ցածր-շերտը, որը մեկ ցուցիքի իրադարձային ցիկլի համար ապահովում է վերադարձելի դեֆեկտի ներդնում, մաքուր հիշողության ֆայլային համակարգ ու ցանց, ինչպես նաև ձեռքով առաջադանձվող ժամացույց։ Այն ավարտող գործողությունների ուղարկումը, ավարտը, առաքումը ու կոլեկտորը նույն փորձարկման ցիկլում է կենտրոնացնում, թույլ տալով zero-copy, զեղծարկի վարձակալություն ու էջի կոլեկտոր հատկանիշները առանց իրական փորձի կրկին ու կրկին ստուգել։

## Կատարման գնահատում

${ ./bench.md }

## Հիմնական առանձնահատկություններ

- Եզակիրական սխալների ներդրում. բոլոր գործողությունները դասավորվում են նույն թելի հաղորդչի մեջ, սերմի հիման վրա ներդրվում են՝ անկարգավոր ավարտներ, կարճ փոխանցումներ, վարձված բուֆերի չափազանց մատակարարում և ուշացված ավարտներ։
- Էջավոր լոկների աղյուսակ. `PagedSlab`-ը 4KB էջում տեղաբաշխում է 64 ամուր լոկ, իսկ լիովին դատարկ էջերը մաքրվում են պարբերական կամ ձեռքով վերաշահման ժամանակ՝ էքսպոնենցիալ շարժական միջինի վալեվսի հիման վրա։ Վերաշահումը բարձրացնում է `gen_floor`-ը, և ուշացված ավարտները չեն հանդիպում վերաօգտագործվող լոկերի։
- Երկշաղակա zero-copy՝ `tcp_send_zc` նախ ստանում է `MORE` կցված ավարտ, զեղծարկը դեռ փորձի ձեռքում է, ապա `NOTIF` զարկում է խնդիրը ու նույն բլոկը վերադարձնում է։ Խնդիրը հայտնվելիս `hio_slab::RawGuard` տոկենը սեփականությունը թողնում է ճարմակում, ծանուցումը հասնելուց հետո է ազատվում։
- Ունակությունների համաձայնեցում՝ `cap()` միայն իրական իմպլեմենտացիայի ունակություններն է հայտարարում, հիշողության ցանցը չունի փորձի TLS նկարագրիչ, հետևաբար `ktls` կեղծ է։
- Մաքուր հիշողության հետին շերտ․ `MockFs`-ը պահպանում է դիրեկտորիաների ծառն ու ֆայլերի բովանդակությունը, իսկ `MockNet`-ը բայթերի օղակով կապում է հոսքերի ծայրակետերը․ դատարկները աջակցում են խմբային ուղարկմանն ու ստացմանը, հատվածավորված բեռնաթափմանը, կապված ուղարկմանն ու ստացմանը (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL-ին և արտահայտված խճողման ծանուցման բիթին։
- Հիշողության վիճակի նշանի ներարկում՝ `SignalState`-ը սլոտների ազատ ցուցակով պահում է `MockSignal`-ի դիտարկումը, `inject_signal`-ը և `inject_signal_err`-ը նշանային բիթային քարտեզի հիման վրա թեղում են փոխանցումը և գործադրման խոչընդոտները, անընդհատ `await`-երի միջև իրադարձությունները չեն կորչում, սիստեմային կանչերի և ատոմային հրամանների կարիք չկա։
- Ձեռքով ժամացույց. `MockClock`-ը չի կարդում օպերացիոն համակարգի ժամանակը, թեստային ցիկլը քայլ առ քայլ առաջ է շարժում, հաղորդիչը յուրաքանչյուր քայլում ֆիքսված մեկ միլիվայրկյան առաջ է շարժվում։
- Սերմի վերաձևավորելիություն. նույն `ChaosCfg` սերմը տվում է նույն սխալների հաջորդականությունը, հաշվիչները և լոկ-էջերի փոփոխությունները հնարավոր է համեմատել յուրաքանչյուր անգամ։

## Ֆայլերի դասավորություն

| Ֆայլ                     | Պարապում                                                                                                            |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Մոդուլների էքսպորտ, բաց ինտերֆեյսները բոլորը ներմուծվում են փաթեթի արմատից։                                         |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` ու պատահական հոսք։                              |
| `src/clock.rs`           | `MockClock`-ը և մեկ միլիվայրկյանի նանովայրկյանների հաստատունը։                                                      |
| `src/wake.rs`            | `MockWake`, թելային տեղային արթնացման գրանցում և հաղորդչի համարը։                                                   |
| `src/signal.rs`          | `SignalState`, `MockSignal` և նշանային սլոտների ազատ ցուցակ։                                |
| `src/topo.rs`            | `MockTopo`-ն և ձևաձևված 12 պրոցեսորների դասավորությունը։                                                            |
| `src/fs/`                | `MockFs`-ի՝ մաքուր հիշողության դիրեկտորիաների ծառն ու `MockFile` հանդերձանքները։                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver`-ի և `FsBulkDirDriver`-ի հիշողային իրականացումները։                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` և `MockUnboundSock`։                                         |
| `src/net_ext.rs`         | `NetExtDriver`-ի կարգավորումը, խուզարկումը և հեշավորված դատարկները։                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`-ի, `ShmDriver`-ի և `TtyDriver`-ի մոդելավորումները, ինչպես նաև `MockSpawnRecord` / `MockShm` / `MockRawGuard`-ը։ |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`-ի, `WatchDriver`-ի և `UdsHandlePassDriver`-ի մոդելավորումները։ |
| `src/ext.rs`             | `ExtChaosCfg`-ը, `ExtChaosStat`-ը և ընդլայնված խափանումների ներարկման հաշվիչները։                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, գործողության հերթաթուղթ ու տարատեսակ ասինքրոն խնդիրներ։                        |
| `examples/mock_chaos.rs` | Վերջնական ցուցադրություն. թոպոլոգիա, զրո-սաթիտ, չեղարկում, ֆայլեր, վարձված բուֆերներ, էջերի վերաշահում և ժամացույց։ |

## Օգտագործում և ինտերֆեյս

```rust
//! Մեկ ինտերդինիսային թելի վրա դետերմինիստիկ քաոսային ցածր-շերտը ղեկավարելու՝ հայտնաբերելով իմիտացիոն տոպոլոգիան, օգտագործելով երկշաղակա zero-copy ուղարկում,
//! փորձի ձեռքում զեղծարկը պահելիս future-ը առաքելով, իմիտացիոն ֆայլը հոսքային ձևով ուղարկելով իմիտացիոն սոքետ,
//! հսկված ընդունման զեղծարկ վարձելով ու 4KB ճարմակ էջերը կոտրելով։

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

/// Վերադարձելի դեֆեկտային հոսքի սերմ։
const SEED: u64 = 0x5eed_cafe;
/// Zero-copy ցուցադրության բեռ։
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Իմիտացիոն ֆայլ գրելու բեռ։
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Հսկված ընդունում ուղարկելու բեռ։
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Մի իմիտացիոն միլիվայրկյանի նանովայրկյանների թիվը։
const NS_PER_MS: u64 = 1_000_000;
/// Էջի կոտրման ցուցադրության մեջ ուղարկված ճարմակների թիվը, գերազանցելով երկու 4KB էջ։
const BURST_CNT: usize = 130;

/// Կիրառական քայլերի միջև `fut`-ը շեղում է մինչև ավարտ։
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

/// Ցույց է տալիս 12 CPU, երկու հանգույցի տոպոլոգիան ու մեկ ցուցիքի տեղադրում։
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

/// Կատարում է երկշաղակա zero-copy ուղարկում ու նույն զեղծարկը վերադարձնում է։
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Առաջին փուլ՝ փորձը փոխանցում է `MORE` ու պահում զեղծարկը։
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Երկրորդ փուլ՝ `NOTIF` զարկում է future-ը ու նույն զեղծարկը վերադարձնում է։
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

/// Փորձի ձեռքում զեղծարկը պահելիս zero-copy future-ը հայտնում է։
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

  // Future-ն արդեն չկայացել է, բայց ճարմակը դեռ զեղծարկը պահում է։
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

/// Իմիտացիոն ֆայլ գրել, տարածք ապահովել ու այն հոսքային ձևով ուղարկել իմիտացիոն սոքետ։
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

/// Հսկված ընդունման զեղծարկ վարձել ու ներդրված էպուշտումը ընդունել։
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

/// Որոշ ճարմակ էջեր լցնել, ապա ազատ էջերը վերադարձնել բաշխիչ։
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
  // Դիմադիր էջի ուշ ավարտի հասնելը ու հայտնվելը սպասում։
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

/// Երկու ժամացույց կարդալ ու ձեռքով փորձի ժամանակը առաջադանձվել։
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

/// Ցույց տալ քաոսային շարժիչի կուտակած հաշվիչները։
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

Ամբողջական գործարկելի ցուցադրությունը տես [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)։

## Ինտերֆեյս

### Հաղորդիչ և պլատֆորմ

`MockPlatform`-ը իրականացնում է `Platform`-ը. `probe_topo`-ն վերադարձնում է `MockTopo`, `new_driver`-ը վերադարձնում է հաղորդիչը և արթնացման ձեռքը։ Առնչական տեսակները `Topo`, `Wake` և `Driver`-ը համապատասխանաբար `MockTopo`, `MockWake` և `MockDriver`-ն են։

`MockDriver`-ը պահպանում է ամբողջ թեստային ցիկլի վիճակը և կարող է օգտագործվել միայն այն թելում, որտեղ այն ստեղծվել է։

- `new` / `with_chaos`․ `DriverCfg`-ի համաձայն ստեղծում է հանգիստ դրայվեր՝ կամ՝ ակնհայտ քաոսային կարգավորումներով․ երկուսն էլ վերադարձնում են `Rc<Self>` և `MockWake`։ Անվավեր `DriverCfg`-ի երկրաչափությունը մերժվում է `InvalidInput`-ով դեռևս որևէ դրայվերի վիճակ գրանցելուց առաջ։
- `tick`. Ժամանակավոր շարքը միավորում է ամուր ցուցակի և քայլ առաջ է շարժվում, վերադարձնում է այս քայլում ավարտված գործողությունների քանակը։
- `advance_clock` / `now_ns`. Ժամացույցի ձեռքով առաջ շարժում կամ սիմուլյացիոն ժամանակի կարդում։
- `chaos_stat`. Հաշվիչների նկարահանված վիճակի ստացում։
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`. Ամուր լոկերի թիվ, 4KB էջերի թիվ, սերնդի սկզբնական մակարդակ և կուտակված վերաշահված էջերի թիվ։
- `raw_wait_slot_cnt`․ պատրաստության սպասման սլոտների սկզբնական քանակը․ զրոն նշանակում է, որ սլոտների արտահոսք չկա։
- `tcp_pair` / `uds_pair`. Մի զույգ միացված հոսքային վերջիակների ստեղծում։
- `set_direct_io`՝ ընտրել, արդյոք ընդունել զեղծարկից զրկված բացում։
- `take_wake_cnt` / `take_wake_record`. Տեղային արթնացման գրառումը կարդում և զրոյացնում է։ Երկրորդը միաժամանակ վերադարձնում է վերջին անգամ իրավատեր թելում `wake_from_core`-ի միջոցով գրանցված աղբյուրի միջուկը։
- `Clock`-ի իրականացում. `now_ns`-ը փոխանցվում է սիմուլյացիոն ժամացույցին։
- `IoDriver`-ի իմպլեմենտացիա՝ `flush_submit` փոխադրում է անցնելի հերթաթուղթը, `submit_wait` միայն մեկ վիրտուալ քայլ է առաջադանձվում ու անտեսում `timeout`-ը, `reclaim_idle` անմիջապես կոլեկտորում է ազատ էջերը, `local_wake` վերադարձնում է այս ցիկլին ուղղված զարկման ձեռոց։ Mock-ը իրական թել քաշում չունի՝ ցանցային ու ֆայլային վիճակը պատկանում է տեր թելին, երկու քայլերի միջև գործողությունը ավարտող արտաքին աղբյուր չկա։ Արտաքին զարկումը միայն `unpark` արձակում է տեր թելը, իրական park-ով է նկատելի։ Իրական ամրացումը նաև պատճառ կլինի դետերմինիստիկությանը ու Miri-ի ստուգումը անհնար կնպաստի, հետևաբար սպասման իմաստը կիրառողին շեղել ավարտ ու կրկին առաջադանձվել, չի կարող իմանալ փորձի `submit_wait`-ի ամրացման իմաստով։
- Նույնպես իրականացնում է `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` և `FsDriver`՝ ֆայլերի և զոկետների հարցումները միավորելով նույն ամուր ցուցակի մեջ։

### Խաոսային վարույթ և հաշվիչներ

`ChaosCfg`-ը նկարագրում է սխալների հաճախությունը, տոկոսային դաշաթները `with_*` մեթոդներով կարգավորելիս սահմանափակվում են 100-ով։

- `seed`. Վերաձևավորելի պատահական հոսքի սերմ։
- `reorder_pct`. Անկարգավոր ավարտների տոկոսը։
- `short_io_pct`. Կարճված փոխանցումների տոկոսը։
- `short_max_len`. Կարճ փոխանցման առավելագույն բայթերի թիվը։
- `enobufs_pct`. Վարձված բուֆերի հատկացման անհաջողության տոկոսը։
- `zc_notif_delay_max`՝ զրոյական պատճենման ծանուցումից առաջ առավելագույն ուշացման ժամանակամիավորների քանակը, տեսակը երաշխավորում է ոչ զրոյական արժեք։
- `stale_cqe_pct`. Ուշացված ավարտներ թողնելու տոկոսը։
- `reclaim_every_tick`. Յուրաքանչյուր քայլից ինչքան է հետո անգործ էջերը վերաշահվում, զրոն նշանակում է դադարեցված։
- `new`. Հանգստյան վարույթ, սխալներ չեն ներդրվում. `Default`-ը հավասար է `new(0)`-ի։
- `stress`. Բարձր ինտենսիվության վարույթ. անկարգավոր 40%, կարճ փոխանցում 35%, կարճ փոխանցման սահման 64 բայթ, մատակարարման անհաջողություն 15%, ծանուցման ուշացում 3 քայլ, ուշացված 30%, յուրաքանչյուր 16 քայլում վերաշահում։
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`. Յուրաքանչյուր դաշաթը հաջորդապես փոխարինվում է համապատասխան դաշաթին։

`ChaosStat` պահպանում է հաշվիչներ՝ `submit_cnt` ուղարկումների թիվ, `complete_cnt` ավարտների թիվ, `reorder_cnt` անկանոնության թիվ, `short_io_cnt` կարճ տրանսպորտների թիվ, `enobufs_cnt` էպուշտումների թիվ (պուլի էպուշտումն ու ներդրված էպուշտումը հաշվվում են), `zc_more_cnt` `MORE` կցված առաջին ավարտների թիվ, `zc_notif_cnt` ծանուցման ավարտների թիվ, `cancel_cnt` անցնող խնդիրների հայտնման թիվ, `orphan_drop_cnt` ազատված անապտուկ ճարմակների թիվ (ավարտի ժամանակ ազատված անապտուկ ճարմակներն ու ցանկացած թելի քայքայման ժամանակ ազատված անվարձված վերջնակետերը հաշվվում են), `stale_cqe_injected_cnt` ներդրված ուշ ավարտների թիվ, `stale_cqe_ignored_cnt` հայտնված ուշ ավարտների թիվ, `reclaim_page_cnt` կոլեկտորված էջերի թիվ։

`is_enobufs` որոշում է, արդյոք սխալը ներդրված էպուշտում է՝ դասակարգված `OutOfMemory`, ինչպես և համակարգային կոդը հավասար է ներդրման նշանի `105`։ Սխալի արժեքը արտակարգ բաշխում չունի, պուլի էպուշտումն ու ներդրված էպուշտումը վերադարձնում են նույն սխալը։

### Թոպոլոգիա

`MockTopo`-ն սիմուլյացիա է կատարում 2 NUMA (ոչ-համաձայնեցված հիշողության մատուցման) հանգույցի համար, յուրաքանչյուր հանգույցը ունի 2 տպագրական և 2 արդյունավետության միջուկ, յուրաքանչյուր տպագրական միջուկը ունի 2 հիպերթրեդային եղբայր, ընդհանուր՝ 12 լոգիկական պրոցեսոր։

- `new` / `with_cpu_li` / `Default`. Տեղեկատվական դասավորության կառուցում, կամ կանչողի առաջարկած պրոցեսորների ցուցակի հիման վրա կառուցում։
- `reset_pin`. Ստեղծվող թելի միջուկի կապի գրառման ջնջում։
- `Topology`. `probe`-ը վերադարձնում է ձևաձևված դասավորություն, `allowed_cpu_li`-ը տալիս է պրոցեսորների ցուցակը, `pin_current`-ը գրանցում է ընթացիկ պրոցեսորը, `pin_verify`-ը ստուգում է գրառումը։

### Արթնացում

`MockWake`-ը թելերի միջև արթնացման ձեռք է, իրականացնում է `RemoteWake`-ը։

- `wake` / `wake_from_core`. Իրավատեր թելում հաշվիչը ավելացվում է, `wake_from_core`-ը նաև գրանցում է աղբյուրի միջուկը։ Որոնյա թելում երկուսն էլ միայն `Thread::unpark` են կանչում, գրառաման աղյուսակը չեն փոխում։
- Հաղորդիչի քանդումից հետո ժամանող արթնացումները գրառաման մուտքը չեն վերակառուցում, թելային տեղային գրառաման աղյուսակը չի կուտակվում։
- `MockDriver::take_wake_record`-ը հաշվիչը և վերջին աղբյուրի միջուկը կարդում և զրոյացնում է. `take_wake_cnt`-ը միայն հաշվիչն է վերադարձնում, համապատասխան գրառումը նույնպես զրոյացնում է։

### Ժամացույց

`MockClock`-ը մոնոտոն ժամացույց է, որը չի կարդում օպերացիոն համակարգի ժամանակը։

- `new`. Նստված զրոյական պահին։
- `now_ns` / `tick_cnt`. Ընթացիկ նանովայրկյանների քանակը և կատարված քայլերի թիվը։
- `advance` / `advance_ns`. Ժամանակային միջամուցիկի կամ նանովայրկյանների թվի հիման վրա առաջ շարժում, լարումով գումարում։
- `step_tick`. Պարապված նանովայրկյանների թվով առաջ շարժում և քայլերի թվին մեկի ավելացում։
- `Clock::now_ns`. Իմաստական մեթոդի հետ նույնանուն, փոխանցվում է նույն կարդման։

### Ֆայլերի համակարգ

`MockFs`-ը `FsDriver`-ի հետևապահ թելային իրականացումն է. արմատային ֆոլդերը `/` է, ճանապարհները կտրվում են `/`-ով և `\`-ով, ապա `.` և `..`-ը վերացվում են, յուրաքանչյուր բացված ֆայլը համապատասխանում է մեկ ձեռքի, ֆոլդերների ցուցակը դասավորվում է անունով։ `MockFile`-ը համարակալված ձեռք է, իրականացնում է `Debug`-ը։

- Բացելիս ստուգվում են `direct`-ը, `create`-ը, `create_new`-ը և `truncate`-ը․ ծնողական ուղին պետք է լինի պատկերակ, իսկ բացառիկ ստեղծման դեպքում արդեն զբաղեցված անվան (ներառյալ կախված սիմվոլային հղումների) հանդիպելիս վերադարձվում է `AlreadyExists`-ը, և վերջին հատվածի հղումները չեն հետևվում։
- Միայն հավելումով բացելիս ձեռք է բերվում գրելու իրավունք, իսկ գրումը միշտ տեղի է ունենում ֆայլի վերջում․ նոր ֆայլերի համար օգտագործվում են կանչող կողմի ներկայացրած իրավունքների բիթերը, և հյուրընկալող համակարգի umask-ը չի կիրառվում․ վերաբացումը չի փոխում առկա իրավունքները։
- Կարդալու և գրելու իրավունքները ստուգվում են բացման ժամանակ որոշված ռեժիմով․ հավելումով գրումը տեղի է ունենում ֆայլի վերջում․ ոչ դատարկ գրումը զրոյով ընդլայնում է ֆայլը․ դատարկ գրումը վերադարձնում է զրո, իսկ երկարությունն ու ժամանակի կնիքը չեն փոխվում․ `file_alloc`-ը միայն պահուստում է տարածք․ `file_set_len`-ը փոխում է երկարությունը․ հասցեների տիրույթից դուրս երկարությունները մերժվում են, իսկ պահուստման ձախողման դեպքում վերադարձվում է հիշողության պակաս։
- Գրանցված սկզբնական դեսկրիպտորները պահպանում են գրանցման ժամանակի բացման ռեժիմն ու inode-ի գոյությունը, կարող են ստանձնվել միայն մեկ անգամ, իսկ ստանձնումից հետո փակումը ազատում է նախկին հղումը։
- Ֆոլդերների գործողությունները ընդգրկում են՝ ստեղծում, ռեկուրսիվ ստեղծում, ֆայլի ջնջում, դատարկ ֆոլդերի ջնջում, վերանույնացում, ֆոլդերի ճկման համաժամանկացում և համարում. արմատային ֆոլդերը չի կարելի ջնջել կամ վերանույնացնել, վերանույնացումը չի կարող ֆոլդեր տեղափոխել իրեն իսկ պատվիրապետող ենթածառ։
- Ճանապարհը օրինական UTF-8 չլինելը, միջակայքի հեռավոր դուրս գալը հասցեային տարածությունից, ֆոլդերի անդառնալի լինելը՝ արտացոլվում են համապատասխան `io::ErrorKind`-ի վրա։

`FsDriver`-ի ֆունկցիոնալ տիպը `File`-ը `MockFile` է, մեթոդներն են `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ինչպես նաև `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`։

`SendFileDriver`-ի `send_file_raw`-ը սիմուլյացիոն ֆայլից կարդում է նշված միջակայքը և գրում է հոսքային վերջիակի, վերադարձնում է իրական բայթերի թիվը։

### Բուֆերային պուլ և զոկետներ

`MockBufPool`-ը ստեղծվում է `NetDriver::buf_pool_new`-ի միջոցով և պահպանում է ֆիքսված թվով զրոյապատված բլոկներ։

- `total_cap` / `buf_len` / `free_cnt`. Բլոկների ընդհանուր թիվ, յուրաքանչյուր բլոկի բայթերի թիվ և ընթացիկ ազատ բլոկների թիվ։
- Պաշարպետի ստացման ձախողումը `ENOBUFS` է հաշվում, ներդրված էպուշտումն էլ նույն սխալով է ձգտում։ `buf_acquire`-ն ու յուրաքանչյուր հսկված ընդունման ուղի նույն ներդրման հաշվիչն են բաժանում, հետևաբար UDP հսկված ընդունման պուլի էպուշտումը mock-ում նույնպես նկատելի է։
- `MockManagedBuf`-ը վարձված բլոկն է. `as_slice`-ը տալիս է ինիցիալիզացված նախգոտքը, `cap`-ը՝ ամբողջ բլոկի տարողությունը, իրականացնում է `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` և `SetLen`-ը. փոխարինման ժամանակ բլոկը վերադարձվում է պուլին։

`MockSock`-ը փորձին գրանցված սոքետ ձեռոց է։ `MockUnboundSock`-ը փորձի բացած, բայց դեռ իրադարձային ցիկլ չհանձնած ձեռոց է։ `sock_adopt` ստուգում է փորձն ու տեր թելը, օտար ձեռոցը `Unsupported` է հաշվում։ Ստացված, բայց անվարձված ձեռոցը, արդյոք այս թելում թե այլ թելում քայքայվում է, վերջնակետի համարը փորձի ընդհանուր ազատման հերթաթուղթ է գրում, փորձը հաջորդ քայլում ազատում է, համապատասխան `UnboundSock`-ի `Send` ու գծային սեփականության պայմանավորվածությանը։

`NetDriver`-ի մեթոդներն են՝ `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` և `sock_close`. Ստանդարտ գրադարանի զոկետից ընդունելու երկու մեթոդները վերադարձնում են `Unsupported`։

`TcpDriver`-ը ծածկում է `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` և `tcp_shutdown`․ `tcp_connect_with`-ը նախ կապվում է, ապա ուղարկում բուֆերը։ Ուայլդքարդային լսումից ընդունված կապերի տեղային հասցեն որպես հաճախորդի կանչի թիրախն է օգտագործվում, իսկ ժամանակավոր պորտերի սպառման դեպքում կապումը հաղորդում է `AddrInUse`։ Առանց `listen` կանչված հոսքային սոկետի վրա accept-ը ավարտվում է `InvalidInput`-ով։

`UdpDriver`-ը ծածկում է `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` և `udp_send_gso`, ինչպես նաև ոչարգելիչ `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` և `try_send_gso`։ `udp_recv_meta_from`-ը և զանգվածային ուղին հաղորդում են նույն մետաՏվաքանակը՝ `len`-ը չի գերազանցում ընդունման զանգվածի արժանաչափայինությունը, `truncated`-ը նշում է, որ վահանագիրը կարճվել է, հատվածի չափը և ECN բիթերը պահպանվում են առանց փոփոխության, լռիվ նախազգուշացված `udp_recv_managed_from`-ը `buf_acquire`-ի միջոցով ձեռք է բերում բլոկ և այլ ղեկավարվող բլոկ-ձեռքբերումների հետ ընդհանուր սպառման ներգցում ունի։ Լռիվ հատվածային բեռը 1472 բայթ է, վահանագրի ժամանակավոր նույնականները հատկացվում են 50000-ից սկսած, սպառման դեպքում կապելը հանդիպում է `AddrInUse`։

`UdsDriver`-ը ընդգրկում է `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` և `uds_shutdown`. Ճանապարհի վերահսկման աղյուսակը երաշխավորում է, որ նույն ճանապարհը կարող է կապվել միայն մեկ անգամ, տեղային հասցեն ներկայացված է որպես անորոշ չլինած հասցե։

### Տարածված խաոսային սիմուլյացիա

- `ExtChaosCfg` և `ExtChaosStat`՝ համապատասխանաբար ներարկում են դիրեկտորիայի վաբչի օվերֆլոու (`watch_overflow_pct`), խառնաշփոթ (`watch_reorder_pct`), բայթային փականոցի հակասություն (`lock_conflict_pct`), UDS համատարածի քուոտային սահման (`handle_quota_cap`) և կառավարման հաղորդագրության կտրտում (`cmsg_trunc_pct`)։
- Ծածկույթի պայմանավորվածություն՝ `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ամուր հղում, փուշ հղում, միջակայքային փականոց, ժամանակային կնիք և վեկտորային կարդել-գրել), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` և `TtyDriver`՝ բոլորը պահպանում են մեկ միների առանց սիստեմային կանչերի և համապատասխանում են Miri-ի խիստ ստուգումներին։
- Համապատասխան ձեռոցիք՝ `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`։ `MockDriver::proc_record`-ը վերադարձնում է տվյալ pid-ի `MockSpawnRecord`-ը, որը գրանցում է ծրագիրը, պարամետրերը, միջավայրը, աշխատանքային թղթապանակը, ժառանգված ձեռոցիքը, արդեն մատուցված ազդանշանները և կասեցված վիճակը։

## Կատարման գնահատման մանրամասնություններ

${ ./bench/detail.md }
