# hio_exec

Kernel ng uniprosesor na pag-ayos para sa hio. Isang OS thread ay eksklusibo sa isang exec core; ang lahat ng task, ready queue, time wheel, at blocking pool ay nakapangalan sa thread na iyon; ang hot path ng pag-ayos ay walang lock at walang atomiko na utos.

Tatlong bagay ang ibinibigay nito sa upper layer: paglikha at pagpapagising ng task, pagpapagising ng task ayon sa deadline, at pagbibigay ng blocking call sa off-core thread. Ang completion event ay ipinagbibigay ng driver ng caller, kaya ang iisang kernel ay maaaring tumakbo sa real platform driver at sa pure-memory na deterministic test backend.

## Pagsusuri sa Pagganap

${ ./bench.md }

## Pangunahing Katangian

- Biased reference counting: Ang 56-byte na task header ay gumagamit ng ordinaryong count sa owner thread; ang cross-core na cloned waker lamang ang gumagamit ng remote count; ang local wake, clone, at release ay lahat ay ordinaryong read/write.
- Nakapaghaing task slot: ang limang kategorya ng sukat mula 128 hanggang 2048 bayt ay inihahati mula 16 KiB na page ayon sa 16-bayt na pag-align; bawat core ay may cache ng mga libang bloke; ang hot path ng paglikha at pagtapos ay walang atomiko na utos; ang address ay hindi nagbabago habang nabubuhay ang task; kapag ang lahat ng buong page na bloke ay ibinalik, ang page ay direkta na ibinabalik sa global allocator; ang sukat na kategorya na walang gumagamit na loob ng isang 1 Hz na beat ay ipinuputol din ang cache na bloke pabalik sa page, kaya ang idle na core ay hindi matagal na humawak ng memory. Ang future na may hihinging alignment na higit sa 16 bayt ay bumabalik sa indibidwal na heap allocation.
- Zero-atomic na root wake: ang wake ng root future ng `block_on` ay ipinapakita ang refcount at wake flag sa normal na unit ng owning thread; ang local wake, clone, at release ay walang atomiko na utos; lamang ang nakaklon sa ibang thread na wake ang umuaging sa strong ref at lumalagay sa loop gamit ang atomic field. Ang cross-core wake ay nailalabas sa isang lockless na hook slot, na hindi na naglilipat ng lock sa bawat wake; sa close signal, pinaghihintay muna ang mga in-transit na cross-core signal na lumabas, pagkatapos ang naging local ref ay inilipat sa strong ref count, at ang naglaan na wake ay kinolektahin ng huling thread na nag-release nito.
- Ilang beses na pagsakli: bawat loop ng executor ay isang beses lamang ang context entry; ang wake ticket, time advance, at task drive ay gumagamit ng parehong entry state; ang walang timer na loop ay lazy sampling ng clock reclaim ayon sa 64-loop na beat; ang idle o pure local na loop ay hindi na tumatawag sa clock bawat loop.
- Remote wake-driven na adaptive spin: lamang kapag may totoong cross-core na ticket na bumalik, o ang root future ay nakita ang remote wake, ay ire-reset ang dwell budget na `SHORT_SPIN_CNT`; bawat spin na walang nakatanggap na trabaho ay nababawasan nang kalahati. Kaya ang pure single-core na I/O loop ay zero spin bago ang kernel wait, at kaya ring makakuha ng susunod na wake pag may remote producer burst.
- Hindi humihawak ng ref ang task: ang task na inilagay sa core context ay nakakatawag lamang ng context id, inbox pointer, at generation; bawat paglikha at pag-release ay isang beses na kulang sa ref count; ang cross-core ticket ay diretso sa inbox na iyon, hindi na nagscan ng global registry. Ang inbox ay ginagamit ulit ayon sa generation, at ang naging lapas na ticket ay ibinabalik sa sender, kaya ang naglaan na wake ay hindi nagwawrite sa bagong context.
- Zero-allocation ready queue: Ang 2 KB na fixed ring ay permanenteng nasa L1 cache, may isang recently-woken slot at isang intrusive overflow linked list na nagmumula sa mga field ng task header; pagkatapos ng peak, bumabalik ang queue sa fixed footprint.
- Constant-time na orasan: ang apat na antas na 64-slot time wheel ay 4 KB ang kabuuang sakop, ang susunod na deadline ay nakuha sa isang beses gamit ang pag-ikot ng bitmap at pag-bilang ng trailing zeros, ang mga walang-laman na slot ay naka-skip; maydinagdag pa ang independent na `TimerSlot` na maaaring i-reload sa lugar at i-cancel. Maaaring palitan ang tick na 250 µs o 500 µs sa `with_tick_ns`, ang layout ng apat na antas na 64-slot at 4 KB na sakop ay mananatili, ang representable na duration ng buong wheel ay lumiliit kasama ang tick; ang mga sub-tick deadline ay lumalpas sa eksaktong nanosecond na fast path, kung hindi pa due ang linked list ay mananatili sa lugar, kapag nangyayaring cross-level cascade ang buong due list ay isang bulk redistribution, at mananatiling FIFO sa loob ng iisang slot. Ang batch cancellation ay isang beses lamang ang recompute pagkatapos alisin ang kasalukuyang minimum, upang maiwasan ang per-item na rescan.
- Lazong wall clock at post-wake hook: ang `now_ns` / `now_ms` ay bumabasa ng cached na monotonic clock mula sa bawat executor loop, ang `wall_clock_us` / `wall_clock_ms` ay naglalagay ng lazy calibration upang maiwasan ang mabilis na `clock_gettime` system call; pinapayuhan ng `register_wake_hook` ang connection pool o state machine na mag-register ng low-overhead callback pagkatapos ng kernel wake return, ayon sa generation.
- Weighted group scheduling: ang auxiliary scheduling group ay pinipili sa pinakamababang scaled virtual runtime, ang share conversion ay ginamit ang precomputed na fixed-point reciprocal, isang multiply-add at isang right-shift na sapat sa billing, wala nang integer division; bawat poll ay binabayaran base sa wall clock difference, ang single billing ay capped sa cooperative slice, ang oras na naka-preempt ng OS sa core thread ay hindi isasaad sa preempted group; ang real blocking sa loob ng poll ay iisang slice lang din ang isasadi, sapagkat ang core ay naka-exclusive sa buong core, at ang blocking task ay dapat isampa sa blocking pool; ang core na hindi pa gamit ang auxiliary group ay kompletely na lalampas sa idle reset.
- Idle memory reclaim: ang 1 Hz na reclaim hook ay umuunlad kasama ang loop; ang slot table, buffer pool, o driver ay maaaring ibalik ang libreng physical memory nito, walang kailangan ng dedicated na timer task; ang hooks ay nakalatag sa isang dense slot table na may generation; ang deregister at liveness check ay constant-time; ang beat snapshot ay gumagamit ng parehong buffer; sa stable na runtime ay walang na allocation; ang idle na sukat na kategorya ng task slot table ay nakakabit din sa beat na ito, at lamang kapag may cache na bloke ay isinasama ang susunod na reclaim time sa dwell ceiling.
- Lazy-start na blocking pool: ang unang blocking task lamang ang lumilikha ng unang worker thread; pagkatapos ng idle timeout, ang thread ay bumababa; ang core na hindi gumagamit ng blocking capability ay walang natitirang thread; ang resulta ay ipinapasa sa lockless na single-value channel; ang waiting side ay walang lock habang naga-poll; ang cancel at pool shutdown ay naitutranslata sa malinaw na error.
- Ordered shutdown: Ang executor ay muna sa sarado ang root wake, susundan ang pag-cancel ng active tasks, pagpapatay ng timer wheel, pag-join ng worker threads, at sa huli ang pag-release ng driver; ang mga late wake ay tutalumpak lamang sa closed signal.
- Dobleng landas ng `no_std` + `alloc`: ang default na `std` feature ay nag-aalok ng system clock, blocking thread pool, at std lib error conversion; kapag pinatagos ang default feature, ang scheduling kernel, time wheel, at ticket inbox ay ganap na na-compile; ang local state ay ginagamit na ng isang unified slot interface; sa bare-metal na platform ay maaaring gamitin ang `register_bare_tls_hook` para sa "current core id + per-core slot pointer" callback; kapag walang nakarehistro, bumabagsak sa built-in na static slot ng core 0.

