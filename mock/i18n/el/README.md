# hio_mock

Το ντετερμινιστικό backend χάους του hio παρέχει, για έναν βρόχο συμβάντων μονού πυρήνα, αναπαραγώγιμη έγχυση σφαλμάτων, σύστημα αρχείων και δίκτυο αποκλειστικά στη μνήμη, καθώς και ρολόι που προωθείται χειροκίνητα. Τοποθετεί την υποβολή, την ολοκλήρωση, την ακύρωση και την ανάκτηση λειτουργιών βάσει ολοκλήρωσης στον ίδιο βρόχο δοκιμής, επιτρέποντας την επαναλαμβανόμενη επαλήθευση διαδρομών όπως η μηδενική αντιγραφή, η μίσθωση buffer και η ανάκτηση σελίδων, χωρίς πραγματικό πυρήνα.

## Αξιολόγηση επιδόσεων

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Ενέσιμη αποτυχία μονοπύρηνου: Όλες οι ενέργειες αναγράφονται στην ουρά του οδηγού του ίδιου νήματος, εισάγοντας αταξία ολοκλήρωσης, σύντομες μεταφορές, εξάντλωση διαχειριζόμενων buffer και καθυστερημένες ολοκληρώσεις κατά σπόρο.
- Σελιδοποιημένος πίνακας θέσεων: Το `PagedSlab` φιλοξενεί 64 θέσεις σε-μεταφορά σε σελίδες 4KB, οι εντελώς κενές σελίδες απελευθερώνονται με βάση το επίπεδο εκθετικού κινούμενου μέσου όρου κατά την περιοδική ή χειροκίνητη ανακύκλωση· η ανακύκλωση ανυψώνει το `gen_floor`, οι καθυστερημένες ολοκληρώσεις δεν πλήττουν ξαναχρησιμοποιημένες θέσεις.
- Μηδενική αντιγραφή δύο σταδίων: το `tcp_send_zc` λαμβάνει πρώτα μια ολοκλήρωση με `MORE`, ενώ το buffer εξακολουθεί να ανήκει στον πυρήνα, και στη συνέχεια το `NOTIF` ξυπνά την εργασία και επιστρέφει το ίδιο buffer. Όταν η εργασία απορριφθεί, το διακριτικό `hio_slab::RawGuard` αφήνει την κυριότητα στη θέση και το buffer απελευθερώνεται μόλις φτάσει η ειδοποίηση.
- Ευθυγράμμιση δυνατοτήτων: η `cap()` δηλώνει μόνο τις δυνατότητες που έχουν πράγματι υλοποιηθεί· το δίκτυο στη μνήμη δεν διαθέτει περιγραφείς TLS πυρήνα, επομένως το `ktls` είναι ψευδές.
- Μπροστινό μέρος αποκλειστικά στη μνήμη: ο `MockFs` αποθηκεύει το δέντρο καταλόγων και το περιεχόμενο των αρχείων, ενώ ο `MockNet` συνδέει τα άκρα ροής μέσω κυκλικού αποθέματος byte· τα datagram υποστηρίζουν μαζική αποστολή/λήψη, τμηματική εκφόρτωση, συνδεδεμένη αποστολή/λήψη (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL και ρητά bits ECN.
- Είσοδος σήματος σε επίπεδο μνήμης: το `SignalState` διατηρεί ακρόβιωση `MockSignal` μέσω ελεύθερης λίστας θέσεων, ενώ τα `inject_signal` και `inject_signal_err` επικλειδώνουν παραδόσεις και βλάβες βάσει χάρτη σήματος· μεταξύ συνεχών `await` δεν χάνονται γεγονότα, χωρίς συστηματικές κλήσεις ούτε ατομικές εντολές.
- Χειροκίνητο ρολόι: Το `MockClock` δεν διαβάζει τον χρόνο του λειτουργικού, προωθείται από τον βρόχο δοκιμών βήμα-βήμα, κάθε βήμα προχωρά σταθερά ένα millisecond.
- Αναπαραγωγή κατά σπόρο: Ο ίδιος σπόρος `ChaosCfg` παράγει την ίδια σειρά αποτυχιών, οι μετρητές και οι αλλαγές σελίδας-θέσεων συγκρίνονται βήμα-βήμα.

## Διάταξη αρχείων

| Αρχείο                   | Περιεχόμενο                                                                                               |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | Εξαγωγές μονάδων, τα δημόσια interfaces εισάγονται όλα από τη ρίζα του πακέτου.                           |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` και τυχαία ροή.                              |
| `src/clock.rs`           | `MockClock` και σταθερά nanoseconds ανά millisecond.                                                      |
| `src/wake.rs`            | `MockWake`, καταχώριση αφύπνισης νήματος-τοπικού και αριθμός οδηγού.                                      |
| `src/signal.rs`          | `SignalState`, `MockSignal` και ελεύθερη λίστα θέσεων σήματος.                                |
| `src/topo.rs`            | `MockTopo` και σταθερή διάταξη 12 επεξεργαστών.                                                           |
| `src/fs/`                | Δέντρο καταλόγων αποκλειστικά στη μνήμη και χειριστήρες `MockFile` του `MockFs`.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | Υλοποιήσεις στη μνήμη των `FsExtDriver` και `FsBulkDirDriver`.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` και `MockUnboundSock`.                             |
| `src/net_ext.rs`         | Βελτιστοποίηση, peek και datagram διασποράς του `NetExtDriver`.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | Προσομοιώσεις των `ProcSpawnDriver`, `ShmDriver` και `TtyDriver`, καθώς και `MockSpawnRecord` / `MockShm` / `MockRawGuard`. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | Προσομοιώσεις των `MountWatchDriver`, `WatchDriver` και `UdsHandlePassDriver`. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` και μετρητές έγχυσης σφαλμάτων επέκτασης.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, ουρές λειτουργιών και διάφοροι τύποι ασύγχρονων εργασιών.                        |
| `examples/mock_chaos.rs` | Πλήρης demo: topology, μη-αντιγραφή, ακύρωση, αρχεία, ενοικιαζόμενα buffer, ανακύκλωση σελίδων και ρολόι. |

## Χρήση και interfaces

```rust
//! Οδηγεί το ντετερμινιστικό backend χάους σε ένα μόνο νήμα: διερευνά την προσομοιωμένη τοπολογία, στέλνει με μηδενική αντιγραφή δύο σταδίων,
//! ακυρώνει το future ενώ ο πυρήνας εξακολουθεί να κατέχει το buffer, μεταδίδει με ροή το προσομοιωμένο αρχείο σε προσομοιωμένο socket,
//! μισθώνει διαχειριζόμενα buffer λήψης και συρρικνώνει σελίδες θέσεων 4KB.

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

/// Σπόρος για την αναπαραγώγιμη ροή σφαλμάτων.
const SEED: u64 = 0x5eed_cafe;
/// Το ωφέλιμο φορτίο της επίδειξης μηδενικής αντιγραφής.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Το ωφέλιμο φορτίο που εγγράφεται στο προσομοιωμένο αρχείο.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Το ωφέλιμο φορτίο που τροφοδοτείται στη διαχειριζόμενη λήψη.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Αριθμός νανοδευτερολέπτων σε ένα προσομοιωμένο χιλιοστό του δευτερολέπτου.
const NS_PER_MS: u64 = 1_000_000;
/// Ο αριθμός θέσεων που υποβάλλονται στην επίδειξη συρρίκνωσης σελίδων, ο οποίος υπερβαίνει δύο σελίδες 4KB.
const BURST_CNT: usize = 130;

/// Καλεί επαναληπτικά το poll του `fut` μεταξύ των βημάτων του βρόχου, μέχρι να ολοκληρωθεί.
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

/// Εκτυπώνει την τοπολογία 12 CPU και δύο κόμβων, καθώς και μία τοποθέτηση σε πυρήνα.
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

/// Εκτελεί αποστολή μηδενικής αντιγραφής δύο σταδίων και επιστρέφει το ίδιο buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Πρώτο στάδιο: ο πυρήνας παραδίδει `MORE` και διατηρεί το buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Δεύτερο στάδιο: το `NOTIF` ξυπνά το future και επιστρέφει το ίδιο buffer.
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

/// Απορρίπτει το future μηδενικής αντιγραφής ενώ ο πυρήνας εξακολουθεί να κατέχει το buffer.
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

  // Το future έχει εξαφανιστεί, αλλά η θέση εξακολουθεί να κατέχει το buffer.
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

/// Εγγράφει ένα προσομοιωμένο αρχείο, δεσμεύει χώρο και το μεταδίδει με ροή σε ένα προσομοιωμένο socket.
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

/// Μισθώνει διαχειριζόμενα buffer λήψης και ανέχεται την εισαγόμενη εξάντληση.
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

/// Γεμίζει αρκετές σελίδες θέσεων και στη συνέχεια επιστρέφει τις κενές σελίδες στον κατανομέα.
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
  // Περιμένει να φτάσει και να απορριφθεί η καθυστερημένη ολοκλήρωση της ανακτημένης σελίδας.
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

/// Διαβάζει δύο ρολόγια και προωθεί χειροκίνητα τον χρόνο του driver.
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

/// Εκτυπώνει τους μετρητές που συλλέγει η μηχανή χάους.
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

Για πλήρες λειτουργικό παράδειγμα, δείτε [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs).

## Interfaces

### Οδηγός και πλατφόρμα

Το `MockPlatform` υλοποιεί το `Platform`: το `probe_topo` επιστρέφει `MockTopo`, το `new_driver` επιστρέφει οδηγό και handle αφύπνισης· οι σχετιζόμενοι τύποι `Topo`, `Wake` και `Driver` είναι το `MockTopo`, `MockWake` και `MockDriver` αντίστοιχα.

Το `MockDriver` κατέχει την κατάσταση του ολόκληρου δοκιμαστικού βρόχου και μπορεί να χρησιμοποιηθεί μόνο στο νήμα που το δημιούργησε.

- `new` / `with_chaos`：Δημιουργεί έναν ήρεμο οδηγό σύμφωνα με το `DriverCfg`, ή έναν με ρητή διαμόρφωση χαοτικής συμπεριφοράς· και τα δύο επιστρέφουν `Rc<Self>` και `MockWake`. Μη έγκυρη γεωμετρία `DriverCfg` απορρίπτεται με `InvalidInput` πριν καταχωρηθεί οποιαδήποτε κατάσταση οδηγού.
- `tick`: Μετακίνηση της προσωρινής ουράς στον κατάλογο σε-μεταφορά και προώθηση ενός βήματος, επιστρέφει τον αριθμό ολοκληρωμένων εργασιών στο βήμα.
- `advance_clock` / `now_ns`: Χειροκίνητη προώθηση ή ανάγνωση προσομοιωμένου χρόνου.
- `chaos_stat`: Ανάκτηση snapshot μετρητών.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: Αριθμός ενεργών θέσεων σε-μεταφορά, σελίδων 4KB, σημείο εκκίνησης γενιάς και συνολικά ανακυκλωμένες σελίδες.
- `raw_wait_slot_cnt`：Ακατέργαστος αριθμός υποδοχών αναμονής ετοιμότητας· μηδέν σημαίνει ότι δεν υπάρχει διαρροή υποδοχών.
- `tcp_pair` / `uds_pair`: Δημιουργία ζεύγους συνδεδεμένων τελιωμάτων ροής.
- `set_direct_io`: επιλέγει αν θα γίνονται αποδεκτά ανοίγματα χωρίς προσωρινή αποθήκευση.
- `take_wake_cnt` / `take_wake_record`: Ανάγνωση και μηδενισμός τοπικής καταχώρισης αφύπνισης· το δεύτερο επιστρέφει επίσης τον τελευταίο πυρήνα προέλευσης που καταχωρίστηκε μέσω `wake_from_core` στο νήμα-κατοχή.
- Υλοποίηση `Clock`: το `now_ns` προβάλλεται στο προσομοιωμένο ρολόι.
- Υλοποίηση του `IoDriver`: η `flush_submit` μετακινεί την ουρά προσωρινής συγκέντρωσης, η `submit_wait` προωθεί μόνο ένα εικονικό βήμα και αγνοεί το `timeout`, η `reclaim_idle` ανακτά αμέσως τις κενές σελίδες και η `local_wake` επιστρέφει ένα handle αφύπνισης που δείχνει σε αυτόν τον βρόχο. Το mock δεν κάνει park πραγματικά νήματα: η κατάσταση του δικτύου και των αρχείων ανήκει στο νήμα ιδιοκτήτη και, ανάμεσα σε δύο βήματα, δεν υπάρχει εξωτερική πηγή που να μπορεί να ολοκληρώσει λειτουργίες. Το απομακρυσμένο ξύπνημα κάνει μόνο `unpark` στο νήμα ιδιοκτήτη, το οποίο πρέπει να έχει τεθεί πραγματικά σε park για να παρατηρηθεί. Το πραγματικό μπλοκάρισμα θα κατέστρεφε επίσης τον ντετερμινισμό και θα καθιστούσε αδύνατο τον έλεγχο από το Miri, επομένως η σημασιολογία αναμονής απαιτεί από τον καλούντα να καλεί επαναληπτικά poll για την ολοκλήρωση και να προωθεί ξανά τον driver, και δεν πρέπει να ερμηνεύεται σύμφωνα με τη σημασιολογία μπλοκαρίσματος της `submit_wait` του πυρήνα.
- Υλοποιεί επίσης `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver` και `FsDriver`, τοποθετώντας αιτήματα αρχείων και socket στην ίδια ουρά σε-μεταφορά.

### Χαοτική διαμόρφωση και μετρητές

Το `ChaosCfg` περιγράφει τα ποσοστά αποτυχίας, τα πεδία ποσοστών κλώνονται στα 100 κατά τη ρύθμιση μέσω μεθόδων `with_*`.

- `seed`: Σπόρος αναπαραγώσιμης ροής τυχαίων.
- `reorder_pct`: Ποσοστό αταξίας ολοκλήρωσης.
- `short_io_pct`: Ποσοστό διακοπής μεταφοράς.
- `short_max_len`: Μέγιστο πλήθος bytes σύντομης μεταφοράς.
- `enobufs_pct`: Ποσοστό αποτυχίας 할당έυσης διαχειριζόμενου buffer.
- `zc_notif_delay_max`: μέγιστος αριθμός παλμών καθυστέρησης πριν από την ειδοποίηση μηδενικής αντιγραφής· ο τύπος εγγυάται μη μηδενική τιμή.
- `stale_cqe_pct`: Ποσοστό εγκατάλειψης καθυστερημένης ολοκλήρωσης.
- `reclaim_every_tick`: Κάθε πόσα ticks ανακυκλώνεται μια ελεύθερη σελίδα, μηδέν σημαίνει απενεργοποίηση.
- `new`: Ήρεμη διαμόρφωση, χωρίς ενέσιμη αποτυχία· το `Default` ισοδυναμεί με `new(0)`.
- `stress`: Έντονη διαμόρφωση, αταξία 40%, σύντομες μεταφορές 35%, όριο σύντομης μεταφοράς 64 bytes, εξάντλωση 15%, καθυστέρηση ενημέρωσης 3 ticks, καθυστερημένες 30%, ανακύκλωση κάθε 16 ticks.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: Μεμονωμένη υπέρβαση του αντίστοιχου πεδίου.

Το `ChaosStat` αποθηκεύει μετρητές: `submit_cnt` αριθμός υποβολών, `complete_cnt` αριθμός ολοκληρώσεων, `reorder_cnt` αριθμός αναδιατάξεων, `short_io_cnt` αριθμός σύντομων μεταφορών, `enobufs_cnt` αριθμός εξαντλήσεων (συνυπολογίζονται τόσο η εξάντληση της δεξαμενής όσο και η εισαγόμενη εξάντληση), `zc_more_cnt` αριθμός πρώτων ολοκληρώσεων με `MORE`, `zc_notif_cnt` αριθμός ολοκληρώσεων ειδοποίησης, `cancel_cnt` αριθμός εργασιών σε εξέλιξη που απορρίφθηκαν, `orphan_drop_cnt` αριθμός ορφανών θέσεων που απελευθερώθηκαν (συνυπολογίζονται οι ορφανές θέσεις που απελευθερώνονται κατά την ολοκλήρωση και τα μη υιοθετημένα ακραία σημεία που απελευθερώνονται κατά την καταστροφή από οποιοδήποτε νήμα), `stale_cqe_injected_cnt` αριθμός εισαγόμενων καθυστερημένων ολοκληρώσεων, `stale_cqe_ignored_cnt` αριθμός καθυστερημένων ολοκληρώσεων που απορρίφθηκαν, `reclaim_page_cnt` αριθμός ανακτημένων σελίδων.

Η `is_enobufs` ελέγχει αν ένα σφάλμα οφείλεται σε εισαγόμενη εξάντληση: ταξινομείται ως `OutOfMemory` και ο κωδικός συστήματος ισούται με τον δείκτη έγχυσης `105`. Η τιμή του σφάλματος δεν δεσμεύει μνήμη· η εξάντληση της δεξαμενής και η εισαγόμενη εξάντληση επιστρέφουν το ίδιο σφάλμα.

### Topology

Το `MockTopo` προσομοιώνει 2 κόμβους NUMA, κάθε κόμβος έχει 2 πυρήνες απόδοσης και 2 πυρήνες ενεργειακής απόδοσης, κάθε πυρήνας απόδοσης έχει 2 αδελφούς υπερνήματα, συνολικά 12 λογικοί επεξεργαστές.

- `new` / `with_cpu_li` / `Default`: Δημιουργία προεπιλεγμένης διάταξης, ή δημιουργία κατά λίστα επεξεργαστών που δίνεται από τον καλούμενο.
- `reset_pin`: Καθαρισμός καταχώρισης pin του τρέχοντος νήματος.
- `Topology`: Το `probe` επιστρέφει σταθερή διάταξη, το `allowed_cpu_li` δίνει λίστα επεξεργαστών, το `pin_current` καταγράφει τρέχοντα επεξεργαστή, το `pin_verify` επιβεβαιώνει καταχώριση.

### Αφύπνιση

Το `MockWake` είναι handle δια-νηματικής αφύπνισης, υλοποιεί `RemoteWake`.

- `wake` / `wake_from_core`: Στο νήμα-κατοχή αυξάνει μετρητή, το `wake_from_core` καταγράφει επίσης πυρήνα προέλευσης· σε άλλο νήμα και τα δύο καλούν απλώς `Thread::unpark`, χωρίς αλλαγή στον πίνακα καταχώρισης.
- Αφύπνιση που φθάνει μετά από αποδόμηση οδηγού δεν επαναδημιουργεί καταχώριση, ο τοπικός πίνακας καταχώρισης δεν παραμένει.
- Το `MockDriver::take_wake_record` διαβάζει και μηδενίζει μετρητή και τελευταίο πυρήνα προέλευσης· το `take_wake_cnt` επιστρέφει μόνο τον μετρητή, επίσης μηδενίζοντας την καταχώριση.

### Ρολόι

Το `MockClock` είναι μονότονο ρολόι που δεν διαβάζει χρόνο λειτουργικού.

- `new`: Έναυσμα στο μηδέν.
- `now_ns` / `tick_cnt`: Τρέχοντες nanoseconds και εκτελεσθέντα βήματα.
- `advance` / `advance_ns`: Προώθηση κατά χρονικό διάστημα ή αριθμό nanoseconds, κορεσμένη πρόσθεση.
- `step_tick`: Προώθηση κατά δοσμένο αριθμό nanoseconds και αύξηση βημάτων κατά ένα.
- `Clock::now_ns`: Ίσο όνομα με εγγενή μέθοδο, προβάλλεται στην ίδια ανάγνωση.

### Σύστημα αρχείων

Το `MockFs` είναι υλοποίηση εξ ολοκλήρου σε μνήμη πίσω από `FsDriver`: ρίζα στο `/`, μονοπάτια κόβονται κατά `/` και `\` και αφομοιώνονται `.` και `..`, κάθε ανοιχτό αρχείο αντιστοιχεί σε handle, ενοποίηση καταλόγου κατά όνομα. Το `MockFile` είναι handle με αριθμό, υλοποιεί `Debug`.

- Κατά το άνοιγμα ελέγχονται οι `direct`, `create`, `create_new` και `truncate`· ο γονεϊκός καταλόγος πρέπει να είναι κατάλογος. Η αποκλειστική δημιουργία επιστρέφει `AlreadyExists` όταν συναντήσει ήδη καταλημμένο όνομα (συμπεριλαμβανομένων αποκομμένων συμβολικών συνδέσμων), και δεν ακολουθούνται σύνδεσμοι στο τελευταίο τμήμα.
- Το άνοιγμα μόνο για προσθήκη χορηγεί άμεσα δικαιώματα εγγραφής, και οι εγγραφές τοποθετούνται πάντοτε στο τέλος του αρχείου· τα νέα αρχεία χρησιμοποιούν τα ψηφία δικαιωμάτων που παρέχει ο καλών, χωρίς εφαρμογή του umask του οικοδεσπότη, και το επαναάνοιγμα δεν μεταβάλλει τα ήδη υπάρχοντα δικαιώματα.
- Οι εγγραφές και αναγνώσεις ελέγχουν τα δικαιώματα σύμφωνα με τη λειτουργία ανοίγματος· οι εγγραφές προσθήκης τοποθετούνται στο τέλος του αρχείου· μια μη κενή εγγραφή επεκτείνει το αρχείο με μηδενικά· μια κενή εγγραφή επιστρέφει μηδέν, με μήκος και χρονικά στίγματα αμετάβλητα· το `file_alloc` μόνο προκρατά χωρητικότητα· το `file_set_len` προσαρμόζει το μήκος· μήκη που υπερβαίνουν τον χώρο διευθύνσεων απορρίπτονται, και αποτυχία προκράτησης επιστρέφει ανεπαρκή μνήμη.
- Οι καταχωρισμένες ακατέργαστες χειρολαβές διατηρούν τη λειτουργία ανοίγματος και την επιβίωση του inode που είχαν κατά την καταχώριση· μπορούν να αναληφθούν μόνο μία φορά, και το κλείσιμο μετά την ανάληψη απελευθερώνει την προηγούμενη αναφορά.
- Οι κατάλογοι καλύπτουν δημιουργία, αναкурсική δημιουργία, διαγραφή αρχείου, διαγραφή κενού καταλόγου, μετονομασία, συγχρονισμό καταλόγου και ενοποίηση· η ρίζα δεν μπορεί να διαγραφεί ή να μετονομαστεί, η μετονομασία δεν επιτρέπει μετακίνηση καταλόγου στο υποδέντρο του.
- Μονοπάτι μη-εγκυρούμενο UTF-8, υπέρβαση εύρους address space, μη-κενός κατάλογος κ.λπ. μαπώνονται στο αντίστοιχο `io::ErrorKind`.

Ο συσχετισμένος τύπος `File` του `FsDriver` είναι `MockFile`· οι μέθοδοι περιλαμβάνουν `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, καθώς και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

Το `SendFileDriver` `send_file_raw` διαβάζει συγκεκριμένο εύρος από προσομοιωμένο αρχείο και γράφει σε τελειωματικό ροής, επιστρέφοντας πραγματικό πλήθος bytes.

### Pool buffer και socket

Το `MockBufPool` δημιουργείται από `NetDriver::buf_pool_new`, αποθηκεύει σταθερό αριθμό μηδενικών τμημάτων.

- `total_cap` / `buf_len` / `free_cnt`: Συνολικό πλήθος τμημάτων, bytes ανά τμήμα και τρέχοντες ελεύθεροι.
- Η αποτυχία απόκτησης μπλοκ αναφέρει `ENOBUFS`, και η εισαγόμενη εξάντληση οδηγεί στο ίδιο σφάλμα· το `buf_acquire` και όλες οι διαδρομές διαχειριζόμενης λήψης μοιράζονται τον ίδιο μετρητή εγχύσεων, επομένως η εξάντληση της δεξαμενής στη διαχειριζόμενη λήψη πακέτων UDP είναι επίσης ορατή στο mock.
- Το `MockManagedBuf` είναι εκμισθωμένο τμήμα: το `as_slice` δίνει πρωταρχικό prefix, το `cap` δίνει πλήρη χωρητικότητα τμήματος, υλοποιεί `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut` και `SetLen`· κατά την αφομοίωση επιστρέφει το τμήμα στο pool.

Το `MockSock` είναι ένα handle socket εγγεγραμμένο στον driver. Το `MockUnboundSock` είναι ένα handle που άνοιξε ο driver αλλά δεν έχει παραδοθεί ακόμη στον βρόχο συμβάντων· η `sock_adopt` ελέγχει τον driver και το νήμα ιδιοκτήτη, ενώ για ξένο handle αναφέρει `Unsupported`. Τα handles που έχουν γίνει αποδεκτά αλλά δεν έχουν υιοθετηθεί, είτε καταστραφούν στο τρέχον νήμα είτε σε άλλο, εγγράφουν τον αριθμό του ακραίου σημείου στην κοινόχρηστη ουρά απελευθέρωσης του driver, και ο driver τα απελευθερώνει στο επόμενο βήμα του, σύμφωνα με το συμβόλαιο `Send` και γραμμικής κυριότητας του `UnboundSock`.

Οι μέθοδοι του `NetDriver` είναι `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` και `sock_close`, οι δύο μέθοδοι λήψης από standard library socket επιστρέφουν `Unsupported`.

Το `TcpDriver` επαναπροσδιορίζει τα `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`· το `tcp_connect_with` πρώτα συνδέεται και έπειτα στέλνει το buffer. Οι συνδέσεις που αποδεκτούν από ακρόαση wildcard χρησιμοποιούν ως τοπική διεύθυνση τον προορισμό κλήσης του πελάτη· όταν εξαντληθούν οι προσωρινές θύρες, η δέσμευση αποτυγχάνει με `AddrInUse`. Η εκτέλεση accept σε socket ροής χωρίς προηγούμενη κλήση στο `listen` ολοκληρώνεται με `InvalidInput`.

Το `UdpDriver` καλύπτει τα `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch` και `udp_send_gso`, ενώ υπάρχουν επίσης μη μπλοκάρισμα εκδοχές: `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch` και `try_send_gso`. Το `udp_recv_meta_from` και οι διαδρομές παρτίδας αναφέρουν τα ίδια μεταδεδομένα: το `len` δεν υπερβαίνει τη χωρητικότητα του buffer λήψης, το `truncated` σημαίνει ότι το datagram κόπηκε, το μέγεθος τμήματος και τα bit ECN διατηρούνται αμετάβλητα· το προεπιλεγμένο `udp_recv_managed_from` αποκτά μπλοκ μέσω `buf_acquire`, κοινοποιώντας εγχύσεις εξάντλησης με τις υπόλοιπες διαχειριζόμενες αποκτές. Το προεπιλεγμένο φορτίο τμήματος είναι 1472 bytes, οι προσωρινές θύρες datagram αποδίδονται αρχίζοντας από 50000, και σε εξάντληση το bind επιστρέφει `AddrInUse`.

Το `UdsDriver` καλύπτει `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`· πίνακα λίστας listening διασφαλίζει ότι το ίδιο μονοπάτι δεσμεύεται μόνο μια φορά, τοπικές διεύθυνσεις αναπαρίστανται με μη-καθορισμένη διεύθυνση.

### Έκτατη προσομοίωση χάους

- `ExtChaosCfg` και `ExtChaosStat`: εισάγουν ξεχωριστά υπέρχειμα ακρόβιωσης καταλόγου (`watch_overflow_pct`), αταξία (`watch_reorder_pct`), σύγκρουση byte lock (`lock_conflict_pct`), όριο ποσότητας handles UDS (`handle_quota_cap`) και αποκοπή ελεγκτικών μηνυμάτων (`cmsg_trunc_pct`).
- Κάλυψη συμβολαίων: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, σκληροί σύνδεσμοι, μαλακοί σύνδεσμοι, κλειδώματα εύρους, χρονόσημοι και διανυσματικές αναγνώσεις/εγγραφές), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver` και `TtyDriver`· όλα σε single-core χωρίς συστηματικές κλήσεις και συμβατά με αυστηρούς ελέγχους Miri.
- Αντιστοιχούντες handles: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`· το `MockDriver::proc_record` επιστρέφει το `MockSpawnRecord` του συγκεκριμένου pid, καταγράφοντας πρόγραμμα, παράμετροι, περιβάλλον, κατάλογο εργασίας, κληρονομημένα handles, αποσταλθέντα σήματα και κατάσταση αναστολής.

## Λεπτομέρειες αξιολόγησης επιδόσεων

${ ./bench/detail.md }
