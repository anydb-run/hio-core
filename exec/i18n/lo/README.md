# hio_exec

ເນື້ອໃຈການແຈ່ງແບບແຮບດຽວຂອງ hio. ເສື່ອງ OS ໜຶ່ງຈະດຶງໃຊ້ execution core ໜຶ່ງໂດຍດຽວ, ຕາເຮັດວຽກ, ເສັ້ນທາງລໍຖ້າ, ໝູນເວລາ ແລະ ແຖມ blocking ທັງໝົດເປັນຂອງເສື່ອງນັ້ນ, ເສັ້ນທາງແຈ່ງ rapid ບໍ່ໃຊ້ lock, ແລະ ບໍ່ແຈ່ງ atomic instruction.

ມັນສະໜອງສາມສິ່ງໃຫ້ຊັ້ນເທິງ: ສ້າງແລະປຸກວຽກ ປຸກວຽກຕາມເສັ້ນຕາຍ ແລະ ມອບການໂທທີ່ບລັອກໃຫ້ເທຣດນອກແກນ ເຫດການສຳເລັດຖືກສົ່ງເຂົ້າໂດຍໄດຣເວີຂອງຜູ້ໂທ ດັ່ງນັ້ນເຄີເນັນດຽວກັນຈຶ່ງສາມາດເຮັດວຽກໄດ້ທັ້ງກັບໄດຣເວີແພລດຟອມຈິງ ແລະ ແບັກເອັນການທົດສອບແບບກຳນົດໄດ້ທີ່ຢູ່ໃນຫນ່ວຍຄວາມຈຳລ້ວນ。

## ການປະເມີນປະສິດທິພາບ

${ ./bench.md }

## ຄຸນສົມບັດຫຼັກ

