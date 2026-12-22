# hio_chan

Kütahkha kanalên hio: Navoka yekgira rêza bê-qûfiyê di heman demê de xalên astengkirinê û xalên asînkron pêşkêş dike.

Dema kanal hatiye çêkirin, cûreya statîk tê diyarkirin; xal dikare bi sifir-kenkopiyan berpel bibe. Xalên çavdêriyê yên rawestandîn û pîvandînê li ser dembê (future) an çarçeya stacka bixwenderê sabît têne girtin; şandin û wergirtina asayî bîra heapê nadihn.

## Vekolîna Rêbûnê

${ ./bench.md }

## Taybetmendiyên sereke

- Xalên çavdêriyê yên sabît li ser stackê: `SingleWait` di nav navoka kanala de hate navxweşkirin; `WaitNode` wek qada rasterast a `RecvFut` û `SendFut` tevdigere; rawestandina asînkron û rawestandina astengkirinê heman pergalê makîneya rewşê bi hev re bikar tînin; rêha çavdêriyê qutiyan nade.
- Cûreyên statîk: `spsc`, `mpsc`, `mpmc` di dema komilkirinê de cihê rêza, bingeha hilberandin û vexwerînê û tabloya qeydkirina çavdêriyê diyar dikin; `Single` û `Multi` nîşan didin ku ayn çavberkirin û parvekirina nav-xêzî dikare an na.
- Girêdana xalên astengkirin û asînkron: Çar kombînasyonên avakirinê şandin û wergirtina astengkirinê, asînkron û tevlihev vedibin; `into_async` û `into_blocking` mijariya navokê rasterast veguherînin, daneyan nakopiyarînin.
- Kanala yekcarî ya xwendin û veguherandina atomî ya yekcarî: `oneshot` bi nîşanên derketinê yên wekhev ji aliyê şandok û wergirê ve mijariya navokê diyar dike; serê dawîbûyî li aliyê wergirê operasyona atomî tune ye; `OneshotPool` navokan dîsa bikar tîne da ku dagirkirina dubare neyê kirin.
- Peyama girtinê: `NullQueue` peyam nakevîne, tenê pêşkêş dike ku hemû şandok çûne; `CloseHandle` çavberkirin dikare; dema aynê dawî hate berdan an `close` rasterast hate kirin, wergir tê pîvandin.
- Koma çavdêriyê ya zivir: `WaitGroup` bîta çavdêriyê, hejmara parêzvan û hejmartina xwedî li nav peyva atomî ya 64-bit pîçûk dike; `guard` û çûna parêzvan her yek careke nûvekirina atomî dimeşînin; `InlineWaitGroup` rasterast dikare navxweşe be.
- Prîmîtîfên rêniyê: `Select` bi bit mapê bûyara gihandina herî zêde 64 kanalan kayde dike; dema ku sînor derbas bû, peyamên zêde (overflow word) bi hewceyî veqetînin; çavdêriya astengker û ya asînkronek piştgirî dide. Dema slotên çalak heman cure bin, skana tevahî dorê di hundirê fonksiyona monomorfîk de temam dibe. `TypedSelect` di nîşanê xwe de cureya aliyê wergir sabît dike; di dema çalakkirinê de heman rêniya dorber a `Select` bi kar tîne û bi tenê bi parametreya cure di dema komîlê de aliyên wergir ên cuda red dike; `Multiplex` li gorî giraniya her kanalê kanalan ên heman avahî vala dike.
- Kanalên heman-xêzî: `*_local_async` xalên `!Send` vedigerîne; kompîler garantî dike ku her du ali li heman xêzî bimînin; navok jî bi vî awayî hemû pelûnên pîvandina nav-pergalî dide girtin.
- Protocola hişyarkirinê li gorî platformê û kapasîteyê hilbijêre: dema endpointên nav-thread tên avakirin, protokol li gorî `barrier::light_barrier_free()` û kapasîteyê tê diyarkirin; Linux `membarrier`-a bilezkirî qeyd dike, li Windowsê ji bo kapasîteyên mezin û endpointên bê-sînor protokola asîmetrîk a «sifir bariyera hardwareyî ya rêya germ + nûvekirineke asta pêvajoyê ya aliyê rawestiyayî» tê bikaranîn, kapasîteyên biçûk (`cap <= ASYNC_SC_MAX_BOUND`, 256) û platformên din SC-ya simetrîk diparinin, binêre `shared::async_sc_bounded`.
- Entekasyona dem-jêrî ya bijînî: piştî çalakkirina `rt`, pîvandina heman-çal bi 0 atomî LIFO dibe nav rêzê; dem-burdin dem-sêwirîna 4KB dîsa bikar tîne; û bi qapika 1Hz blokên valakirî yên rêza bejkirî vedigerîne.

