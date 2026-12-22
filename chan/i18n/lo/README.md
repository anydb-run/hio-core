# hio_chan

ສະຖາບັນເຊັນເຄື່ອນຂອງ hio: ສະຖາບັນແຖວບໍ່ມີໂລກຊຸດດຽວກັນສະໜອງທັງເທີບບໍລິເວນປິດລົກ ແລະ ເທີບບໍລິເວນບໍ່ປິດລົກ.

ລັກສະໜາທາງຄອມພ ຖືກກຳນົດໄວ້ເມື່ອສ້າງເຊັນເຄື່ອນ, ເທີບບໍລິເວນສາມາດປ່ຽນທິດໄດ້ໂດຍສູນສະຖານທີ່ສູນ. ນອດໄລ້ສຳລັບການຊຸກຢືນ ແລະ ການຊຸກສະບາຍ ຖືກກຳແໜງໃສ່ເຄື່ອງໃກ້ຈອມ ຫຼື ຟຣເມ້ສະຕາກຂອງທາງເຊີນ, ການສົ່ງ-ຮັບປົກກະຕິບໍ່ໄດ້ບໍລິໂພກສະຖານທີ່ໃນຫຸງ.

## การประเมินประสิทธิภาพ

${ ./bench.md }

## ຄຸນສົມບັດຫຼັກ

- ນອດໄລ້ກຳແໜງໃສ່ສະຕາກ: `SingleWait` ເຊີນນູ້ໃນສະຖາບັນເຊັນເຄື່ອນ, `WaitNode` ຖືກໃຊ້ເປັນສະໜ່າງຂອງ `RecvFut`, `SendFut` ຈາກນັ້ນ, ການຊຸກຢືນບໍ່ປິດລົກ ແລະ ການຊຸກຢືນປິດລົກ ເຊື່ອມໃສ່ກັບເຄື່ອງມືກຳລັງ (state machine) ຊຸດດຽວກັນ, ຕາເນີ່ງໄລ້ບໍ່ໄດ້ເຮັດ boxing.
- ລັກສະໜາທາງຄອມພ: `spsc`, `mpsc`, `mpmc` ຖືກເລືອກໃນໄລຍະ compile ເພື່ອກຳນົດການປັບງວດແຖວ, ຂະໜາດຜູ້ຜະລິດ-ຜູ້ບໍລິໂພກ ແລະ ການດາງທະບຽນນອດໄລ້; `Single` ແລະ `Multi` ປະກາດວ່າຫນິ່ງ (handle) ສາມາດຄລ໊ອນ ແລະ ປະສານຂ້າມເທັດໄດ້ຫຼືບໍ່.
- ເທີບບໍລິເວນປິດລົກ ແລະ ບໍ່ປິດລົກ ສາມາດສືບຕໍ່: ຄວາມປະສານການສ້າງ 4 ແບບ ກວມເອົາການສົ່ງ-ຮັບປິດລົກ, ບໍ່ປິດລົກ ແລະ ປະສົມ; `into_async`, `into_blocking` ປ່ຽນເຊື່ອມຖືກຂອງສະຖາບັນໂດຍກົງ, ບໍ່ຄອບຜ່ອນຂໍ້ມູນ.
- ເຊັນເຄື່ອນຂໍ້ມູນດຽວ (oneshot) ທີ່ອ່ານ-ປ່ຽນແບບ atomic: `oneshot` ໃຊ້ເຊັນນ້ຳຕາ (flag) ຂອງຝ່າງສົ່ງ ແລະ ຝ່າງຮັບ ເພື່ອກຳນົດວ່າສະຖາບັນຢູ່ຂ້າງໃດ, ເມື່ອສຳເລັດແລ້ວ ຝ່າງຮັບບໍ່ມີການເຮັດ atomic ຫຼື; `OneshotPool` ໃຊ້ສະຖາບັນຟັງໃໝ່ ເພື່ອຫຼີກລ່ຽງການບໍລິໂພກສະຖານທີ່ຊ້ຳ.
- ການສຳເລັດປິດ (close broadcast): `NullQueue` ບໍ່ນຳສຸດຂໍ້ມູນ, ສຳເລັດວ່າຜູ້ຜະລິດທັງໝົດປິດແລ້ວ; `CloseHandle` ສາມາດຄລ໊ອນໄດ້, ເມື່ອຫນິ່ງສຸດທ້າຍໄລ່ ຫຼື ຕັ້ງໃຈເຮັດ `close` ຈະຊຸກສະບາຍຝ່າງຮັບ.
- ກຸ່ມໄລ້ແຄບ: `WaitGroup` ປັດໄວ້ນອດ, ຂະໜາດເອັດ (guard count) ແລະ ຈຳນວນເຈົ້າຂອງ ເຂົ້າໃນຄຳ atomic 64-ບິດດຽວ, `guard` ແລະ ເອັດ drop ແຕ່ລະເທື່ອຈະເຮັດ atomic update ລາຍການຄັ້ງດຽວ; `InlineWaitGroup` ສາມາດເຊີນນູ້ກົງໄດ້.
- primitive ດ້ານການເລືອກທາງ: `Select` ໃຊ້ bitmaps ບັນທຶກເຫດການການເຖິງຂອງແຖບທາງຫຼາຍສຸດ 64 ແຖບ, ເມື່ອເກີນຈຳນວນຈະເຊື່ອມຕໍ່ຄູ່ overflow ຕາມຄວາມຕ້ອງການ, ຮອງຮັບການລໍຖ້າແບບ blocking ແລະ async; ເມື່ອ slot ທີ່ກຳລັງພ້ອມເຮັດວຽກມີປະເພດດຽວກັນ ການສະແກນທັງໝົດຈະສຳເລັດໃນຟັງຊັນ monomorphic ດຽວ. `TypedSelect` ຕັ້ງປະເພດຜູ້ຮັບໃນ signature, ໃນ runtime ໃຊ້ການເລືອກທາງ round-robin ດຽວກັບ `Select`, ໃຊ້ປາລາມິເຕີປະເພດຕອບເສຍຜູ້ຮັບປະເພດແຍກໃນ compile time ເທົ່ານັ້ນ; `Multiplex` ແຕກຄ່ອນແຖບທາງ isomorphic ຕາມນຳໜັກຂອງແຕ່ລະແຖບ.
- ເຊັນເຄື່ອນໃນເທັດດຽວກັນ: `*_local_async` ກັບຄືນເທີບບໍລິເວນ `!Send`, ຊີມພາຣ໌ (compiler) ຮັບປະກັນວ່າທັງສອງຂ້າງຢູ່ໃນເທັດດຽວກັນ, ສະຖາບັນຈຶ່ງປິດ fence ຊຸກສະບາຍຂ້າມຄິນ (cross-core) ທັງໝົດ.
- ເລືອກໂປໂຕຄອລການປຸກຕາມແພລດຟອມ ແລະ ຂະໜາດ: ເວລາສ້າງຈຸດຈົບຂ້າມເທຣດ ຈະກຳນົດໂປໂຕຄອລຕາມ `barrier::light_barrier_free()` ແລະ ຂະໜາດ, Linux ລົງທະບຽນ `membarrier` ເພື່ອເລັ່ງລັດ, Windows ສຳລັບຈຸດຈົບຂະໜາດໃຫຍ່ ແລະ ແບບບໍ່ຈຳກັດ ໃຊ້ໂປໂຕຄອລແບບບໍ່ສົມມາດ «ເສັ້ນທາງຫູ່ງບໍ່ມີຮາກເຟນຊຳ + ຕ້ານຂ້າງຢຸດອັບເດດລະດັບໂປຣເຊສພຽງຄັ້ງດຽວ», ຂະໜາດນ້ອຍ (`cap <= ASYNC_SC_MAX_BOUND`, 256) ແລະ ແພລດຟອມອື່ນໆ ຄຸ້ມຄຸມ SC ແບບສົມມາດ, ເບິ່ງ `shared::async_sc_bounded`
- ການເຊື່ອມຕໍ່ runtime ທີ່ເລືອກໄດ້: ເມື່ອເປີດ `rt`, ການຊຸກສະບາຍໃນຄິນດຽວ ເຂົ້າແຖວແບບ LIFO ໂດຍບໍ່ໃຊ້ atomic, timeout ໃຊ້ timer wheel 4KB ຟັງ, ແລະ ໃຊ້ hook 1Hz ເພື່ອຮັກສາສະຖານທີ່ທີ່ຫວ່າງຂອງແຖວ segment.