- ການນັບອ້າງອີງແບບລໍ້ຽງ: ຫົວວຽກຂະໜາດ 56 ໄບຕ໌ໃຊ້ຕົວນັບປົກກະຕິໃນເທຣດເຈົ້າຂອງ ມີພຽງໂຕປຸກທີ່ສຳເນົາຂ້າມແກນເທົ່ານັ້ນທີ່ໃຊ້ການນັບຝັ່ງໄກ ການປຸກ ການສຳເນົາ ແລະ ການປ່ອຍພາຍໃນລ້ວນເປັນການອ່ານແລະຂຽນປົກກະຕິ。
- ຕາຮາບແບບ paging: ແຖມ 5 ລະດັບຂະໜາດຈາກ 128 ຫາ 2048 ບາຍ, 16 ບາຍ align, ຄັ່ງແຕ່ page 16 KiB; ຕ້ານ core ໜຶ່ງ cache free block; hot path ຂອງ spawn ແລະ completion ບໍ່ມີ atomic instruction, address ບໍ່ປ່ຽນໃນຊ່ວງທີ່ task ຍັງມີຊີວິດ; ເມື່ອ page ທັງໝົດ block ກັບຄືນ, page ສ່ງກັບ global allocator ໂດຍກົງ; ແຖມທີ່ບໍ່ໄດ້ໃຊ້ມາໜຶ່ງ 1 Hz tick ກໍ່ flush cache block ກັບ page, ຈຶ່ງ core ທີ່ idle ບໍ່ຄວາມ long-held memory. ຄວາມຕ້ອງການ align ຕ່າງ 16 ບາຍ, future fallback ໄປ independent heap allocation.
- Zero atomic root wakeup: `block_on` root future ຂອງ wakeup ເຈົ້າຈັດ reference count ແລະ wakeup bit ພາຍໃນ regular cell ຂອງ owner thread, local wakeup, clone ແລະ release ບໍ່ມີ atomic instruction; ເຖັງແຕ່່ວກ clone ໄປ thread ອື່ນ wakeup ຈະ upgrade ເປັນ strong ref ແລະ notify loop ຜ່ານ atomic field. Cross-core wakeup ຜ່ານ lock-free hook slot ໜຶ່ງ, ບໍ່ lock ສຳລັບແຕ່່ວກ wakeup; ເມື່ອ shutdown signal, ລໍ້ cross-core signal ທີ່ຍັງ transit ຂາດ, ຫຼັງຈາກນັ້ນ local refs ທີ່ຍັງຄົງໄປ strong ref count, late wakeup ຈະ reclaim ກ່ອນ thread ທີ່ release ຝາກຖ້ວນ.
- Single entry loop: executor ແຕ່່ວກ round ເຮັດ entry ໃສ່ context ໜຶ່ງຄັ້ງເທົ່ານັ້ນ, wakeup ticket, time advance ແລະ task driving ສ່ວນໃຊ້ entry state ເດີ່ນດູ່ນ; ຮອບທີ່ບໍ່ມີ timer ຈະ lazy sample reclaim clock ຕາມ 64 round tick, idle ຫຼື local-only loop ບໍ່ແຕ່່ວກ round ເອີ້ນ clock ອີກ.
- Remote wakeup-driven adaptive spin: ເຖັງແຕ່່ວກ cross-core ຄືນ ticket ທີ່ແທ້ຈິງ, ຫຼື root future ກວດຫາ remote wakeup, spin budget ຈຶ່ງ reset ເປັນ `SHORT_SPIN_CNT`; ແຕ່່ວກ spin ທີ່ບໍ່ມີ work ໄດ້ຈະ half. Pure single-core I/O loop ຈຶ່ງ zero spin ກ່ອນ kernel wait, ແຕ່່ວກ remote producer burst ຈະ catch ອື່ນຂ້າງ wakeup ທີ່ຕາມມາ.
- Task ບໍ່ໄພ້ ref: task ທີ່ spawn ຜ່ານ core context ຈະ log context id, inbox pointer ແລະ epoch ເທົ່ານັ້ນ, generation ແລະ release ທຸກຄັ້ງມີ ref count ນ້ອຍລົງ; cross-core ticket ບໍ່ຈະ drop ໃນ inbox ນັ້ນໂດຍກົງ, ບໍ່ scan global registry. Inbox ຊ້າຍໃຊ້ຄືນຕາມ epoch, expired ticket ກັບຄືນໄປ sender, ຈຶ່ງ late wakeup ບໍ່ຈະ write ໃສ່ new context.
- ຄິວພ້ອມເຮັດວຽກແບບບໍ່ຈັດສັນ: ວົງແຫວນຄົງທີ່ຂະໜາດ 2 KB ປະຈຳຢູ່ໃນແຄຊລະດັບ 1 ນອກຈາກນີ້ຍັງມີຊ່ອງສຳລັບການປຸກຫຼ້າສຸດໜຶ່ງຊ່ອງ ແລະ ລາຍການເຊື່ອມໂຍງແບບ intrusive ສຳລັບສ່ວນລົ້ນທີ່ນຳຟິວຂອງຫົວວຽກມາໃຊ້ຊ້ຳ ເມື່ອກະແສວຽກສູງສຸດຫຼຸດລົງ ຄິວຈະກັບສູ່ການໃຊ້ພື້ນທີ່ຄົງທີ່。
- ການຕັ້ງເວລາແບບຄົງທີ່: ກົງລໍ້ເວລາແບບບິດແມັບ 4 ລະດັບ 64 ຊ່ອງ ໃຊ້ພື້ນທີ່ທັງໝົດ 4 KB, ເວລາສິ້ນສຸດຕໍ່ໄປຖືກຄຳນວນໄດ້ພຽງຄັ້ງດຽວໂດຍການໝູນບິດແມັບ ແລະ ການນັບໂຕສູນທ້າຍ, ຊ່ອງວ່າງທັງໝົດຖືກຂ້າມ; ຍັງມີ `TimerSlot` ອິດສະຫຼະທີ່ສາມາດຕິດຕັ້ງໃໝ່ ແລະ ຍົກເລີກຢູ່ກັບທີ່ໄດ້. `with_tick_ns` ສາມາດປ່ຽນຂັ້ນເວລາເປັນ 250 µs ຫຼື 500 µs, ໂຄງສ້າງ 4 ລະດັບ 64 ຊ່ອງ ແລະ ການໃຊ້ 4 KB ຍັງຄົງເກົ່າ, ໄລຍະເວລາສູງສຸດທີ່ວົງຈອນໜຶ່ງສາມາດສະແດງໄດ້ຈະສັ້ນລົງຕາມຂັ້ນເວລາ; ເວລາສິ້ນສຸດແບບນອກຂັ້ນຈະໄປຜ່ານເສັ້ນທາງໄວແບບນາໂນວິນາທີ, ຕອນທີ່ຍັງບໍ່ຮອດເວລາລິສັດແບບເຊື່ອມຈະຖືກເກັບໄວ້ບໍ່ປ່ຽນ, ຕອນລະເບີດຂ້າມລະດັບຈະແຈກຈ່າຍລິສັດແບບເຊື່ອມທີ່ໝົດເວລາທັງໝົດໃໝ່ເປັນກຸ່ມ, ພາຍໃນຊ່ອງດຽວກັນຍັງຮັກສາລຳດັບ FIFO. ການຍົກເລີກເປັນກຸ່ມຈະຄຳນວນໃໝ່ພຽງຄັ້ງດຽວຫຼັງເອົາຄ່ານ້ອຍສຸດປັດຈຸບັນອອກ, ເພື່ອຫຼີກລ່ຽງການກວດຄືນໃໝ່ເອກະລາດ.
- ນາຍົກແບບຊັກຊ້າ ແລະ ຮູກຫຼັງຕື່ນ: `now_ns` / `now_ms` ອ່ານນາຍົກທີ່ເພີ່ມຂຶ້ນຢ່າງຕໍ່ເນື່ອງທີ່ຜູ້ດຳເນີນງານແຕ່ລະວົງຈອນໄດ້ເກັບໄວ້, `wall_clock_us` / `wall_clock_ms` ໃຊ້ການປັບແບບຊັກຊ້າເພື່ອຫຼີກລ່ຽງການເອີ້ນລະບົບ `clock_gettime` ດ້ວຍຄວາມຖີ່ສູງ; `register_wake_hook` ໃຫ້ສິດສູດປະຕິບັດ ຫຼື ເຄື່ອງຈັກສະຖານະລົງທະບຽນຟັງຊັນເອີ້ນກັບຊັບພະຍາກອນຕ່ຳຕາມໄລຍະສະໜາມຫຼັງນິວເຄລຍຕື່ນກັບມາ.
- ການຈັດສັນແບບຈັດກຸ່ມຕາມນ້ຳໜັກ: ກຸ່ມຊ່ວຍຈັດສັນຈະເລືອກໂຕດີທີ່ສຸດຕາມເວລາດຳເນີນງານສຳຜັດທີ່ຫານນ້ອຍສຸດ, ການປ່ຽນຄ່າສ່ວນແບ່ງໃຊ້ຄ່າປີ້ນກັບແບບຈຸດຄົງທີ່ທີ່ຄຳນວນໄວ້ລ່ວງໜ້າ, ເຊິ່ງການຄູນບວກໜຶ່ງຄັ້ງ ແລະ ເລື່ອນຂວາໜຶ່ງຄັ້ງກໍພຽງພໍ, ບໍ່ຕ້ອງຫານຈຳນວນເຕັມອີກ; ແຕ່ລະການສອບຖາມຈະຄິດໄລ່ຕາມຄວາມແຕກຕ່າງຂອງນາຍົກ, ການຄິດໄລ່ແຕ່ລະຄັ້ງມີຂອບເຂດເທິງຄືຊິ້ນແບບຮ່ວມມື, ເວລາທີ່ແກນຖືກລະບົບປະຕິບັດການຍຶດບໍ່ຖືກບັນທຶກເຂົ້າກຸ່ມທີ່ຖືກຍຶດ; ການຂັດຂວາງແທ້ຈິງໃນ poll ກໍຄິດໄລ່ພຽງໜຶ່ງຊິ້ນເຊັ່ນກັນ, ເພາະມັນໄດ້ໃຊ້ແກນໜຶ່ງໝົດແລ້ວ, ໜ້າວຽກຂັດຂວາງຄວນມອບໃຫ້ຊຸດຂັດຂວາງ; ແກນທີ່ບໍ່ເຄີຍໃຊ້ກຸ່ມຊ່ວຍຈະຂ້າມການຣີເຊັດທອນວ່າງໄປໂດຍສິ້ນເຊີງ.
- Idle memory reclaim: 1 Hz reclaim hook ຈະ advance ຕາມ loop, slot table, buffer pool ຫຼື driver ຈະ borrow ນີ້ ກັບ free physical memory, ບໍ່ຕ້ອງ dedicated timer task; hook ໃນ dense slot table ທີ່ມີ epoch, unregister ແລະ liveness check ລ້ວນໆ constant time, tick snapshot ຊ້າຍໃຊ້ same buffer, stable runtime ບໍ່ allocate ອີກ; task slot table ຂອງ idle size class ຍັງຕັ້ງຢູ່ເທື່ອນ tick ນີ້, ແລະ ເຖັງແຕ່່ວກມີ cache block ນັ້ນ ຈຶ່ງ ຕັ້ງ next reclaim time ໃນ spin ceiling.
- Lazy start blocking pool: first blocking task ຈຶ່ງ create worker thread, idle timeout ຫຼັງ thread ຈະ exit ຊ້າຍ, core ທີ່ບໍ່ໃຊ້ blocking capability ບໍ່ມີ residual thread; result ຜ່ານ lock-free single-value channel ກັບຄືນ, waiting side ບໍ່ lock ໃນ poll, cancel ແລະ pool close ຈຶ່ງ convert ເປັນ explicit error.
- ການປິດຢ່າງມີລຳດັບ: Executor ປິດການປຸກຮາກກ່ອນ ຈາກນັ້ນຍົກເລີກວຽກທີ່ຍັງເຄື່ອນໄຫວ ລ້າງວົງລໍ້ເວລາ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ສຸດທ້າຍຈຶ່ງປ່ອຍໄດຣເວີ ການປຸກທີ່ມາຊ້າຈະກະທົບສະເພາະສັນຍານທີ່ປິດແລ້ວເທົ່ານັ້ນ。
- `no_std` + `alloc` dual track: ດ້ວຍ default `std` feature ຈະ provide system clock, blocking thread pool ແລະ std lib error conversion; ຕັ້ງ default feature off, scheduling kernel, time wheel ແລະ ticket inbox ຈະ compile ຈ້າງຂຶ້ນ, local state ຈະດູດດູນເຊິ່ງຢູ່ໃນ unified slot interface ໜຶ່ງ, bare-metal platform ສາມາດ `register_bare_tls_hook` ຕັ້ງ "current core id + per-core slot pointer" callback, ຖ້າບໍ່ຕັ້ງ ຈຶ່ງ fallback ໄປ core 0 built-in static slot.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ຂໍ້ຄວາມພາບລວມລະດັບພາກສ່ວນ ແລະ ການສົ່ງອອກອິນເຕີເຟສຳປະທານ.
- `src/task/`: ຫົວຂໍ້ໜ້າວຽກ, ການນັບອ້າງອີງແບບເລື່ອນ, ເຄື່ອງຈັກສະຖານະ ແລະ ຫຼັກຖານໜ້າວຽກດັ້ງເດີມ.
- `src/slab.rs`: ແຄຊຊ່ອງໜ້າວຽກຕາມໄລຍະຂະໜາດຂອງແຕ່ລະແກນ, ການແບ່ງກ້ອນໜ້າ 16 KiB ແລະ ການຟື້ນຄືນລະດັບໜ້າ.
- `src/tls.rs`: ຊ່ອງສະຖານະສະເພາະແກນແບບເອກະພາບ, ສະຖານະສະເພາະເທຣດຂອງໂຮສ ແລະ ຟັງຊັນເອີ້ນກັບຂອງຊ່ອງແບບບໍ່ມີເຄື່ອງຈັກ.
- `src/cold_mutex.rs`: ການລັອກແບບເສັ້ນທາງເຢັນ: `Mutex` ຂອງໂຮສ ຫຼື ລັອກແບບໝູນວຽນໜຶ່ງໄບບໍ່ມີເຄື່ອງຈັກ.
- `src/portable.rs`: ການຫາຈຸດປະສານໃນສະຖານະຕົກຕະລຶງ, ການສິ້ນສຸດເມື່ອການນັບອ້າງອີງເກີນຂອບເຂດ ແລະ ການຖອຍກັບໂດຍການຍອມປ່ອຍ.
- `src/waker.rs`: ຕາຕະລາງການຕື່ນແບບສອງເສັ້ນທາງ, ຜູ້ຕື່ນແບບຢືມ ແລະ ກ່ອງຮັບຕັ່ວຂ້າມແກນ.
- `src/queue/`: ວົງແຫວນຄວາມພ້ອມ, ລິສັດແບບເຊື່ອມເກີນຂະໜາດ, ງົບປະມານແບບຮ່ວມມື ແລະ ບໍລິບົດຂອງແກນ.
- `src/sched/`: ການກັດກອນແບບຮ່ວມມືຕາມຊ່ວງເວລາ ແລະ ໂຄລແນະນຳຕາມນໍ້າໜັກ (`SchedGroup`, `maybe_yield`, `need_preempt`)
- `src/timer/`: ລູກໝາກເວລາ, ຫລັກການຫນັດ ແລະ ເວລາອະສົຈ, ການຈັດໄວ້ຕາມໄວ້, `TimerSlot` ທີ່ຍຶດກັບໄດ້ທີ່ບ່ອນດຽວ, ເກິການຫວດກັບ 1 Hz (`ReclaimSlot`) ແລະ ເກິຫຼັງເຕີບ
- `src/blocking.rs`: ຊຸດເທຣດຂັດຂວາງທີ່ສ້າງຕາມຄວາມຕ້ອງການ ແລະ ປິດເມື່ອວ່າງ (ມີພຽງ `std`).
- `src/blocking_job.rs`: ອັດຕິຈັດການງານຕັ້ງໄຫ້ແບບລັບປະເພດ, ບ່ອນເກັບຜົນຄ່າດ່ຽວ ແລະ `BlockingHandle` (ມີໃນ `std` ເທົ່ານັ້ນ)
- `src/stack.rs`: ການຄິດໄລ່ເສັ້ນລຸ່ມຕໍ່າສຸດຂອງ stack ເສັ້ນງານງານງານ (`worker_stack_byte`, ມີໃນ `std` ເທົ່ານັ້ນ)
- `src/exec/`: ວົງຈອນຜູ້ດຳເນີນງານ, ນາຍົກລະບົບ ແລະ ລຳດັບການປິດ.
- `src/step.rs`: ແບຣຈໄດວຽ້ງບັດດຽວບໍ່ຕັ້ງໄຫ້ສຳລັບລຸບເຫດການຂອງຫມໍ (`Executor::poll_step`, `StepOutcome`)
- `src/fast_wake.rs`: ຂໍ້ມູນສະຖານະຄອຣແບບສາມສະຖານະເກັດຕີມຂອງການຫນັດ `CoreState` ແລະ ເຈັງເຕີບຕາມທາງກົງບໍ່ຕ້ອງໃຊ້ແອເຕມິກ `TaskWakeRef`
- `src/ui_wake.rs`: ແບຣຈເຕີບ UI ຂອງຫມໍແບບຫຼຸດລາຍການຕີມຜ່ານເສັ້ນ `UiWakeBridge`
- `src/join.rs`: ຫຼັກຖານການເຊື່ອມຕໍ່ໜ້າວຽກ ແລະ ການຂະຫຍາຍຜົນລັບ.
- `src/comb.rs`: `join`, `try_join`, `select` ແລະ `Either` ແບບບໍ່ຈັດສັນໜ່ວຍຄວາມຈຳ.
- `src/error.rs`: ເຫດຜົນຄວາມລົ້ມເຫຼວຂອງໜ້າວຽກ.
- `examples/exec_loop.rs`: ການສະແດງຜົນຄົບຖ້ວນ: ການສ້າງໜ້າວຽກຍ່ອຍ, ການຍອມປ່ອຍ, ການຕັ້ງເວລາ, ການຂັດຂວາງ ແລະ ການລ້າງຂໍ້ມູນຕອນປິດ.

