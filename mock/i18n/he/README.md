# hio_mock

באקאנד הכאוס הדטרמיניסטי של hio מספק עבור לולאת אירועים חד־ליבתית הזרקת תקלות הניתנת לשחזור, מערכת קבצים ורשת הפועלות אך ורק בזיכרון, ושעון המקודם ידנית. הוא ממקם את ההגשה, ההשלמה, הביטול והמחזור של פעולות מבוססות־השלמה באותה לולאת בדיקה, כך שניתן לאמת שוב ושוב נתיבים של העברה ללא העתקה, השכרת מאגרים ומחזור עמודים, ללא ליבת מערכת אמיתית.

## הערכת ביצועים

${ ./bench.md }

## תכונות מרכזיות

- הזרקת תקלות ליבה-יחידה: כל הפעולות מתיישבות בתור על ה-driver של thread אחד; על פי seed מזריקות השלמות באי-סדר, העברות קצרות, חוסר מטליונים מנוהלים והשלמות מאוחרות.
- טבלת slots מדורגת: `PagedSlab` מכיל 64 slots פעילים בעמודת 4KB; עמודות ריקות לחלוטין משוחררות לפי מד עמידה בממוצע מעריכי-מוביל במהלך איסוף מחזורי או ידני; האיכוף מרים את `gen_floor`, והשלמה מאוחרת לא תפגע ב-slot שחוזר לשימוש.
- העברה ללא העתקה דו־שלבית: `tcp_send_zc` מקבל תחילה השלמה עם `MORE`, בעוד המאגר עדיין בידי הליבה, ורק לאחר מכן `NOTIF` מעיר את המשימה ומחזיר את אותו מאגר; כאשר המשימה משוחררת, אסימון `hio_slab::RawGuard` משאיר את הבעלות בחריץ, והשחרור מתבצע רק עם הגעת ההתראה.
- יישור יכולות: `cap()` מצהיר רק על יכולות המיושמות בפועל. לרשת הזיכרון אין מתארי TLS של הליבה, ולכן `ktls` הוא שקר.
- Backend של זכרון טהור: `MockFs` שומר את עץ הספריות ותוכן הקבצים; `MockNet` מחבר קצות זרמים באמצעות טבעת בתים. הודעות נתונים תומכות בקליטה ומשלוח בהמונים, בפירוק לפי מקטעים, בקליטה ומשלוח דרך חיבורים קיימים (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), ב-TTL ובסימני ECN מפורשים.
- הזרקת איתות במצב זיכרון: `SignalState` מנהל ניטור `MockSignal` באמצעות רשימה חופשית של סלוטים, `inject_signal` ו-`inject_signal_err` נעולים ומשדרים ערכים וכשלים לפי מפת סיביות של האיתות, ללא אובדן אירועים בין `await` רצופים, ללא צורך בהזמנות מערכת או פקודות אטומיות.
- שעון ידני: `MockClock` לא קורא את הזמן של מערכת ההפעלה; לולאת הבדיקה מזיזה אותו שלב-שלב, וה-driver מתקדם בדיוק מילי-שנייה בכל שלב.
- seed חוזר: אותו seed של `ChaosCfg` מייצר את אותו רצף תקלות; צ'יינרים ושינויי slots ועמודות ניתנים להשוואה צעד-בצעד.

## פריסת קבצים

| קובץ                     | תוכן                                                                                |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | יבוא modules; כל הממשקים הציבוריים נמסרים מן השורש של החבילה.                       |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` וזרמים אקראיים.                              |
| `src/clock.rs`           | `MockClock` וקבוע ננו-שניות למילי-שנייה.                                            |
| `src/wake.rs`            | `MockWake`, הרשמת עירון thread-local ומספר ה-driver.                                |
| `src/signal.rs`          | `SignalState`, `MockSignal` ורשימה חופשית של סלוטי איתות.                                |
| `src/topo.rs`            | `MockTopo` ופריסת 12 מעבדים קבועה.                                                  |
| `src/fs/`                | עץ ספריות זכרון טהור של `MockFs` וידיות של `MockFile`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | יישומי זכרון של `FsExtDriver` ושל `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ו-`MockUnboundSock`.         |
| `src/net_ext.rs`         | כוונון, צצה (peek) והודעות נתונים מפוזרות של `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | סימולציות של `ProcSpawnDriver`, `ShmDriver` ושל `TtyDriver`, וכן `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | סימולציות של `MountWatchDriver`, `WatchDriver` ושל `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` וספירות הזרקת תקלות מורחבות.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, תורי פעולות ומגוון משימות אסינכרוניות.                        |
| `examples/mock_chaos.rs` | הדגמה מלאה: טופולוגיה, העתקה-אפס, ביטול, קבצים, שכירת מטליונים, איסוף עמודות ושעון. |

