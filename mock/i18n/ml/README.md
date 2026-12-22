# hio_mock

hio-യുടെ നിശ്ചിത ചോസ് ബാക്കെൻഡ്, ഏക-കോർ ഇവന്റ് ലൂപ്പിന് പുനർനിർമ്മിക്കാവുന്ന തവർ ഇൻജക്ഷൻ, ശുദ്ധ ഓർമ്മയിലുള്ള ഫയൽ സിസ്റ്റവും നെറ്റ്വർക്കും, കൈകൊണ്ട് മുന്നോട്ട് നയിക്കുന്ന ക്ലോക്ക് നൽകുന്നു. ഇത് തീർച്ചതല പ്രവർത്തനങ്ങളുടെ സമർപ്പണം, തീർച്ച, റദ്ദാക്കൽ, തിരിച്ചുപിടിക്കൽ എന്നിവ ഒരേ ടെസ്റ്റ് ലൂപ്പിൽ ചേർക്കുന്നു, അതിലൂടെ സിസ്റോപ്പി, ബഫർ ലോൺ, പേജ് തിരിച്ചുപിടിക്കൽ തുടങ്ങിയ പാതകൾ യഥാർത്ഥ കേർണൽ ഇല്ലാതെ ആവൃത്തികൊണ്ട് പരിശോധിക്കാൻ കഴിയുന്നു.

## പ്രകടന നിരീക്ഷണം

${ ./bench.md }

## കോർ ഫീച്ചറുകൾ

- ഫിംഗിൾ ഫെയിൽഓവർ ഇൻജെക്ഷൻ: എല്ലാ ഓപറേഷനുകളും ഒരേ ത്രെഡിലെ ഡ്രൈവറിൽ ക്യൂവ് ചെയ്യുന്നു, സീഡ പ്രകാരം റീഓർഡർഡ് കംപ്ലീഷൻ, ഷോർട്ട് ട്രാൻസ്മിഷൻ, മാനേജഡ് ബഫർ എക്സോസ്റ്റൻ, റെടാർഡഡ് കംപ്ലീഷൻ എന്നിവ ഇൻജെക്റ്റു ചെയ്യുന്നു.
- പേജഡ് സ്ലോട്ട് ടേബിൾ: `PagedSlab` 4KB പേജിൽ 64 ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ടുകൾ കരുത്തുന്നു, പൂർണ്ണമായും ശൂന്യമായ പേജുകൾ എക്സ്പോണൻഷ്യൽ മൂവിംഗ് ആവറേജ് വാട്ടർമാർക്ക് പ്രകാരം പെരിവഡിക് റികോവറി അല്ലെങ്കിൽ മാനുവൽ റികോവറി സമയത്ത് പുറംകാഴ്ച ചെയ്യുന്നു; റികോവറി `gen_floor` ഉയർത്തുന്നു, റെടാർഡഡ് കംപ്ലീഷൻ റീയൂസ്ഡ് സ്ലോട്ടിനെ ഹിറ്റ് ചെയ്യില്ല.
- രണ്ട് ഘട്ട സിസ്റോപ്പി: `tcp_send_zc` ആദ്യം `MORE` ഉള്ള തീർച്ച നേടുന്നു, ബഫർ ഇനിയും കേർണൽ നൽകുന്നു, തുടർന്ന് `NOTIF` ടാസ്ക് ഉണർത്തുന്നു ഒരേ ബ്ലോക്ക് തിരിച്ചുപിടിക്കുന്നു; ടാസ്ക് ഉപേക്ഷിക്കപ്പെടുമ്പോൾ, `hio_slab::RawGuard` ടോക്കൺ അവകാശം സ്ലോട്ടിൽ വിടുന്നു, അറിയിപ്പ് എത്തുമ്പോൾ മാത്രം വിടുന്നു.
- കഴിവ് ക്രമീകരണം: `cap()` യഥാർത്ഥ നടപ്പിലെ കഴിവുകൾ മാത്രം പ്രഖ്യാപിക്കുന്നു, ഓർമ്മ നെറ്റ്വർക്കിൽ കേർണൽ TLS ഡിസ്ക്രിപ്റ്റർ ഇല്ല, അതിനാൽ `ktls` തെറ്റ്.
- ശുദ്ധ മെമ്മറി ബാക്കൻഡ്: `MockFs` ഡയറക്ടറി വൃക്ഷവും ഫയൽ ഉള്ളടക്കവും സൂക്ഷിക്കുന്നു; `MockNet` ബൈറ്റ് റിംഗുകൾ ഉപയോഗിച്ച് സ്ട്രീം എൻഡ്പോയിന്റുകൾ കണക്റ്റ് ചെയ്യുന്നു. ഡാറ്റാഗ്രാമുകൾക്ക് ബാച്ച് അയക്കൽ/സ്വീകരണം, സെഗ്‌മെന്റ് അൺലോഡിംഗ്, കണക്റ്റഡ് അയക്കൽ/സ്വീകരണം (`udp_send_connected`/`try_send_connected`/`udp_recv_connected`/`try_recv_connected`), TTL, എക്സ്പ്ലിസിറ്റ് കൺജെഷൻ നോട്ടിഫിക്കേഷൻ ബിറ്റ് എന്നിവ പിന്തുണയ്ക്കുന്നു.
- മെമ്മറി-സ്റ്റേറ്റ് സിഗ്നൽ ഇൻജക്ഷൻ: `SignalState` സോട്ട് ഫ്രീ ലിസ്റ്റ് ഉപയോഗിച്ച് `MockSignal` നിരീക്ഷണം നിലനിർത്തുന്നു; `inject_signal` ഉം `inject_signal_err`-ഉം സിഗ്നൽ ബിറ്റ്മേപ്പ് പ്രകാരം ലാച്ച് ഡെലിവറിയും ഫോൾട്ടും നടത്തുന്നു; തുടർച്ചയായ `await`-കൾക്കിടയിൽ ഇവന്റുകൾ നഷ്ടപ്പെടുന്നില്ല; സിസ്റ്റം കോളുകളും ആറ്റോമിക് ഇൻസ്റ്റർക്ഷനുകളും ആവശ്യമില്ല.
- മാനുവൽ ക്ലോക്ക്: `MockClock` ഓപ്പറേറ്റിംഗ് സിസ്റ്റം സമയം വായിക്കുന്നില്ല, ടെസ്റ്റിംഗ് ലുപ്പ് സ്പെഷ് പ്രകാരം പ്രൊഗ്രസ് ചെയ്യുന്നു, ഡ്രൈവർ ഓരോ സ്പെഷിലെ ഫിക്സ്ഡ് ഒരു മില്ലിസെക്കൻഡ് മുന്നോട്ട് പോകുന്നു.
- സീഡ് പ്രതിവർത്തനക്ഷമ: ഒരേ `ChaosCfg` സീഡ് ഒരേ ഫെയിൽഓവർ സീക്വൻസ് സൃഷ്ടിക്കുന്നു, കൗണ്ടറുകളും സ്ലോട്ട് പേജ് മാറ്റങ്ങളും ഓരോ തവണയും താരതമ്യം ചെയ്യാം.

