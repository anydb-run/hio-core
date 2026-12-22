# hio_chan

Библиотека за канали на hio: истиот безбловков кернел за редови едновременно нуди блокирачки и асинхрони краеви.

Статичкиот тип на каналот се одредува при создавање, а краевите можат да се претворат со нула копирања. Чекатењата чворови за суспендирање и будење се фиксираат на иднини или рамнини на стекот на повикувачот, а рутинска праќање и примање не алоцира меморија на тепиштето.

## Процена на перформансите

${ ./bench.md }

## Клучни карактеристики

- Чворови за чекање со фиксирана рамнина: `SingleWait` е инлайниран во кернелот на каналот, `WaitNode` директно е поле на `RecvFut` и `SendFut`, асинхроното суспендирање и блокирачкото суспендирање споделуваат иста стаписна машина, патот на чекање не пакува во кутија.
- Статички тип: `spsc`, `mpsc`, `mpmc` го одредуваат имплементацијата на редот, кардиналноста на продуцирање и конзумирање, како и табелата за регистрација на чекање во компилерската фаза; `Single` и `Multi` го означуваат дали рачката може да се клонира и се дели меѓу нитки.
- Взаемна поврзаност на блокирачки и асинхрони краеви: четири конструкциски комбинации покриваат блокирачко праќање/примање, асинхрно праќање/примање и мешано праќање/примање; `into_async` и `into_blocking` директно го пренесуваат власништвото над кернелот, без копирање на податоци.
- Еднаштен канал со една атомска читај-промени: `oneshot` ги користи излезните знаци на праќачот и примачот за да го одреди власништвото над кернелот, завршената рунда нема атомски операции на страната на примачот; `OneshotPool` го поврзува кернелот за да се избегне повторна алокација.
- Дифузија на затворање: `NullQueue` не пренесува пораки, туку само го дифузира фактот што сите праќачи се затворени; `CloseHandle` може да се клонира, кога последната рачка се ослободува или се извршува експлицитно `close`, се буди примачот.
- Компактна група за чекање: `WaitGroup` ги пакува битовете за чекање, бројот на гарди и бројачот на сопственици во еден 64-битен атомски збор, `guard` и разградувањето на гардата извршуваат по една атомска ажурирање; `InlineWaitGroup` може директно да се вгради.
- Рутинг примитиви: `Select` со бит-мапа ги регистрира до 64 настани за пристигнување на канали, по преминување ги прикачува зборовите за преливање по потреба, поддржува блокирачко и асинхрон чекање; кога активните слотови се истотипни, целото скенирање во еден круг се завршува во мономорфна функција. `TypedSelect` го фиксира типот на примачот во потписот, при извршување следи ист ротационски рутинг како `Select`, користејќи ги само типовите параметри за компилерско одбивање на хетерогени примачи; `Multiplex` ги исцедува изоморфните канали според тежина по канал.
- Канали во иста нитка: `*_local_async` врати `!Send` краеви, компилерот гарантира дека двата краеви остануваат во истата нитка, кернелот со тоа ги исклучува сите меѓујадра бариери за будење.
- Изберете протокол за будење според платформата и капацитетот: при конструирање на меѓунишки крајни точки, протоколот се определува според `barrier::light_barrier_free()` и капацитетот; Linux го регистрира забрзаното `membarrier`, а на Windows големите капацитети и неограничените крајни точки користат асиметричен протокол „топол пат без хардверски бариери + еден процесен освежувањки на задржаната страна“, додека малите капацитети (`cap <= ASYNC_SC_MAX_BOUND`, 256) и останатите платформи го задржуваат симетричниот SC; видете `shared::async_sc_bounded`.
- Опционална интеграција со runtime: откако ќе се овозможи `rt`, будењето во исто јадро се става во LIFO ред со 0 атомски операции, времето на изминатост повторно користи 4KB временско коланче, а 1Hz хукот ги собира слободните блокови на сегментираниот ред.

## Контрола на карактеристики