## ການໃຊ້ງານ ແລະ API

```rust
//! ເດີ່ນ drive `Executor` ໜຶ່ງ ສູ່ deterministic mock backend: spawn task,
//! collaborative yield, ລໍ້ sleep, interval ແລະ timeout, offload
//! blocking closure, ຕັ້ງ 1 Hz reclaim hook, ແລະ ສາທິດ executor drop
//! ໃຫ້ background task ຖືກ cancel.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// ຄິດໄລ່ຂໍ້ reclaim tick ທີ່ຮັບ.
struct TickHook {
  /// ຂໍ້ tick ທີ່ຮັບ.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ເມື່ອ future ທີ່ມັນມີຖືກຊ່ອນ, ຈະ set flag.
struct DropProbe {
  /// Flag ທີ່ share ກັບ main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// ສາທິດຕົວເລກທີ່ collect.
struct Summary {
  /// ປ່ຽນ output ຂອງ spawned task, ເອີ້ນຜ່ານ `JoinResultExt`.
  joined: u32,
  /// Spawned task output ຜ່ານ free entry.
  nested: u32,
  /// ຄ່າປ່າຍອອກຂອງ closure ທີ່ block ທີ່ຖືກແກ້ໄພ
  offloaded: u32,
  /// ຂໍ້ reclaim tick ທີ່ຮັບໃນ root future sleep.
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
    // Spawned task ຈະ yield ໜຶ່ງ 3 ຄັ້ງກ່ອນ produce value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Free entry ຈະ point ໄປ context ທີ່ເດີ່ນກ່າວວ່າ enter.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blocking closure ຈະ run ນອກ core, ແລະ ຜ່ານ loop ສູ່ result.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // ໃນແຕ່່ວກ cycle ໜຶ່ງ tick, ຈາກ same 4 KB time wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Inner sleep ຈະ past deadline, ຈຶ່ງ race ຈະ timeout ກ່ອນ.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Cancelled task ຈະ report cancel ແທນ return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Mock clock ລ້າວ interval ໜຶ່ງ, 1 Hz hook ຈະ trigger.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Background task ຈະ spin ຢູ່ສຸດນີ້; drop executor ຈະ cancel ມັນ.
    // Probe ຖືກ future capture, ຈຶ່ງ task ທີ່ບໍ່ poll ຍັງຈະ drop ມັນ.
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

ເບິ່ງການສາທິດແບບຄົບຖ້ວນໄດ້ທີ່ `examples/exec_loop.rs` ເຊິ່ງເຮັດວຽກຢູ່ເທິງແບັກເອັນການທົດສອບແບບກຳນົດໄດ້。

## API

### Executor

`Executor<D, C = SystemClock>` ໃນໂໝດ `std` ຍຶດໂມງລະບົບໂດຍເລີຍ, ຕໍ່ລວມຂອບເຂດຄອຣໜຶ່ງ ແລະ ໄດວຽ້ງໜຶ່ງເຂົ້າກັນ; ໃນໂໝດ `not(feature = "std")` ບໍ່ມີໂມງລະບົບ, ດັ່ງນັ້ນ `Executor<D, C>` ຕ້ອງລະບຸປະເພດໂມງໂດຍກົງ. ການຈັດຕັ້ງແບບເຈນນິກຫຼັກດຽວຮັບທັງສອງແບບ build, ລຸບ ແລະ ລໍາດັບການປິດຕັ້ງຂຶ້ນລາຍການຮຽກໄວ້ຄັ້ງດຽວ

- `new`, `with_tick_ns`, `with_driver_clock`, `with_clock`, `with_clock_and_tick_ns`: ສ້າງໂດຍໃຊ້ໂມງລະບົບ (ເລີຍ ຫຼື ວັດເຫວລຕັ້ງ), ໂມງຂອງໄດວຽ້ງຕົວມັນເອງ ຫຼື ໂມງໃດໆ; `new` ແລະ `with_tick_ns` ໃຊ້ໄດ້ໃນ `std` ເທົ່ານັ້ນ
- `driver`, `ctx`, `local_wake`, `enter`, `core_state`: ເອົາໄດວຽ້ງ, ຂອບເຂດຄອຣ, ເຈັງເຕີບລຸບ, ເຂົ້າຂອບເຂດ, ຫຼື ເອົາ `CoreState` ເກັດຕີມຂອງການຫນັດຂອງຄອຣນັ້ນ
- `spawn`, `spawn_in`, `set_group_share`, `group_share`: ສ້າງງານໃນກຸ່ມເລີຍ ຫຼື ກຸ່ມ `SchedGroup` ທີ່ກຳນົດ, ແລະ ຕັ້ງ ຫຼື ຄຳຄວາມສ່ວນຂອງກຸ່ມຈັດຕາ
- `spawn_blocking`, `set_blocking_cfg`: ສົ່ງ closure ຕັ້ງໄຫ້, ຕັ້ງຕ່າງຂອງມັນກ່ອນສ້າງ pool; ທັງສອງມີໃນ `std` ເທົ່ານັ້ນ
- `set_poll_budget`, `poll_budget`, `set_backoff_from_profile`: ຕິດຕັ້ງ ຫຼື ຄຳຄວາມ budget ການ poll; `PollBudget` ຫານງານ budget ຂອງງານຮ່ວມມື ແລະ budget ການ busy-poll ແບບ user-space, `from_mode` ສະຫຼາຍ `PollMode::BusyPoll` ເປັນລາຍວັດ spin ທີ່ບໍ່ເກີນ `MAX_BUSY_POLL_US` (50 µs), ລາຍຍຶດລໍ້ອື່ນໆຮັບ budget ຂອງການແຈຣເດດ; `set_backoff_from_profile` ຂຽນລາຍວັດ spin ແລະ ຄວາມເລິກ yield ຈາກ hardware profile ເຂົ້າ config ສາກົນ
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`: ເພີ່ມ ຫຼື ຍ້າງ hook ການຫວດກັບ 1 Hz ຫຼື ຄຳເຕີບຫຼັງຈາກການລໍ້ຕັ້ງໄຫ້ກັບ
- `set_ui_wake`, `clear_ui_wake`: ຕິດຕັ້ງ ຫຼື ບິນ `UiWakeBridge`, ຫຼຸດລາຍການເຕີບຈາກຫ່າງໃຫ້ລຸບເຫດການ UI ຂອງຫມໍ, ແລະ ຍຶດກັບ latch ຕີມໂດຍອັດຕະໂນມັດໃນເລີ່ມທຸກຄັ້ງ `poll_step`
- `block_on`: ດຶງ root future. ແຕ່່ວກ round ຈະ clear cross-core ticket ກ່ອນ, advance ໝູນເວລາ ແລະ reclaim tick, ເຮັດ coop budget ໜຶ່ງ round; single-core fast path ຖ້າ local queue, pending ticket ຫຼື root wakeup ຍັງມີວຽກ ຈະເຂົ້າ round ຕໍ່ໄປໂດຍກົງ, ເຖັງທັງສາມວ່າງຈຶ່ງ wait. ບໍ່ມີ timer ແລະ driver `has_dirty_reclaim()` ບໍ່ແທ້ ເອີ້ນ `None` ລໍຖ້າບໍ່ມີຂີດຈຳກັດ, ແຕ່່ວກຕ້ອງ bounded wait ຕາມ deadline ທີ່ໃກ້ທີ່ສຸດ. ກວດ local queue ວ່າງ ຈະຖ້າຍ length counter ເທົ່ານັ້ນ, ບໍ່ scan ready ring. ໝູນເວລາບໍ່ມີ deadline, ບໍ່ມີ reclaim hook ແລະ driver ບໍ່ dirty ຈະ skip ທຳການຖ້າຍ clock, reading ຄົງຢູ່ຈຸດ advance ຄັ້ງສຸດທ້າຍ; deadline relative ແລະ periodic tick ທີ່ mount ຫຼັງຈາກນັ້ນ ຈະ refresh reading ດ້ວຍ clock ກ່ອນ, ຫຼັງຈາກນັ້ນ resolve ເປັນ absolute time. Re-enter ໃນ future ທີ່ດຶງໂດຍຕົນເອງ ຈະ direct error.
- `poll_step`: ຕີບຕໍ່ລະບຽບ budget ດ້ວຍບໍ່ຕັ້ງໄຫ້, ຫວດ I/O ໃຊ້ `Duration::ZERO` ດັ່ງກົງບໍ່ຕັ້ງໄຫ້ເສັ້ນເອີ້ນ, ຄຳຄວາມ `StepOutcome { polled, has_more_work, next_user_deadline_ns, next_reclaim_deadline_ns }` ໃຫ້ລຸບເຫດການ UI ຂອງຫມໍຈັດຕາລະບຽບການຖ້າຄັ້ງຕໍ່ໄປ
- ປະຕິບັດຕາມ `Clock` ແລະ `LocalSpawn`; ເມື່ອຖືກທຳລາຍ ມັນຈະປິດສັນຍານຕາມລຳດັບຄົງທີ່ ຍົກເລີກວຽກ ລໍຖ້າໃຫ້ເທຣດຜູ້ເຮັດວຽກສິ້ນສຸດ ແລະ ປ່ອຍໄດຣເວີ。