## שימוש וממשקים

```rust
//! הפעלת באקאנד הכאוס הדטרמיניסטי בשרשור יחיד: בדיקת הטופולוגיה המדומה, שליחה ללא העתקה דו־שלבית,
//! ביטול future בעוד הליבה עדיין מחזיקה במאגר, הזרמת קובץ מדומה לתוך שקע מדומה,
//! השכרת מאגרי קבלה מנוהלים וכיווץ עמודי חריצים של 4KB.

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

/// זרע לזרם תקלות הניתן לשחזור.
const SEED: u64 = 0x5eed_cafe;
/// המטען להדגמת ההעברה ללא העתקה.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// המטען הנכתב לקובץ המדומה.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// המטען המוזן לקבלה המנוהלת.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// מספר הננו־שניות במילי־שנייה מדומה אחת.
const NS_PER_MS: u64 = 1_000_000;
/// מספר החריצים המוגשים בהדגמת כיווץ העמודים, יותר משני עמודי 4KB.
const BURST_CNT: usize = 130;

/// תשאול של `fut` בין צעדי הלולאה, עד להשלמה.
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

/// הדפסת הטופולוגיה של 12 מעבדים בשני צמתים ושל שיבוץ ליבה אחד.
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

/// ביצוע שליחה ללא העתקה דו־שלבית והחזרת אותו מאגר.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // השלב הראשון: הליבה מספקת את `MORE` ושומרת את המאגר.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // השלב השני: `NOTIF` מעיר את ה־future ומחזיר את אותו מאגר.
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

/// שחרור future של העברה ללא העתקה בעוד הליבה עדיין מחזיקה במאגר.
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

  // ה־future כבר נעלם, אך החריץ עדיין מחזיק במאגר.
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

/// כתיבה לקובץ מדומה, הקצאת שטח מראש והזרמתו לתוך שקע מדומה.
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

/// השכרת מאגר קבלה מנוהל והתמודדות עם מיצוי משאבים מוזרק.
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

/// מילוי כמה עמודי חריצים ולאחר מכן החזרת העמודים הפנויים למקצה.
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
  // המתנה להגעתה ולשחרורה של השלמה מאוחרת של עמוד שעבר מחזור.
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

/// קריאת שני שעונים וקידום ידני של זמן מנהל ההתקן.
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

/// הדפסת המונים שנאספו על ידי מנוע הכאוס.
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

הדגמה מלאה ופעילה נמצאת ב-[examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## ממשקים

### driver ו-platform

`MockPlatform` מיישם `Platform`: `probe_topo` מחזיר `MockTopo`, `new_driver` מחזיר את ה-driver ומגפת עירון; הסוגים הקשורים `Topo`, `Wake` ו-`Driver` הם `MockTopo`, `MockWake` ו-`MockDriver` בהתאמה.

`MockDriver` מחזיק את כל מצב לולאת הבדיקה; ניתן לשימוש רק ב-thread שבו נוצר.

- `new` / `with_chaos`: יוצר מנהל התקן שקט לפי `DriverCfg`, או מנהל התקן עם תצורת כאוס מפורשת; שניהם מחזירים `Rc<Self>` ו-`MockWake`. גיאומטריית `DriverCfg` בלתי-חוקית נדחית ב-`InvalidInput` לפני רישום כל מצב מנהל התקן.
- `tick`: מעביר את התור המזומן לרשימת ה-slots הפעילים ומקדם שלב אחד; מחזיר את מספר הפעולות שהושלמו בשלב.
- `advance_clock` / `now_ns`: הזזה ידנית או קריאת זמן מדומה.
- `chaos_stat`: קבלת snapshot של הצ'יינרים.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: מספר slots פעילים, מספר עמודות 4KB, נקודת פתיחת דור והצבור של עמודות שנועדו.
- `raw_wait_slot_cnt`: מספר חריצי ההמתנה לזמינות; אפס מעיד שאין דליפת חריצים.
- `tcp_pair` / `uds_pair`: יצירת זוג קצוות זרם מחוברים.
- `set_direct_io`: בחירה אם לקבל פתיחת קבצים ללא חציצה.
- `take_wake_cnt` / `take_wake_record`: קריאה ואיפוס של רישום העירון המקומי; השני מחזיר גם את ה-core המקור האחרון שהורשם ב-thread הבעלים דרך `wake_from_core`.
- מיישם `Clock`: `now_ns` מעביר לשעון המדומה.
- מימוש `IoDriver`: `flush_submit` מעביר את תור ההכנה, `submit_wait` מקדם רק צעד וירטואלי אחד ומתעלם מ־`timeout`, `reclaim_idle` ממחזר מיד עמודים פנויים, ו־`local_wake` מחזיר ידית השכמה המצביעה על לולאה זו. ה־mock אינו משהה שרשורים אמיתיים: מצב הרשת והקבצים שייך לשרשור הבעלים, ובין שני צעדים אין מקור חיצוני שיכול להשלים פעולות; התעוררות מרוחקת רק מבצעת `unpark` לשרשור הבעלים, וכדי לצפות בה יש לבצע השהיה אמיתית. חסימה אמיתית תהרוס גם את הדטרמיניזם וגם תמנע מ־Miri לבצע בדיקה, ולכן סמנטיקת ההמתנה מחייבת את המתקשר לתשאל את ההשלמה ולקדם שוב, ואין להבינה כסמנטיקת החסימה של `submit_wait` בליבה.
- מיישם גם `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` ו-`FsDriver`, משימים בקשות קבצים ו-sockets באותה רשימת slots פעילים.

### תצורת כאוס דטרמיניסטי וצ'יינרים

`ChaosCfg` מגדיר את אחוזי התקלות; שדות באחוזים נחתכים ל-100 כשמגדירים אותם דרך שיטות `with_*`.

- `seed`: seed של זרם אקראי חוזר.
- `reorder_pct`: אחוז השלמות באי-סדר.
- `short_io_pct`: אחוז העברות מקוצרות.
- `short_max_len`: מספר הבתים המקסימלי להעברה מקוצרת.
- `enobufs_pct`: אחוז כשלת התאמה של מטליונים מנוהלים.
- `zc_notif_delay_max`: מספר מחזורי ההשהיה המרבי לפני התראת העברה ללא העתקה; הטיפוס מבטיח ערך שאינו אפס.
- `stale_cqe_pct`: אחוז השלמות המאוחרות שנשארות.
- `reclaim_every_tick`: כל כמה ticks בודקים איסוף עמודות פנויות; אפס = כבוי.
- `new`: תצורה שקטה, ללא הזרקת תקלות; `Default` שקול ל-`new(0)`.
- `stress`: תצורה אינטנסיבית - אי-סדר 40%, העברות קצרות 35%, תקרה 64 בתים, חוסר 15%, עיכוב התראה 3 ticks, השלמות מאוחרות 30%, איסוף כל 16 ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: החלפה שדה-אחרי-שדה.

`ChaosStat` שומר מונים: `submit_cnt` — מספר ההגשות, `complete_cnt` — מספר ההשלמות, `reorder_cnt` — מספר שינויי הסדר, `short_io_cnt` — מספר ההעברות הקצרות, `enobufs_cnt` — מספר מקרי מיצוי המשאבים (נספרים גם מיצוי המאגר וגם מיצוי מוזרק), `zc_more_cnt` — מספר ההשלמות הראשונות עם `MORE`, `zc_notif_cnt` — מספר השלמות ההתראה, `cancel_cnt` — מספר המשימות בדרך ששוחררו, `orphan_drop_cnt` — מספר החריצים היתומים ששוחררו (נספרים גם חריצים יתומים ששוחררו בעת ההשלמה וגם נקודות קצה שלא אומצו ושוחררו בעת השמדתן בשרשור כלשהו), `stale_cqe_injected_cnt` — מספר ההשלמות המאוחרות שהוזרקו, `stale_cqe_ignored_cnt` — מספר ההשלמות המאוחרות שנזרקו, ו־`reclaim_page_cnt` — מספר העמודים שמוחזרו.

`is_enobufs` קובע אם השגיאה היא מיצוי משאבים מוזרק: היא מסווגת כ־`OutOfMemory`, וקוד המערכת שלה שווה לסמן ההזרקה `105`. ערך השגיאה אינו מקצה זיכרון, ומיצוי המאגר ומיצוי מוזרק מחזירים את אותה שגיאה.

### טופולוגיה

`MockTopo` מדמה 2 נודים NUMA (גישת זיכרון לא-אחידה), כל נוד עם 2 ליבות ביצועים ו-2 ליבות יעילות אנרגיה; כל ליבת ביצועים נושאת 2 אחים hyperthread, בסך הכול 12 מעבדים לוגיים.

- `new` / `with_cpu_li` / `Default`: בניית פריסת ברירת-המחדל, או בנייה לפי רשימת מעבדים שנותן המתקשר.
- `reset_pin`: איפוס רישום ה-fixing ב-thread הנוכחי.
- `Topology`: `probe` מחזיר את הפריסה הקבועה, `allowed_cpu_li` מציג את רשימת המעבדים, `pin_current` מרשם את המעבד הנוכחי, `pin_verify` בודק את הרישום.

### עירון

`MockWake` הוא מגפת עירון cross-thread, מיישם `RemoteWake`.

- `wake` / `wake_from_core`: ב-thread הבעלים - ספירה מצטברת; `wake_from_core` מרשם גם את ה-core המקור. ב-thread אחר - שניהם רק קוראים `Thread::unpark`, ללא שינוי בטבלת ההרשמה.
- עירון שמגיע לאחר שחרור ה-driver לא שחזר רכיב הרשמה; טבלת ההרשמה thread-local לא נשארת בתוקף.
- `MockDriver::take_wake_record` קורא ומאפס את הספירה ואת ה-core האחרון; `take_wake_cnt` מחזיר רק את הספירה ומאפס את הרישום באותה מידה.

### שעון

`MockClock` הוא שעון מונוטוני שאינו קורא את זמן מערכת ההפעלה.

- `new`: נעצר בזמן אפס.
- `now_ns` / `tick_cnt`: מספר הננו-שניות הנוכחי ומספר השלבים שבוצעו.
- `advance` / `advance_ns`: הזזה בפרקי זמן או במספר ננו-שניות, עם saturating addition.
- `step_tick`: הזזה במספר הננו-שניות הנתון והוספת שלב.
- `Clock::now_ns`: שם זהה ל- inherent method, מעביר לאותה קריאה.

### מערכת קבצים

`MockFs` הוא המימוש בלעדיות-לזיכרון מאחורי `FsDriver`: השורש הוא `/`, נתיבים נחתכים לפי `/` ו-`\` עם פירוק `.` ו-`..`; לכל קובץ פתוח יש מגפה, ורשימת תיקיות ממוינת לפי שם. `MockFile` הוא מגפה ממוספרת, מיישם `Debug`.

- בעת הפתיחה נבדקים `direct`, `create`, `create_new` ו-`truncate`; נתיב האב חייב להיות ספרייה, יצירה בלעדית שנתקלת בשם תפוס (כולל קישור סמלי תלוי) מחזירה `AlreadyExists`, ואינה עוקבת אחר קישור בקצה השם.
- פתיחה במצב הוספה בלבד מעניקה הרשאת כתיבה; הכתיבה תמיד נופלת לסוף הקובץ; קובץ חדש משתמש בסיבי ההרשאה שהועברו על ידי הצולא, ללא יישום ה-umask של המארח; פתיחה מחדש אינה משנה את ההרשאות הקיימות.
- קריאה וכתיבה בודקות הרשאות לפי מצב הפתיחה; כתיבת הוספה נופלת לסוף הקובץ; כתיבה שאינה ריקה מרחיבה את הקובץ באפסים; כתיבה ריקה מחזירה אפס, האורך והחותמת הזמן אינם משתנים; `file_alloc` משריח קיבולת בלבד; `file_set_len` משנה את האורך; אורך החורג ממרחב הכתובות נדחה, וכישלון בהשריה מחזיר שגיאת מחסור בזיכרון.
- ידיות מקוריות שנרשמו שומרות על מצב הפתיחה וקיום ה-inode כפי שהיו ברגע הרישום; ניתן להשתלט עליהן פעם אחת בלבד, והסגירה לאחר ההשתלטות משחררת את הייחוס המקורי.
- פעולות תיקיות כוללות: יצירה, יצירה רקורסיבית, מחיקת קובץ, מחיקת תיקייה ריקה, שינוי שם, sync תיקייה וצפייה; השורש אינו ניתן למחיקה או שינוי שם; אי-אפשר להעביר תיקייה לתוך עצמה.
- נתיב לא-UTF-8 חוקי, overflow של טווח חלל הכתובות, תיקייה לא-ריקה וכו' - כולם מיוצגים כ-`io::ErrorKind` מתאים.

הסוג המשויך `File` של `FsDriver` הוא `MockFile`, והמתודות כוללות את `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, וכן את `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`send_file_raw` של `SendFileDriver` קורא טווח נתון מהקובץ המדומה וכותב לקצה הזרם; מחזיר את מספר הבתים האמיתי.

### בריכת מטליונים ו-sockets

`MockBufPool` נוצר דרך `NetDriver::buf_pool_new` ושומר על כמות קבועה של chunks מאופסות.

- `total_cap` / `buf_len` / `free_cnt`: סך ה-chunks, בתים לכל chunk ומספר החופשיים נכון לעכשיו.
- כשל בהשגת בלוק מדווח `ENOBUFS`, וגם מיצוי מוזרק מוביל לאותה שגיאה; `buf_acquire` וכל נתיבי הקבלה המנוהלים חולקים את אותו מונה הזרקה, ולכן מיצוי המאגר של קבלת מנות UDP מנוהלת נראה גם ב־mock.
- `MockManagedBuf` הוא chunk בסכירות: `as_slice` מחזיר את הקידומת המתוקננת, `cap` מחזיר את השטח המלא; מיישם `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` ו-`SetLen`; ב-drop החוזר את ה-chunk לבריכה.

`MockSock` הוא ידית שקע הרשומה במנהל ההתקן. `MockUnboundSock` הוא ידית שנפתחה על ידי מנהל ההתקן אך טרם הועברה ללולאת האירועים; `sock_adopt` בודק את מנהל ההתקן ואת שרשור הבעלים, וידית חיצונית מדווחת `Unsupported`; ידיות שהתקבלו אך לא אומצו, בין אם הושמדו בשרשור זה ובין אם בשרשור אחר, כותבות את מספר נקודת הקצה לתור השחרור המשותף של מנהל ההתקן, ומנהל ההתקן משחרר אותן בצעד הבא, בהתאם לחוזה `Send` והבעלות הליניארית של `UnboundSock`.

שיטות `NetDriver` כוללות `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ו-`sock_close`; שתי השיטות שנוטלות את סוקט ממערכת היחידה מחזירות `Unsupported`.