## Perçeyên kontrolê

- Avakirina standard (bê taybetmendî): kanal, endpointên blokker û asînkron, hilbijartina rê, koma bendê, kanala carekê û weşana girtinê
- `rt` (ne standard): [hio_exec](https://docs.rs/hio_exec) tê zêdekirin; ji bo endpointên asînkron `send_timeout`, `recv_timeout`, herwiha `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` û deriyê hişyarkirina UI tên zêdekirin
- `spin-stats` (ne standard): jimêrkerên hilbijêr ên her threadê (`spin_stat::Stats`, `take` û `record_*`) û derbas kirina `hio_queue/spin-stats`; hilbijêrê rê li gorî threadê hejmara carên ceribandina slotan tomar dike; dema standardê girtî be, lêçûna jimartinê sifir e

Modûla `rt` bi xwe `pub(crate)` ye, bi derveyî ve nayê nîşandan; pişta çalakirin, tenê `TrimSpare` bi rêya kokê crate tê berdan; girtina jiyanbûna UI bi rêya modûla `ui_wake` û `ChanUiGate` tê berdan.

Xalên asînkronê ne girêdayî `rt` in: `send` û `recv` dembên bê-qutiyê çêdikin; `send_with_timer` û `recv_with_timer` her cureyê dembê dem-pîvandinê qebûl dikin.

## Arasteya pelan

- `src/lib.rs`: Ravekirina modulê, derxistina dîsa ya cureyên xalan û xeletiyan, û traitên yekgirtî yên `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: Cureyên xeletiyên operasyonên kanalê û dem-burdinê.
- `src/block_tx.rs`: Xalên şandinê yên astengkirinê `Tx`, `MTx` û `WeakTx`.
- `src/block_rx.rs`: Xalên wergirtinê yên astengkirinê `Rx`, `MRx`, `WeakRx` û nêrînên iteratorma.
- `src/async_tx.rs`: Xalên şandinê yên asînkron `AsyncTx`, `MAsyncTx` û dema şandinê ya bê-qutiyê `SendFut`.
- `src/async_rx.rs`: Xalên wergirtinê yên asînkron `AsyncRx`, `MAsyncRx` û dema wergirtinê ya bê-qutiyê `RecvFut`.
- `src/local.rs`: Xalên heman-xêzî `LocalTx`, `LocalRx` û dembên `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: Avakêrên hilberîner-yekane û vexwerîner-yekane, û navê cudakirinê yên `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: avakerên pir-hilberîner û yek-xwarîner, herwiha navên alternatîf ên cureyên `Ring`, `One`, `Seg`, `SegFifo` û `Null`.
- `src/mpmc.rs`: avakerên pir-hilberîner û pir-xwarîner, herwiha navên alternatîf ên cureyên `Ring`, `One`, `Seg`, `SegFifo` û `Null`.
- `src/flavor.rs`: Pênaseya cûreyên statîk ên `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: Navoka `ChanShared`, bi rêza cache ya 128 byte rêzê ji hejmartina referansê ya sar veqetandî dike.
- `src/wait/`: Qeyda bawerkirina `WaitReg`, noda blokirî `BlockNode`, noda asînkron a ku di pêşerojê de tê sabitkirin `WaitNode` û `SingleWait` yê nav-xuyayî.
- `src/wait_multi.rs`: Tabloya qeydkirina çavdêr-ên piraniyê `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` û `SelectRx`, bi vebûna asînkron û çareseriya slotan.
- `src/typed.rs`: Qalikî cure-yekserê `TypedSelect` û `TypedToken` ji `Select`; bi parametreya cure di dema komîlê de aliyê wergir sabît dike.
- `src/sel_state.rs`: Nexşeya bitê ya dîtinê ya bê-qûfiyê û rewşa çavdêriyê ya ku `Select` û `Multiplex` bi hev re bikar tînin.
- `src/mux.rs`: `Multiplex`, `Mux` û `DEFAULT_WEIGHT` yên valakirina mezin a bi giraniyê.
- `src/oneshot.rs`: Kanala yekcarî `OneshotTx`, `OneshotRx` û komûna navokê `OneshotPool`.
- `src/null.rs`: Rêza peyama girtinê ya bê-mezûn `NullQueue` û `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` û `WaitGuard`.
- `src/stream.rs`: Alîkariya rêsişandina dem-pîvandinê û rewşa baskirina `AsyncStream`, `AsyncSink` yên ku dikarin dîsa bên bikaranîn.
- `src/rt.rs`: Modûla veşartî li binê taybetmendiya `rt`, `TrimSpare` û kîla veguherandina blokên vala peyda dike, tenê `TrimSpare` bi rêya kokê crate tê berdan.
- `src/ui_wake.rs`: di bin taybetmendiya `rt` de, deriyê vekirina yekalî ji bo UI `ChanUiGate` e, ku `SleepGate` ji [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs) ji nû ve bi kar tîne.
- `src/spin_stat.rs`: modula jimartinê ya hilbijêrê her threadê di bin taybetmendiya `spin-stats` de (`Stats`, `take` û `record_*`).
- `examples/basic.rs`: Dîmendeka temam a hilbijartina rêya astengkirinê û veguherandina astengkirinê bo asînkron.
- `examples/typed_select.rs`: Dîmendeka hilbijartina rêyê ya astengkirinê ji bo `TypedSelect` a kanalên wekhev-cure.
- `examples/mem_audit.rs`: Bîra domdar a kanalên valakirî hejmara dike; li gorî sê beşên avakirin, şandina yekcarî û piştî valakirinê, bûyerên dagirkirinê rapor dike.

## Bikaranîn û navçey

Mînakê temam ê jêrîn li gorî `examples/basic.rs` e:

```rust
//! Dîmendeka hio_chan a tevliheviya astengkirin û asînkron, hilbijartina rêya Select û dem-burdina rt.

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
  // 1. MPSC-yê astengkirinê û Select-a pir-kanal a nav-xêzên pergala karûbarê.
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

  // 2. Hilberînerê astengkirinê -> xala wergirtinê ya asînkron a hio_exec, bi dem-burdina dem-sêwirîna 4KB.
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

Dîmendek du rêheke derdixe: `blocking select received: ["alpha", "beta"]` (ordê li gorî ber-û-pêşîbûna her du xêzên hilberîner e) û `hybrid async value: 42`. Beşa duyemîn pêdivî bi çalakkirina perçeya `rt` heye.

### Avakêr

`hio_chan::spsc`, `mpsc`, `mpmc` her yek fonksiyonên jêrîn derdixin:

- `bounded_block(cap)`: Rêza bi-sînor, xala şandinê ya astengkirinê û xala wergirtinê ya astengkirinê.
- `bounded_async(cap)`: Rêza bi-sînor, xala şandinê ya asînkron û xala wergirtinê ya asînkron.
- `bounded_block_async(cap)`: Rêza bi-sînor, xala şandinê ya astengkirinê û xala wergirtinê ya asînkron.
- `bounded_async_block(cap)`: Rêza bi-sînor, xala şandinê ya asînkron û xala wergirtinê ya astengkirinê.
- `one_block()`, `one_async()`: Rêza der-baskirina kapasîteya 1.
- `unbounded_block()`, `unbounded_async()`: Rêza bejkirî ya bê-sînor.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: Guherîna giştî ya pêş-û-pêş (FIFO) a rêza bejkirî ya bê-sînor (`SegFifo`), bi jimareya tilkeyê garantî dike ku li ser hemû hilberîner û piştî ku ayn nav-xêzî hatibin veguherandin hîn jî rêza wergirtinê ye; bihayê wê ew e ku hilberînerên piraniyê heman rêza tilkeyê parve dikin. `mpmc` û `mpsc` her du pêşkêş dikin.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: Kanalên heman-xêzî yên `spsc` û `mpsc`, `LocalTx` û `LocalRx` vedigerînin.
- `mpsc` û `mpmc` her wiha `null_block()`, `null_async()` hene: Kanala peyama girtinê, `CloseHandle` û xala wergirtinê vedigerîne.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` û `new::<F, S, R>()`: Xalên dawî ji `Flavor` a bi-xwe-veçûkirî ve ava dike; `build_sc` protokola jiyanbûna her du aliyan dayînê dike.

Constraktor navguyandina cûpên xalên dawî vedigerîne: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` û `AsyncBlockPair<F>`; `spsc` û `mpsc` herwiha `LocalPair<F>` yê heman threadê jî hene.

`Seg` a `mpsc::unbounded_block()`, `mpsc::unbounded_async()` û `mpsc::unbounded_local_async()` rêza bê-sînor e ku li gorî xêzên hilberîner bej tê: şandin di nav xêza hilberînerê wekhev de qet pêş-û-pêş e; di navbera hilberînerên cuda de garantîya rêzê tune ye. Bejkirin li gorî xêzê ye ne li gorî aynê şandinê; ji ber vê, dema aynek `MTx` an `MAsyncTx` veguherin xêzeke din, peyamên berê yên wî aynê dikarin dûrê peyamên xêza nû hatine şandin werгirin. Heke hewce ye ku piştî veguherandina nav-xêzî rêza aynê yekane bimîne, bixwaze ku ayn li ser xêzekê sabît şandin bike, an bixwe şandina hemseng bike.

Dema rêza giştî hewce be, veguherî `mpsc::unbounded_block_fifo()` an `mpsc::unbounded_async_fifo()` (`SegFifo`): ew zincîra tilkeyê yekane diparêze; xala wergirtinê peyamên hemû hilberîner bi rêza şandinê dibîne; veguherandina nav-xêzî ya aynê jî rêzê nadişkêje; bihayê wê ew e ku her hilberînek ji bo her peyamekê heman rêza cache ya tilkeyê biyê xwe digere; lezgirtin bi hejmara hilberîneran dakeve. Dema lezgirtin bingehîn e û tenê li gorî rêza nav-xêzî ye, `Seg`ê bingehîn bikar bînin.

`Seg` a `mpmc::unbounded_block()`, `mpmc::unbounded_async()` wekhev li gorî xêzên hilberîner bej tê: 16 rêyên serbixwe yên `MpmcSeg` her yek bi xwe hilberînerên pir û vexwerînerên pir dikeve; vexwerîner di navbera rêyan de skana perçeyî dike. Di nav xêza hilberînerê wekhev de pêş-û-pêş e; di navbera hilberînerên cuda de bê-rêz e; bandora veguherandina aynê nav-xêzî wek `mpsc` e. Dema rêza aynê yekane ya nav-xêzî an rêza tilkeyê giştî hewce be, veguherî `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`); ew dîsa ve dibe zincîra yekane ya `tail`/`head`; bihayê wê ew e ku hemû xêz heman rêza tilkeyê biyê xwe digerin.

16 rêyên du `Seg`ên bingehîn li gorî hewce têne sazkirin; her yek tenê 1 / 2 blokên berevayî di cache de diparêze; kanala vala li dora 1.2 KB (MPSC) û 0.9 KB (MPMC) domdar e; `SegFifo` ya rêyê yekane li dora 2.0 KB û 1.4 KB (baristeya `u64`). Rêyên ne-bikaranînê blokên peyamê nadigirnin; her rêya hilberînerê di şandina yekem de pelûsa dorpêçê dike û bloka yekem dagir dike (li `u64`, pelûsa 512 byte, blok 2072 / 1024 byte); vexwerîner li gorî nexşeya bitê ya `used` skan dike; dema hilberînerek li rêya jimarê bilind dibe, tenê yek rêyek tê kontrolkirin. Dema kanal zêde in û xêzên şandinê kêm in, `Ring` an `SegFifo` bingehîn in.

### Xalên astengkirinê

`Tx` û `MTx` `try_send`, `send`, `send_timeout`, `send_batch` û `send_batch_vec` peyda dikin; `Rx` û `MRx` jî `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter` peyda dikin.

Her du ali `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` ji bo pirsina rewşê hene; `into_async` vediguherîne xala asînkron. `downgrade` ya `MTx` û `MRx` `WeakTx` û `WeakRx` didizênin; aynên lawaz jiyanê kanalê nadin dirêjkirin.

### Xalên asînkron

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, wekû jî `send_with_timer` û `recv_with_timer` peyda dikin. Pişta çalakkirina `rt`, herwiha `send_timeout`, `recv_timeout`, `bind_ui_wake` û `register_reclaim` jî hene. `downgrade` ya `MAsyncTx` û `MAsyncRx` dibe `WeakAsyncTx` û `WeakAsyncRx`; stûhêlaw jiyanê kanalê dirêj nake.

`AsyncTx` û `AsyncRx` tomarxaneyeke bi yek slotê bendewariyê bi kar tînin; `send`, `recv` û guhertoyên wan ên demdar bi awayekî exklûsîv `&mut self` deyn dikin, ji ber vê yekê li heman xalê tenê dikare yek future-ya astengkirî hebe; `MAsyncTx` û `MAsyncRx` tomarxaneyeke bi gelek bendewaran bi kar tînin, lê hîn jî `&self` e û dikare bi awayekî hevdem bendewar bimîne.

`AsyncStream` û `AsyncSink` di dema avakirinê de bi awayekî exklûsîv `AsyncRx` û `AsyncTx` deyn dikin (`new(&mut rx)`, `new(&mut tx)`), rewşa future-ya ku di navbera gera kontrolê de dimîne diparêzin, da ku çerxa `select` bi berdewamî ji bo şandin û wergirtinê wan kontrol bike.

### Kanalên heman-xêzî

Dema her du ali li heman xêzî tên bikaranîn, pelûnên protokola pîvandînê tenê bihay in. Avakêrên wek `spsc::bounded_local_async`, `mpsc::bounded_local_async` `LocalTx` û `LocalRx` vedigerînin; `PhantomData<Rc<()>>` yê wan dibe sedem ku xal û dembên ji `send`, `recv` çêbûne hemû `!Send` bin; kompîler veguherandina nav-xêzî red dike; navok jî li gorî vê `sc_fence`, `light_barrier` û pelûnên aliyê rawestandinê derbas dike.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Li nav heman xêzî dikare bê-astengkirinê rasterast şandin û wergirtin bike; dema li ser hev pêş dikeve, qet na-rawestî.
tx.try_send(1).expect("cih vala heye");
assert_eq!(rx.try_recv().expect("di rêzê de ye"), 1);

// Dema rêz dagirtî be, dema send pîvandînê qeyd dike; çavdêrîya derketina aliyê din a heman xêzî dike.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` `try_send`, `send`, `try_send_batch` û pirsên rewşê pêşkêş dike; `LocalRx` `try_recv`, `recv`, `try_recv_batch` û pirsên rewşê pêşkêş dike. `LocalTx` a `mpsc` di nav heman xêzî de dikare `clone` bike; ya `spsc` nayê çavberekirin.

Xalên heman-xêzî şandin û wergirtina astengkirinê, `into_blocking`, aynên lawaz, qeydkirina `Select` û `register_reclaim` nayên pêşkêşkirin: van navçeyên dê navokê bidin xêzeke din an sînorên nav-xêzî bînin, û ev bi peymana bê-pelûnê li hev dikin.

### Protokola pîvandînê

Ji bo xalên di navbera herikînan de du rêyên girtina xêzên Dekker hene; di dema avakirinê de li gorî platform û kapasîteyê yek ji wan tê hilbijartin (`shared::async_sc` / `shared::async_sc_bounded`; xalên astengker û xalên asînkronon heman rêbazê dişopînin, tenê avakirina tevlihev xala astengker wekî ya neasîmetrîk sabît dike):

- Ne-sîmetrîk: Li rêha germ hilberîner tenê `light_barrier` dike; dema Linux `MEMBARRIER_CMD_PRIVATE_EXPEDITED` qeyd kiribe (an Windows), ew `compiler_fence` e, ango her peyamek sifir pelûna hardware; aliyê rawestandinê careke `heavy_barrier` ya asta prosesê dide (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- SC-yê sîmetrîk: Her du ali di navbera belavkirin û kontrolkirinê de careke `fence(SeqCst)` dimeşînin; her peyamek nêzîkî 7.5 ns e, lê rawestandin nûvekirina asta prosesê pêdivî nake.

Çareseriya ne-simetrik di her peyamekê de du barîyer (valan) qet dike, lê lêçûn tenê dema rawestîşeke rastîn heye. Dema rêjeya rawestîşê kêm be, ew zûtir e (senaryoyên veguhastinê −25% −44%), lê dema rawestîş tûj be, 1.5–1.6 caran hêdîtir dibe (şiklê ping-pongê bi qebareya 1). Ji ber vê yekê nirxa bingehîn a dawiya sînorî wiha ye: `cap <= ASYNC_SC_MAX_BOUND` (256) SC bi kar tîne, `cap > 256` û dawiya bê-sînorî protokola ne-simetrika bingehîna platformê bi kar tînin; `Multiplex` her rêwîşekê li gorî qebareya xwe aliyekê dihêrîne. Senaryoyên `chan/rt_*_park` rêzeyên berhevkirina `_asym` dihînin, senaryoyên `chan/rt_*_b100` rêzeyên berhevkirina `_sc` dihînin, `./tool/benchGuard.js` rêjeya navîn a wan bi kar tîne da ku her du aliyan vê rêyê girtinê bide.

### Hilbijartina rêyê

`Select::new(mode)` hilbijêrek diafirîne; `add` encama `Result<usize, SelectError>` vedigere, û di serkeftinê de hejmara slotê bi xwe re tîne; `remove` qeydkirinê betal dike, `active_cnt` jî hejmara kanalên qeydkirî hesab dike. Heman xala wergirtinê di hilbijêrê de herî zêde yek slot digire; xalên wergirtinê yên yek-bendewar (SPSC/MPSC) di heman demê de tenê dikarin bi yek hilbijêr ve girêdayî bin; binpêkirina her yek ji van şertan `SelectError::AlreadySelected` vedigere, û girêdana berê bêguher dimîne. Xalên wergirtinê yên gelek-bendewar (MPMC) dikarin ji aliyê gelek hilbijêran ve bên parvekirin. Hilbijêr dikare herî zêde `sel_state::SLOT_CAP` slotan qeyd bike; dema ku ji vê hejmarê derbas bibe, `add` `SelectError::Full` vedigere; `add`-a redkirî nexşeya bitên amadeyî naguherîne, û lêçûna qeydkirinê bi hejmara kanalên qeydkirî re ne girêdayî ye.

Çavdêriya astengkirinê `try_select`, `select`, `select_timeout` bikar tîne; çavdêriya asînkronê `select_async`, `select_with_timer` bikar tîne; `select_timeout_async` li binê `rt` dem-sêwirînê dîsa bikar tîne. `Rr`, `Rand`, `Bias` yên `SelectMode` rêza skana dema pir kanal di heman demê de amade bin diyar dike.

`SelectToken::slot_idx` jimara slotê dixwîne; `recv` peyamê ji xala wergirtinê ya wekhev derdixe; dema token bê-înqirandinê çûnê tê kirin, slotê pê-şopandinê tê berdan.

`state` `sel_state::SelState`-a ku hilbijêr bi her kanalê re parve dike vedigere; herikînên din dikarin bi wê rewşa bendewariyê bibînin (`is_waiting_sc`), ji ber ku hilbijêr bi xwe di navbera herikînan de nayê parvekirin.

Dema gelek cureyên wergir wek hev bin, `TypedSelect` dikare were bikaranîn: ew di îmzeyê de cureya wergir sabît dike; di dema pêkanînê de tenê `Select`-a bi `SelectMode::Rr` dimeşe, slot, bitmap, skanîna cureyên wekhev û protokola hişyarkirinê bi tevahî heman in; parametreya cureyê tenê di dema derbirînê de wergirên cuda red dike. Navgîn bi `Select` re heman e: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; di bin `rt` de herwiha `select_timeout_async` heye. `TypedToken::slot_idx` slotê dide, û `recv(&R)` peyamê derdixe.

Dîmendeka jêrîn li gorî `examples/typed_select.rs` e:

```rust
//! Nîşandana bikaranîna `TypedSelect`-a bi cureya sabît li ser kanalên ji heman cureyî.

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

`Multiplex::new()` karanînera pir-aliyî ya wekhev-struktura çêdike; `bounded_tx`, `bounded_tx_with_weight` xalên şandinê girê didin û `MTx` vedigerînin. Valakirina astengkirinê `try_recv`, `recv`, `recv_timeout` bikar tîne; valakirina asînkronê `recv_async`, `recv_with_timer` bikar tîne; `recv_timeout_async` li binê `rt` dem-sêwirînê dîsa bikar tîne. Her kanalek her carekê her zêde qasî giraniya peyam vala dike; `DEFAULT_WEIGHT` 128 e.

### Kanala yekcarî

`oneshot::channel()` `(OneshotTx, OneshotRx)` vedigere. `send(self, val)` a aliyê şandinê tenê carekê dikare were gazîkirin; aliyê wergirtinê bi `try_recv`, `recv` û `recv_timeout` bi blokkerî dixwîne, an jî rasterast wek `Future` tê bikaranîn an `recv_with_timer` gazî dike da ku bi asînkron bendê bimîne; piştî çalakkirina `rt`, `recv_timeout_async` û `bind_ui_wake` tên pêşkêşkirin.

`OneshotPool::new(cap)` her zêde `cap` navok di cache de diparêze; `channel()` wan distîne û piştî encamgirtinê vegerdîne; bixwandinên paşê bi bingehînî navokên cache dîsa bikar tînin.

### Peyama girtinê

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle` û xala wergirtinê vedigerînin.

`CloseHandle` dikare were kopîkirin; `tx_cnt` hejmara destkeftiyên mayî vedigere, `close` jî destkeftiya heyî bi awayekî eşkere bi kar tîne; `is_closed` ya destkeftiya şandê ragihîne ka hemû xalên wergirtinê derketine an na. Dema ku destkeftiya dawîn tê berdan, `recv` li xala wergirtinê bi xeletiya girtinê encam vedigere.

### Koma çavdêriyê

`WaitGroup::new`, `with_data` û `with_threshold` komeke bendê diafirînin; `guard` ji `WaitGuard` derdikeve, dema destructor tê gazîkirin hejmarê kêm dike; `set_threshold` asta hişyarkirinê bi dînamîk diguherîne; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` û `wait_async` ji bo pirsîn û bendê hene; piştî çalakkirina `rt`, `bind_ui_wake` jî heye.

`InlineWaitGroup` bi jenerîka sabît astengîya diyar dike; `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` pêşkêş dike; xwe dikare di nav struktûrê de navxweşe be.

### Pîvandina bîrê

`examples/mem_audit.rs` dagirkera hejmarandî sazkirine; ji bo her kanalekê sê bûyerên dagirkirina heapê ya rast dike: piştî avakirin, piştî şandina peyameke yekane, û blokên berevayî yên ku piştî valakirinê hîn jî tên girtin.

```sh
cargo run -p hio_chan --example mem_audit
```

Beşa navxweş jî bi `size_of` bi taybet tê çapkirin. Rêzên bi-sînor û blokên peyam bi beşa heapê wek sereke ne; ayn û rêzên bejkirî bi beşa navxweş wek sereke ne.

### Operasyonên yekgirtî û xeletî

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` destûrê kodeyê jenerîk didin ku xalên heman-cure bi awayekî yekgirtî bibihêje.

Xeletî li gorî operasyonê cuda dibin: `TrySendErr` `Full` û `Closed` heye; `SendErr` nîşan dide ku hemû xalên wergirtinê hatine girtin; `SendTimeoutErr` `Timeout` û `Closed` heye; `TryRecvErr` `Empty` û `Closed` heye; `RecvErr` nîşan dide ku hemû xalên şandinê hatine girtin; `RecvTimeoutErr` `Timeout` û `Closed` heye. Xeletiya şandina windakirî hemû dikarin bi `into_inner` peyamê vegerandin.

## Hûrkariyên Nirxandina Performansa

${ ./bench/detail.md }