## Estruktura ng mga File

- `src/lib.rs`: package-level overview at public interface exports.
- `src/task/`: task header, biased reference counting, state machine at raw task handle.
- `src/slab.rs`: per-core na task slot cache ayon sa size class, 16 KiB na page chunking at page-level reclamation.
- `src/tls.rs`: unified na core-local state slot, host thread-local at bare-metal slot callback.
- `src/cold_mutex.rs`: cold path na mutual exclusion: host `Mutex` o bare-metal na single-byte spinlock.
- `src/portable.rs`: panic containment, reference counting overflow termination at yield fallback.
- `src/waker.rs`: dual-path wake table, borrowed waker at cross-core ticket inbox.
- `src/queue/`: ready ring, overflow linked list, cooperative budget at core context.
- `src/sched/`: kooperatibong time-slice preemption at weighted fair queue (`SchedGroup`, `maybe_yield`, `need_preempt`).
- `src/timer/`: time wheel, sleep at timeout primitives, periodic timing, in-place reinstallable `TimerSlot`, 1 Hz reclaim hook (`ReclaimSlot`), at post-wake hook.
- `src/blocking.rs`: on-demand na blocking thread pool na may idle exit (host `std` lang).
- `src/blocking_job.rs`: type-erased unit para sa blocking tasks, single-value result slot, at `BlockingHandle` (`std` lang).
- `src/stack.rs`: pagkukuha ng stack floor para sa worker thread (`worker_stack_byte`, `std` lang).
- `src/exec/`: executor loop, system clock at shutdown ordering.
- `src/step.rs`: non-blocking single-step driver bridge para sa host event loop (`Executor::poll_step`, `StepOutcome`).
- `src/fast_wake.rs`: three-state core sleep edge-gated `CoreState` at zero-atomic direct wake handle na `TaskWakeRef`.
- `src/ui_wake.rs`: cross-thread edge-merged host UI wake bridge na `UiWakeBridge`.
- `src/join.rs`: task join handle at result extension.
- `src/comb.rs`: zero-allocation na `join`, `try_join`, `select` at `Either`.
- `src/error.rs`: task failure reason.
- `examples/exec_loop.rs`: buong demo: task spawning, yield, timing, blocking at cleanup pagka-shutdown.