`SystemClock` ໃຊ້ `Instant` ເປັນຈຸດເລີ່ມຕົ້ນ, ຄ່າທີ່ຖ້າຍເປັນ monotonic nanoseconds, ລົບລະບາດ system sleep time, ໃຫ້ໃນ `std` ເທົ່ານັ້ນ. ຢູ່ bare-metal ຜູ້ເອີ້ນຈະດຶງ `Clock` ຂອງຕົນເອງຜ່ານ `with_clock`.

### ບໍລິບົດແກນ ແລະ ວຽກ

`CoreContext` ຖືຄິວພ້ອມເຮັດວຽກ ຕາຕະລາງວຽກທີ່ຍັງເຄື່ອນໄຫວ ວົງລໍ້ເວລາ ກ່ອງຈົດໝາຍເຂົ້າ ticket ຂ້າມແກນ ແລະ ພູລການບລັອກ。

- `new`、`with_now_ns`：ສ້າງຈາກຄ່າສູນ ຫຼື ຈາກຄ່າອ່ານທີ່ກຳນົດໃຫ້。
- `enter`: ເຂົ້າຂອບເຂດຈົນກ່ວາ `CoreGuard` ຖືກແຍກ; `spawn` ແລະ `spawn_in` ສ້າງງານໃນກຸ່ມເລີຍ ຫຼື ກຸ່ມທີ່ກຳນົດ; `set_group_share` ແລະ `group_share` ຂຽນ ແລະ ຄຳຄວາມສ່ວນຂອງກຸ່ມ
- `drive_budget`、`drive_until_idle`、`drain_remote`：ປະຕິບັດງົບປະມານຮ່ວມມືໜຶ່ງຮອບ ເຮັດວຽກຈົນຫວ່າງ ຫຼື ປະມວນຜົນສະເພາະ ticket ຝັ່ງໄກ。
- `advance_time`, `now_ns`, `now_ms`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ຕີບ ແລະ ຄຳຄວາມເສັ້ນເວລາ; `next_deadline_ns` ຄຳຄວາມ cache ທີ່ຖືກທົດໃໝ່ທຸກຄັ້ງຕຳແໜ່ງ, ຍ້າງ, ແລະ ຕີບ, ການຄຳຄວາມເອງບໍ່ຕ້ອງໃຊ້ລູກໝາກເວລາ
- `next_slab_reclaim_ns`: ແຕະ 1 Hz ຕໍ່ໄປຂອງການຫວດກັບ slab ຂອງ task ທີ່ຫວ່າງ, ຄຳຄວາມແບບມີ block ໃນ cache ເທົ່ານັ້ນ; ວ່າງຮອດ `u64::MAX` ແລ້ວເພີ່ມອີກແຕະໜຶ່ງລ້າມຂອບ ຄຳຄວາມ `None`
- `register_reclaim`, `unregister_reclaim`, `register_wake_hook`, `unregister_wake_hook`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `wall_clock_us`, `wall_clock_ms`, `set_wall_clock_us`, `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ມີໃນ `std` ເທົ່ານັ້ນ

ຄິວສຳເລັດຖືກຂັບເຄື່ອນໂດຍ `CoreContext::drive_budget` ແລະ `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ແລະ `clear` ເປັນລາຍລະອຽດການຈັດວາງພາຍໃນ crate. `drive_budget` ສົ່ງຄືນ `DriveStat { polled, has_more }`. `COOP_BUDGET` ເປັນງົບປະມານແບບຮ່ວມມືສຳປະທານ; ຄວາມຈຸວົງແຫວນ, ຂອບເຂດເທິງການເອົາ LIFO ແລະ ຮູບຮ່າງຄົງທີ່ແມ່ນຄ່າຄົງທີ່ການຈັດວາງພາຍໃນ crate, ບໍ່ໄດ້ຖືກຕັ້ງຊື່ຈາກພາຍນອກ.