## ഫയൽ ലേഔട്ട്

| ഫയൽ                      | കണ്ടൻ്റ്                                                                                     |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | മോഡ്യൂൾ എക്സ്പോർട്ടുകൾ, പബ്ലിക് ഇന്റർഫേസ് എല്ലാം പാക്ക് റൂട്ടിൽ നിന്ന് ഇംപോർട്ട് ചെയ്യുന്നു. |
| `src/chaos.rs`           | `ChaosCfg`, `ChaosStat`, `is_enobufs` എന്നിവയും റേൻഡം സ്ട്രീവും.                              |
| `src/clock.rs`           | `MockClock` ഉം ഓരോ മില്ലിസെക്കൻഡിനും നാനോസെക്കൻഡ് കോൺസ്റ്റന്റും.                             |
| `src/wake.rs`            | `MockWake`, ത്രെഡ് ലോക്കൽ വേക്കിംഗ് റജിസ്ട്രേഷനും ഡ്രൈവർ നമ്പറും.                            |
| `src/signal.rs`          | `SignalState`, `MockSignal` എന്നിവയും സിഗ്നൽ സോട്ട് ഫ്രീ ലിസ്റ്റും.                                |
| `src/topo.rs`            | `MockTopo` ഉം ഫിക്സ്ഡ് 12 പ്രൊസസർ ലേഔട്ടും.                                                  |
| `src/fs/`                | `MockFs` ശുദ്ധ മെമ്മറി ഡയറക്ടറി വൃക്ഷവും `MockFile` ഹാൻഡിലുകളും.                                     |
| `src/fs_ext.rs`、`src/fs_bulk.rs` | `FsExtDriver`, `FsBulkDirDriver` എന്നിവയുടെ മെമ്മറി നടപ്പിലാക്കലുകൾ.                     |
| `src/net.rs`             | `MockNet`, `MockBufPool`, `MockManagedBuf`, `MockSock` ഉം `MockUnboundSock` ഉം.              |
| `src/net_ext.rs`         | `NetExtDriver`-ന്റെ ട്യൂണിംഗ്, പീക്കിംഗ്, ഹാഷ് ചെയ്ത ഡാറ്റാഗ്രാമുകൾ.                                      |
| `src/proc.rs`、`src/shm.rs`、`src/tty.rs` | `ProcSpawnDriver`, `ShmDriver`, `TtyDriver` എന്നിവയുടെ സിമുലേഷനുകളും `MockSpawnRecord` / `MockShm` / `MockRawGuard` എന്നിവയും. |
| `src/mount.rs`、`src/watch.rs`、`src/uds_pass.rs` | `MountWatchDriver`, `WatchDriver`, `UdsHandlePassDriver` എന്നിവയുടെ സിമുലേഷനുകൾ. |
| `src/ext.rs`             | `ExtChaosCfg`, `ExtChaosStat` എന്നിവയും എക്സ്റ്റൻഷൻ ഫോൾട്ട് ഇൻജക്ഷൻ കൗണ്ടുകളും.                            |
| `src/driver/`            | `MockDriver`, `MockPlatform`, പ്രവർത്തന ക്യൂയും വിവിധ അസിങ്ക് ടാസ്കുകളും.                        |
| `examples/mock_chaos.rs` | പൂർണ്ണ ഡെമോ: ടോപോളജി, പൂർണ്ണ കോപ്പി, കാൻസൽ, ഫയൽ, ലീസ്ഡ് ബഫർ, പേജ് റികോവറി, ക്ലോക്ക്.         |

## ഉപയോഗവും ഇന്റർഫേസും

