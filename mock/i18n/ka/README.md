# hio_mock

hio-ს დეტერმინანტული ქაოსური უკანა კვალობა, რომელიც ერთკერადაპირულ ღონისძიების ბეზერგას აძლევს განმარტავად გამეორებად შეცდომის ინჰექციას, სუფთა მეხსიერის ფაილების სისტემასა და ქსელს, ასევე ხელით წინ წანაცვლებულ საათს. იგი დასრულების ტიპის ოპერაციების წარდგენას, დასრულებას, გაუქმებასა და დაბრუნებას ერთსა და იმავე ტესტის ბეზერგაში ატეხავს, რაც ნულოვანი კოპირების, ბუფერის გაყივისა და გვერდის დაბრუნების გზებს საშუალებას აძლევს, რომ რეალური ბირთვების გარეშე განმეორებითად შევამოწმოთ.

## პერფორმანსის შეფასება

${ ./bench.md }

## ძირითადი მახასიათებლები

- ერთბირთვიანი ხარვეზების ინექცია: ყველა ოპერაცია რიგდება ერთი და იმავე ნაკადის დრაივერზე; თესლის მიხედვით ინექცირდება არეული დასრულებები, მოკლე გადაცემები, მართული ბუფერის ამოწურვა და დაგვიანებული დასრულებები.
- გვერდებიანი სლოტების ცხრილი: `PagedSlab` 4KB-იან გვერდებში იტევს 64 მიმდინარე სლოტს; სრულიად ცარიელი გვერდები პერიოდული ან ხელით რეკლემაციისას თავისუფლდება ექსპონენციური მოძრავი საშუალოს წყლის ნიშნის მიხედვით; რეკლემაცია ზრდის `gen_floor`-ს და დაგვიანებული დასრულებები ხელახლა გამოყენებულ სლოტებს ვერ მოხვდებიან.
- ორფაზიანი ნულოვანი კოპირება: `tcp_send_zc` ჯერ იღებს `MORE`-ით დასრულებას, ბუფერი კვლავ ბირთვითაა დაკავებული, შემდეგ კი `NOTIF` იღვიძებს ამოცანას და აბრუნებს იმავე ბლოკს; ამოცანის გასროლისას `hio_slab::RawGuard` ტოკენი მფლობელობას სლოტში დატოვებს და მხოლოდ შეტყობინების მისვლასთან ერთად დაიწესება.
- შესაძლებლობების შეხამება: `cap()` მხოლოდ რეალური განხორციელების შესაძლებლობებს აცხადებს, მეხსიერის ქსელში ბირთვული TLS დესკრიპტორი არ არსებობს, შესაბამისად `ktls` მცდარია.
- მხოლოდ მეხსიერებაში მოქმედი ბექენდი: `MockFs` ინახავს კატალოგების ხესა და ფაილების შინაარსს, `MockNet` ბაიტების მრგვალ ბუფერს იყენებს ნაკადის წერტილების შესაკავშირებლად; პაკეტების გადაცემა მხარს უჭერს მასობრივ მიღება-გაგზავნას, ფრაგმენტების განტვირთვას, დაკავშირებული კავშირებით მიღება-გაგზავნას (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL-სა და კონგესტიის მკაფიო შეტყობინების ბიტებს。
- მემორიული სიგნალების შეყვანა: `SignalState` იყენებს სლოტების სათავსო სიას `MockSignal` მონიტორინგის შესანარჩუნებლად, `inject_signal` და `inject_signal_err` კი სიგნალის ბიტმაპის ლატჩების მიხედვით ახორციელებენ გადაცემასა და ხარვეზს, თანმიმდევრულ `await`-ებს შორის მოვლენები არ იკარგება, რაც არ საჭიროებს სისტმაურ ზარებსა და ატომურ ინსტრუმენტებს.
- ხელით მართული საათი: `MockClock` არ კითხულობს ოპერაციული სისტემის დროს; ტესტის ციკლი მას ნაბიჯ-ნაბიჯ წინსწევს, ხოლო დრაივერი ყოველ ნაბიჯზე ფიქსირებულად ერთი მილიწამით წინ მიიწევს.
- თესლის განმეორებადობა: ერთი და იმავე `ChaosCfg` თესლი წარმოქმნის ხარვეზების ერთსა და იმავე მიმდევრობას; მრიცხველებისა და სლოტის გვერდების ცვლილებები ნაბიჯ-ნაბიჯ შეიძლება შევადაროთ.

## ფაილების განლაგება

| ფაილი                    | შიგთავსი                                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | მოდულის ექსპორტები; საჯარო ინტერფეისები იმპორტირდება კრატის ფესვიდან.                                                    |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` და შემთხვევითი ნაკადი.                              |
| `src/clock.rs`           | `MockClock` და ნანოწამების მუდმივა თითო მილიწამზე.                                                                       |
| `src/wake.rs`            | `MockWake`, ნაკადის ლოკალური გამოღვიძების რეგისტრაცია და დრაივერის ნომერი.                                               |
| `src/signal.rs`          | `SignalState`, `MockSignal` და სიგნალის სლოტების სათავსო სია.                                |
| `src/topo.rs`            | `MockTopo` და ფიქსირებული 12-პროცესორიანი განლაგება.                                                                     |
| `src/fs/`                | `MockFs` — მხოლოდ მეხსიერებაში არსებული კატალოგების ხე და `MockFile`-ის ჰანდლები。                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver`-ისა და `FsBulkDirDriver`-ის მეხსიერებაში განხორციელება。                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` და `MockUnboundSock`.                                             |
| `src/net_ext.rs`         | `NetExtDriver`-ის დალაგება, მონიტორინგი და ჰეშირებული პაკეტები。                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`-ის, `ShmDriver`-ისა და `TtyDriver`-ის სიმულაცია, აგრეთვე `MockSpawnRecord` / `MockShm` / `MockRawGuard`。 |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`-ის, `WatchDriver`-ისა და `UdsHandlePassDriver`-ის სიმულაცია。 |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` და გაფართოებული შეცდომების ინექციის მრიცხველები。                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ოპერაციების რიგი და სხვადასხვა ასინქრონული ამოცანა.                        |
| `examples/mock_chaos.rs` | სრული დემონსტრაცია: ტოპოლოგია, ნულოვანი კოპირება, გაუქმება, ფაილები, ნაქირავები ბუფერები, გვერდების რეკლემაცია და საათი. |

## გამოყენება და ინტერფეისი

```rust
//! ერთ ხენზე დეტერმინანტული ქაოსური უკანა კვალობის მართვა: სიმულაციური ტოპოლოგიის გამოკვლვა, ორფაზიანი ნულოვანი კოპირებით გაგზავნა,
//! future-ის გაუქმება, სანამ ბირთვი ბუფერს კვლავ ინახავს, სიმულაციური ფაილის სტრიმული გაგზავნა სიმულაციურ სოკეტში,
//! მართული მიღების ბუფერის გაყივა და 4KB სლოტ გვერდების შეკუმშვა.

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

/// განმარტავად გამეორებადი შეცდომის ნაკადის ქარტყენა.
const SEED: u64 = 0x5eed_cafe;
/// ნულოვანი კოპირების დემონსტრაციის გადატანა.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// სიმულაციურ ფაილში ჩაწერის გადატანა.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// მართულ მიღებაში გაგზავნის გადატანა.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ერთი სიმულაციური მისესეს წამის ნანოწამები.
const NS_PER_MS: u64 = 1_000_000;
/// გვერდის შეკუმშვის დემონსტრაციაში წარდგენილი სლოტების რაოდენობა, ორ 4KB გვერდს მეტი.
const BURST_CNT: usize = 130;

/// `fut`-ის ჟღერადობა ციკლის ნაბიჯებს შორის, სანამ არ დასრულდება.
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

/// 12 CPU, ორ კვანძის ტოპოლოგიისა და ერთი ბირთვული განთავსების გამოდგმა.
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

/// ორფაზიანი ნულოვანი კოპირებით გაგზავნის შესრულება და იმავე ბუფერის დაბრუნება.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // პირველი ფაზა: ბირთვი გაგზავნის `MORE`-ს და ინახავს ბუფერს.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // მეორე ფაზა: `NOTIF` იღვიძებს future-ს და აბრუნებს იმავე ბუფერს.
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

/// ნულოვანი კოპირის future-ის გასროლა, სანამ ბირთვი ბუფერს კვლავ ინახავს.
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

  // future უკვე გაქრია, მაგრამ სლოტი კვლავ ინახავს ბუფერს.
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

/// სიმულაციურ ფაილში ჩაწერა, სივრცის გამოყოფა და მისი სტრიმული გაგზავნა სიმულაციურ სოკეტში.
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

/// მართული მიღების ბუფერის გაყივა და ინჰექტირებული ამოგდობის ტირება.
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

/// რამდენიმე სლოტ გვერდის სავსე, შემდეგ თავისუფალი გვერდების ალოკატორში დაბრუნება.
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
  // დაბრუნებული გვერდების დაგვიანებული დასრულების მისვლასა და გასროლას ველით.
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

/// ორი საათის წაკითხვა და მართვის დროის ხელით წინ წანაცვლება.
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

/// ქაოსური ძრავის დაგროვილი მთვლევების გამოდგმა.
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

სრულად გასაშლელი დემონსტრაცია ნახეთ [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs)。

## ინტერფეისი

### დრაივერი და პლატფორმა

`MockPlatform` ახორციელებს `Platform`-ს: `probe_topo` აბრუნებს `MockTopo`-ს, `new_driver` აბრუნებს დრაივერსა და გამოღვიძების სახელურს; ასოცირებული ტიპები `Topo`, `Wake` და `Driver` შესაბამისად არის `MockTopo`, `MockWake` და `MockDriver`.

`MockDriver` ინახავს მთელი ტესტის ციკლის მდგომარეობას და მისი გამოყენება შესაძლებელია მხოლოდ იმ ნაკადში, სადაც ის შეიქმნა.

- `new` / `with_chaos`: `DriverCfg`-ის მიხედვით ქმნის მშვიდ დრაივერს ან აშკარა ქაოსის კონფიგურაციას; ორივე აბრუნებს `Rc<Self>`-სა და `MockWake`-ს. არამართებული `DriverCfg` გეომეტრია უარდება `InvalidInput`-ით, სანამ სხვა რომელიმე დრაივერის მდგომარეობა რეგისტრირდება.
- `tick`: გადააქვს დროებითი რიგი მიმდინარე სიაში და ასრულებს ერთ ნაბიჯს; აბრუნებს ამ ნაბიჯში დასრულებული ოპერაციების რაოდენობას.
- `advance_clock` / `now_ns`: ხელით წინსწევს ან კითხულობს სიმულირებულ დროს.
- `chaos_stat`: აბრუნებს მრიცხველების სნეპშოტს.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: მიმდინარე სლოტების რაოდენობა, 4KB გვერდების რაოდენობა, თაობის საწყისი მნიშვნელობა და სულ რეკლემირებული გვერდების რაოდენობა.
- `raw_wait_slot_cnt`: საწყისი მზადყოფნის ლოდინის სლოტების რაოდენობა; ნული ნიშნავს, რომ სლოტების გაჟონვა არ მომხდარა.
- `tcp_pair` / `uds_pair`: ქმნის დაკავშირებულ ნაკადის ბოლო წერტილთა წყვილს.
- `set_direct_io`: აირჩევს, მიიღებს თუ არა უბუფერო გახსნას.
- `take_wake_cnt` / `take_wake_record`: კითხულობს და ანულირებს ლოკალურ გამოღვიძების ჩანაწერს; ეს უკანასკნელი ამავდროულად აბრუნებს იმ ბირთვის წყაროს, რომელიც ბოლოს მფლობელ ნაკადში `wake_from_core`-ით დარეგისტრირდა.
- ახორციელებს `Clock`-ს: `now_ns` გადამისამართდება სიმულირებულ საათზე.
- `IoDriver`-ის განხორციელება: `flush_submit` დროებით რიგს ადგილზე გადააქვს, `submit_wait` მხოლოდ ერთ ვირტუალურ ნაბიჯს აკეთებს და `timeout`-ს უგულებელყოფს, `reclaim_idle` თავისუფალ გვერდებს მაყურად იბრუნებს, `local_wake` ამ ციკლის გაღვიძების ჰანდლს უბრუნებს. mock რეალურ თრედებს არ park-ავს: ქსელისა და ფაილის მდგომარეობა მფლობელ თრედს ეკუთვნება, ორ ნაბიჯს შორის ოპერაციის დასრულების გარე წყარო არ არსებობს; შორეული გაღვიძება მხოლოდ მფლობელ თრედს unpark-ავს და დასაკვირვებლად აუცილებელია რეალური park. რეალური ბლოკირება ასევე არღვევს დეტერმინისტულობას და Miri-ს შემოწმებას უშვებ, ამიტომ მოლოდინის სემანტიკა მოითხოვს მხარეს დასრულება პოლინგით შეამოწმოს და კვლავ გააგრძელოს; მას ბირთვის `submit_wait`-ის ბლოკირების სემანტიკით განვხილვა შეუძლებელია.
- იმავდროულად ახორციელებს `NetDriver`-ს, `TcpDriver`-ს, `UdpDriver`-ს, `UdsDriver`-ს, `SendFileDriver`-სა და `FsDriver`-ს და ფაილისა და სოკეტის მოთხოვნებს ერთსა და იმავე მიმდინარე სიაში ათავსებს.

### ქაოსური კონფიგურაცია და მრიცხველები

`ChaosCfg` აღწერს ხარვეზების სიხშირეებს; პროცენტული ველები `with_*` მეთოდებით დაყენებისას იკვეცება 100-მდე.

- `seed`: განმეორებადი შემთხვევითი ნაკადის თესლი.
- `reorder_pct`: დასრულებათა რიგის დარღვევის პროცენტი.
- `short_io_pct`: გადაცემათა შეკვეცის პროცენტი.
- `short_max_len`: მოკლე გადაცემის მაქსიმალური ბაიტების რაოდენობა.
- `enobufs_pct`: მართული ბუფერის გამოყოფის წარუმატებლობის პროცენტი.
- `zc_notif_delay_max`: ნულგადამცემი შეტყობინებამდე მაქსიმალური დაყოვნების ტაქტების რაოდენობა; ტიპი უზრუნველყოფს, რომ მნიშვნელობა ნულის ტოლი არ იყოს.
- `stale_cqe_pct`: დაგვიანებული დასრულებების დატოვების პროცენტი.
- `reclaim_every_tick`: რამდენ ტაქტში ერთხელ ხდება უსაქმური გვერდების რეკლემაცია; ნული ნიშნავს გამორთვას.
- `new`: მშვიდი კონფიგურაცია ხარვეზების ინექციის გარეშე; `Default` უდრის `new(0)`-ს.
- `stress`: მაღალი დატვირთვის კონფიგურაცია: რიგის დარღვევა 40%, მოკლე გადაცემა 35%, მოკლე გადაცემის მაქსიმუმი 64 ბაიტი, ამოწურვა 15%, შეტყობინების დაყოვნება 3 ტაქტი, დაგვიანება 30%, რეკლემაცია ყოველ 16 ტაქტში.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: თითოეული ცალ-ცალკე ანაცვლებს შესაბამის ველს.

`ChaosStat` ინახავს მთვლევებს: `submit_cnt` — წარდგენათა რაოდენობა, `complete_cnt` — დასრულებათა რაოდენობა, `reorder_cnt` — გარბილობის რაოდენობა, `short_io_cnt` — მოკლე გადატანების რაოდენობა, `enobufs_cnt` — ამოგდობის რაოდენობა (პოლის ამოგდობა და ინჰექციური ამოგდობა ერთად ითვლება), `zc_more_cnt` — `MORE`-ით პირველი დასრულებების რაოდენობა, `zc_notif_cnt` — შეტყობინებით დასრულებების რაოდენობა, `cancel_cnt` — მდგომარეობაში მყოფი ამოცანების გასროლის რაოდენობა, `orphan_drop_cnt` — გათავისუფლებული ორფანე სლოტების რაოდენობა (დასრულებისას გათავისუფლებული ორფანე სლოტები და ნებისმიერ ხენში დესტრუქციისას გათავისუფლებული მიუღები ბოლოები ერთად ითვლება), `stale_cqe_injected_cnt` — ინჰექტირებული დაგვიანებული დასრულებების რაოდენობა, `stale_cqe_ignored_cnt` — გასროლილი დაგვიანებული დასრულებების რაოდენობა, `reclaim_page_cnt` — დაბრუნებული გვერდების რაოდენობა.

`is_enobufs` განსაზღვრავს, შეცდომა ინჰექტირებული ამოგდობაა თუ არა: კლასიფიცირებულია როგორც `OutOfMemory` და სისტემური კოდი ემთხვევა ინჰექციის მარკერს `105`. შეცდომის მნიშვნელობა ნულოვან ალოკაციას იყენებს, პოლის ამოგდობა და ინჰექციური ამოგდობა ერთსა და იმავე შეცდომას აბრუნებენ.

### ტოპოლოგია

`MockTopo` ახდენს 2 NUMA (არაერთგვაროვანი მეხსიერების წვდომის) კვანძის იმიტაციას; თითოეულ კვანძში არის 2 შესრულების ბირთვი და 2 ენერგოეფექტური ბირთვი, თითოეულ შესრულების ბირთვს ჰყავს 2 ჰიპერნაკადური დობილი, სულ 12 ლოგიკური პროცესორი.

- `new` / `with_cpu_li` / `Default`: ქმნის ნაგულისხმევ განლაგებას ან აგებს მას გამომძახებლის მიერ მოცემული პროცესორების სიის მიხედვით.
- `reset_pin`: ასუფთავებს მიმდინარე ნაკადის ბირთვზე მიბმის ჩანაწერს.
- `Topology`: `probe` აბრუნებს ფიქსირებულ განლაგებას, `allowed_cpu_li` იძლევა პროცესორების სიას, `pin_current` აფიქსირებს მიმდინარე პროცესორს, ხოლო `pin_verify` ამოწმებს ჩანაწერს.

### გამოღვიძება

`MockWake` არის ნაკადთაშორისი გამოღვიძების სახელური და ახორციელებს `RemoteWake`-ს.

- `wake` / `wake_from_core`: მფლობელ ნაკადზე ზრდის მრიცხველს; `wake_from_core` ასევე აღრიცხავს წყაროს ბირთვს; სხვა ნაკადებზე ორივე მხოლოდ `Thread::unpark`-ს იძახებს და რეგისტრაციის ცხრილს არ ცვლის.
- დრაივერის განადგურების შემდეგ მოსული გამოღვიძებები აღარ აღადგენს რეგისტრაციის ჩანაწერებს და ნაკადის ლოკალური რეგისტრაციის ცხრილი არ შემორჩება.
- `MockDriver::take_wake_record` კითხულობს და ანულირებს მრიცხველსა და უახლეს წყაროს ბირთვს; `take_wake_cnt` მხოლოდ მრიცხველს აბრუნებს და ასევე ანულირებს ამ ჩანაწერს.

### საათი

`MockClock` არის მონოტონური საათი, რომელიც არ კითხულობს ოპერაციული სისტემის დროს.

- `new`: ჩერდება ნულოვან მომენტზე.
- `now_ns` / `tick_cnt`: მიმდინარე ნანოწამების რაოდენობა და შესრულებული ნაბიჯების რაოდენობა.
- `advance` / `advance_ns`: წინსწევს დროის ინტერვალით ან ნანოწამების რაოდენობით, გაჯერებადი მიმატებით.
- `step_tick`: წინსწევს მოცემული ნანოწამების რაოდენობით და ნაბიჯების მრიცხველს ერთით ზრდის.
- `Clock::now_ns`: სახელით ემთხვევა inherent მეთოდს და გადამისამართდება იმავე წაკითხულ მნიშვნელობაზე.

### ფაილური სისტემა

`MockFs` არის `FsDriver`-ის უკან მდგარი წმინდა მეხსიერებაში არსებული იმპლემენტაცია: ძირეული დირექტორიაა `/`, ბილიკები იყოფა `/`-ითა და `\`-ით და იხსნება `.` და `..` კომპონენტები, თითოეული გახსნილი ფაილი შეესაბამება ერთ სახელურს, დირექტორიის სია დალაგებულია სახელების მიხედვით. `MockFile` არის დანომრილი სახელური და ახორციელებს `Debug`-ს.

- გახსნისას შემოწმდება `direct`, `create`, `create_new` და `truncate`; მშობელი გზა უნდა იყოს კატალოგი; ექსკლუზიური შექმნისას დაკავებულ სახელთან შეხვედრისას (მათ შორის, დაკიდულ სიმბოლურ ბმებთან) აბრუნდება `AlreadyExists` და ბოლო დონის ბმებთან არ მიჰყვება.
- მხოლოდ დამატებითი რეჟიმით გახსნისასაც მიიღება წერის უფლება; წერა ყოველთვის ფაილის ბოლოში ხდება; ახალ ფაილზე გამოიყენება მწოდნის მიერ გადაცემული უფლებების ბიტები, მასპინძლის umask არ გამოიყენება, ხოლო ხელახლა გახსნა არ ცვლის არსებულ უფლებებს.
- წაკითხვა და წერა შემოწმდება გახსნისას არჩეული რეჟიმის მიხედვით; დამატებითი წერა ფაილის ბოლოში ხდება; არანულოვანი წერა ფაილს ნულოვანი გაფართოებით ავსებს; ცარიელი წერა აბრუნებს ნულს — სიგრძე და დროის ბეჭდები უცვლელი რჩება; `file_alloc` მხოლოდ სივრცეს იკავებს; `file_set_len` ცვლის სიგრძეს; მისამართთა სივრცეზე მეტი სიგრძე უარდება, ხოლო რეზერვაციის წარუმახეროებლობა აბრუნებს მეხსიერების უკმარისობას.
- რეგისტრირებული საწყისი ხელსახელები ინარჩუნებენ რეგისტრაციის მომენტში არჩეულ გახსნის რეჟიმსა და inode-ის სიცოცხლეს; მათ მხოლოდ ერთხელ შეუძლიათ მართვის მიღება, ხოლო მართვის მიღების შემდეგ დახურვა ათავისუფლებს საწყის რეფერენსებს.
- დირექტორიის ოპერაციები მოიცავს შექმნას, რეკურსიულ შექმნას, ფაილის წაშლას, ცარიელი დირექტორიის წაშლას, გადარქმევას, დირექტორიის სინქრონიზაციასა და ჩამოთვლას; ძირეული დირექტორიის წაშლა ან გადარქმევა შეუძლებელია; გადარქმევისას დირექტორია საკუთარ ქვეხეში ვერ გადავა.
- არავალიდური UTF-8 ბილიკის, მისამართების სივრცის ფარგლებს გადაცილების, არაცარიელი დირექტორიის და სხვა შემთხვევები გადაისახება შესაბამის `io::ErrorKind`-ზე.

`FsDriver`-ის დაკავშირებული ტიპი `File` არის `MockFile`, მეთოდები მოიცავს `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ასევე `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-ის `send_file_raw` სიმულირებული ფაილიდან კითხულობს მითითებულ დიაპაზონს, წერს მას ნაკადის ბოლო წერტილში და აბრუნებს ფაქტობრივ ბაიტთა რაოდენობას.

### ბუფერების პული და სოკეტები

`MockBufPool` იქმნება `NetDriver::buf_pool_new`-ით და ინახავს ფიქსირებული რაოდენობის ნულებით ინიციალიზებულ ბლოკებს.

- `total_cap` / `buf_len` / `free_cnt`: ბლოკების საერთო რაოდენობა, თითო ბლოკის ბაიტების რაოდენობა და მიმდინარე თავისუფალი რაოდენობა.
- ბლოკის მიღების წარუმადებლობა იძლევა `ENOBUFS` შეცდომას, ინჰექტირებული ამოგდობაც იმავე შეცდომას აბრუნებს; `buf_acquire` და ყველა მართული მიღების გზა იზიარებენ ერთსა და იმავე ინჰექციის მთვლელს, ამიტომ UDP მართული მიღების პოლის ამოგდობა mock-შიც ხილვარია.
- `MockManagedBuf` არის გაქირავებული ბლოკი: `as_slice` აბრუნებს ინიციალიზებულ პრეფიქსს, `cap` — მთელი ბლოკის ტევადობას; ახორციელებს `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` და `SetLen`-ს; განადგურებისას ბლოკს პულს უბრუნებს.

`MockSock` დრაივერზე რეგისტრირებული სოკეტის ხელსაწააააა. `MockUnboundSock` დრაივერის მიერ გახსნილი, მაგრამ ჯერ ღონისძიების ბეზერგას მიუღებული ხელსაწააააა; `sock_adopt` ადგის დრაივერსა და მფლობელი ხენს, სხვა ხელსაწააააა `Unsupported`-ს აბრუნებს; მიღებული, მაგრამ მიუღები ხელსაწააააა, ნებისმიერ ხენში დესტრუქციისას ბოლოსის ნომერს დრაივერის საზაფირო გათავისუფლების რიგში წერს, რომელსაც დრაივერი შემდეგ ნაბიჯში ათავისუფლებს, რაც შეესაბამება `UnboundSock`-ის `Send` და ლინიალური მფლობელობის კონტრაქტს.

`NetDriver`-ის მეთოდებია `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` და `sock_close`; სტანდარტული ბიბლიოთეკის სოკეტიდან ჩამორთმევის ორი მეთოდი აბრუნებს `Unsupported`-ს.

`TcpDriver` მოიცავს `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` და `tcp_shutdown`; `tcp_connect_with` ჯერ აკავშირებს, შემდეგ კი ბუფერს აგზავნის. უაილდკარტით მოსმენისას მიღებული კავშირების ადგილობრივ მისამართად გამოიყენება კლიენტის მიერ დადგენილი მიზანი; დროებითი პორტების ამოწურვისას შეკავშირება აბრუნებს `AddrInUse`-ს. `listen`-ის გამოუძახებელ სტრიმ-სოკეტზე `accept`-ის შესრულება `InvalidInput`-ით სრულდება.

`UdpDriver` მოიცავს `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` და `udp_send_gso`; ამასთან არსებობს არაბლოკირებადი `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` და `try_send_gso`. `udp_recv_meta_from` და პაკეტური გზები ერთსა და იმავე მეტამონაცემებს აანგარიშებენ: `len` არ აღემატება მიმღები ბუფერის მოცულობას, `truncated` ნიშნავს, რომ დიაგრამა დაიჭრა, სეგმენტის ზომა და ECN ბიტები უცვლელად რჩებიან; დეფოლტური `udp_recv_managed_from` `buf_acquire`-ით იღებს ბლოკებს და სხვა მართული ბლოკების ამოწურვის ინექციას მათთან ლაგავს. დეფოლტური სეგმენტის ტვირთი 1472 ბაიტია, დიაგრამების დროებითი პორტები 50000-დან იწყება; ამოწურვისას შეკავშირება `AddrInUse`-ს აბრუნებს.

`UdsDriver` მოიცავს: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` და `uds_shutdown`; ბილიკების მოსმენის ცხრილი უზრუნველყოფს, რომ ერთი და იმავე ბილიკის მიბმა მხოლოდ ერთხელ იყოს შესაძლებელი; ლოკალური მისამართი წარმოდგენილია დაუზუსტებელი მისამართით.

### გაფართოებული ქაოსის სიმულაცია

- `ExtChaosCfg` და `ExtChaosStat`: შეყვანს სხვადასხვა ქვეწარმეების დაკვირვების გადატვირთვა (`watch_overflow_pct`), მიზნის გარეშე დალაგება (`watch_reorder_pct`), ბაიტის ბლოკის კონფლიქტი (`lock_conflict_pct`), UDS მეანდრის კვოტის ზედა ზღვარი (`handle_quota_cap`) და მართვის პაკეტის დაკვეთა (`cmsg_trunc_pct`).
- მოწვდომის კონტრაქტი: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, მაგარი ბმული, მცირე ბმული, საზღვრის ბლოკი, დროის მარკერი და ვექტორის წერა-გაკითხვა), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` და `TtyDriver`, ყველა ინარჩუნებს ერთიან ბირთვს სისტმაური ზარების გარეშე და ემორჩილება Miri-ს მკაცრი შემოწმების მოთხოვნებს.
- შესაბამისი ჰანდლები: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` მოცემული pid-ისთვის აბრუნებს `MockSpawnRecord`-ს, რომელიც აფიქსირებს პროგრამას, არგუმენტებს, გარემოს, სამუშაო კატალოგს, მემკვიდრეობით მიღებულ ჰანდლებს, გაგზავნილ სიგნალებსა და შეჩერებულ მდგომარეობას.

## პერფორმანსის შეფასების დეტალები

${ ./bench/detail.md }