- ຂ້າງເຟີ: `spawn_local`, `try_spawn_local`, `spawn_local_in`, `try_spawn_local_in`, `sched_group`, `set_group_share`, `try_set_group_share`, `group_share`, `try_group_share` ສ້າງງານ ແລະ ຄຳຄວາມ ຫຼື ບາງການແກ້ໄຂນໍ້າໜັກກຸ່ມ ສຳລັບຂອບເຂດທີ່ເຂົ້າຢູ່
- ການຍອມປ່ອຍແລະການຍຶດເອົາແບບຮ່ວມມື: `yield_now` ສົ່ງຄືນ `YieldNow` ເພື່ອຍອມປ່ອຍໜຶ່ງຄັ້ງ ແລະ ສົ່ງການຈັດລຽງຄືນໃໝ່ໃຫ້ແກ່ຝ່າຍ FIFO; `maybe_yield` ສົ່ງຄືນ `MaybeYield` ເຊິ່ງຈະຍອມປ່ອຍກໍຕໍ່ເມື່ອຊ່ວງເວລາໝົດລົງເທົ່ານັ້ນ; `need_preempt`, `preempt_slice_ns` ແລະ `set_preempt_slice_ns` ອ່ານ ແລະ ກຳນົດຊ່ວງເວລາແບບຮ່ວມມືຂອງແຕ່ລະຄອ (ຄ່າເລີ່ມຕົ້ນແມ່ນ `DEFAULT_PREEMPT_SLICE_NS`).
- ກຸ່ມການຈັດສັນແບບມີນ້ຳໜັກ: `SchedGroup` (ລວມມີ `DEFAULT`, `from_raw`, `as_u8`, `index`) ບົ່ງບອກລະຫັດກຸ່ມ, ມີຂອບເຂດສູງສຸດເທົ່າກັບ `MAX_SCHED_GROUP` ແລະ ມີນ້ຳໜັກເລີ່ມຕົ້ນເທົ່າກັບ `DEFAULT_SHARE`.
- ຄອມໂບນັນເທີແບບບໍ່ຈັດສັນໜ່ວຍຄວາມຈຳ: `join`, `try_join`, `select` ແລະ `Either` ໂພລລິງ ຫຼື ແຂ່ງກັນແບບພ້ອມກັນດ້ວຍຈຳນວນອອເປຣັນຄົງທີ່ເທິງສະແຕັກຂອງຜູ້ເອີ້ນ.
- ຮູບຈັບງານ: `RawTask` ສະໜອງການຈັດສັນ, ການຍົກເລີກ, ການປຸກ ແລະ ການເຊື່ອມຕໍ່ໃນລະດັບງານ; `TaskSched` ແມ່ນສັນຍາຂອງຕົວຈັດສັນທີ່ມາພ້ອມກັບງານ, `TaskHdr` ແມ່ນສ່ວນຫົວຂອງງານທີ່ມີຂະໜາດຄົງທີ່ 56 ໄບ, ແລະ `current_owner_id` ສົ່ງຄືນລະຫັດເຈົ້າຂອງຂອງເທຣດປັດຈຸບັນ.