## Paggamit at Interface

```rust
//! Pagpapatakbo ng isang `Executor` sa deterministic na mock backend: paglikha ng task,
//! collaborative yield, paghihintay sa sleep, interval, at timeout, paglalagay ng isang
//! blocking closure, pag-a-attach ng 1 Hz na reclaim hook, at pagpapakita ng
//! pag-cancel ng background task kapag na-destruct ang executor.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Binibilang ang bilang ng tinanggap na reclaim beat.
struct TickHook {
  /// Bilang ng tinanggap na beat.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Ipinapalagong isang flag kapag inabot ng hawak nito na future.
struct DropProbe {
  /// Flag na hihintay kasama ang main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demo ng kolektadong halaga.
struct Summary {
  /// Output ng inilagay na task, nababasa gamit ang `JoinResultExt`.
  joined: u32,
  /// Output ng task na inilagay sa pamamagitan ng free entry.
  nested: u32,
  /// Output ng na-offload na blocking closure.
  offloaded: u32,
  /// Bilang ng tinanggap na reclaim beat habang natutulog ang root future.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Nagre-yield ang task na inilagay tatlong beses bago ang produksyon ng halaga.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Ang free entry ay tumuturo sa context na pinasok ng kasalukuyang thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Ang blocking closure ay nagpapaanlabad ng core, at naituturo ang resulta sa loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Isang beat bawat period, na hango sa iisang 4 KB na time wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Ang inner sleep ay lumampas sa deadline, kaya ang race ay unang nawalan ng deadline.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Ang na-cancel na task ay nag-uulat ng cancel imbes na return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Pag lumampas ng mock clock sa isang interval, umu-trigger ang 1 Hz hook.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Nagdadaan ang background task dito; kapag inabot ang executor, ma-canceleto ito.
    // Ang probe ay nakuha ng future, kaya ang hindi pa naga-poll na task ay naitatagos pa rin.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Ang buong demo ay nasa `examples/exec_loop.rs`, na tumatakbo sa deterministic test backend.

## Interface

### Executor

`Executor<D, C = SystemClock>` sa ilalim ng `std`, awtomatikong naka-bind sa system clock at pinagsasama ang isang core context at isang driver; sa bare-metal na `not(feature = "std")`, walang system clock, kaya dapat tahasang ibigay ang clock type sa `Executor<D, C>`. Isang generic implementation lang ang sumusuporta sa parehong build, at isang beses lang isinusulat ang loop at shutdown order.

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: gumagawa ng instance gamit ang system clock (default o may tinukoy na tick interval), clock ng driver mismo, o anumang clock; ang `new` at `with_tick_ns` ay available lang sa ilalim ng `std`.
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: kinukuha ang driver, core context, loop wake handle, pumapasok sa context, o kinukuha ang `CoreState` sleep edge-gate ng core na iyon.
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: nag-spawn ng task sa default group o sa tinukoy na `SchedGroup`, at nagtatakda o nagbabasa ng scheduling group share.
- `spawn_blocking`, `set_blocking_cfg`: nagsusumite ng blocking closure at nagtatakda ng configuration nito bago gawin ang pool; parehong nasa ilalim lang ng `std`.
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: nag-i-install o nagbabasa ng poll budget; ang `PollBudget` ay nahahati sa cooperative task budget at user-space busy-poll budget. Ina-map ng `from_mode` ang `PollMode::BusyPoll` sa isang spin window na hindi lalampas sa `MAX_BUSY_POLL_US` (50 µs), habang pinapanatili ng ibang wait policy ang interrupt budget; isinusulat naman ng `set_backoff_from_profile` ang spin at yield depth mula sa hardware profile sa global backoff configuration.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: nagdaragdag o nag-aalis ng 1 Hz reclaim hook o wake callback na pinapatakbo pagbalik mula sa blocking wait.
- `set_ui_wake`, `clear_ui_wake`: nag-i-install o nag-a-uninstall ng `UiWakeBridge`, nagsasama at nagtatrigger ng host UI event loop sa remote wake, at awtomatikong nag-i-install muli ng edge latch sa simula ng bawat `poll_step`.
- `block_on`: nagpapatakbo ng root future. Bawat loop, unang linisin ang cross-core ticket, ilipat ang time wheel at reclaim beat, at gawin ang isang cooperative budget na loop; ang single-core fast path ay direktang pumapasok sa susunod na loop kapag may trabaho pa sa local queue, pending ticket, o root wake; lamang kapag walang laman ang tatlo ay naghihintay. Walang timer at ang driver `has_dirty_reclaim()` ay false, ipinasa ang `None` para sa walang hanggan na block; kung hindi, bounded wait ayon sa pinakamalapit na deadline. Ang local empty queue check ay nagbabasa lamang ng length count, hindi nagscan ng ready ring. Kapag walang deadline ang time wheel, walang reclaim hook, at ang driver ay hindi dirty, ang loop ay nalalampasan ang pagbasa ng clock; ang reading ay nakaupo sa huling advance na posisyon; ang nakatagong relative deadline at periodic beat ay unang ginawa ng clock ang refresh ng reading, pagkatapos ay na-resolve sa absolute time. Ang reentrancy sa sariling driven future ay direct error.
- `poll_step`: nagpapatuloy ng isang round ng lokal na budget nang non-blocking; para sa I/O reaping, mahigpit na gumagamit ng `Duration::ZERO` nang hindi binablock ang calling thread, at nagbabalik ng `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` para ma-schedule ng host UI event loop ang susunod na dispatch.
- Kinakatawan ang `Clock` at `LocalSpawn`; ang destructor ay sumusunod sa fixed order ng pag-sara ng signal, pag-cancel ng tasks, pag-join ng worker threads, at pag-release ng driver.

Ang `SystemClock` ay may origin na `Instant`, ang reading ay monotonic nanoseconds na hindi kasama ang system sleep time, available sa `std` lamang. Sa bare-metal, ang caller ang nagpapakita ng sariling `Clock` gamit ang `with_clock`.

### Core Context at Task

`CoreContext` ang nagbabantay ng ready queue, active task table, timer wheel, cross-core ticket inbox, at blocking pool.

- `new`, `with_now_ns`: galing sa zero o sa given na reading.
- `enter`: pumapasok sa context hanggang sa ma-drop ang `CoreGuard`; ang `spawn` at `spawn_in` ay nagde-derive ng mga task sa default group o sa tinukoy na group; ang `set_group_share` at `group_share` ay nagbabasa at nagsusulat ng share ng group.
- `drive_budget`, `drive_until_idle`, `drain_remote`: i-execute ang isang cooperative budget, tumakbo hanggang idle, o i-process lamang ang remote tickets.
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: pagpapaabante at pagtatanong sa timeline; binabasa ng `next_deadline_ns` ang cache na nire-refresh sa bawat pag-mount, pag-revoke, at pag-abante, at hindi naman humihiram ng time wheel ang mismong pagtatanong.
- `next_slab_reclaim_ns`: ang susunod na 1 Hz na beat para sa pag-reclaim ng mga bakanteng task slot, ibinabalik lamang kapag may mga cached block; kapag umabot na sa `u64::MAX` ang reading at mag-overflow na sa susunod na beat, ibinabalik ang `None`.
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; ang `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ay umiiral lamang sa ilalim ng `std`.