## ເລືອກຕາມ feature gate

- ການສ້າງແບບປົກກະຕິ (ບໍ່ມີຟີເຈີເພີ່ມ): ຊ່ອງທາງ, ຈຸດຈົບແບບບລັອກ ແລະ ແບບອາຊິງ, ການເລືອກເສັ້ນທາງ, ກຸ່ມລໍຖ້າ, ຊ່ອງທາງແບບໃຊ້ເທື່ອດຽວ ແລະ ການໂຄສະນາເມື່ອປິດ
- `rt` (ບໍ່ແມ່ນຄ່າເລີ່ມຕົ້ນ): ນຳເຂົ້າ [hio_exec](https://docs.rs/hio_exec); ເພີ່ມ `send_timeout`, `recv_timeout` ສຳລັບຈຸດຈົບແບບອາຊິງ, ພ້ອມທັງ `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` ແລະ ປະຕູປຸກ UI
- `spin-stats` (ບໍ່ແມ່ນຄ່າເລີ່ມຕົ້ນ): ເຄົ້າໄນເອີ່ມເລືອກແບບສະເພາະເທຣດ (`spin_stat::Stats`, `take` ແລະ `record_*`) ແລະ ສົ່ງຕໍ່ `hio_queue/spin-stats`; ຜູ້ເລືອກເສັ້ນທາງຈະບັນທຶກຈຳນວນຄັ້ງທີ່ກວດຫາຊ່ອງຕາມເທຣດ; ເມື່ອປິດໂດຍປົກກະຕິ ຄ່າໃຊ້ຈ່າຍໃນການນັບຈະເປັນສູນ

ໂມດຽວ `rt` ເອງແມ່ນ `pub(crate)`, ບໍ່ເປີດໃຫ້ພາຍນອກ; ຫຼັງຈາກເປີດໃຊ້, ຈະສົ່ງອອກພຽງ `TrimSpare` ຜ່ານ crate root, ເຕືອນ UI gate ສົ່ງອອກຜ່ານໂມດຽວ `ui_wake` ແລະ `ChanUiGate`.

ເທີບບໍລິເວນບໍ່ປິດລົກ ບໍ່ຂຶ້ນກັບ `rt`: `send`, `recv` ສ້າງ future ທີ່ບໍ່ໄດ້ boxing, `send_with_timer`, `recv_with_timer` ຕີບຮຽບຈົ່ງ timer future ແບບໃດກໍໄດ້.

## ພຶມຕາຂອງ file

- `src/lib.rs`: ຕົກທຳມະນຸ (module) ອາທິການ, ການ export ເທີບບໍລິເວນ ແລະ ຕົວປະເຊດ (error) ເຊື່ອມໃສ່, ລວມທັງ trait ປະກັນ ແບບດຽວຂອງ `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: ຕົວປະເຊດ (error types) ຂອງການປະຕິບັດເຊັນເຄື່ອນ ແລະ timeout.
- `src/block_tx.rs`: ເທີບບໍລິເວນສົ່ງປິດລົກ `Tx`, `MTx` ແລະ `WeakTx`.
- `src/block_rx.rs`: ເທີບບໍລິເວນຮັບປິດລົກ `Rx`, `MRx`, `WeakRx` ແລະ ຕົວດຶ່ນ (iterator) ມຸມມອງ.
- `src/async_tx.rs`: ເທີບບໍລິເວນສົ່ງບໍ່ປິດລົກ `AsyncTx`, `MAsyncTx` ແລະ ເຄື່ອງໃກ້ຈອມສົ່ງທີ່ບໍ່ໄດ້ boxing `SendFut`.
- `src/async_rx.rs`: ເທີບບໍລິເວນຮັບບໍ່ປິດລົກ `AsyncRx`, `MAsyncRx` ແລະ ເຄື່ອງໃກ້ຈອມຮັບທີ່ບໍ່ໄດ້ boxing `RecvFut`.
- `src/local.rs`: ເທີບບໍລິເວນເທັດດຽວກັນ `LocalTx`, `LocalRx` ແລະ ເຄື່ອງໃກ້ຈອມ `!Send` ແບບ `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: ຕົວສ້າງຜູ້ຜະລິດດຽວ-ຜູ້ບໍລິໂພກດຽວ, ລວມທັງ alias ລັກສະໜາ `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: ຜູ້ສ້າງແບບຜູ້ຜະລິດຫຼາຍ-ຜູ້ບໍລິໂພກໜຶ່ງ, ພ້ອມທັງຊື່ເອກະນາມຂອງປະເພດ `Ring`, `One`, `Seg`, `SegFifo`, `Null`
- `src/mpmc.rs`: ຜູ້ສ້າງແບບຜູ້ຜະລິດຫຼາຍ-ຜູ້ບໍລິໂພກຫຼາຍ, ພ້ອມທັງຊື່ເອກະນາມຂອງປະເພດ `Ring`, `One`, `Seg`, `SegFifo`, `Null`
- `src/flavor.rs`: ການກຳນົດລັກສະໜາທາງຄອມພ `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: ສະຖາບັນ `ChanShared`, ໃຊ້ cache line 128 ໄບ ເພື່ອແຍກແຖວ ແລະ ຈຳນວນອ້າງອີງເຟັ່ງ (cold refcount).
- `src/wait/`: ລາຍການຄັດບັນທຶກການລໍຖ້າ `WaitReg`, ໂນດ blocking `BlockNode`, ໂນດ asynchronous `WaitNode` ທີ່ສາມາດແຕະຕິດໄວ້ໃນອະນາຄົດ ແລະ inline `SingleWait`.
- `src/wait_multi.rs`: ການດາງທະບຽນໄລ້ຫຼາຍຝ່າງ `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` ແລະ `SelectRx`, ບັນຊາຈຸດເຂົ້າ asynchronous ແລະ ການຈະລິດ slot.
- `src/typed.rs`: shell ປະເພດດຽວກັນຂອງ `Select` ແມ່ນ `TypedSelect` ແລະ `TypedToken`, ຕັ້ງປະເພດຜູ້ຮັບໃນ compile time ໂດຍໃຊ້ປາລາມິເຕີປະເພດ.
- `src/sel_state.rs`: bitmap ສະຖານະການມາຮອດບໍ່ມີໂລກ ແລະ ສະຖານະໄລ້ ທີ່ `Select` ແລະ `Multiplex` ໃຊ້ປ່ວງກັນ.
- `src/mux.rs`: `Multiplex`, `Mux` ທີ່ລ້າງ (drain) ລາຍການຕາມນໍ້າໜັກ ແລະ `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: ເຊັນເຄື່ອນຂໍ້ມູນດຽວ `OneshotTx`, `OneshotRx` ແລະ ພູລຊະຖາບັນ `OneshotPool`.
- `src/null.rs`: ແຖວສຳເລັດປິດທີ່ບໍ່ມີບຸເຟີ `NullQueue` ແລະ `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` ແລະ `WaitGuard`.
- `src/stream.rs`: ເຄື່ອງມືເພື່ອຊ່ວຍ timing race ແລະ ສະຖານະການເກີນ (poll) ທີ່ສາມາດໃຊ້ຟັງຂອງ `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: ໂມດຽວເອກະຜະລິດຕາມ feature ຂອງ `rt`, ບໍລິການ `TrimSpare` ແລະ hook ເກັບຄືນ block ທີ່ຫວ່າງ, ສົ່ງອອກພຽງ `TrimSpare` ຜ່ານ crate root ເທົ່ານັ້ນ.
- `src/ui_wake.rs`: `ChanUiGate` ເປັນປະຕູປຸກ UI ແບບທາງດຽວພາຍໃຕ້ຄຸນສົມບັດ `rt`, ໂດຍນຳໃຊ້ `SleepGate` ຈາກ [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) ຄືນໃໝ່.
- `src/spin_stat.rs`: ໜ່ວຍນັບຜູ້ເລືອກແບບສະເພາະເທຣດພາຍໃຕ້ຟີເຈີ `spin-stats` (`Stats`, `take` ແລະ `record_*`)
- `examples/basic.rs`: ວາລະພາບໂດຍສົມບູນ ການຊ່ວງເລືອກປິດລົກ ແລະ ປ່ຽນຈາກປິດລົກເປັນບໍ່ປິດລົກ.
- `examples/typed_select.rs`: ວາລະພາບການຊ່ວງເລືອກປິດລົກຂອງ `TypedSelect` ສຳລັບເຊັນເຄື່ອນລັກສະໜາດຽວ.
- `examples/mem_audit.rs`: ຈັດຢຶດສະຖານທີ່ແນ່ນອນຂອງເຊັນເຄື່ອນທີ່ຫວ່າງ, ລາຍງານເຫດການ allocation ໃນ 3 ກໍລະນີ: ຫຼັງສ້າງ, ຫຼັງສົ່ງຂໍ້ມູນດຽວ ແລະ ຫຼັງລ້າງ (drain).

## ການໃຊ້ ແລະ ເກືອນການເຊີນ

ຕົວຢ່າງໂດຍສົມບູນລຸ່ມນີ້ ຕົ້າຕັ້ງກັບ `examples/basic.rs`:

```rust
//! ວາລະພາບ hio_chan ທີ່ປະສົມປິດລົກ ແລະ ບໍ່ປິດລົກ, ຊ່ວງເລືອກຂອງ Select ແລະ timeout ຂອງ rt.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. MPSC ປິດລົກ ແລະ Select ຫຼາຍເຊັນເຄື່ອນຂ້າມເທັດຂອງ OS.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. ຜູ້ຜະລິດປິດລົກ -> ຕົວຮັບ hio_exec ບໍ່ປິດລົກ, ໃຊ້ timer wheel 4KB ເປັນ timeout.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

ຄຳນຳອອກຂອງວາລະພາບມີ 2 ລິ້ນ: `blocking select received: ["alpha", "beta"]` (ລຳດັບຂຶ້ນກັບເທັດຜູ້ຜະລິດທັງສອງ) ແລະ `hybrid async value: 42`. ກໍລະນີທີ 2 ຕ້ອງເປີດ feature `rt`.

### ຕົວສ້າງ

`hio_chan::spsc`, `mpsc`, `mpmc` ທ່າງ export ແຟນຊັນລຸ່ມນີ້:

- `bounded_block(cap)`: ຈອມມີຂີດ, ເທີບບໍລິເວນສົ່ງປິດລົກ ແລະ ເທີບບໍລິເວນຮັບປິດລົກ.
- `bounded_async(cap)`: ຈອມມີຂີດ, ເທີບບໍລິເວນສົ່ງບໍ່ປິດລົກ ແລະ ເທີບບໍລິເວນຮັບບໍ່ປິດລົກ.
- `bounded_block_async(cap)`: ຈອມມີຂີດ, ເທີບບໍລິເວນສົ່ງປິດລົກ ແລະ ເທີບບໍລິເວນຮັບບໍ່ປິດລົກ.
- `bounded_async_block(cap)`: ຈອມມີຂີດ, ເທີບບໍລິເວນສົ່ງບໍ່ປິດລົກ ແລະ ເທີບບໍລິເວນຮັບປິດລົກ.
- `one_block()`, `one_async()`: ແຖວຮັບ-ສົ່ງ ຂະໜາດ 1.
- `unbounded_block()`, `unbounded_async()`: ແຖວ segment ບໍ່ມີຂີດ.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: ແບບ global FIFO ຂອງແຖວ segment ບໍ່ມີຂີດ (`SegFifo`), ຖືກໂປລິ (token) ຮັບປະກັນວ່າລຳດັບການຮັບຍັງຖືກຕ້ອງ ທັງຂ້າມຜູ້ຜະລິດທັງໝົດ ແລະ ຫຼັງຈາກຫນິ່ງ (handle) ຖືກຍ້າຍຂ້າມເທັດ, ປະໂຫດຄ່າກໍແມ່ນຜູ້ຜະລິດຫຼາຍຝ່າງຕ້ອງໃຊ້ cache line ຂອງ token ດຽວກັນ. ທັງ `mpmc` ແລະ `mpsc` ສະໜອງ.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: ເຊັນເຄື່ອນເທັດດຽວກັນຂອງ `spsc` ແລະ `mpsc`, ກັບຄືນ `LocalTx` ແລະ `LocalRx`.
- `mpsc` ແລະ `mpmc` ຍັງມີ `null_block()`, `null_async()` ດ້ວຍ: ເຊັນເຄື່ອນສຳເລັດປິດ, ກັບຄືນ `CloseHandle` ແລະ ເທີບບໍລິເວນຮັບ.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` ແລະ `new::<F, S, R>()`: ສ້າງ endpoint ຈາກ `Flavor` ທີ່ກຳນົດເອງ; `build_sc` ບັງຄັບ protocol ເຕືອນເຊື່ອມຕໍ່ທັງສອງຂ້າງ.

Constructor ກັບຄືນ alias ຂອງຄູ່ endpoint: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` ແລະ `AsyncBlockPair<F>`; `spsc` ແລະ `mpsc` ອີກທັງມີ `LocalPair<F>` ໃນ thread ດຽວກັນ.

`Seg` ຂອງ `mpsc::unbounded_block()`, `mpsc::unbounded_async()` ແລະ `mpsc::unbounded_local_async()` ແມ່ນແຖວບໍ່ມີຂີດທີ່ແຍກຕາມເທັດຜູ້ຜະລິດ: ການສົ່ງໃນເທັດຜູ້ຜະລິດດຽວກັນ ສັ່ງເດັດຂາດກ່ອນ-ໃນ-ກ່ອນ (strict FIFO), ແຕ່ລະຫ່າງຜູ້ຜະລິດ ບໍ່ມີການຮັບປະກັນລຳດັບ. ການແຍກຮີ່ງຈາກເທັດ ບໍ່ແມ່ນຈາກຫນິ່ງສົ່ງ, ດັ່ງນັ້ນ ຫຼັງຈາກຍ້າຍ `MTx`, `MAsyncTx` ໄປເທັດໃໝ່, ຂໍ້ມູນຂອງຫນິ່ງນັ້ນກ່ອນໆມາ ອາດຈະຮອດຫຼັງຂໍ້ມູນທີ່ສົ່ງຈາກເທັດໃໝ່. ຖ້າຕ້ອງການລຳດັບດຽວຫນິ່ງຂ້າມເທັດ ຈົ່ງໃຫ້ຫນິ່ງນັ້ນສົ່ງໃນເທັດດຽວຢ່າງຄົງຄືນ ຫຼື ໃຫ້ປະສານການສົ່ງດ້ວຍເອງ.

ຫຼັງຈາກຕ້ອງການລຳດັບທົ່ວໄປ ໃຫ້ໃຊ້ `mpsc::unbounded_block_fifo()` ຫຼື `mpsc::unbounded_async_fifo()` (`SegFifo`): ມັນເກີນໃຊ້ token chain ດຽວ, ຝ່າງຮັບຈະເຫັນຂໍ້ມູນຂອງຜູ້ຜະລິດທັງໝົດຕາມລຳດັບການສົ່ງ, ຍ້າຍຫນິ່ງຂ້າມເທັດກໍບໍ່ເສຍລຳດັບ; ປະໂຫດຄ່າກໍແມ່ນຜູ້ຜະລິດຫຼາຍຝ່າງ ແຕ່ລະຂໍ້ມູນຕ້ອງຕຸກ (contend) cache line ຂອງ token ດຽວກັນ, throughput ຈະຫຼຸດລົງຕາມຈຳນວນຜູ້ຜະລິດ. ຖ້າເນັ້ນ throughput ແລະ ຂໍພຽງລຳດັບໃນເທັດດຽວ ໃຫ້ໃຊ້ `Seg` ທີ່ເປັນ default.

`Seg` ຂອງ `mpmc::unbounded_block()`, `mpmc::unbounded_async()` ກໍແຍກຕາມເທັດຜູ້ຜະລິດດ້ວຍ: ຖານ (lane) 16 ເສັ້ນ `MpmcSeg` ທຸກໆເສັ້ນປະຕິບັດໃຫ້ຜູ້ຜະລິດຫຼາຍ ແລະ ຜູ້ບໍລິໂພກຫຼາຍ, ຜູ້ບໍລິໂພກສະເລັດຕາລະຫວ່າງທຸກເສັ້ນ. ໃນເທັດຜູ້ຜະລິດດຽວກັນ ແມ່ນ FIFO, ແຕ່ລະຫ່າງຜູ້ຜະລິດ ບໍ່ມີລຳດັບ; ຜົນການຍ້າຍຫນິ່ງຂ້າມເທັດ ຄືກັບ `mpsc`. ຖ້າຕ້ອງການລຳດັບຫນິ່ງດຽວຂ້າມເທັດ ຫຼື ລຳດັບ token ທົ່ວໄປ ໃຫ້ໃຊ້ `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), ມັນກັບໄປໃຊ້ chain `tail`/`head` ດຽວ, ປະໂຫດຄ່າກໍແມ່ນທຸກເທັດຕຸກ cache line ຂອງ token ດຽວກັນ.