ຕາເຮັດວຽກ join ທີ່ລໍຖ້າ `JoinHandle<T>` ຈະຖືກຈັດຮຽບໄປດ້ານ FIFO ຜ່ານການເຕືອນຈົບ ແທນທີ່ຈະໄປ slot ເຕືອນໃດໃກ້: ຕາເຮັດວຽກລະດັບດຽວທີ່ເລີ່ມຈົບສ່ວນຫຼາຍຈະສຸດໃນ round ເດີ່ນດູ່ນ, ກ່ອນຢ່າງ joiner ຈະເຮັດໃຫ້ມັນ block ອີກ. `JoinHandle<T>` ຕັ້ງ `Future<Output = ExecResult<T>>`, ຢູ່ `std` alias ນີ້ແມ່ນ `io::Result<T>`, ຢູ່ bare-metal ແມ່ນ `hio_trait::IoResult<T>` ທີ່ບໍ່ຂຶ້ນກັບ allocation; ໃຫ້ `is_finished`, `cancel`, `detach` ແລະ `abort`. `JoinResultExt` ໃຫ້ `exec_error`, `is_cancelled`, `is_panicked` ແລະ `unwrap_or_cancel` ໃນ result, ໃຫ້ cancel ແລະ panic ສາມາດແຍກກັນໄດ້.

### ການຈັດເວລາ

`TimerWheel` ເປັນກົງລໍ້ເວລາແບບບິດແມັບ 4 ລະດັບ, `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` ກວມຄອບການຕິດຕັ້ງ, ການຍົກເລີກ, ການເລື່ອນໄປ ແລະ ການສອບຖາມ; `SLOT_CNT` ແລະ `WHEEL_SPAN` ເປັນຄ່າຄົງທີ່ການຈັດວາງພາຍໃນ crate, `NS_PER_TICK` ເປັນຂັ້ນເວລາເລີ່ມຕົ້ນສຳປະທານ, `NS_PER_TICK_NZ` ເປັນຮູບແບບ `NonZeroU64` ທີ່ຜູ້ສ້າງຂັ້ນເວລາໃຊ້; `tick_ns` ແລະ `span_ns` ລາຍງານຂັ້ນເວລາຕອນດຳເນີນງານ ແລະ ໄລຍະເວລາດົນສຸດທີ່ສາມາດສະແດງໄດ້. `WHEEL_SPAN` ນັບໂດຍໃຊ້ຂັ້ນເວລາສະເໝີ (2²⁴ ໄພກ), ດັ່ງນັ້ນ `span_ns = WHEEL_SPAN × tick_ns`: ຄ່າເລີ່ມຕົ້ນ 1 ms ປະມານ 4.7 ຊົ່ວໂມງ, 250 µs ປະມານ 70 ນາທີ, 125 µs ປະມານ 35 ນາທີ.

