# hio_chan

Llyfrgell sianeli hio: mae un set o gannu ciaw heb lwc yn darparu terfynau blocyddol a therfynau asyncron gydag ei gilydd.

Mae math statig y sianel yn cael ei bennu ar ei chreu; mae terfynau'n gallu newid cyfeiriad heb gopi. Mae nodi aros atal a deffro wedi'u seilio ar y dyfodol neu ar ffram stach y galwyydd; nid yw anfon a derbyn arferol yn dosbarthu cof tynnu.

## Arholiad Perfformiad

${ ./bench.md }

## Nodweddion craidd

- Nodi aros sefydlog ar y stach: mae `SingleWait` wedi'i fewnosod yn gannu craidd y sianel; mae `WaitNode` yn cael ei ddefnyddio'n uniongyrchol fel maes ar `RecvFut` a `SendFut`; mae atal asyncron a blocyddol yn rhannu'r un peiriant cyflwr; nid yw llwybr aros yn pacio.
- Math statig: mae `spsc`, `mpsc`, `mpmc` yn dewis gweithrediad y ciaw, cryfder cynhyrchu a defnyddio, a'r cofrestr aros ar amser codi; mae `Single` a `Multi` yn marcio a all deal gael ei chlonio a'i rhannu traws-ffwyth.
- Rhyngweithio terfynau blocyddol ac asyncron: mae pedwar cyfuniad adeiladu'n gwahaniaethu anfon a derbyn blocyddol, asyncron, a chymysg; mae `into_async` a `into_blocking` yn trosglwyddo eiddoliaeth y craidd yn uniongyrchol, heb duplio data.
- Sianel unwaith gyda darllen-ailwyneddu atomig unwaith: mae `oneshot` yn defnyddio baner gorffennu y anfonnydd a'r derbynnydd i bennu eiddoliaeth y craidd; nid oes gweithrediadau atomig ar ochr y derbynnydd ar gyfer cylch wedi'i gwblhau; mae `OneshotPool` yn aildddefnyddio crannau craidd i osgoi dosbarthu ailadroddus.
- Rhaddelu cau: nid yw `NullQueue` yn cario negeseuon; mae'n rhaddelu yn unig bod pob anfonnydd wedi cau; gellir clone `CloseHandle`, ac mae'r derbynnydd yn cael ei ddeffro pan gaiff y deal olaf ei rhyddhau neu pan fydd `close` yn cael ei alw'n glir.
- Grŵp aros cynhwys: mae `WaitGroup` yn pacio bit aros, nifer gwarchodwyr, a chyfrif perchnogion mewn un gair atomig 64-bit; mae `guard` a difa gwarchodwr yn gwneud un diweddariad atomig bob un; gellir mewnosod `InlineWaitGroup` yn uniongyrchol.
- Prifeg rhuthrwydd: cofnodir digwyddiadau cyrraedd ar hyd hyd at 64 sianel gan `Select` drwy ddefnyddio map bit, ac mae'n ychwanegu geiriau gorymsybori ar ofalmid pan dros y terfyn, gan gefnogi aros blociol a hynol; prysgwn sleo actif yn homogedig, cau'r sgan cylch cyfan o fewn ffwythiant monomorffig. Mae `TypedSelect` yn sefydlu math y derfnydd yn y llofn, yn dilyn yr un ffordd rhuthro cylch-gilch o `Select` ar amser rhedeg, ac yn defnyddio paramedrau math yn unig i wrthod derfnyddion anhomogedig ar amser cyflwyno; mae `Multiplex` yn gwadloi sianelau isomorphig yn ôl pwysau fesul sianel.
- Sianelau yr un ffwyth: mae `*_local_async` yn dychwelyd terfynau `!Send`; mae'r codwr yn sicrhau bod y ddau derfyn yn aros ar yr un ffwyth; felly mae'r craidd yn cau pob garw deffro traws-caen.
- Dewiswch y protocol ysgytwu yn ôl platfform a chynhwysedd: wrth adeiladu terfyneddau traws-ddannedd, penderfynir y protocol yn ôl `barrier::light_barrier_free()` a'r gynhwysedd. Mae Linux wedi cofrestru `membarrier` cyflymiadol; ar Windows, mae terfyneddau cynhwysedd uchel a di-ffin yn defnyddio protocol anghymesur o "ffensyll hardwariaidd sero ar y llwybr poeth + ddiweddariad lefel-proses unwaith ar yr ochr aros", tra bod cynhwysedd bach (`cap <= ASYNC_SC_MAX_BOUND`, 256) a phlatfformau eraill yn cadw SC cymesur; gweler `shared::async_sc_bounded`.
- Cyd-destun gweithredol dewisol: ar ôl galluogio `rt`, mae deffro cynnil cyfun yn cael ei ychwanegu at y ciaw fel LIFO gyda 0 atomig; mae amserter yn aildddefnyddio olwyn amser 4KB; ac mae pich 1Hz yn adfer bloci gwag y ciaw segment.