- Стандардна изградба (без карактеристики): канали, блокирачки и асинхрони крајни точки, избор на патека, групи за чекање, еднократни канали и затворечко поширување
- `rt` (не по подразбирање): воведува [hio_exec](https://docs.rs/hio_exec); ги додава `send_timeout` и `recv_timeout` за асинхроните крајни точки, како и `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` и вратата за будење на UI
- `spin-stats` (не по подразбирање): локално-нишки сметачи за селекторот (`spin_stat::Stats`, `take` и `record_*`) и проследување на `hio_queue/spin-stats`; изборникот ги бележи испитувањата на слотовите по нишка; кога е исклучен по подразбирање, трошокот за броење е нула

Модулот `rt` сам по себе е `pub(crate)` и не се изложува надвор; кога е овозможено, само преку коренот на crate се извезува `TrimSpare`, а вратата за UI пробудување се извезува преку модулот `ui_wake` и извозот `ChanUiGate`.

Асинхроните краеви не зависат од `rt`: `send` и `recv` генерираат иднини без пакување во кутија, `send_with_timer` и `recv_with_timer` прифаќаат произволни временски иднини.

## Распоред на датотеки

- `src/lib.rs`: Декларации на модули, ре-експорти на типови за краеви и грешки, како и единствениот trait `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: Типови на грешки за операции на канали и истекување на време.
- `src/block_tx.rs`: Блокирачки праќачки краеви `Tx`, `MTx` и `WeakTx`.
- `src/block_rx.rs`: Блокирачки примајки краеви `Rx`, `MRx`, `WeakRx` и итераторски поглед.
- `src/async_tx.rs`: Асинхрони праќачки краеви `AsyncTx`, `MAsyncTx` и иднина за праќање без пакување `SendFut`.
- `src/async_rx.rs`: Асинхрони примајки краеви `AsyncRx`, `MAsyncRx` и иднина за примање без пакување `RecvFut`.
- `src/local.rs`: Краеви во иста нитка `LocalTx`, `LocalRx` и `!Send` иднини `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Конструктор за еден продуцент-еен консумент, како и алиси `Ring`, `One`, `Seg` за типови.
- `src/mpsc.rs`: конструктори за повеќе производители и еден потрошувач, како и алијаси за видовите `Ring`, `One`, `Seg`, `SegFifo` и `Null`.
- `src/mpmc.rs`: конструктори за повеќе производители и повеќе потрошувачи, како и алијаси за видовите `Ring`, `One`, `Seg`, `SegFifo` и `Null`.
- `src/flavor.rs`: Дефиниции на статички типови `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: Кернел `ChanShared`, изолирајќи го редот и студиот бројач на референци со 128-бајтна линија на кеш.
- `src/wait/`: Регистар за чекање `WaitReg`, чвор за блокирање `BlockNode`, асинхрон чвор `WaitNode` што може да се зацврсти во иднина и вграден `SingleWait`.
- `src/wait_multi.rs`: Табела за регистрација на повеќе чекачки `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` и `SelectRx`, со асинхрон влез и спроведување на слотови.
- `src/typed.rs`: истотипни овивки `TypedSelect` и `TypedToken` за `Select`, кои со типови параметри го фиксираат типот на примачот во фаза на компилација.
- `src/sel_state.rs`: Заедничка безбловкова битова карта за пристигнување и состојба на чекање за `Select` и `Multiplex`.
- `src/mux.rs`: `Multiplex` со тежински пакетно изпишување, `Mux` и `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: Еднаштен канал `OneshotTx`, `OneshotRx` и базен на кернели `OneshotPool`.
- `src/null.rs`: Ред за дифузија на затворање со нула буфер `NullQueue` и `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` и `WaitGuard`.
- `src/stream.rs`: Помошни функции за временско надметкање и повторливо користливи состојби на poll за `AsyncStream` и `AsyncSink`.
- `src/rt.rs`: Приватен модул под feature-от `rt`, нуди `TrimSpare` и hook за враќање на слободни блокови; само преку коренот на crate се извезува `TrimSpare`.
- `src/ui_wake.rs`: `ChanUiGate`, едностраната порта за UI будење под карактеристиката `rt`, го користи повторно `SleepGate` од [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: модул за локално-нишко броење на селекторот под карактеристиката `spin-stats` (`Stats`, `take` и `record_*`).
- `examples/basic.rs`: Комплетна демонстрација за блокирачко routing и претворање од блокирачко во асинхрон.
- `examples/typed_select.rs`: Демонстрација за блокирачко routing со `TypedSelect` на истотипни канали.
- `examples/mem_audit.rs`: Годи меморијата на постојаниот дел на слободни канали, пријавувајќи алокациски настани во три ставки: по конструирање, по еденштина праќање и по изпишување.

## Користење и интерфејс

Следната целосна примерка одговара на `examples/basic.rs`:

```rust
//! Демонстрација на мешан hio_chan со блокирачки и асинхрони краеви, Select routing и rt истекување на време.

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
  // 1. Блокирачки MPSC и повеќе-канален Select преку OS нитки.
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

  // 2. Блокирачки продуцент -> асинхрон hio_exec приемник, со 4KB временско коланче за истекување.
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

Демонстрацијата изведува две линии: `blocking select received: ["alpha", "beta"]` (редоследот зависи од редот на двете продуцентски нитки) и `hybrid async value: 42`. Вториот дел бара овозможена карактеристика `rt`.

### Конструктори

`hio_chan::spsc`, `mpsc`, `mpmc` секој експортираат следниве функции:

- `bounded_block(cap)`: Ограничен прстен, блокирачки праќачки и блокирачки примајки краеви.
- `bounded_async(cap)`: Ограничен прстен, асинхрон праќачки и асинхрон примајки краеви.
- `bounded_block_async(cap)`: Ограничен прстен, блокирачки праќачки и асинхрон примајки краеви.
- `bounded_async_block(cap)`: Ограничен прстен, асинхрон праќачки и блокирачки примајки краеви.
- `one_block()`, `one_async()`: Ред за препорака со капацитет 1.
- `unbounded_block()`, `unbounded_async()`: Безграничен сегментиран ред.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Глобална FIFO-варијанта на безграничниот сегментиран ред (`SegFifo`), со броеви на картици гарантира редослед на примање низ сите продуценти и по преместување на рачки меѓу нитки, цена е дека повеќе продуценти споделуваат една линија на картици. Достапен кај `mpmc` и `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: Канали во иста нитка за `spsc` и `mpsc`, врати `LocalTx` и `LocalRx`.
- `mpsc` и `mpmc` дополнително нудат `null_block()`, `null_async()`: Канал за дифузија на затворање, врати `CloseHandle` и примајки крај.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` и `new::<F, S, R>()`: Конструираат крајни точки од сопствен `Flavor`; `build_sc` го наметнува протоколот за пробудување на двете краишта.

Конструкторите враќаат алијаси за парови на крајни точки: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` и `AsyncBlockPair<F>`; `spsc` и `mpsc` дополнително имаат `LocalPair<F>` за иста нитка.

`Seg` во `mpsc::unbounded_block()`, `mpsc::unbounded_async()` и `mpsc::unbounded_local_async()` е безграничен ред делен по нитки на продуцентот: праќањето во иста продуцентска нитка е стриктно FIFO, меѓу различни продуценти нема гаранција на редослед. Деленето се врши по нитка, а не по рачка за праќање, па кога ќе се помести `MTx` или `MAsyncTx` рачка во друга нитка, претходните пораки на таа рачка може да се примат подоцна отколку пораките испратени од новата нитка. Кога по преместување меѓу нитки треба да се задржи редослед на една рачка, нека таа рачка следи да праќа фиксирана во една нитка, или самосинхронизирајте ги праќањата.

Кога е потребен глобален редослед, преминете кон `mpsc::unbounded_block_fifo()` или `mpsc::unbounded_async_fifo()` (`SegFifo`): таа задржува единечен синк на картици, примајки крајот ги гледа сите пораки на продуцентите по редослед на праќање, преместувањето на рачки меѓу нитки не го нарушува редоследот; цена е што секоја порака од повеќе продуценти бара конкурирање за истата кеш линија на картици, брзината опаѓа со бројот на продуценти. Кога е прва брзината и зависите само од редослед во една нитка, користете го подрабниот `Seg`.

`Seg` во `mpmc::unbounded_block()` и `mpmc::unbounded_async()` исто така е делен по нитки на продуцентот: 16 независни `MpmcSeg` ленти секоја обработува повеќе продуценти и повеќе консументи, консументите ротираат меѓу лентите. Во иста продуцентска нитка е FIFO, меѓу различни продуценти е без редослед; ефектот на преместување на рачки меѓу нитки е ист како кај `mpsc`. Кога по преместување меѓу нитки треба единечен редослед или глобален редослед на картици, преминете кон `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), таа се враќа на единечна `tail`/`head` синка, цена е што сите нитки конкурираат за истата линија на картици.

Двете подрабни `Seg` имаат 16 ленти што се инсталираат по потреба, секоја кешува само 1 / 2 резервни блокови, празен канал зафаќа околу 1.2 KB (MPSC) и 0.9 KB (MPMC), единечна лента `SegFifo` околу 2.0 KB и 1.4 KB (терет `u64`). Неползани ленти не алоцираат пораки-блокови, секоја продуцентска лента инсталира обвивка и алоцира прв блок само при првото праќање (под `u64`: обвивка 512 бајти, блок 2072 / 1024 бајти); консументите скенираат според `used` битова карта, еден продуцент на високо броење лента истражува само еден. Кога има многу канали и малку нитки за праќање, приоритетно користете `Ring` или `SegFifo`.

### Блокирачки краеви

`Tx`, `MTx` нудат `try_send`, `send`, `send_timeout`, `send_batch` и `send_batch_vec`; `Rx`, `MRx` нудат `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Двајата краева имаат упитни состојби `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`, `into_async` претвора во асинхрон крај. `downgrade` на `MTx`, `MRx` дава `WeakTx`, `WeakRx`, слабите рачки не го продолжуваат животот на каналот.

### Асинхрони краеви

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` нудат `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, како и `send_with_timer`, `recv_with_timer`. Со овозможен `rt`, дополнително `send_timeout`, `recv_timeout`, `bind_ui_wake` и `register_reclaim`. `downgrade` на `MAsyncTx` и `MAsyncRx` дава `WeakAsyncTx` и `WeakAsyncRx`; слабите рачки не го продолжуваат животниот век на каналот.

`AsyncTx` и `AsyncRx` користат регистар со еден слот за чекање; `send`, `recv` и нивните временски варијанти ексклузивно го позајмуваат `&mut self`, па иста крајна точка може да има само еден суспендиран future; `MAsyncTx` и `MAsyncRx` користат регистар со повеќе чекачи, сè уште со `&self`, што овозможува паралелно чекање.

`AsyncStream` и `AsyncSink` при конструирањето ексклузивно ги позајмуваат соодветно `AsyncRx` и `AsyncTx` (`new(&mut rx)` и `new(&mut tx)`), зачувувајќи ја состојбата на future-от преку прелистувања, за select циклусот повторно да ги прелистува испраќањето и примањето.

### Канали во иста нитка

Кога двата краја се користат во иста нитка, бариерите на протоколот за будење се само трошок. Конструктори како `spsc::bounded_local_async`, `mpsc::bounded_local_async` врати `LocalTx`, `LocalRx`, чии `PhantomData<Rc<()>>` ги прави краевите и иднините од `send`, `recv` `!Send`, компилерот го отфрлува преместувањето меѓу нитки, кернелот според тоа ги пропуска `sc_fence`, `light_barrier` и бариерата на паркирана страна.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Во иста нитка може директно не-блокирачко праќање и примање, при алтернативно извршување никогаш не се суспендира.
tx.try_send(1).expect("има слободно место");
assert_eq!(rx.try_recv().expect("е внесено во редот"), 1);

// Кога прстенот е полн, send иднината го регистрира будењето, чекајќи противната страна во иста нитка да извади од редот.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` нуди `try_send`, `send`, `try_send_batch` и упити за состојба, `LocalRx` нуди `try_recv`, `recv`, `try_recv_batch` и упити за состојба. `LocalTx` кај `mpsc` може да се клонира во иста нитка, кај `spsc` не може.

Краеви во иста нитка не нудат блокирачко праќање/примање, `into_blocking`, слаби рачки, `Select` регистрација ниту `register_reclaim`: овие интерфејси би го дал кернелот на друга нитка или воведуваат меѓунитка граници, што е во спротив со претпоставката без бариери.

### Протокол за будење

Крајните точки меѓу нишки имаат два патишта со затворени Декерови рабови; при конструирање се бира едно од двете според платформата и капацитетот (`shared::async_sc` / `shared::async_sc_bounded`; блокирачките и асинхроните крајни точки ја следат истата правила, а само мешаната конструкција го фиксира блокирачкиот крај на асиметричната страна):

- Асиметрична: на топлиот пат продуцентот извршува само `light_barrier`, кога на Linux е регистриран `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (или Windows) тоа е `compiler_fence`, односно нула хардверски бариери по порака; паркираната страна плаќа едно процесно `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Симетрична SC: двата краја извршуваат по еден `fence(SeqCst)` меѓу објавувањето и истражувањето, околу 7.5 ns по порака, но паркирањето не бара процесно ажурирање.

Ne-asimetričната shema sekoja poraka štedi dve barieri, troshotot se javi samo pri navistinskoto stanojanje. Koga stopot na stanojanje e nizok, toa e po-brez (sceni na propusnost −25% −44%), no koga stanojanjata se gusti gubi 1.5–1.6 pata (ping-pong oblik so kapatsitet 1). Zatoa poosnoznata vrednost za ogranoten kraj e: `cap <= ASYNC_SC_MAX_BOUND` (256) oti vo SC, `cap > 256` i ne-ogranoteni kraevi oti vo poosnojniot ne-asimetričen protokol na platformata; `Multiplex` sekoj tok gi izbiruva kraevite po sopstven kapatsitet. Scenite `chan/rt_*_park` imaat sporedbeni redovi so `_asym`, scenite `chan/rt_*_b100` imaat sporedbeni redovi so `_sc`, `./tool/benchGuard.js` gi koristi nivovite medijanski soodnos za da ja održi ova pravilo od dvedvete kraevi.

### Routing

`Select::new(mode)` создава селектор, а `add` враќа `Result<usize, SelectError>`; при успех го носи бројот на слотот; `remove` ја поништува регистрацијата, додека `active_cnt` ги брое регистрираните канали. Иста приемна крајна точка може да зазема најмногу еден слот во селекторот, а приемна крајна точка со еден чекач (SPSC/MPSC) во даден момент може да биде врзана само за еден селектор; прекршување на кое било ограничување враќа `SelectError::AlreadySelected`, а постојаната врска останува непроменета. Приемни крајни точки со повеќе чекачи (MPMC) може да се споделуваат меѓу повеќе селектори. Селекторот може да регистрира најмногу `sel_state::SLOT_CAP` слотови; кога ќе се надмине, `add` враќа `SelectError::Full`; одбиен `add` не ја менува битовата маска на подготвеност, а трошокот на регистрација не зависи од бројот на веќе регистрирани канали.

Блокирачко чекање користи `try_select`, `select`, `select_timeout`; асинхрон чекање користи `select_async`, `select_with_timer`, `select_timeout_async` под `rt` повторно користи временско коланче. `Rr`, `Rand`, `Bias` на `SelectMode` го одредуваат редоследот на скенирање кога повеќе канали се готови истовремено.

`SelectToken::slot_idx` го чита бројот на слот, `recv` ја вади пораката од соодветниот примајки крај; ако токенот се разгради без да се потроши, се ослободува резервираниот слот.

`state` го враќа `sel_state::SelState` што селекторот го споделува со каналите; други нишки можат преку него да ја набљудуваат состојбата на чекање (`is_waiting_sc`), бидејќи самиот селектор не се простира меѓу нишки.

Кога повеќе примачи се од ист тип, може да се користи `TypedSelect`: тој го фиксира типот на примачот во сигнатурата, а во време на извршување претставува `Select` со `SelectMode::Rr`; слотовите, битмапот, скенирањето на истотипни примачи и протоколот за будење се сосема исти; типскиот параметар само ги отфрла примачите од различен тип при компилирање. Интерфејсот е ист како кај `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, а под `rt` е достапен и `select_timeout_async`. `TypedToken::slot_idx` го дава слотот, а `recv(&R)` ја извлекува пораката.

Следната демонстрација одговара на `examples/typed_select.rs`:

```rust
//! Демонстрација на користење на типски фиксиран `TypedSelect` врз канали од иста класа.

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

`Multiplex::new()` креира изоморфен мулти-струен мультиплексер, `bounded_tx`, `bounded_tx_with_weight` поврзуваат праќачки краеви и врати `MTx`. Блокирачко изпишување користи `try_recv`, `recv`, `recv_timeout`, асинхрон изпишување користи `recv_async`, `recv_with_timer`, `recv_timeout_async` под `rt` повторно користи временско коланче. Секој канал по рунда изпишува најмногу толку пораки колку е тежината, `DEFAULT_WEIGHT` е 128.

### Еднаштен канал

`oneshot::channel()` враќа `(OneshotTx, OneshotRx)`. Слатната страна `send(self, val)` може да се повика само еднаш; примачката страна користи `try_recv`, `recv` и `recv_timeout` за блокирачко читање, а може директно да се користи и како `Future` или да се повика `recv_with_timer` за асинхроното чекање; кога е овозможена `rt`, се достапни `recv_timeout_async` и `bind_ui_wake`.

`OneshotPool::new(cap)` кешува најмногу `cap` кернели, `channel()` зема и враќа по завршување, последователни барања приоритетно повторно користат кеширани кернели.

### Дифузија на затворање

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` врати `CloseHandle` и примајки крај.

`CloseHandle` може да се клонира; `tx_cnt` го враќа преостанатиот број рачки, а `close` експлицитно ја троши тековната рачка; `is_closed` на рачката на испраќачот известува дали сите приемни крајни точки веќе излезле. Кога последната рачка се ослободи, `recv` на приемната крајна точка враќа грешка за затворање.

### Групи за чекање

`WaitGroup::new`, `with_data` и `with_threshold` создаваат група за чекање; `guard` создава `WaitGuard`, при деструкција на чуварот се намалува за еден; `set_threshold` динамички ја приспособува прагот за будење; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` и `wait_async` служат за прашање и чекање, а кога е овозможена `rt` е достапен и `bind_ui_wake`.

`InlineWaitGroup` со константен генерик дава праг, нуди `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`, може директно да се вгради во структурата.

### Мерење на меморија

`examples/mem_audit.rs` инсталира бројач на алокатори, за секој канал се испечатуваат три точни настани на алокација на тепиштето: по конструирање, по праќање на една порака, и резервните блокови што сè уште се држат по изпишување.

```sh
cargo run -p hio_chan --example mem_audit
```

Инлајн делот се печати посебно со `size_of`. Ограничените прстенови и пораки-блокови се предоминувано на тепиштето, рачките и масивите на ленти се предоминувано во инлајн делот.

### Еднински операции и грешки

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` овозможуваат генеричкиот код еднински да ги обработува краевите од иста класа.

Грешките се разликуваат според операцијата: `TrySendErr` има `Full`, `Closed`, `SendErr` значи сите примајки краеви се затворени, `SendTimeoutErr` има `Timeout`, `Closed`, `TryRecvErr` има `Empty`, `Closed`, `RecvErr` значи сите праќачки краеви се затворени, `RecvTimeoutErr` има `Timeout`, `Closed`. Сите грешки од неуспешно праќање овозможуваат враќање на пораката преку `into_inner`.

## Детали за оценувањето на перформансите

${ ./bench/detail.md }