`sleep` ແລະ `sleep_until` ສົ່ງຄືນ `Sleep` ທີ່ມີ `TimerNode` ຝັງຢູ່ພາຍໃນ ໂດຍບໍ່ຈັດສັນໜ່ວຍຄວາມຈຳ; ໂນດຈະຖືກເລີ່ມຕົ້ນຢູ່ບ່ອນໃນການໂພລລິງຄັ້ງທຳອິດ, ດັ່ງນັ້ນ `Timeout` ທີ່ future ຊັ້ນໃນພ້ອມແລ້ວ ແລະ ບໍ່ເຄີຍໂພລລິງຈະຂຽນພຽງຄຳອະທິບາຍເວລາສິ້ນສຸດ ແລະ ບໍ່ສ້າງໂນດ, ສ່ວນ `node` ຈະສົ່ງຄືນ `None` ກ່ອນການໂພລລິງຄັ້ງທຳອິດຂອງມັນ. `timeout` ແລະ `timeout_at` ສົ່ງຄືນ `Timeout<F>`, ເມື່ອໝົດເວລາຈະລາຍງານ `Elapsed`; `interval` ສົ່ງຄືນ `Interval`, ສ່ວນ `tick` ຈະກ້າວໄປຕາມຮອບເວລາ ແລະ ຂ້າມຈັງຫວະທີ່ຄັງຄ້າງ. `Deadline` ຮັບ `Instant` (ສະເພາະ `std`) ຫຼື ຄ່າອ່ານເປັນນາໂນວິນາທີ. `TimerSlot` ແມ່ນຊ່ອງຕົວຈັບເວລາທີ່ນຳໃຊ້ຊ້ຳໄດ້ໃນບ່ອນເດີມ ເຊິ່ງສາມາດ `arm`, `arm_after`, `rearm`, `rearm_after`, `disarm` ແລະ `poll_elapsed` ໄດ້ຊ້ຳໆ, ແລະ ການຕັ້ງຄືນໄປຫາເວລາສິ້ນສຸດດຽວກັນຈະເປັນການດຳເນີນການທີ່ບໍ່ມີຜົນ.

`now_ns`, `now_ms`, `try_now_ns` ແລະ `try_now_ms` ອ່ານໂມງທີ່ເພີ່ມຂຶ້ນພຽງທາງດຽວຂອງບໍລິບົດທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ; `wall_clock_us`, `wall_clock_ms`, `try_wall_clock_us`, `try_wall_clock_ms`, `set_wall_clock_us` ແລະ `try_set_wall_clock_us` (ສະເພາະ `std`) ອ່ານ ແລະ ຂຽນໂມງຝາ Unix ທີ່ຖືກປັບປະສົມແບບຂີ້ຄ້ານ.

`register_reclaim`, `try_register_reclaim` ແລະ `unregister_reclaim` ຈັດການຮູກການກູ້ຄືນຄວາມຈຳຄວາມຖີ່ 1 Hz ຂອງບໍລິບົດທີ່ເຂົ້າຢູ່ໃນປັດຈຸບັນ ໂດຍມີຮອບເວລາເທົ່າກັບ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ລາຍງານຈຳນວນໂນດທີ່ຖືກກະຕຸ້ນ ແລະ ຈຳນວນຮູກທີ່ຖືກດຳເນີນໃນການກ້າວໜ້າແຕ່ລະຄັ້ງ. `ReclaimId` ບັນທຶກບໍລິບົດເຈົ້າຂອງ ແລະ ກີ່ຂອງຊ່ອງທີ່ມີຮຸ່ນ ແລະ ເປັນ `!Send`; `ReclaimSlot` ຈັດການການລົງທະບຽນແບບ idempotent ແລະ ການຍົກເລີກການລົງທະບຽນຕອນຖືກທຳລາຍພາຍໃນໂຄງສ້າງເຈົ້າພາບໂດຍໃຊ້ RAII. `register_wake_hook`, `try_register_wake_hook`, `unregister_wake_hook` ແລະ `WakeHookId` ຈັດການການເອີ້ນກັບທີ່ມີຄ່າໃຊ້ຈ່າຍຕ່ຳ ເຊິ່ງຈະຖືກດຳເນີນທັນທີຫຼັງຈາກເຄີເນລກັບຄືນຈາກການຂັດຂວາງ.

`WeakReclaim<T>` ລະບຶກຫຼັງຈາກຫຼຸດ `Rc<T>` ໃຫ້ເປັນ weak reference, ເວລາ reclaim beat ຈະບໍ່ຍາດຊີວິດ owner: ໃນແຕ່ລະ beat ຈະພະຍາຍາມ upgrade ເທດໜຶ່ງ, ເມື່ອ owner ຖືກ release ແລ້ວຈະເປັນ no-op, `is_alive` ແລະ `has_reclaim` ທັງສອງກັບຄືນ `false`, idle loop ຈຶ່ງ park ທົນບົດ. `new` ລໍກອບ owner, `is_alive` ກວດ liveness ໂດຍສະເດ່.

ເມື່ອໂມງຖືກເລື່ອນໄປທີ່ `u64::MAX` ແລ້ວ ຈະບໍ່ມີຊ່ວງເວລາຕໍ່ໄປ: ການສອບຖາມເວລາສິ້ນສຸດຂອງການກູ້ຄືນຈະສົ່ງຄືນ `None`, ການກະຕຸ້ນກໍຈະຖືກຈັດການຄືກັບວ່າບໍ່ມີເວລາສິ້ນສຸດ, ລູບຈະບໍ່ໝູນຢ້ອນໄປທີ່ຄ່າສູນ ແລະ ເວລາຜ່ານໄປ, ຮູກກໍຈະບໍ່ຖືກດຳເນີນຊ້ຳໃນແຕ່ລະຮອບ.

### ພູລການບລັອກ