Ang ready queue ay pinapatawid ng `CoreContext::drive_budget` at `has_queued`; ang `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` at `clear` ay layout details sa loob ng crate. Ang `drive_budget` ay bumabawi ng `DriveStat { polled, has_more }`. Ang `COOP_BUDGET` ay public na cooperative budget; ang ring capacity, LIFO consecutive pop limit at fixed shape ay layout constants sa loob ng crate, hindi named sa labas.

- Mga libreng entry point: ang `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` ay para sa pag-distribute ng mga task at pagtatanong o pag-aayos ng bigat ng group sa kasalukuyang context na pinasukan.
- Pagbibigay-daan at pag-agaw sa pakikipagtulungan: ibinabalik ng `yield_now` ang `YieldNow` para magbigay-daan nang isang beses at ipasa ang muling pagsasaayos sa FIFO end; ibinabalik ng `maybe_yield` ang `MaybeYield`, at magbibigay-daan lamang kapag naubos na ang time slice; binabasa at kinokonfigura ng `need_preempt`, `preempt_slice_ns`, at `set_preempt_slice_ns` ang bawat-core na collaborative time slice (default ay `DEFAULT_PREEMPT_SLICE_NS`).
- May bigat na scheduling group: tinutukoy ng `SchedGroup` (kabilang ang `DEFAULT`, `from_raw`, `as_u8`, at `index`) ang numero ng grupo, na may limitasyong `MAX_SCHED_GROUP`, at ang default na bigat ay `DEFAULT_SHARE`.
- Zero-allocation na kompositor: ang `join`, `try_join`, `select`, at `Either` ay nagsasagawa ng concurrent polling o race sa fixed na bilang ng operand sa stack ng tumatawag.
- Task handle: nagbibigay ang `RawTask` ng task-level scheduling, cancellation, pag-bubuhay-buhay, at connection; ang `TaskSched` ay ang scheduler contract na dala ng task; ang `TaskHdr` ay isang fixed 56-byte task header; ibinabalik ng `current_owner_id` ang owner ID ng kasalukuyang thread.