ທຸດ 16 ຂອງ `Seg` ທີ່ເປັນ default ທັງສອງ ຖືກ install ຕາມຄວາມຕ້ອງການ, ແຕ່ລະທຸດເກີນ cache ບລັອກແກວ່ງພຽງ 1 / 2, ເຊັນເຄື່ອນທີ່ຫວ່າງ ຍຶດຢູ່ຕະຫຼອດປະມານ 1.2 KB (MPSC) ແລະ 0.9 KB (MPMC), `SegFifo` ທຸດດຽວປະມານ 2.0 KB ແລະ 1.4 KB (payload `u64`). ທຸດທີ່ບໍ່ໄດ້ໃຊ້ ບໍ່ໄດ້ allocation ບລັອກຂໍ້ມູນ, ແຕ່ລະທຸດຜູ້ຜະລິດ ເທື່ອທຳມະຖິ່ນສົ່ງຈຶ່ງ install shell ແລະ ເຮັດ allocation ບລັອກທຳມະຖິ່ນ (shell ສຳລັບ `u64` ເປັນ 512 ໄບ, ບລັອກ 2072 / 1024 ໄບ); ຜູ້ບໍລິໂພກສະເລັດຕາມ bitmap `used`, ຜູ້ຜະລິດດຽວຢູ່ທຸດຕົ້ນສູງກໍ probe ເພື່ອຜູ້ຜະລິດນັ້ນພຽງ. ເຊັນເຄື່ອນຫຼາຍ, ເທັດສົ່ງໜ້ອຍ ຕອບນັ້ນໃຫ້ໃຊ້ `Ring` ຫຼື `SegFifo`.