## Cywara nodwedd

- Adeiladu rhagosodedig (nodweddion gwag): sianelau, terfyneddau blocio ac asyncronaidd, dewis llwybr, grwpiau aros, sianel unwaith a darllediad cau
- `rt` (nad yw'n rhagosodedig): mewnbynnir [hio_exec](https://docs.rs/hio_exec); ychwanegir `send_timeout` a `recv_timeout` i derfyneddau asyncronaidd, yn ogystal â `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` a phorth ysgytwu UI
- `spin-stats` (nad yw'n rhagosodedig): cyfrifwyr dewisydd lleol i ddannedd (`spin_stat::Stats`, `take` a `record_*`), gan anfon ymlaen `hio_queue/spin-stats`; cofnodir nifer yr ymchiliadau slot gan y dewisydd ar sail dannedd; pan fo cau'n rhagosodedig, dim cost yw'r cyfrif

Mae'r moddwl `rt` ei hun yn `pub(crate)`, heb ei arganfod yn allanol; ar ôl ei chymhwyso, dim ond `TrimSpare` a arganfyd trwy rhen wchod y crate, ac mae'r porth wach UI yn cael ei arganfod trwy'r moddwl `ui_wake` a `ChanUiGate`.

Nid yw terfynau asyncron yn dibynnu ar `rt`: mae `send` a `recv` yn creu dyfodolheb heb bacio sero; mae `send_with_timer` a `recv_with_timer` yn derbyn unrhyw ddadlen amseru.

## Trefniant ffeiliau

- `src/lib.rs`: datganiadau modiwl, ail-eksportio mathau terfyn a chamganiadau, yn ogystal â'r traitiau unedig `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: mathau camganiadau gweithrediadau sianel a chanfod amser.
- `src/block_tx.rs`: terfynau anfon blocyddol `Tx`, `MTx` a `WeakTx`.
- `src/block_rx.rs`: terfynau derbyn blocyddol `Rx`, `MRx`, `WeakRx` a golygfeydd iterydd.
- `src/async_tx.rs`: terfynau anfon asyncron `AsyncTx`, `MAsyncTx` a dyfodol anfon heb bacio `SendFut`.
- `src/async_rx.rs`: terfynau derbyn asyncron `AsyncRx`, `MAsyncRx` a dyfodol derbyn heb bacio `RecvFut`.
- `src/local.rs`: terfynau yr un ffwyth `LocalTx`, `LocalRx` a dyfodolaeth `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: creuwyr cynhyrchydd-sengl-defnyddiwr-sengl, yn ogystal â aliases math `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: creawyr lluosog-gynhyrchydd un-cynhwyrtydd, yn ogystal ag enwau arall ar gyfer y mathau `Ring`, `One`, `Seg`, `SegFifo` a `Null`.
- `src/mpmc.rs`: creawyr lluosog-gynhyrchydd lluosog-cynhwyrtydd, yn ogystal ag enwau arall ar gyfer y mathau `Ring`, `One`, `Seg`, `SegFifo` a `Null`.
- `src/flavor.rs`: diffiniadau mathau statig `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: craidd `ChanShared`, yn gwahaniaethu'r ciaw a chyfrif referiad oer gan ddefnyddio llinell cyflwr 128 byted.
- `src/wait/`: rhestr gofnodi aros `WaitReg`, nŵd blocio `BlockNode`, nŵd anghynhwysol y gellir ei seilio yn y dyfodol `WaitNode` a `SingleWait` mewnol.
- `src/wait_multi.rs`: cofrestr arosiwr lluosog `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` a `SelectRx`, gan gynnwys mewnffordd anghynhwysol a chynulliad sbot.
- `src/typed.rs`: rywyn homogedig `TypedSelect` a `TypedToken` o `Select`, yn defnyddio paramedrau math i sefydlu derfnyddion ar amser cyflwyno.
- `src/sel_state.rs`: llun bitiau cyrraedd heb lwc a chyflwr aros a rhannir rhwng `Select` a `Multiplex`.
- `src/mux.rs`: `Multiplex` a `Mux` gwaedu batch pwysig a `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: sianelau unwaith `OneshotTx`, `OneshotRx` a thir craidd `OneshotPool`.
- `src/null.rs`: ciaw rhaddelu cau heb gylch `NullQueue` a `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` a `WaitGuard`.
- `src/stream.rs`: help rhasio amseru a chyflwr pollinio aildddefnyddadwy `AsyncStream` a `AsyncSink`.
- `src/rt.rs`: moddwl preifat o dan nodwedd `rt`, sy'n darparu `TrimSpare` a chrochell adennill bloc tawdd, dim ond `TrimSpare` a arganfyd trwy rhen wchod y crate.
- `src/ui_wake.rs`: y porth ysgogi rhyngwyneb defnyddiwr gylch un-ochr `ChanUiGate` o dan nodwedd `rt`, sy'n ail-ddefnyddio `SleepGate` o [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modiwl cyfrif dewisydd lleol i ddannedd o dan nodwedd `spin-stats` (`Stats`, `take` a `record_*`).
- `examples/basic.rs`: arddangosiad cyflawn o ddewis llwybr blocyddol a newid o blocyddol i asyncron.
- `examples/typed_select.rs`: arddangosiad dewis llwybr blocyddol ar gyfer `TypedSelect` sianelau yr un fath.
- `examples/mem_audit.rs`: cyfrif cof preswyl sianelau gwag, gan adrodd digwyddiadau dosbarthu yn ôl tri elfen: ar ôl adeiladu, ar ôl anfon unwaith, ac ar ôl gwaedu.

## Defnydd a rhyngwynebau

Mae'r enghraifft gyflawn ganlynol yn cyfateb i `examples/basic.rs`:

```rust
//! Arddangos hio_chan cymysg blocyddol ac asyncron, dewis llwybr Select, ac amsteru rt.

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
  // 1. MPSC blocyddol a Select lluosog-sianel traws-linellau gweithrediad.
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

  // 2. Cynhyrchydd blocyddol -> terfyn derbyn asyncron hio_exec, gydag olwyn amser 4KB.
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

Mae'r arddangosiad yn allbwrdd dau linell: `blocking select received: ["alpha", "beta"]` (mae'r trefn yn dibynnu ar drefn y ddau ffwyth cynhyrchydd) a `hybrid async value: 42`. Mae angen galluogio nodwedd `rt` ar gyfer yr ail ran.

### Creuwyr

Mae `hio_chan::spsc`, `mpsc`, `mpmc` bob un yn allforio'r ffwythiannau canlynol:

- `bounded_block(cap)`: cylch ffiniedig, terfyn anfon blocyddol a therfyn derbyn blocyddol.
- `bounded_async(cap)`: cylch ffiniedig, terfyn anfon asyncron a therfyn derbyn asyncron.
- `bounded_block_async(cap)`: cylch ffiniedig, terfyn anfon blocyddol a therfyn derbyn asyncron.
- `bounded_async_block(cap)`: cylch ffiniedig, terfyn anfon asyncron a therfyn derbyn blocyddol.
- `one_block()`, `one_async()`: ciaw newid llaw â maint 1.
- `unbounded_block()`, `unbounded_async()`: ciaw segment diffiniedig.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: amrywiaeth FFIO byd-eang o'r ciaw segment diffiniedig (`SegFifo`); mae'n sicrhau trefn derbyn traws bob cynhyrchydd ac ar ôl symud deal traws-ffwyth, gan ddefnyddio rhifau toc; y cost yw bod cynhyrchwyr lluosog yn rhannu un llinell toc. Mae `mpmc` a `mpsc` bob un yn darparu hyn.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: sianelau yr un ffwyth ar gyfer `spsc` a `mpsc`, yn dychwelyd `LocalTx` a `LocalRx`.
- Mae `mpsc` a `mpmc` hefyd yn darparu `null_block()` a `null_async()`: sianelau rhaddelu cau, yn dychwelyd `CloseHandle` a therfyn derbyn.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` a `new::<F, S, R>()`: adeiladu terfyn o `Flavor` arbenigol; mae `build_sc` yn gorfodi protocol wach ar y ddau ben.

Mae gweithredu adeiladu yn dychwelyd enwau allanol par terfyn: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` a `AsyncBlockPair<F>`; mae gan `spsc` a `mpsc` `LocalPair<F>` yr un thrhied hefyd.

Mae `Seg` ar gyfer `mpsc::unbounded_block()`, `mpsc::unbounded_async()` a `mpsc::unbounded_local_async()` yn giaw diffiniedig wedi'i rhannu yn ôl ffwyth cynhyrchydd: mae anfon o fewn yr un ffwyth cynhyrchydd yn FFIO llym, ond nid oes sicrwydd trefn rhwng cynhyrchwyr gwahanol. Mae sail y rhannu yn ffwyth yn hytrach na deal anfon, felly ar ôl symud deal `MTx` neu `MAsyncTx` i ffwyth arall, efallai y bydd negeseuon blaenorol y deal hwnnw'n cael eu derbyn yn hwyrach na negeseuon y ffwyth newydd. Os oes angen cadw trefn deal sengl ar ôl symudiad traws-ffwyth, sicrhewch bod y deal yn seilio ar un ffwyth am anfon, neu gysoniwch anfon yn eich hun.

Ar gyfer trefn byd-eang, defnyddiwch `mpsc::unbounded_block_fifo()` neu `mpsc::unbounded_async_fifo()` (`SegFifo`) yn hytrach: mae'n cadw cadwyn toc sengl, mae terfyn derbyn yn gweld negeseuon pob cynhyrchydd yn ôl trefn anfon, ac nid yw symud deal traws-ffwyth yn achosi camdrefn; y cost yw bod pob cynhyrchydd yn gystadleu am yr un llinell cyflwr toc am bob neges, ac mae trwyad yn gostwng yn ôl nifer y cynhyrchwyr. Os yw trwyad yn bwysicaf a dim ond trefn o fewn un ffwyth sy'n cael ei ddefnyddio, defnyddiwch `Seg` diffydd.

Mae `Seg` ar gyfer `mpmc::unbounded_block()` a `mpmc::unbounded_async()` hefyd yn cael ei rhannu yn ôl ffwyth cynhyrchydd: 16 lôn `MpmcSeg` annibynnol yn defnyddio cynhyrchwyr a defnyddwyr lluosog bob un; mae defnyddwyr yn caniatod cylchdro rhwng lônau. Mae FFIO o fewn yr un ffwyth cynhyrchydd, trefn camgywer rhwng cynhyrchwyr gwahanol; mae effaith symud deal traws-ffwyth yn yr un fath â `mpsc`. Os oes angen trefn deal sengl traws-ffwyth neu drefn toc byd-eang, defnyddiwch `mpmc::unbounded_block_fifo()` a `mpmc::unbounded_async_fifo()` (`SegFifo`) yn hytrach, sy'n dychwelyd at un cadwyn `tail`/`head`, gyda'r cost bod pob ffwyth yn gystadleu am yr un llinell toc.

Mae 16 lôn y ddau `Seg` diffydd yn cael eu gosod wrth ofyn, yn cael 1/2 o floci cynorthwyo bob un; mae sianel wag yn cadw tua 1.2 KB (MPSC) a 0.9 KB (MPMC); mae un lôn `SegFifo` tua 2.0 KB a 1.4 KB (llwyth `u64`). Nid yw lônau heb eu defnyddio yn dosbarthu bloci neges; mae pob lôn cynhyrchydd yn gosod y sblinder ac yn dosbarthu'r bloc cyntaf wrth y tro anfon cyntaf (sblinder 512 byted, bloc 2072/1024 byted ar `u64`); mae defnyddwyr yn caniatod llun `used`, ac nid yw cynhyrchydd sengl yn lôn rhif uwch ond yn archwilio un. Pan fo sianelau lluosog ac ffwythiadau anfonych yn lleich, dewiswch `Ring` neu `SegFifo`.

### Terfynau blocyddol

Mae `Tx`, `MTx` yn darparu `try_send`, `send`, `send_timeout`, `send_batch` a `send_batch_vec`; mae `Rx`, `MRx` yn darparu `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Mae'r ddau derfyn yn cynnwys `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` i wirio cyflwr; mae `into_async` yn newid i derfyn asyncron. Mae `downgrade` ar `MTx` a `MRx` yn rhoi `WeakTx` a `WeakRx`; nid yw deali wan yn ymestyn oes y sianel.

### Terfynau asyncron

Mae `AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` yn darparu `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, yn ogystal â `send_with_timer`, `recv_with_timer`. Ar ôl cymhwyso `rt`, mae `send_timeout`, `recv_timeout`, `bind_ui_wake` a `register_reclaim` hefyd ar gael. Mae `downgrade` `MAsyncTx`, `MAsyncRx` yn rhoi `WeakAsyncTx`, `WeakAsyncRx`; ni chynhalia delweddau gwan oes y sianel.

Mae `AsyncTx` a `AsyncRx` yn defnyddio cofrestrfa un-slot aros; mae `send`, `recv` a'u haniaethau amseriedig yn cymryd benthyg unigryw `&mut self`, felly dim ond un future aros ar y tro i bob pwynt derbyn; mae `MAsyncTx` a `MAsyncRx` yn defnyddio cofrestrfa aroswyr lluosog, sy'n dal i ddefnyddio `&self`, gan ganiatáu aros ar y cyd.

Mae `AsyncStream` a `AsyncSink` yn cymryd benthyg unigryw o `AsyncRx` a `AsyncTx` wrth eu hadeiladu (`new(&mut rx)`, `new(&mut tx)`), gan gadw cyflwr y future ar draws polio, er mwyn i gylch `select` bwrw polio anfon a derbyn eto.

### Sianelau yr un ffwyth

Pan fo'r ddau derfyn yn cael eu defnyddio ar yr un ffwyth, nid cost yw garw y cyd-destun deffro. Mae creuwyr fel `spsc::bounded_local_async` a `mpsc::bounded_local_async` yn dychwelyd `LocalTx` a `LocalRx`; mae eu `PhantomData<Rc<()>>` yn gwneud y terfynau a'r dyfodolheb a gynhyrchir gan `send` a `recv` yn `!Send`; mae'r codwr yn gwrthod symudiad traws-ffwyth, ac mae'r craidd yn hepgor `sc_fence`, `light_barrier` a garw ymyl parhau.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// O fewn yr un ffwyth, mae anfon a derbyn heb blocio'n uniongyrchol; wrth weithredu yn gyfnewidus, bydd byth yn atal.
tx.try_send(1).expect("ceir lle");
assert_eq!(rx.try_recv().expect("wedi'i ychwanegu i'r ciaw"), 1);

// Pan fo'r cylch yn llawn, mae dyfodolheb send yn cofrestru deffro, gan aros am y terfyn gwrthwyneb yr un ffwyth i ddewis o'r ciaw.
let send_fut = tx.send(2);
drop(send_fut);
```

Mae `LocalTx` yn darparu `try_send`, `send`, `try_send_batch` a gwrthod cyflwr; mae `LocalRx` yn darparu `try_recv`, `recv`, `try_recv_batch` a gwrthod cyflwr. Gellir clone `LocalTx` ar `mpsc` o fewn yr un ffwyth; nid yw `LocalTx` ar `spsc` yn clonio.

Nid yw terfynau yr un ffwyth yn darparu anfon a derbyn blocyddol, `into_blocking`, deali wan, cofrestru `Select` na `register_reclaim`: byddai'r rhyngwynebau hyn yn rhoi'r craidd i ffwyth arall neu'n gyflwyno ffin traws-ffwyth, sy'n gwrthdroi â'r cymhwyraeth o garwau heb eu defnyddio.

### Cyd-destun deffro

Mae gan bwyntiau derbyn rhwng dedlau ddwy lwybr ar gyfer cau ymylon Dekker; wrth adeiladu, dewisir un o'r ddau yn ôl platfform a capasiti (`shared::async_sc` / `shared::async_sc_bounded`); mae pwyntiau derbyn blocio ac asinkron yn dilyn yr un rheol, ac dim ond wrth adeiladu cymysg y caiff y pwynt derbyn blocio ei binnellu i'r lwybr anghymesur:

- Anghymesur: ar y llwybr poeth, nid yw cynhyrchwyr ond yn gwneud `light_barrier`; pan fo `MEMBARRIER_CMD_PRIVATE_EXPEDITED` wedi'i gofrestru ar Linux (neu Windows), mae'n `compiler_fence`, h.y. garwau caledwedd sero fesul neges; mae'r ochr parhau yn talu un adnewyddiad lefel broses `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC cymesur: mae'r ddau derfyn yn gwneud `fence(SeqCst)` unwaith rhwng cyhoddi a harchwilio, tua 7.5 ns fesul neges, ond nid oes angen adnewyddiad lefel broses ar y parhau.

Mae'r dull anghymesym yn arbed dau rhewr fesul neges, gyda'r cost yn digwydd yn unig pryd mae goroesi go iawn yn digwydd. Pan fo cyfradd y goroesi'n isel, mae'n gyflymach (gweithrediadau cynnyrch −25% i −44%), ond pryd mae goroesi'n ddwys, mae'n colli 1.5–1.6 gwaith (patrwm ping-pong â chynhwysiad 1). Felly y gwerth diofyn ar gyfer pwyntiau terfynol terfynol yw: `cap <= ASYNC_SC_MAX_BOUND` (256) yn dilyn SC, `cap > 256` a phwyntiau terfynol difyfn yn dilyn y protocol anghymesym diofyn y platfform; mae `Multiplex` yn dewis ochr fesul llif yn ôl ei chynhwysiad ei hun. Mae sceniâu `chan/rt_*_park` yn cario llinellau cyferbynnu `_asym`, mae sceniâu `chan/rt_*_b100` yn cario llinellau cyferbynnu `_sc`, a mae `./tool/benchGuard.js` yn defnyddio eu cymhareb canolrif i warchod y ddau ben i'r rheol hon.

### Dewis llwybr

Mae `Select::new(mode)` yn creu dewiswr; mae `add` yn dychwelyd `Result<usize, SelectError>`, ac ar llwyddiant mae'n dod â rhif y slot; mae `remove` yn dadgofnodi'r cofrestriad, ac mae `active_cnt` yn cyfrif sianeli cofrestredig. Gall pwynt derbyn unig gymryd slot un yn y dewiswr; mae pwynt derbyn un-aresywyr (SPSC/MPSC) yn cael ei gysylltu â dim ond un dewiswr ar y tro; os caiff unrhyw gyfyngiad ei dgorffwys, dychwelir `SelectError::AlreadySelected` a chadwir y cysylltiad presennol. Gall pwynt derbyn aroswyr lluosog (MPMC) gael ei rannu rhwng sawl dewiswr. Gall y dewiswr gofnodi hyd at `sel_state::SLOT_CAP` o slottiau; os caiff y terfyn ei oresgyn, dychwelir `SelectError::Full` gan `add`; nid yw `add` a wrthodir yn newid y map bitiau parod, ac nid yw cost y cofrestriad yn dibynnu ar nifer y sianeli sydd wedi'u cofrestru.

Mae aros blocyddol yn defnyddio `try_select`, `select`, `select_timeout`; mae aros asyncron yn defnyddio `select_async`, `select_with_timer`, ac mae `select_timeout_async` yn aildddefnyddio olwyn amser dan `rt`. Mae `Rr`, `Rand`, `Bias` o `SelectMode` yn penderfynu dilyniad ganiatâd pan fo sianelau lluosog yn barod ar yr un pryd.

Mae `SelectToken::slot_idx` yn darllen rhif y slot; mae `recv` yn tynnu'r neges o'r terfyn derynnol cyfatebol; os caiff y token ei ddifa heb ei ddefnyddio, mae'n rhyddhau'r slot rhag-bris.

Mae `state` yn dychwelyd `sel_state::SelState` a rannir rhwng y dewiswr a phob sianel; gall dedlau eraill ei ddefnyddio i arsylwi cyflwr aros (`is_waiting_sc`), gan nad yw'r dewiswr ei hun yn croesi dedlau.

Pan fo terfynau derbyn sawl o'r un math, gellir defnyddio `TypedSelect`: mae'n sefydlu math y terfyn derbyn yn y llofnod; ar adeg rhedeg, mae'n `Select` sy'n dilyn `SelectMode::Rr`, gyda slotiau, map bit, sgan unmath a phrotocoli gwakesio'n union yr un fath; dim ond wrth gyfansoddi y mae'r paramedr math yn gwrthod derbynnwyr o fathau gwahanol. Mae'r rhyngwyneb yr un fath â `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; o dan `rt`, ceir hefyd `select_timeout_async`. Mae `TypedToken::slot_idx` yn rhoi'r slot, ac mae `recv(&R)` yn tynnu'r neges.

Mae'r arddangosiad canlynol yn cyfateb i `examples/typed_select.rs`:

```rust
//! Dangos defnyddio `TypedSelect` â math sefydlog ar sianeli o'r un math.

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

Mae `Multiplex::new()` yn creu lluosogydd llif lluosog isotropig; mae `bounded_tx` a `bounded_tx_with_weight` yn gysylltu terfyn anfon ac yn dychwelyd `MTx`. Mae gwaedu blocyddol yn defnyddio `try_recv`, `recv`, `recv_timeout`; mae gwaedu asyncron yn defnyddio `recv_async`, `recv_with_timer`, ac mae `recv_timeout_async` yn aildddefnyddio olwyn amser dan `rt`. Mae pob sianel yn gwaedu hyd at nifer y pwysau o negeseuon fesul cylch; mae `DEFAULT_WEIGHT` yn 128.

### Sianelau unwaith

Mae `oneshot::channel()` yn dychwelyd `(OneshotTx, OneshotRx)`. Dim ond unwaith y gellir galw `send(self, val)` ar y sendwr; mae'r derbynnydd yn defnyddio `try_recv`, `recv` a `recv_timeout` i ddarllen yn rhwystredig, neu gall hefyd gael ei ddefnyddio'n uniongyrchol fel `Future` neu alw `recv_with_timer` i aros yn anghydfeithiol; pan fo `rt` wedi'i alluogi, ceir `recv_timeout_async` a `bind_ui_wake`.

Mae `OneshotPool::new(cap)` yn clymu hyd at `cap` o gerrnnau craidd; mae `channel()` yn eu hynychu ac yn eu dychwelyd ar gwblhau, gan roi hwyrder i gerrnnau craidd wedi'u clymu ar gais dilynol.

### Rhaddelu cau

Mae `mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` yn dychwelyd `CloseHandle` a therfyn derbyn.

Mae `CloseHandle` yn gelladwy; mae `tx_cnt` yn dychwelyd nifer y ddelweddau sy'n weddill, ac mae `close` yn defnyddio'r ddelwedd bresennol yn bennodol; mae `is_closed` ar ddelwedd anfon yn adrodd a yw pob pwynt derbyn wedi gadael. Pan ryddheir y ddelwedd olaf, mae `recv` ar y pwynt derbyn yn dychwelyd gwall cau.

### Grŵp aros

Mae `WaitGroup::new`, `with_data` a `with_threshold` yn creu grŵp aros; mae `guard` yn deillio `WaitGuard`, sy'n lleihau'r cyfrif un wrth i'r gwarchod gael ei ddadfeilio; mae `set_threshold` yn addasu'r trothwy gwakesio'n ddeinamig; mae `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` a `wait_async` yn holi ac yn aros; pan fo `rt` wedi'i alluogi, ceir hefyd `bind_ui_wake`.

Mae `InlineWaitGroup` yn dewis trostal drwy fanerig cyson, yn darparu `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, ac ellir ei fewnosod yn uniongyrchol mewn strwythur.

### Mesur cof

Mae `examples/mem_audit.rs` yn gosod dosbarthwr cyfrifol, yn printio tair digwyddiad dosbarthu tyn uniongyrchol ar gyfer pob math o sianel: ar ôl adeiladu, ar ôl anfon neges sengl, ac y bloci cynorthwyo a gadewyd ar ôl gwaedu.

```sh
cargo run -p hio_chan --example mem_audit
```

Mae'r rhan fewnosodedig hefyd yn cael ei harchwilio'n annibynnol drwy `size_of`. Mae cylchoedd ffiniedig a bloci neges yn bennaf yn y rhan tyn; mae deali a rhestrau lôn rhannu yn bennaf yn y rhan fewnosodedig.

### Gweithrediadau a chamganiadau unedig

Mae `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` yn caniatáu i god generic dealu â therfynau o'r un math yn gyson.

Mae camganiadau wedi'u gwahaniaethu yn ôl gweithred: mae `TrySendErr` â `Full` a `Closed`; mae `SendErr` yn golybod bod pob terfyn derbyn wedi cau; mae `SendTimeoutErr` â `Timeout` a `Closed`; mae `TryRecvErr` â `Empty` a `Closed`; mae `RecvErr` yn golybod bod pob terfyn anfon wedi cau; mae `RecvTimeoutErr` â `Timeout` a `Closed`. Gellir adfer y neges o bob camganiad anfon methedig drwy `into_inner`.

## Manylebion Asesu Perfformiad

${ ./bench/detail.md }