ແຖມ blocking ທັງໝົດຢູ່ໃນ feature `std`. `BlockingPool` ຈະສ້າງ worker thread ທຳອິດເມື່ອ `spawn` ຄັ້ງທຳອິດເທົ່ານັ້ນ, thread ທີ່ idle ເກີນ `idle_timeout` ຈະ exit ໂດຍຕົນເອງ.

- `new(cfg)`, `with_wake(cfg, wake)`: ສ້າງ pool ຕາມ config, ທາງຫຼັງມາພ້ອມ loop wake source.
- `spawn`：ສົ່ງ closure ແລະ ສົ່ງຄືນ `BlockingHandle<R>`。
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`：ກວດເບິ່ງຕົວນັບ ຫຼື ປິດພູລ。
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: ຂອບເຂດສູງສຸດໂດຍປົກກະຕິແມ່ນ `DEFAULT_MAX_THREAD`, ເວລາວ່າງໂດຍປົກກະຕິແມ່ນ `DEFAULT_IDLE_TIMEOUT`; `WorkerInit` ແມ່ນຮູກທີ່ຖືກດຳເນີນເທື່ອໜຶ່ງກ່ອນໜ້າໜ້າວຽກທຳອິດຂອງແຕ່ລະເທຣດຜູ້ເຮັດວຽກ, ໂດຍປົກກະຕິບໍ່ມີການດຳເນີນການ, ແພລດຟອມສາມາດໃຊ້ມັນເພື່ອກຳນົດການຈັບຄູ່ກັບແກນປະສິດທິພາບ ຫຼື QoS ພາຍຫຼັງໄດ້.
- `BlockingHandle` ປະຕິບັດຕາມ `Future<Output = io::Result<R>>` ສະໜອງ `is_finished`、`cancel` ແລະ `abort` ການຖິ້ມ handle ຈະເປັນການຍົກເລີກວຽກ。
- `spawn_blocking`, `try_spawn_blocking` ແລະ `worker_stack_byte`: ສົ່ງຄິວເລ້ສໄປທີ່ບໍລິບົດທີ່ກຳລັງເຂົ້າມາໃນປັດຈຸບັນ ຫຼື ຄຳນວນຂອບເຂດລຸ່ມຂອງສະແຕັກເທຣດຜູ້ເຮັດວຽກ (ຢ່າງໜ້ອຍ 8 MiB, ຕອບສະໜອງຕາມ `RUST_MIN_STACK`).

### ການປຸກຂ້າມແກນ ແລະ ຂໍ້ຜິດພາດ

- `WakeDrainQueue` ແລະ `WakeReturn`: `WakeDrainQueue` ແມ່ນກ່ອງຮັບຕັດລາງຢູ່ຝັ່ງເທຣດເຈົ້າຂອງ, `set_remote_wake` ຕິດຕັ້ງແຫຼ່ງກະຕຸ້ນແບບໝູນຢ້ອນ; `WakeReturn` ແມ່ນຮູບຈັບຜູ້ຜະລິດທີ່ສົ່ງໃຫ້ເທຣດໄກ່ຍ. ຕັດລາງຂ້າມແກນຈະຖືກສົ່ງໂດຍກົງໄປທີ່ຕົວຊີ້ຂອງກ່ອງຮັບໃນບັນທຶກໜ້າວຽກ, ບໍ່ຜ່ານທາງບັນຊີລາຍການໃດໆ ແລະ ບໍ່ມີການລັອກ; ກ່ອງຮັບຈະຖືກນຳໃຊ້ຊ້ຳຕາມລຳດັບຍຸກ, ຕັດລາງທີ່ລຳດັບຍຸກບໍ່ກົງກັນຈະຖືກສົ່ງຄືນໃຫ້ຜູ້ສົ່ງເຊັ່ນເດີມ, ແລະ ເມື່ອບໍລິບົດຖືກທຳລາຍ ມັນຈະກັບໄປສູ່ຊຸດຈັດສັນພາຍໃນໂປຣເຊສ.
- `CoreState` ແລະ `TaskWakeRef`: `CoreState` ປະກອບການຄວບຄຸມຂອບເຂດການນອນຂ້າມເທຣດ, ແລະ ສົ່ງອອກຄ່າຄົງທີ່ສີ່ຄ່າຄື `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ແລະ `CORE_PENDING`; `TaskWakeRef` ແມ່ນຮູບຈັບກະຕຸ້ນແບບເຊື່ອມຕໍ່ໂດຍກົງຂະໜາດ 8 ໄບ, ການສ້າງ, ກະຕຸ້ນ ແລະ ປ່ອຍຢູ່ຝັ່ງເທຣດເຈົ້າຂອງທັງໝົດບໍ່ໃຊ້ atomic.
- `UiWakeBridge`: ລວມສັນຍານກະຕຸ້ນຂ້າມເທຣດອ້ອມ `UiWakeAdapter` ຂອງແພລດຟອມ, ສະໜອງ `new`, `adapter`, `is_armed` ແລະ `rearm_latch`.
- `BareCoreTlsSlot` ແລະ `register_bare_tls_hook`: ສະໜອງໃຫ້ເມື່ອ `not(feature = "std")` ເທົ່ານັ້ນ, ໃຊ້ສຳລັບແພລດຟອມ bare-metal ເພື່ອເຜີຍແຜ່ຊ່ອງສະຖາບຕາມແຕ່ລະແກນ ແລະ ຟັງຊັນກຳໄມກັບ.
- `ExecError`：ແຍກປະເພດການຍົກເລີກງານ, ການຕົກໃຈຂອງງານ, ການຂາດຕົວປະກອບຈັດການ ແລະ ການປິດຕົວປະກອບຈັດການ; ໃນ `std` ຈະປ່ຽນເປັນ `std::io::Error`, ໃນແບບ bare-metal ຈະປ່ຽນເປັນ `hio_trait::IoError` ແລະ ເຂົ້າລະຫັດເຫດຜົນລະອຽດໄວ້ໃນຟີລດໝາຍລະຫັດລະບົບເດີມ, ເຮັດໃຫ້ `JoinResultExt` ຍັງສາມາດແຍກການຍົກເລີກອອກຈາກການຕົກໃຈໄດ້. `TaskWakeRef` ຮັກສາໄວ້ເປັນ handle ແບບ zero-sized 8 ໄບ, `TaskHdr` ຮັກສາໄວ້ 56 ໄບ, ທັງສອງຖືກກຳນົດຄົງທີ່ດ້ວຍ `assert_size!` ໃນຂັ້ນຕອນແຕ່ງໂປຣແກຣມ.

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