### ເທີບບໍລິເວນປິດລົກ

`Tx`, `MTx` ບໍລິການ `try_send`, `send`, `send_timeout`, `send_batch` ແລະ `send_batch_vec`; `Rx`, `MRx` ບໍລິການ `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

ທັງສອງເທີບບໍລິເວນມີ `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` ສຳລັບກວດສອບສະຖານະ, `into_async` ປ່ຽນເປັນເທີບບໍລິເວນບໍ່ປິດລົກ. `downgrade` ຂອງ `MTx`, `MRx` ໄດ້ `WeakTx`, `WeakRx`, ຫນິ່ງແຫ່ງ (weak handle) ບໍ່ຍາວເຊັນເຄື່ອນ.

### ເທີບບໍລິເວນບໍ່ປິດລົກ

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` ບໍລິການ `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, ແລະ `send_with_timer`, `recv_with_timer`. ຫຼັງຈາກເປີດໃຊ້ `rt`, ອີກທັງມີ `send_timeout`, `recv_timeout`, `bind_ui_wake` ແລະ `register_reclaim`. `downgrade` ຂອງ `MAsyncTx`, `MAsyncRx` ຈະໄດ້ `WeakAsyncTx`, `WeakAsyncRx`; weak handle ບໍ່ເພີ່ມອາຍຸຊີວິດຂອງ channel.

`AsyncTx` ແລະ `AsyncRx` ໃຊ້ບັນຊີລາຍຊ່ອງລໍຖ້າແບບດຽວ, `send`, `recv` ແລະຮູບແບບທີ່ມີຕາຕະລາງເວລາຂອງມັນຈະຢືມ `&mut self` ແບບສະເພາະເໜືອ, ດັ່ງນັ້ນຈຸດສຳຜັດດຽວກັນຈຶ່ງສາມາດມີ future ທີ່ຄ້າງຢູ່ໄດ້ພຽງໜຶ່ງໂຕ; `MAsyncTx` ແລະ `MAsyncRx` ໃຊ້ບັນຊີລາຍຜູ້ລໍຖ້າຫຼາຍຄົນ ແລະຍັງໃຊ້ `&self`, ຈຶ່ງສາມາດລໍຖ້າໄປພ້ອມກັນໄດ້.

`AsyncStream` ແລະ `AsyncSink` ຈະຢືມ `AsyncRx` ແລະ `AsyncTx` ແບບສະເພາະເໜືອຕອນສ້າງ (`new(&mut rx)`, `new(&mut tx)`) ເພື່ອເກັບສະຖານະ future ທີ່ຄົງຢູ່ຂ້າມການໂພລລິງ, ເຊິ່ງຈະຖືກນຳໃຊ້ໂດຍວົງຈອນ select ເພື່ອໂພລລິງການສົ່ງ-ຮັບຊ້ຳໆ.

### ເຊັນເຄື່ອນເທັດດຽວກັນ

ເມື່ອທັງສອງເທີບບໍລິເວນໃຊ້ໃນເທັດດຽວກັນ, fence ຂອງປະຕິບັດການຊຸກສະບາຍກໍແມ່ນພຽງເງິນເດືອນສະເພາະ. ຕົວສ້າງ `spsc::bounded_local_async`, `mpsc::bounded_local_async` ແລະ ຕົວສ້າງອື່ນໆ ກັບຄືນ `LocalTx`, `LocalRx`, ທີ່ `PhantomData<Rc<()>>` ເຮັດໃຫ້ເທີບບໍລິເວນ ແລະ future ທີ່ `send`, `recv` ສ້າງອອກ ແມ່ນ `!Send` ທັງໝົດ, ຊີມພາຣ໌ປະຕິເຫັນການຍ້າຍຂ້າມເທັດ, ສະຖາບັນຈຶ່ງຍ່ອຍ `sc_fence`, `light_barrier` ແລະ fence ຕາເນີ່ງຂ້າມຄິນ.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// ໃນເທັດດຽວກັນ ສາມາດສົ່ງ-ຮັບແບບບໍ່ປິດລົກໄດ້, ຖ້າແປຝັນກັນ ຈະບໍ່ຖືກຊຸກຢືນແທ້.
tx.try_send(1).expect("ມີບ່ອນຫວ່າງ");
assert_eq!(rx.try_recv().expect("ເຂົ້າແຖວແລ້ວ"), 1);

// ເມື່ອຈອມຄົມ, send future ຈະດາງທະບຽນການຊຸກສະບາຍ, ໄລ້ໃຫ້ທາງຈາກຂ້າມໃນເທັດດຽວກັນອອກຈາກແຖວ.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` ສະໜອງ `try_send`, `send`, `try_send_batch` ແລະ ການກວດສອບສະຖານະ, `LocalRx` ສະໜອງ `try_recv`, `recv`, `try_recv_batch` ແລະ ການກວດສອບສະຖານະ. `LocalTx` ຂອງ `mpsc` ສາມາດ `clone` ໃນເທັດດຽວກັນໄດ້, ຂອງ `spsc` ບໍ່ສາມາດ clone ໄດ້.