`TcpDriver` מכסה את `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו-`tcp_shutdown`; `tcp_connect_with` מתחבר תחילה ואחר כך שולח את ממשק הזיכרון. חיבורים המתקבלים בהאזנה עם תווית גנרית משתמשים ביעד אליו התקשר הלקוח כתובת מקומית; בעת אי-ספיקת פורטים זמניים, ההצמדה מדווחת `AddrInUse`. ביצוע accept על סוקט זרם ללא קריאה קודמת ל-`listen` יסתיים ב-`InvalidInput`.

`UdpDriver` ממשיל מחדש את `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` ואת `udp_send_gso`; נוסף על כך קיימות פעולות בלתי-תקועות: `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` ו-`try_send_gso`. `udp_recv_meta_from` ונתיב ההמונים מדווחים על אותה מטא-מידע: `len` אינו עולה על קיבולת חציצת הקליטה, `truncated` מסמן שההודעה נקצצה, גודל המקטע וסימני ECN נשמרים כפי שהם; `udp_recv_managed_from` ברירת המחדל שואל מקטע באמצעות `buf_acquire`, ומשתף את הזרקת הגמר עם שאר שאילת המקטעים המנוהלות. עומס המקטע ברירת המחדל הוא 1472 בתים, היציאות הזמניות של הודעות נתונים מוקצות החל מ-50000, וכאשר נגמרו ההצמדה מדווחת `AddrInUse`.

`UdsDriver` מכסה `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו-`uds_shutdown`; טבלת listening של נתיבים מבטיחה קישור יחיד; כתובת מקומית מסומנת ב-unspecified.

### הרחבת סימולציית כאוס

- `ExtChaosCfg` ו-`ExtChaosStat`: מזריקים באופן נפרד יבשת ניטור דירקטוריות (`watch_overflow_pct`), חוסר סדר (`watch_reorder_pct`), סתירות לייטות בתים (`lock_conflict_pct`), גבילת תעריף מחדלי UDS (`handle_quota_cap`) וקיצוץ חבילות בקרה (`cmsg_trunc_pct`).
- חוזה כיסוי: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, קישורים קשיחים, קישורים רכים, נעילות טווח, חותמות זמן וקריאה/כתבה וקטורית), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` ו-`TtyDriver` – כולם נשמרים על ליבה יחידה ללא הזמנות מערכת ומותאמים לבדיקות Miri מחמירות.
- הידיות המתאימות: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` מחזיר את `MockSpawnRecord` של ה-pid הרלוונטי, המתעד את התוכנית, הפרמטרים, הסביבה, ספריית העבודה, הידיות השיורשו, הסימנים שהוגשו ומצב התליה.

## פירוט הערכת הביצועים

${ ./bench/detail.md }