Ang join task na naghihintay sa `JoinHandle<T>` ay pinapag-una sa FIFO end imbes na sa recent wake slot: ang mga kaklase task na kumawala ay karaniwang matatapos sa iisang loop; ang pagpaunang pagpatakbo ng join side ay magpapatuloy lang sa block. Ang `JoinHandle<T>` ay naka-implement ng `Future<Output = ExecResult<T>>`; sa `std` ang alias ay `io::Result<T>`, sa bare-metal ay allocation-agnostic na `hio_trait::IoResult<T>`; may `is_finished`, `cancel`, `detach`, at `abort`. Ang `JoinResultExt` ay nag-aalok ng `exec_error`, `is_cancelled`, `is_panicked`, at `unwrap_or_cancel` sa result, na nagbibigay-daan sa paghihiwalay ng cancel at panic.

### Timing

Ang `TimerWheel` ay apat na antas na bitmap time wheel; ang `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ay saklaw ng arming, cancellation, advancement at query; ang `SLOT_CNT` at `WHEEL_SPAN` ay layout constants sa loob ng crate, ang `NS_PER_TICK` ay public na default tick, at ang `NS_PER_TICK_NZ` ay ang `NonZeroU64` form nito na ginagamit ng tick constructor; ang `tick_ns` at `span_ns` ay nagsasalamin ng current runtime tick at max representable duration. Ang `WHEEL_SPAN` ay palaging in-tick count (2²⁴ ticks), kaya `span_ns = WHEEL_SPAN × tick_ns`: default na 1 ms ay tungkol 4.7 oras, 250 µs ay tungkol 70 minuto, 125 µs ay tungkol 35 minuto.

Ang `sleep` at `sleep_until` ay nagbabalik ng `Sleep` na may nakapaloob na `TimerNode` nang hindi nag-a-allocate ng memory; ini-inisyal ang node on-site sa unang polling, kaya handa na ang inner future; ang `Timeout` na hindi kailanman nagpo-poll ay nagsusulat lamang ng deadline description at hindi bumubuo ng node; bago ang unang polling, ibinabalik ng `node` ang `None`. Ang `timeout` at `timeout_at` ay nagbabalik ng `Timeout<F>`, at ang timeout report ay `Elapsed`; ang `interval` ay nagbabalik ng `Interval`, at ang `tick` ay umuusad nang periodic at nilalaktawan ang mga naipong tick. Tumatanggap ang `Deadline` ng `Instant` (`std` lamang) o reading sa nanoseconds. Ang `TimerSlot` ay isang reusable timer slot na maaaring paulit-ulit na i-`arm`, `arm_after`, `rearm`, `rearm_after`, `disarm`, at `poll_elapsed` on-site; kapag muling itinakda sa parehong deadline, ito ay isang no-op.

Binabasa ng `now_ns`, `now_ms`, `try_now_ns`, at `try_now_ms` ang kasalukuyang monotonic clock sa pagpasok sa context; binabasa at isinusulat ng `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us`, at `try_set_wall_clock_us` (`std` lamang) ang lazily calibrated na Unix wall clock.

Pinamamahalaan ng `register_reclaim`, `try_register_reclaim`, at `unregister_reclaim` ang 1 Hz reclaim hook sa pagpasok sa context, na may period na `RECLAIM_INTERVAL_NS`; iniuulat ng `TimerStat { fired, reclaimed }` ang bilang ng mga na-trigger na node at naisagawang hook sa isang pag-usad. Itinatala ng `ReclaimId` ang owning context at ang slot key na may generation, at ito ay `!Send`; pinamamahalaan ng `ReclaimSlot` ang idempotent na pagparehistro at pag-de deregister sa host structure gamit ang RAII. Pinamamahalaan ng `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook`, at `WakeHookId` ang low-overhead callback na agad na isinasagawa pagkatapos bumalik mula sa kernel blocking.

`WeakReclaim<T>` ay nagbababa ng `Rc<T>` sa weak reference bago irehistro; ang reclaim beat ay hindi papalawak ng buhay ng owner: bawat beat ay isang pagsubok lamang ng upgrade, kapag ang owner ay libre na, nagiging no-op ito, at ang `is_alive` at `has_reclaim` ay parehong nagbabalik ng `false`; ang idle loop naman ay humihinto nang walang hanggan batay dito. `new` ay nagpapalibot ng owner, `is_alive` ay direktang tumitingin sa liveness.

Pagkatapos umabot sa `u64::MAX` ang clock, wala nang susunod na tick: ang pagtatanong sa reclaim deadline ay nagbabalik ng `None`, at ang trigger ay pinoproseso rin bilang walang deadline; hindi mag-i-loop nang walang hanggan ang loop dahil sa zero timeout, at hindi rin uulitin ng hook ang pag-execute sa bawat round.

### Blocking Pool

Ang buong blocking pool ay nasa `std` feature. Ang `BlockingPool` ay lumilikha ng unang worker thread sa unang `spawn` lamang; ang thread na lumampas sa `idle_timeout` ay nagsasariling lumabas.

- `new(cfg)`, `with_wake(cfg, wake)`: ayon sa configuration ay lumilikha ng pool; ang pangalawa ay may kasamang loop wake source.
- `spawn`: nag-submit ng closure at nagbabalik ng `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observation ng mga counts o pag-shutdown ng pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ang default na limitasyon ay `DEFAULT_MAX_THREAD`, at ang default na idle timeout ay `DEFAULT_IDLE_TIMEOUT`; ang `WorkerInit` ay isang hook na isinasagawa nang isang beses bago ang unang task ng bawat worker thread—walang ginagawa ito sa default, at maaari itong gamitin ng platform para itakda ang affinity sa mga efficiency core o ang background QoS.
- `BlockingHandle` ay nagtatapos ng `Future<Output = io::Result<R>>` na may `is_finished`, `cancel`, at `abort`; ang pag-ihihan ng handle ay pag-cancel ng task.
- `spawn_blocking`, `try_spawn_blocking`, at `worker_stack_byte`: nagpapasumite ng closure sa kasalukuyang context, o kinakalkula ang stack floor ng worker thread (hindi bababa sa 8 MiB, bilang tugon sa `RUST_MIN_STACK`).