```rust
//! ഏക-ത്രുട് പാതയിൽ നിശ്ചിത ചോസ് ബാക്കെൻഡ് പ്രവർത്തനം നടത്തുന്നു: സിമുലേറ്റഡ് ടോപ്പോളജി പരിശോധിക്കുന്നു, രണ്ട് ഘട്ട സിസ്റോപ്പി അയക്കൽ,
//! കേർണൽ ബഫർ ഇനിയും നൽകുമ്പോൾ ഫ്യൂച്ചർ റദ്ദാക്കുന്നു, സിമുലേറ്റഡ് ഫയൽ സിമുലേറ്റഡ് സോക്കറ്റിലേക്ക് സ്ട്രീം ചെയ്യുന്നു,
//! മാനേജ്ഡ് റിസീവ് ബഫർ ലോൺ ചെയ്ത് 4KB സെറ്റ് പേജുകൾ ചുരുക്കുന്നു.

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

/// പുനർനിർമ്മിക്കാവുന്ന തവർ സ്ട്രീമിന്റെ സീഡ്.
const SEED: u64 = 0x5eed_cafe;
/// സിസ്റോപ്പി ഡെമോയ്ക്കുള്ള പേലോഡ്.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// സിമുലേറ്റഡ് ഫയലിലേക്ക് എഴുതാനുള്ള പേലോഡ്.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// മാനേജ്ഡ് റിസീവിലേക്ക് നൽകാനുള്ള പേലോഡ്.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// ഒരു സിമുലേറ്റഡ് മില്ലിസെക്കൻഡിലെ നാനോസെക്കൻഡ് എണ്ണം.
const NS_PER_MS: u64 = 1_000_000;
/// പേജ് ചുരുക്കൽ ഡെമോയിൽ സമർപ്പിച്ച സെറ്റ് എണ്ണം, രണ്ട് 4KB പേജുകളെ മറികടക്കുന്നു.
const BURST_CNT: usize = 130;

/// ലൂപ്പ് ഷേഡുകൾ തമ്മിൽ `fut` പോൾ ചെയ്യുന്നു, തീർച്ചയാകൂസ്വരെ.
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

/// 12 CPU, രണ്ട് നോഡുകൾ ഉള്ള ടോപ്പോളജിയും ഒരു കോർ പ്ലേസ്മെന്റും പ്രിന്റ് ചെയ്യുന്നു.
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

/// രണ്ട് ഘട്ട സിസ്റോപ്പി അയക്കൽ നടത്തി ഒരേ ബഫർ ബ്ലോക്ക് തിരിച്ചുനൽകുന്നു.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // ആദ്യ ഘട്ടം: കേർണൽ `MORE` നൽകി ബഫർ നിലനിർത്തുന്നു.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // രണ്ടാം ഘട്ടം: `NOTIF` ഫ്യൂച്ചർ ഉണർത്തി ഒരേ ബഫർ ബ്ലോക്ക് തിരിച്ചുനൽകുന്നു.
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

/// കേർണൽ ബഫർ ഇനിയും നൽകുമ്പോൾ സിസ്റോപ്പി ഫ്യൂച്ചർ ഉപേക്ഷിക്കുന്നു.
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

  // ഫ്യൂച്ചർ ഇല്ലാതെ പോയി, പക്ഷേ സെറ്റ് ഇനിയും ബഫർ നൽകുന്നു.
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

/// സിമുലേറ്റഡ് ഫയലിൽ എഴുതി, സ്ഥലം നിക്ഷേപിച്ച്, അത് സിമുലേറ്റഡ് സോക്കറ്റിലേക്ക് സ്ട്രീം ചെയ്യുന്നു.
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

/// മാനേജ്ഡ് റിസീവ് ബഫർ ലോൺ ചെയ്ത് ഇൻജക്റ്റ് ചെയ്ത നില താങ്ങുന്നു.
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

/// അനേകം സെറ്റ് പേജുകൾ നിറച്ചിട്ട്, ഖാലി പേജുകൾ അലോക്കേറ്ററിന് തിരിച്ചുനൽകുന്നു.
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
  // തിരിച്ചുപിടിച്ച പേജിന്റെ വൈകിയ തീർച്ച എത്തി ഉപേക്ഷിക്കപ്പെടുന്നത് കാത്തിരിക്കുന്നു.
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

/// രണ്ട് ക്ലോക്കുകൾ വായിച്ച് ഡ്രൈവർ സമയം കൈകൊണ്ട് മുന്നോട്ട് നയിക്കുന്നു.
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

/// ചോസ് എഞ്ചിൻ ശേഖരിച്ച കൗണ്ടറുകൾ പ്രിന്റ് ചെയ്യുന്നു.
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

പൂർണമായി പ്രവർത്തിക്കുന്ന ഡെമോയ്ക്ക് [examples/mock_chaos.rs](https://atomgit.com/anydb/hio-core/blob/main/mock/examples/mock_chaos.rs) കാണുക.

## ഇന്റർഫേസ്

### ഡ്രൈവറും പ്ലാറ്റ്ഫോമും

`MockPlatform` `Platform` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു: `probe_topo` `MockTopo` തിരികെ നൽകുന്നു, `new_driver` ഡ്രൈവറും വേക്കിംഗ് ഹാൻഡിലും തിരികെ നൽകുന്നു; അസോഷിയേറ്റഡ് ടൈപ്പുകൾ `Topo`, `Wake`, `Driver` യഥാക്രമം `MockTopo`, `MockWake`, `MockDriver` ആണ്.

`MockDriver` പൂർണ്ണ ടെസ്റ്റിംഗ് ലുപ്പിന്റെ സാറ്റസ് പിടിച്ചിരിക്കുന്നു, അത് സൃഷ്ടിച്ച ത്രെഡിൽ മാത്രമേ ഉപയോഗിക്കൂ.

- `new` / `with_chaos`：`DriverCfg` പ്രകാരം ശാന്തമായ ഡ്രൈവർ സൃഷ്ടിക്കുകയോ, വ്യക്തമായ കെയോസ് കോൺഫിഗറേഷൻ ഉൾപ്പെടുത്തുകയോ ചെയ്യുന്നു; രണ്ടും `Rc<Self>`-ഉം `MockWake`-ഉം തിരികെ നൽകുന്നു. അസാധുവായ `DriverCfg` ജ്യാമിതി ഏതെങ്കിലും ഡ്രൈവർ അവസ്ഥ രജിസ്റ്റർ ചെയ്യുന്നതിന് മുൻപ് തന്നെ `InvalidInput` വഴി നിരസിക്കപ്പെടുന്നു.
- `tick`: സ്റ്റേജഡ് ക്യൂ ഇൻ-ഫ്ലൈറ്റ് ലിസ്റ്റിലേക്ക് മാറ്റി ഒരു ഫിസിക്സ് ചെയ്യുന്നു, ഈ സ്പെഷിലെ കംപ്ലീറ്റ് ചെയ്ത ഓപറേഷൻ അളവ് തിരികെ നൽകുന്നു.
- `advance_clock` / `now_ns`: മാനുവൽ പ്രൊഗ്രസ് അല്ലെങ്കിൽ സിമുലേറ്റഡ് സമയം വായിക്കുക.
- `chaos_stat`: കൗണ്ടർ സ്നാപ്പ്ഷോട്ട് റീട്രീവ് ചെയ്യുക.
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`: ഇൻ-ഫ്ലൈറ്റ് സ്ലോട്ട് എണ്ണം, 4KB പേജ് എണ്ണം, ജനറേഷൻ ഫ്ലോർ, കണിക്കുലേറ്റീവ് റികോവർഡ് പേജ് എണ്ണം.
- `raw_wait_slot_cnt`：മൂല സജ്ജത കാത്തിരിപ്പ് സ്ലോട്ടുകളുടെ എണ്ണം; പൂജ്യമാണെങ്കിൽ സ്ലോട്ട് ചോർച്ചയില്ലെന്ന് അർത്ഥം.
- `tcp_pair` / `uds_pair`: ഒരു കണക്റ്റഡ് സ്റ്റ്രീം എൻഡ്പോയിന്റ് പെയർ ജനറേറ്റ് ചെയ്യുക.
- `set_direct_io`: ബഫർ ഇല്ലാത്ത ഓപ്പൻ സ്വീകരിക്കുകയോ അല്ലെങ്കിൽ അല്ലേയോ തിരഞ്ഞെടുക്കുന്നു.
- `take_wake_cnt` / `take_wake_record`: ലോക്കൽ വേക്കിംഗ് റെക്കോർഡ് വായിച്ച് സിരോ ചെയ്യുക; തുടർനടപ്പ് ഓണർ ത്രെഡിൽ `wake_from_core` വഴി റജിസ്റ്റർ ചെയ്ത അവസാന സോഴ്സ് കോർ തിരികെ നൽകുന്നു.
- `Clock` ഇംപ്ലിമെൻ്റ്: `now_ns` സിമുലേറ്റഡ് ക്ലോക്കിലേക്ക് ഫോർവേഡ് ചെയ്യുന്നു.
- `IoDriver` നടപ്പ്: `flush_submit` സ്റ്റേജ് ചെയ്ത ക്യൂ നീക്കുന്നു, `submit_wait` ഒരു വാർച്ചാലിക ഷേഡ് മാത്രം മുന്നോട്ട് നയിച്ച് `timeout` അവഗണിക്കുന്നു, `reclaim_idle` ഖാലി പേജുകൾ ഉടൻ തിരിച്ചുപിടിക്കുന്നു, `local_wake` ഏത് ലൂപ്പിലേക്കുള്ള വേക്ക് ഹാൻഡിൾ നൽകുന്നു. mock യഥാർത്ഥ ത്രെഡുകൾ park ചെയ്യുന്നില്ല: നെറ്റ്വർക്കും ഫയൽ സ്ഥിതികളും ഉടമ ത്രെഡിന് ഉള്ളവയാണ്, രണ്ട് ഷേഡുകൾ തമ്മിൽ പ്രവർത്തനം തീർച്ചയാക്കുന്ന ബാഹ്യ സ്രോതസ്സ് ഒന്നുമില്ല; റീമോറ്റ് വേക്ക് ഉടമ ത്രെഡിന് `unpark` മാത്രം ചെയ്യുന്നു, യഥാർത്ഥ park ചെയ്താൽ മാത്രം നിരീക്ഷിക്കാൻ കഴിയും. യഥാർത്ഥ ബ്ലോക്കിംഗ് നിശ്ചിതതകെ തകരാറിലാക്കി Miri പരിശോധനയും അസാധ്യമാക്കും, അതിനാൽ കാത്തിരിപ്പ് സെമന്റിക്സ് വിളിച്ചയാളൻ പൂർത്തീകരണം പോൾ ചെയ്ത് വീണ്ടും മുന്നോട്ട് നയിക്കേണ്ടതുണ്ട്, കേർണൽ `submit_wait`-ന്റെ ബ്ലോക്കിംഗ് സെമന്റിക്സായി വ്യാഖ്യാനിക്കരുത്.
- ഒരേസമയം `NetDriver`, `TcpDriver`, `UdpDriver`, `UdsDriver`, `SendFileDriver`, `FsDriver` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു, ഫയലുകളും സോക്കറ്റുകളും ഒരേ ഇൻ-ഫ്ലൈറ്റ് ലിസ്റ്റിൽ ക്യൂവ് ചെയ്യുന്നു.