ເທີບບໍລິເວນເທັດດຽວກັນ ບໍ່ສະໜອງການສົ່ງ-ຮັບປິດລົກ, `into_blocking`, ຫນິ່ງແຫ່ງ, ການດາງທະບຽນ `Select` ແລະ `register_reclaim`: ເກືອນການເຊີນເຫຼົ່ານີ້ ຈະມອບສະຖາບັນໃຫ້ເທັດອື່ນ ຫຼື ໃສ່ຊຸມຂ້າມເທັດ, ຖົກຕໍ່ກັບກຳນົດການບໍ່ມີ fence.

### ປະຕິບັດການຊຸກສະບາຍ

ຈຸດສຳຜັດຂ້າມເທຣດມີສອງເສັ້ນທາງສຳລັບເຊື່ອມຕໍ່ Dekker ແບບປິດ; ຕອນສ້າງຈະເລືອກຢ່າງໃດຢ່າງໜຶ່ງຕາມແພລດຟອມ ແລະ ຄວາມຈຸ (`shared::async_sc` / `shared::async_sc_bounded`; ຈຸດສຳຜັດແບບ block ແລະແບບ asynchronous ປະຕິບັດຕາມກົດດຽວກັນ, ມີພຽງການສ້າງແບບປະສົມເທົ່ານັ້ນທີ່ຈະກຳນົດຈຸດສຳຜັດແບບ block ໃຫ້ເປັນເສັ້ນທາງແບບບໍ່ສົມມາດ):