### Cross-core Wake at Error

- `WakeDrainQueue` at `WakeReturn`: ang `WakeDrainQueue` ay isang ticket inbox sa panig ng owning thread, at inilalagay ng `set_remote_wake` ang isang loop wake-up source; ang `WakeReturn` ay isang producer handle na ibinibigay sa remote thread. Ang mga cross-core ticket ay direktang napupunta sa inbox pointer na nakatala sa task record, nang hindi dumadaan sa anumang registry o nagla-lock; muling ginagamit ang inbox ayon sa generation, at ang mga ticket na may maling generation ay ibinabalik nang buo sa nagpadala; kapag sinira ang context, bumabalik ang mga ito sa process-local reuse pool.
- `CoreState` at `TaskWakeRef`: pinapabalot ng `CoreState` ang cross-thread na sleep edge gating at nag-e-export ng apat na state constant: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`, at `CORE_PENDING`; ang `TaskWakeRef` ay isang 8-byte na zero-atomic direct-wake handle, na zero-atomic ang pagbuo, pag-wake-up, at pag-release sa owning thread.
- `UiWakeBridge`: pinagsasama ang cross-thread na wake-up signals sa paligid ng platform `UiWakeAdapter` at nagbibigay ng `new`, `adapter`, `is_armed`, at `rearm_latch`.
- `BareCoreTlsSlot` at `register_bare_tls_hook`: available lamang kapag `not(feature = "std")`, at ginagamit sa bare-metal platform para i-publish ang per-core na static slot at callback.
- `ExecError`：kailangang matukoy kung kinansela ang task, nag-panic ang task, kulang ang executor, o sarado na ang executor; sa ilalim ng `std`, i-convert ito sa `std::io::Error`, habang sa bare-metal naman ay i-convert sa `hio_trait::IoError`, at i-encode ang partikular na dahilan sa orihinal na system code field, kaya't kayang matukoy pa rin ng `JoinResultExt` ang pagkakaiba ng cancellation at panic. Panatilihin ang `TaskWakeRef` bilang 8-byte zero atomic handle, at ang `TaskHdr` bilang 56 bytes; parehong itinakda ang sukat ng dalawa gamit ang compile-time `assert_size!`.

## Detalye ng Pagsusuri sa Pagganap

${ ./bench/detail.md }