### ചോസ് കോൺഫിഗും കൗണ്ടറുകളും

`ChaosCfg` ഫെയിൽഓർ റേറ്റുകൾ വിവരിക്കുന്നു, പർസെൻ്റേജ് ഫീൽഡുകൾ `with_*` മെത്തോഡുകൾ വഴി സെറ്റ് ചെയ്യുമ്പോൾ 100-ൽ ക്ലാമ്പ് ചെയ്യുന്നു.

- `seed`: പ്രതിവർത്തനക്ഷമ റാൻഡം സ്ട്രീത്തിന്റെ സീഡ്.
- `reorder_pct`: കംപ്ലീഷൻ റീഓർഡറിംഗിന്റെ പർസെൻ്റേജ്.
- `short_io_pct`: ട്രാൻസ്മിഷൻ ട്രങ്കേറ്റ് ചെയ്യപ്പെടുന്ന പർസെൻ്റേജ്.
- `short_max_len`: ഷോർട്ട് ട്രാൻസ്മിഷന്റെ മാക്സIMUM ബൈറ്റ് എണ്ണം.
- `enobufs_pct`: മാനേജഡ് ബഫർ അലോകേഷൻ ഫേൽ ചെയ്യുന്ന പർസെൻ്റേജ്.
- `zc_notif_delay_max`: സീറോ-കോപ്പി നോട്ടിഫിക്കേഷന് മുൻപുള്ള പരമാവധി വൈകിപ്പ് ടിക്ക് എണ്ണം; ടൈപ്പ് ഇത് പൂജ്യമല്ലെന്ന് ഉറപ്പാക്കുന്നു.
- `stale_cqe_pct`: റെടാർഡഡ് കംപ്ലീഷൻ ഇടംവിടുന്ന പർസെൻ്റേജ്.
- `reclaim_every_tick`: ഏത് ടിക്കുകൾ കഴിഞ്ഞ് ഐഡിൾ പേജുകൾ റികോവർ ചെയ്യണം, സിരോ അർത്ഥം ഓഫ്.
- `new`: ശാന്ത കോൺഫിഗ്, ഫെയിൽഓർ ഇൻജെക്ട് ചെയ്യുന്നില്ല; `Default` `new(0)`-ന് തുല്യം.
- `stress`: ഉയർന്ന ഇന്റൻസിറ്റി കോൺഫിഗ്, റീഓർഡർ 40%, ഷോർട്ട് ട്രാൻസ്മിഷൻ 35%, ഷോർട്ട് ട്രാൻസ്മിഷൻ ലിമിറ്റ് 64 ബൈറ്റ്, എക്സോസ്റ്റൻ 15%, നോട്ടിഫിക്കേഷൻ ഡെലേ 3 ടിക്കുകൾ, റെടാർഡഡ് 30%, ഓരോ 16 ടിക്കുകളിലും റികോവർ.
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`: ഓരോ ഫീൽഡുകളും ഓവർറൈഡ് ചെയ്യുക.

`ChaosStat` കൗണ്ടറുകൾ സൂക്ഷിക്കുന്നു: `submit_cnt` സമർപ്പണം എണ്ണം, `complete_cnt` തീർച്ച എണ്ണം, `reorder_cnt` ക്രമക്കേടി എണ്ണം, `short_io_cnt` കുറച്ച അയവ് എണ്ണം, `enobufs_cnt` നില എണ്ണം (പൂൾ നിലയും ഇൻജക്റ്റ് ചെയ്ത നിലയും ഇരുവശവും കണക്കിലെടുക്കുന്നു), `zc_more_cnt` `MORE` ഉള്ള ആദ്യ തീർച്ച എണ്ണം, `zc_notif_cnt` അറിയിപ്പ് തീർച്ച എണ്ണം, `cancel_cnt` പ്രവർത്തനത്തിലുള്ള ടാസ്കുകൾ ഉപേക്ഷിച്ച എണ്ണം, `orphan_drop_cnt` വിട്ട ഓർഫൻ സെറ്റ് എണ്ണം (തീർച്ചയ്ക്ക് വിട്ട ഓർഫൻ സെറ്റുകളും ഏത് ത്രെഡിലെ വിഘടനത്തിലും വിട്ട സ്വീകരിക്കപ്പെടാത്ത എൻഡ്‌പോയിന്റുകളും കണക്കിലെടുക്കുന്നു), `stale_cqe_injected_cnt` ഇൻജക്റ്റ് ചെയ്ത വൈകിയ തീർച്ച എണ്ണം, `stale_cqe_ignored_cnt` ഉപേക്ഷിച്ച വൈകിയ തീർച്ച എണ്ണം, `reclaim_page_cnt` തിരിച്ചുപിടിച്ച പേജ് എണ്ണം.

`is_enobufs` പിശക് ഇൻജക്റ്റ് ചെയ്ത നിലയാണോ എന്ന് പരിശോധിക്കുന്നു: `OutOfMemory` എന്നിങ്ങനെ തരംതിരിച്ചിരിക്കുന്നു, സിസ്റ്റം കോഡ് ഇൻജക്ഷൻ റൂപം `105`-ന് തുല്യം. പിശക് വാല്യൂ സിസ്റോ അലോക്കേഷൻ, പൂൾ നിലയും ഇൻജക്റ്റ് ചെയ്ത നിലയും ഒരേ പിശക് തിരികെ നൽകുന്നു.

### ടോപോളജി

`MockTopo` 2 NUMA നോഡുകൾ സിമുലേറ്റ് ചെയ്യുന്നു, ഓരോ നോഡിലും 2 പെർഫോർമൻസ് കോറുകളും 2 ഇഫിഷൻസി കോറുകളും, ഓരോ പെർഫോർമൻസ് കോറിലും 2 ഹൈപ്പർത്ത്രെഡിംഗ് ബ്രദർസും, ആകെ 12 ലോജിക്കൽ പ്രൊസസറുകൾ.

- `new` / `with_cpu_li` / `Default`: ഡിഫോൾട്ട് ലേഔട്ട് സൃഷ്ടിക്കുക, അല്ലെങ്കിൽ കോളിംഗർ നൽകിയ പ്രൊസസർ ലിസ്റ്റ് പ്രകാരം സൃഷ്ടിക്കുക.
- `reset_pin`: നിലവിലെ ത്രെഡിന്റെ പിൻനിംഗ് റെക്കോർഡ് ക്ലീർ ചെയ്യുക.
- `Topology`: `probe` ഫിക്സ്ഡ് ലേഔട്ട് തിരികെ നൽകുന്നു, `allowed_cpu_li` പ്രൊസസർ ലിസ്റ്റ് നൽകുന്നു, `pin_current` നിലവിലെ പ്രൊസസർ റെക്കോർഡ് ചെയ്യുന്നു, `pin_verify` റെക്കോർഡ് പരിശോധിക്കുന്നു.

### വേക്കിംഗ്

`MockWake` ക്രോസ്-ത്രിഡ് വേക്കിംഗ് ഹാൻഡിൾ ആണ്, `RemoteWake` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു.

- `wake` / `wake_from_core`: ഓണർ ത്രെഡിൽ കൗണ്ട് കൂട്ടുന്നു, `wake_from_core` സോഴ്സ് കോറും റെക്കോർഡ് ചെയ്യുന്നു; മറ്റുള്ള ത്രെഡുകളിൽ രണ്ടും `Thread::unpark` മാത്രം വിളിക്കുന്നു, റജിസ്റ്ററി മോഡിഫൈ ചെയ്യുന്നില്ല.
- ഡ്രൈവർ ഡിസ്റ്റെക്റ്റ് ചെയ്ത ശേഷം എത്തുന്ന വേക്കുകൾ റജിസ്ട്രേഷൻ റീക്രീട്ട് ചെയ്യില്ല, ത്രെഡ് ലോക്കൽ റജിസ്റ്ററി റെമെയ്ൻ ചെയ്യില്ല.
- `MockDriver::take_wake_record` കൗണ്ടും അവസാന സോഴ്സ് കോറും വായിച്ച് സിരോ ചെയ്യുന്നു; `take_wake_cnt` കൗണ്ട് മാത്രം തിരികെ നൽകുന്നു, അതേ റെക്കോർഡും സിരോ ചെയ്യുന്നു.

### ക്ലോക്ക്

`MockClock` ഓപ്പറേറ്റിംഗ് സിസ്റ്റം സമയം വായിക്കാത്ത മൊണോടോണിക് ക്ലോക്ക് ആണ്.

- `new`: സിരോ ടൈം റിഫറൻസിൽ നിൽക്കുന്നു.
- `now_ns` / `tick_cnt`: നിലവിലെ നാനോസെക്കൻഡ് എണ്ണവും ഏകസിറ്റ് ചെയ്ത സ്റ്റെപ്പുകളും.
- `advance` / `advance_ns`: സമയ ഇടവേവൽ അല്ലെങ്കിൽ നാനോസെക്കൻഡ് എണ്ണം പ്രൊഗ്രസ് ചെയ്യുന്നു, സറ്റുറേറ്റഡ് അഡിഷൻ.
- `step_tick`: നൽകിയ നാനോസെക്കൻഡ് എണ്ണം പ്രൊഗ്രസ് ചെയ്ത് ടിക്ക് എണ്ണം ഒന്ന് കൂട്ടുന്നു.
- `Clock::now_ns`: ഇൻഹെറിറ്റഡ് മെത്തോഡിന് തുല്യമായ പേര്, ഒരേ റീഡിംഗിലേക്ക് ഫോർവേഡ് ചെയ്യുന്നു.

### ഫയൽ സിസ്റ്റം

`MockFs` `FsDriver` ക്കുള്ള പൂർണ്ണ മെമ്മറി ഇംപ്ലിമെൻ്റ് ആണ്: റൂട്ട് ഡയറക്ടറി `/`, പാത്തുകൾ `/` ഉം `\` ഉം പ്രകാരം ഫിഗ്ലും `.` ഉം `..` ഉം റെസോൾവ് ചെയ്യുന്നു, ഓരോ ഓപ്പൻ ചെയ്ത ഫയലിനും ഒരു ഹാൻഡിൾ, ഡയറക്ടറി ലിസ്റ്റിംഗ് നാമം പ്രകാരം ഓർഡർ ചെയ്യുന്നു. `MockFile` നമ്പറോടുകൂടിയ ഹാൻഡിൾ ആണ്, `Debug` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു.

- തുറക്കുമ്പോൾ `direct`, `create`, `create_new`, `truncate` എന്നിവ പരിശോധിക്കുന്നു; പിതൃപാത് ഒരു ഡയറക്ടറിയായിരിക്കണം. ഒറ്റയ്ക്കുള്ള സൃഷ്ടിയിൽ നേരത്തേ ഉപയോഗിക്കപ്പെട്ട പേര് (തൂങ്ങിക്കിടക്കുന്ന സിംബോളിക് ലിങ്കുകൾ ഉൾപ്പെടെ) കണ്ടെത്തിയാൽ `AlreadyExists` തിരികെ നൽകുകയും അവസാന ഭാഗത്തെ ലിങ്ക് പിന്തുടരാതിരിക്കുകയും ചെയ്യുന്നു.
- അഡ്‌ഓൺ മാത്രം ഉപയോഗിച്ച് തുറന്നാൽ എഴുത്ത് അവകാശം ലഭിക്കും; എഴുത്ത് എല്ലായ്പ്പോഴും ഫയലിന്റെ അവസാനത്തെത്താണ് എത്തുന്നത്. പുതിയ ഫയൽ സൃഷ്ടിക്കുമ്പോൾ കോൾ ചെയ്യുന്നവർ നൽകുന്ന അവകാശ ബിറ്റുകളാണ് ഉപയോഗിക്കുക; ഹോസ്റ്റിന്റെ umask പ്രയോഗിക്കില്ല. പുനർത്തുറക്കൽ നിലവിലുള്ള അവകാശങ്ങളെ മാറ്റില്ല.
- വായനയും എഴുത്തും തുറക്കുമ്പോഴുള്ള മോഡ് അനുസരിച്ച് അവകാശങ്ങൾ പരിശോധിക്കുന്നു; അഡ്‌ഓൺ എഴുത്ത് ഫയലിന്റെ അവസാനത്തെത്താണ് എത്തുന്നത്. ശൂന്യമല്ലാത്ത എഴുത്ത് ഫയൽ പൂജ്യം വീതിയിലേക്ക് വികസിപ്പിക്കും; ശൂന്യ എഴുത്ത് പൂജ്യം തിരികെ നൽകുകയും ദൈർഘ്യവും സമയമുദ്രയും മാറ്റാതെ സൂക്ഷിക്കുകയും ചെയ്യും. `file_alloc` ശേഷി മാത്രം മുൻകൂട്ടി അനുവദിക്കുന്നു; `file_set_len` ദൈർഘ്യം ക്രമീകരിക്കുന്നു. വിലാസ സ്പേസിന് പുറത്തുള്ള ദൈർഘ്യം നിരസിക്കപ്പെടും; മുൻകൂട്ടിയുള്ള അനുവദനം പരാജയപ്പെട്ടാൽ മെമ്മറി കുറവ് തിരികെ നൽകും.
- രജിസ്റ്റർ ചെയ്ത മൂല ഹാൻഡിലുകൾ രജിസ്റ്റർ ചെയ്ത സമയത്തെ തുറക്കൽ മോഡും inode-ന്റെ ജീവിതാവസ്ഥയും നിലനിർത്തുന്നു; അവ ഒരിക്കൽ മാത്രമേ ഏറ്റെടുക്കാനാകൂ. ഏറ്റെടുത്ത ശേഷമുള്ള അടച്ചലിൽ മുൻ റഫറൻസുകൾ വിട്ടുനൽകപ്പെടും.
- ഡയറക്ടറി ഓപറേഷനുകൾ: സ്രഷ്ടി, റക്രീവീവ് സ്രഷ്ടി, ഫയൽ ഡിലീറ്റ്, ഐഡിൾ ഡയറക്ടറി ഡിലീറ്റ്, റീനെയിം, ഡയറക്ടറി സിംക്, ലിസ്റ്റ് ചെയ്യുകൾ; റൂട്ട് ഡയറക്ടറി ഡിലീറ്റ് അല്ലെങ്കിൽ റീനെയിം ചെയ്യാൻ പറ്റില്ല, റീനെയിം ഡയറക്ടറിക്ക് സ്വന്തം സബ്ട്രിയിലേക്ക് മോവ് ചെയ്യാൻ പറ്റില്ല.
- പാത്ത് വാലിഡ് UTF-8 അല്ലാതെ, റേഞ്ച് ഏഡ്രസ് സ്പേസ് ഓവർഫ്ലോ, ഡയറക്ടറി നോൺ-എംപ്റി എന്നിവ അനുബന്ധ `io::ErrorKind`-ലേക്ക് മപ്പ് ചെയ്യുന്നു.

`FsDriver`-ന്റെ ബന്ധിത ടൈപ്പ് `File` `MockFile` ആണ്, മെソഡുകൾ: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, കൂടാതെ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.

`SendFileDriver`-ന്റെ `send_file_raw` സിമുലേറ്റഡ് ഫയൽ നിന്ന് നൽകിയ റേഞ്ച് റിഡ് ചെയ്ത് സ്റ്റ്രീം എൻഡ്പോയിന്റിലേക്ക് വൈറ്റ് ചെയ്യുന്നു, ആക്ചുവൽ ബൈറ്റ് എണ്ണം തിരികെ നൽകുന്നു.

### ബഫർ പൂളും സോക്കറ്റുകളും

`MockBufPool` `NetDriver::buf_pool_new` വഴി സൃഷ്ടിക്കുന്നു, ഫിക്സ്ഡ് എണ്ണം സീറോ-ഇൻഷിലൈസഡ് ബ്ലോക്കുകൾ സംരക്ഷിക്കുന്നു.

- `total_cap` / `buf_len` / `free_cnt`: ആകെ ബ്ലോക് എണ്ണം, ഓരോ ബ്ലോക്കിന്റെയും ബൈറ്റ് എണ്ണം, നിലവിലെ ഫ്രീ എണ്ണം.
- ബ്ലോക്ക് നേടൽ പരാജയപ്പെടുക `ENOBUFS` റിപ്പോർട്ട് ചെയ്യുന്നു, ഇൻജക്റ്റ് ചെയ്ത നിലയും ഒരേ പിശകിലേക്കെത്തുന്നു; `buf_acquire` എല്ലാ മാനേജ്ഡ് റിസീവ് പാതകളും ഒരേ ഇൻജക്ഷൻ കൗണ്ടർ പങ്കിടുന്നു, അതിനാൽ UDP മാനേജ്ഡ് റിസീവ് പൂൾ നില mock-ൽ തുല്യമായി കാണാം.
- `MockManagedBuf` ലീസ് ചെയ്ത ബ്ലോക്ക് ആണ്: `as_slice` ഇൻഷിലൈസഡ് പ്രിഫിക്സ് നൽകുന്നു, `cap` പൂർണ്ണ ബ്ലോക്ക് കപ്പാസിറ്റി നൽകുന്നു, `Deref`, `AsRef`, `Debug`, `IoBuf`, `IoBufMut`, `SetLen` ഇംപ്ലിമെൻ്റ് ചെയ്യുന്നു; ഡിസ്റ്റെക്ട് സമയത്ത് ബ്ലോക്ക് പൂലിന് തിരികെ നൽകുന്നു.

`MockSock` ഡ്രൈവറിൽ രജിസ്റ്റർ ചെയ്ത സോക്കറ്റ് ഹാൻഡിളാണ്. `MockUnboundSock` ഡ്രൈവർ ഓപ്പൺ ചെയ്ത പക്ഷേ ഇവന്റ് ലൂപ്പിനേൽ ഇനിയും നൽകിയിട്ടില്ലാത്ത ഹാൻഡിളാണ്; `sock_adopt` ഡ്രൈവറും ഉടമ ത്രെഡും പരിശോധിക്കുന്നു, അന്യ ഹാൻഡിൾ `Unsupported` റിപ്പോർട്ട് ചെയ്യുന്നു; സ്വീകരിച്ച പക്ഷേ സ്വീകരിക്കപ്പെടാത്ത ഹാൻഡിളുകൾ, ഈ ത്രെഡിലാണോ മറ്റു ത്രെഡിലാണോ വിഘടനം, എൻഡ്‌പോയിന്റ് നമ്പർ ഡ്രൈവറിന്റെ പങ്കിട് റിലീസ് ക്യൂവിൽ എഴുതി, ഡ്രൈവർ അടുത്ത ഷേഡിൽ വിടുന്നു, `UnboundSock`-ന്റെ `Send` ലീനിയർ അവകാശ വാഗ്ദാനവുമായി അനുസരിച്ചാണ്.

`NetDriver`-ന്റെ മെത്തോഡുകൾ: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`; സ്റ്റാൻഡാർഡ് ലിബ്രറി സോക്കറ്റുകളിൽ നിന്ന് അഡോപ്റ്റ് ചെയ്യുന്ന രണ്ട് മെത്തോഡുകളും `Unsupported` തിരികെ നൽകുന്നു.