- ບໍ່ສົມມາດ: ໃນ hot path ຜູ້ຜະລິດເຮັດພຽງ `light_barrier`, ເມື່ອ Linux ດາງທະບຽນ `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ຫຼື Windows) ມັນເປັນ `compiler_fence`, ຄື zero hardware fence ຕໍ່ຂໍ້ມູນ; ຝ່າງທີ່ຢືນຈະເຮັດ process-level `heavy_barrier` ລາຍການຄັ້ງດຽວ (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- ສົມມາດ SC: ທັງສອງຂ້າງ ເຮັດ `fence(SeqCst)` ເທື່ອລະຄັ້ງ ລະຫວ່າງ publish ແລະ probe, ປະມານ 7.5 ns ຕໍ່ຂໍ້ມູນ, ແຕ່ຝ່າງທີ່ຢືນບໍ່ຕ້ອງ process-level flush.

ແຜນບໍ່ສົມຊ່ວຍຜ່ອນກັ້ນ 2 ເສັ້ນຕໍ່ແຕ່ລະຂໍ້, ຕົວຊີ້ວັດຍິ່ງຍ່າງໄປເມື່ອພັກຈິງໆເທົ່ານັ້ນ. ເມື່ອອັດຕາພັກຕ່ຳ ມັນໄວກວ່າ (ແຜນການຜ່ານ −25% −44%), ແຕ່ເມື່ອພັກດັນ ກັບຂາດ 1.5–1.6 ເທົ່າ (ຮູບແບບກ້ອນກະໂລກ ປະລິມານ 1). ດັ່ງນັ້ນຄ່າໂດຍຈ້າງຂອງຕຳແໜ່ງມີຂອບເຂດແມ່ນ: `cap <= ASYNC_SC_MAX_BOUND` (256) ໄປ SC, `cap > 256` ແລະ ຕຳແໜ່ງບໍ່ມີຂອບເຂດ ໄປຮັບແປ້ງປະຕິບັດງານບໍ່ສົມເປັນເອກະລັກຂອງພລັດຟອມ; `Multiplex` ແຕ່ລະຂໍ່ໄປຕາມປະລິມານຂອງມັນເອງເລືອກດ້ານ. ເສນສັງເກດ `chan/rt_*_park` ມີເສນບອກຄຳນຳສູບ `_asym`, ເສນສັງເກດ `chan/rt_*_b100` ມີເສນບອກຄຳນຳສູບ `_sc`, `./tool/benchGuard.js` ໃຊ້ອັດຕາສ່ວນຄ່າກາງຂອງມັນເບິ່ງແຍງທັງສອງສົ້າຂອງກົດໝາຍນີ້.

### ຊ່ວງເລືອກ

`Select::new(mode)` ສ້າງເຄົ້າໄນເຕີ, `add` ສົ່ງຄືນ `Result<usize, SelectError>` ແລະ ເມື່ອສຳເລັດຈະລວມເອົາໝາຍເລກຊ່ອງ; `remove` ຍົກເລີກການລົງທະບຽນ, ສ່ວນ `active_cnt` ນັບຊ່ອງທີ່ຍັງລົງທະບຽນຢູ່. ຈຸດຮັບດຽວກັນສາມາດກວມເອົາໄດ້ສູງສຸດໜຶ່ງຊ່ອງໃນເຄົ້າໄນເຕີ; ຈຸດຮັບແບບຜູ້ລໍຖ້າໜຶ່ງຄົນ (SPSC/MPSC) ສາມາດຜູກກັບເຄົ້າໄນເຕີໄດ້ພຽງໜຶ່ງໂຕໃນເວລາດຽວກັນ; ການລະເມີດຂໍ້ຈຳກັດໃດໜຶ່ງຈະສົ່ງຄືນ `SelectError::AlreadySelected` ແລະ ການຜູກທີ່ມີຢູ່ເກົ່າຈະຍັງຄົງເຊັ່ນເດີມ. ຈຸດຮັບແບບຜູ້ລໍຖ້າຫຼາຍຄົນ (MPMC) ສາມາດຖືກແບ່ງປັນໂດຍເຄົ້າໄນເຕີຫຼາຍໂຕ. ເຄົ້າໄນເຕີສາມາດລົງທະບຽນໄດ້ສູງສຸດ `sel_state::SLOT_CAP` ຊ່ອງ; ເມື່ອເກີນຈຳນວນນີ້, `add` ຈະສົ່ງຄືນ `SelectError::Full`; `add` ທີ່ຖືກປະຕິເສດຈະບໍ່ປ່ຽນແປງບິດແມັດຂອງຊ່ອງທີ່ພ້ອມໃຊ້, ແລະ ຄ່າໃຊ້ຈ່າຍໃນການລົງທະບຽນບໍ່ຂຶ້ນກັບຈຳນວນຊ່ອງທີ່ລົງທະບຽນໄວ້ແລ້ວ.

ການໄລ້ປິດລົກ ໃຊ້ `try_select`, `select`, `select_timeout`; ການໄລ້ບໍ່ປິດລົກ ໃຊ້ `select_async`, `select_with_timer`, `select_timeout_async` ໃຊ້ timer wheel ຟັງ ພາຍໃຕ້ `rt`. `Rr`, `Rand`, `Bias` ຂອງ `SelectMode` ກຳນົດລຳດັບການສະເລັດ ເມື່ອເຊັນເຄື່ອນຫຼາຍເກີດພ້ອມກັນ.

`SelectToken::slot_idx` ອ່ານ slot index, `recv` ເອີດຂໍ້ມູນຈາກຕົວຮັບທີ່ກົງກັນ; ເມື່ອ token ຍັງບໍ່ຖືກໃຊ້ ຫຼື drop ຈະປ່ອຍ slot ທີ່ຄ້າງໄວ້.

`state` ສົ່ງຄືນ `sel_state::SelState` ທີ່ເຄົ້າໄນເຕີ ແລະ ຊ່ອງຕ່າງໆແບ່ງປັນກັນ; ເທຣດອື່ນສາມາດໃຊ້ມັນເພື່ອກວດສອບສະຖານະການລໍຖ້າ (`is_waiting_sc`), ເນື່ອງຈາກເຄົ້າໄນເຕີເອງບໍ່ໄດ້ຂ້າມເທຣດ.

ເມື່ອຈຸດຈົບຮັບຂໍ້ຄວາມຫຼາຍອັນມີປະເພດດຽວກັນ, ສາມາດໃຊ້ `TypedSelect` ໄດ້: ມັນຈະກຳນົດປະເພດຈຸດຈົບຮັບຂໍ້ຄວາມໃນລາຍການເຊັນ, ໃນເວລາເຮັດວຽກແມ່ນ `Select` ທີ່ໃຊ້ `SelectMode::Rr`, ຊ່ອງເກັບຂໍ້ມູນ, ມາດຕາສ່ວນບິດ, ການສະແກນປະເພດດຽວກັນ ແລະ ພຶດຕິກຳການປຸກແມ່ນຄືກັນທັງໝົດ; ພາລາມິເຕີປະເພດມີໜ້າທີ່ພຽງແຕ່ປະຕິເສດຈຸດຈົບຮັບຂໍ້ຄວາມທີ່ບໍ່ຄືກັນໃນເວລາສ້າງໂປຣແກຣມ. ອິນເຕີເຟດຄືກັນກັບ `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, ແລະ ໃນ `rt` ຈະມີ `select_timeout_async` ເພີ່ມເຕີມ. `TypedToken::slot_idx` ຈະໃຫ້ຊ່ອງເກັບຂໍ້ມູນ, ສ່ວນ `recv(&R)` ໃຊ້ເອົາຂໍ້ຄວາມອອກມາ.