`TcpDriver` `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown` എന്നിവ ഓവർറൈറ്റ് ചെയ്യുന്നു; `tcp_connect_with` ആദ്യം കണക്റ്റ് ചെയ്ത ശേഷമാണ് ബഫർ അയയ്ക്കുന്നത്. വൈൽഡ്‌കാർഡ് ലിസൺ ഉപയോഗിച്ച് സ്വീകരിക്കുന്ന കണക്ഷനുകളിൽ ക്ലയന്റ് ഡയൽ ചെയ്ത ലക്ഷ്യമാണ് ലോക്കൽ വിലാസമായി ഉപയോഗിക്കുക. താൽക്കാലിക പോർട്ടുകൾ തീർന്നാൽ ബൈൻഡ് ചെയ്യുമ്പോൾ `AddrInUse` റിപ്പോർട്ട് ചെയ്യും. `listen` വിളിക്കാത്ത സ്ട്രീം സോക്കറ്റിൽ accept നടത്തിയാൽ `InvalidInput` ഉപയോഗിച്ച് പൂർത്തിയാകും.

`UdpDriver` `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`, `udp_recv_from`, `udp_recv_connected`, `udp_recv_meta_from`, `udp_recv_batch`, `udp_send_to`, `udp_send_connected`, `udp_send_batch`, `udp_send_gso` എന്നിവ ഓവർറൈറ്റ് ചെയ്യുന്നു. ഇതിനു പുറമെ നോൺ-ബ്ലോക്കിംഗ് `try_recv_from`, `try_recv_connected`, `try_send_to`, `try_send_connected`, `try_recv_batch`, `try_send_batch`, `try_send_gso` എന്നിവയുമുണ്ട്. `udp_recv_meta_from`-ഉം ബാച്ച് പാതയും ഒരേ മെറ്റാഡാറ്റ റിപ്പോർട്ട് പങ്കിടുന്നു: `len` റീസിപ് ബഫർ കോറേസണെ മറികടക്കില്ല, `truncated` ഡാറ്റാഗ്രാം കുറച്ചതാണെന്ന് അടയാളപ്പെടുത്തുന്നു, സെഗ്‌മെന്റ് സൈസും ECN ബിറ്റുകളും യഥാവിധി സൂക്ഷിക്കുന്നു; ഡിഫോൾട്ട് `udp_recv_managed_from` `buf_acquire` വഴി ബ്ലോക്കുകൾ എടുക്കുകയും മറ്റ് മാനേജ്ഡ് ബ്ലോക്ക് ഏക്വയ്റുകളോടൊപ്പം എക്സോസ്റ്റീഷൻ ഇൻജക്ഷൻ പങ്കിടുകയും ചെയ്യുന്നു. ഡിഫോൾട്ട് സെഗ്‌മെന്റ് പേലോഡ് 1472 ബൈറ്റാണ്; ഡാറ്റാഗ്രാം താൽക്കാലിക പോർട്ടുകൾ 50000 മുതൽ അലോക്കറ്റ് ചെയ്യുന്നു, തീർന്നാൽ ബൈൻഡിൽ `AddrInUse` അറിയിക്കുന്നു.

`UdsDriver` `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` എന്നിവ ഓവർറൈഡ് ചെയ്യുന്നു; പാത്ത് ലിസ്റ്റൻ ടേബിൾ ഒരേ പാത്ത് ഒരിക്കൽ മാത്രം ബൈൻഡ് ചെയ്യാനാകുമെന്ന് ഉറപ്പുവരുത്തുന്നു, ലോക്കൽ ഏഡ്രസ് അൺസ്പെസിഫൈഡ് ഏഡ്രസ് ഉപയോഗിക്കുന്നു.

### ചോസ് സിമുലേഷൻ വിപുലീകരണം

- `ExtChaosCfg` ഉം `ExtChaosStat`-ഉം: ഡയറക്ടറി വാച്ച് ഓവർഫ്ലോ (`watch_overflow_pct`), റീഓർഡറിംഗ് (`watch_reorder_pct`), ബൈറ്റ് ലോക്ക് കോൺഫ്ലിക്കറ്റ് (`lock_conflict_pct`), UDS ഹാൻഡിൽ ക്വാട്ട ഉപരിമിതി (`handle_quota_cap`), കൺട്രോൾ മെസ്സേജ് ട്രംക്കേഷൻ (`cmsg_trunc_pct`) എന്നിവ വേർതിരിച്ച് ഇൻജക്ട് ചെയ്യുന്നു.
- കവറേജ് കൺട്രാക്റ്റ്: `WatchDriver`, `MountWatchDriver`, `FsExtDriver` (inode, ഹാർഡ് ലിങ്ക്, സിംബോളിക് ലിങ്ക്, റേഞ്ച് ലോക്ക്, ടൈംസ്റ്റാമ്പ്, വെക്ടർ റെഡ്/റൈറ്റ്), `FsBulkDirDriver`, `NetExtDriver`, `UdsHandlePassDriver`, `ShmDriver`, `ProcSpawnDriver`, `TtyDriver` എന്നിവെല്ലാം സിംഗിൾ-കോർ സിസ്റ്റം കോൾ-മുക്തമായി നിലനിർത്തി, Miri കർശന പരിശോധനയ്ക്ക് അനുയോജ്യമാക്കുന്നു.
- അനുബന്ധ ഹാൻഡിലുകൾ: `MockDirWatch`, `MockMountWatch`, `MockShm`, `MockSignal`, `MockRawGuard`; `MockDriver::proc_record` ആ pid-യുടെ `MockSpawnRecord` തിരികെ നൽകുന്നു; പ്രോഗ്രാം, ആർഗ്യുമെന്റുകൾ, എൻവയൺമെന്റ്, വർക്കിംഗ് ഡയറക്ടറി, ഇൻഹെറിറ്റ് ചെയ്ത ഹാൻഡിലുകൾ, അയച്ച സിഗ്നലുകൾ, സസ്പെൻഡ് സ്റ്റാറ്റസ് എന്നിവ രേഖപ്പെടുത്തുന്നു.

## പ്രകടന നിരീക്ഷണ വിശദാംശങ്ങൾ

${ ./bench/detail.md }