ວາລະພາບລຸ່ມນີ້ ຕົ້າຕັ້ງກັບ `examples/typed_select.rs`:

```rust
//! ສະແດງຕົວຢ່າງການໃຊ້ `TypedSelect` ທີ່ກຳນົດປະເພດຄົງທີ່ເທິງຊ່ອງປະເພດດຽວກັນ.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` ສ້າງ multiplexer ຫຼາຍ stream ທີ່ເທື່ອດຽວກັນ, `bounded_tx`, `bounded_tx_with_weight` ຕໍ່ເທີບບໍລິເວນສົ່ງ ແລະ ກັບຄືນ `MTx`. ການລ້າງປິດລົກ ໃຊ້ `try_recv`, `recv`, `recv_timeout`; ການລ້າງບໍ່ປິດລົກ ໃຊ້ `recv_async`, `recv_with_timer`, `recv_timeout_async` ໃຊ້ timer wheel ຟັງ ພາຍໃຕ້ `rt`. ແຕ່ລະເຊັນເຄື່ອນ ແຕ່ລະຮອດ ລ້າງໄດ້ຈົນເຖິງ weight ຂໍ້, `DEFAULT_WEIGHT` ເປັນ 128.

### ເຊັນເຄື່ອນໃຊ້ຕັ້ງໃຈ

`oneshot::channel()` ສົ່ງຄືນ `(OneshotTx, OneshotRx)`. ຝ່າຍສົ່ງ `send(self, val)` ສາມາດເອີ້ນໄດ້ພຽງຄັ້ງດຽວ; ຝ່າຍຮັບໃຊ້ `try_recv`, `recv`, `recv_timeout` ເພື່ອອ່ານແບບຂັດຂວາງ, ຫຼື ສາມາດໃຊ້ເປັນ `Future` ໂດຍກົງ ຫຼື ເອີ້ນ `recv_with_timer` ເພື່ອລໍຖ້າແບບອາຊິງ; ເມື່ອເປີດໃຊ້ `rt` ຈະມີ `recv_timeout_async` ແລະ `bind_ui_wake` ເພີ່ມເຕີມ.

`OneshotPool::new(cap)` cache ສະຖາບັນຈົນເຖິງ `cap`, `channel()` ນຳໃຊ້ ແລະ ກັບຄືນເມື່ອສຳເລັດ, ການຮ້ອງຂໍຕໍ່ມາ ໃຊ້ສະຖາບັນທີ່ cache ໄວ້ກ່ອນ.

### ສຳເລັດປິດ

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` ກັບຄືນ `CloseHandle` ແລະ ເທີບບໍລິເວນຮັບ.

`CloseHandle` ສາມາດຄລອນໄດ້, `tx_cnt` ສົ່ງຄືນຈຳນວນ handle ທີ່ຍັງເຫຼືອ, ແລະ `close` ໃຊ້ handle ປັດຈຸບັນຢ່າງຊັດເຈນ; `is_closed` ຂອງ handle ຝັ່ງສົ່ງຈະລາຍງານວ່າຈຸດຮັບທັງໝົດໄດ້ອອກຈາກລະບົບແລ້ວຫຼືບໍ່. ເມື່ອ handle ສຸດທ້າຍຖືກປ່ອຍ, `recv` ຢູ່ຝັ່ງຮັບຈະສົ່ງຄືນຂໍ້ຜິດພາດແບບປິດ.

### ກຸ່ມໄລ້

`WaitGroup::new`, `with_data`, `with_threshold` ໃຊ້ສ້າງກຸ່ມລໍຖ້າ; `guard` ສ້າງ `WaitGuard` ຂຶ້ນ, ເຊິ່ງຈະຫຼຸດຄ່ານັບໜຶ່ງເມື່ອຕົວປ້ອງກັນຖືກທຳລາຍ; `set_threshold` ປັບຄ່າຂີດເລີ່ມຂອງການປຸກແບບໄດນາມິກ; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` ໃຊ້ສຳຫຼວດ ແລະ ລໍຖ້າ; ເມື່ອເປີດໃຊ້ `rt` ຈະມີ `bind_ui_wake` ເພີ່ມເຕີມ.

`InlineWaitGroup` ກຳນົດ threshold ດ້ວຍ const generic, ສະໜອງ `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, ເອີ່ມຕົນເອງສາມາດເຊີນນູ້ໃນ struct ໄດ້.

### ການວັດເມມໍລີ

`examples/mem_audit.rs` ຕິດຕັ້ງ counting allocator, ໃຫ້ຫຼຽກການເຮັດ allocation ໃນ heap ທີ່ຖືກຕ້ອງ 3 ລາຍການ ສຳລັບເຊັນເຄື່ອນແຕ່ລະຊະນິດ: ຫຼັງສ້າງ, ຫຼັງສົ່ງຂໍ້ມູນ 1 ຂໍ້, ແລະ ບລັອກແກວ່ງທີ່ຍັງຖືຢູ່ຫຼັງລ້າງ.

```sh
cargo run -p hio_chan --example mem_audit
```

ສ່ວນ inline ເອີ່ມຫຼຽກດ້ວຍ `size_of` ແຍກອອກ. ຈອມມີຂີດ ແລະ ບລັອກຂໍ້ມູນ ເນັ້ນສ່ວນ heap ເປັນຫຼັກ, ຫນິ່ງ ແລະ ຕາຕະລາງ lane ແຍກຕາມເທັດ ເນັ້ນສ່ວນ inline ເປັນຫຼັກ.

### ການປະຕິບັດພ້ອມກັນ ແລະ ຕົວປະເຊດ

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ໃຫ້ແບບ generic ປະຕິບັດໄດ້ດ້ວຍກັນ ສຳລັບເທີບບໍລິເວນແບບດຽວກັນ.

ຕົວປະເຊດແຍກຕາມການປະຕິບັດ: `TrySendErr` ມີ `Full`, `Closed`; `SendErr` ໝາຍຄວາມວ່າຕົວຮັບທັງໝົດປິດ; `SendTimeoutErr` ມີ `Timeout`, `Closed`; `TryRecvErr` ມີ `Empty`, `Closed`; `RecvErr` ໝາຍຄວາມວ່າຕົວສົ່ງທັງໝົດປິດ; `RecvTimeoutErr` ມີ `Timeout`, `Closed`. ຕົວປະເຊດທີ່ສົ່ງບໍ່ສຳເລັດ ແຕ່ລະແບບ ໃຊ້ `into_inner` ເພື່ອເອີດຂໍ້ມູນຄືນໄດ້.

## ລາຍລະອຽດການປະເມີນປະສິດທິພາບ

${ ./bench/detail.md }
