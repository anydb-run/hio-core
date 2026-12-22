# hio_chan

Knižice kanálů hio: jednotné bezuzamínkové jádro fronty současně poskytuje blokující i asynchronní koncové body.

Statická varianta se určuje při vytvoření kanálu; koncové body lze vyměnit bez kopí dat. Uzel čekajícího stavu pro pozastavení i probuzení je zakotven buď ve future, buď na stackovém rámci volajícího; běžná operace odesílání a přijímání nealokuje haldovou paměť.

## Test výkonu

${ ./bench.md }

## Hlavní vlastnosti

- Stackem zakotvené uzly čekání: `SingleWait` je inlinován do jádra kanálu, `WaitNode` slouží přímo jako pole `RecvFut` a `SendFut`; asynchronní i blokující pozastavení sdílejí stejný stavový automat a čekací cesta je bez krabicování.
- Statické varianty: `spsc`, `mpsc`, `mpmc` vybírají v čase kompilace implementaci fronty, aritu výroby a konzumpce i rejstřík čekání; `Single` a `Multi` označují, zda lze handle klonovat a sdílet mezi vlákny.
- Propojení blokujících a asynchronních konců: čtyři konstrukční kombinace pokrývají blokující, asynchronní i smíšené odesílání a přijímání; `into_async` a `into_blocking` přímo předávají vlastnictví jádru bez kopí dat.
- Jednorázový kanál s jedním atomickým čtením a přepsáním: `oneshot` určuje vlastnictví jádra pomocí příznaků ukončení odesílatele i příjemce; dokončený kolotok na straně příjemce nevyžaduje žádnou atomickou operaci; `OneshotPool` znovu využívá jádra a zamezuje opakovaným alokacím.
- Rozesílání uzavření: `NullQueue` nepřepravuje zprávy, pouze rozesílá informaci o uzavření všech odesílatelů; `CloseHandle` lze klonovat; po uvolnění posledního handle nebo explicitním `close` se probudí příjemci.
- Kompaktní čekací skupina: `WaitGroup` zabalí čekací bit, počet stráží a počítadlo vlastníků do jednoho 64bitového atomického slova; `guard` i destruktor gardy provedou po jednom atomickém updátní; `InlineWaitGroup` lze přímo vložit do struktury.
- Primitiva routování: `Select` registruje bitmapou příchozí události maximálně 64 kanálů; po vyčerpání limitu se na požádání připojí overflowové slovo, podporuje blokovací i asynchronní čekání; jsou-li aktivní sloty stejného typu, sken celého kola se dokončí v monostavové funkci. `TypedSelect` fixuje typ příjemce v signatuře, v běhu používá stejné kolooběžné routování jako `Select`; typové parametry slouží pouze k zamítnutí nesouladných příjemců v době kompilace; `Multiplex` vyprazdňuje homogení kanály dle váhy jednotlivých kanálů.
- Jednovláknové kanály: `*_local_async` vrací `!Send` koncové body; kompilátor zajišťuje, že obě strany zůstanou ve stejném vlákně, a jádro proto vypne všechny mezijádrové bariéry probuzení.
- Protokol probuzení se volí podle platformy a kapacity: při konstruování napříčvláknových endpointů je protokol určován podle `barrier::light_barrier_free()` a kapacity. Linux registruje akceleraci `membarrier`, na Windows se velkokapacitní a neomezené endpoiny řídí asymetrickým protokolem „nulové hardwarové bariéry na horké cestě + jednorázové procesní obnovení na parkované straně“; malé kapacity (`cap <= ASYNC_SC_MAX_BOUND`, 256) a zbytek platform si uchovává symetrické SC, viz `shared::async_sc_bounded`.
- Volitelná runtime integrace: po zapnutí `rt` se stejné jádro probouzí přes 0-atomickou LIFO frontu, časové limity využívají sdílený 4KB časovač a hák s periodou 1 Hz sbírá volné bloky segmentových front.

## Přepínače vlastností

- Výchozí sestavení (prázdné feature): kanály, blokující i asynchronní endpoiny, směrování, čekací skupiny, jednorázové kanály a broadcast ukončení
- `rt` (není výchozí): zavádí [hio_exec](https://docs.rs/hio_exec); přidává pro asynchronní endpoiny `send_timeout`, `recv_timeout` a dále `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` a bránu probuzení UI
- `spin-stats` (není výchozí): lokální čítače voliče pro vlákno (`spin_stat::Stats`, `take` a `record_*`) a přeposlání `hio_queue/spin-stats`; směrovač zaznamenává počet sondování slotů pro každé vlákno. Při výchozím vypnutí je režie počítání nulová

Modul `rt` má sám o sobě viditelnost `pub(crate)` a není veřejně exportován; po aktivaci se přes kořen crate exportuje pouze `TrimSpare`, brána probuzení UI je exportována přes modul `ui_wake` a `ChanUiGate`.

Asynchronní koncové body nezávisí na `rt`: `send` a `recv` generují bezkrabicová future; `send_with_timer` a `recv_with_timer` přijímají libovolné časované future.

## Rozvržení souborů

- `src/lib.rs`: deklarace modulů, přeexportování typů konců a chyb, unifikované traity `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: typy chyb pro operace s kanály a časové limity.
- `src/block_tx.rs`: blokující odesílací koncové body `Tx`, `MTx` a `WeakTx`.
- `src/block_rx.rs`: blokující přijímací koncové body `Rx`, `MRx`, `WeakRx` a iterační pohledy.
- `src/async_tx.rs`: asynchronní odesílací koncové body `AsyncTx`, `MAsyncTx` a bezkrabicové odesílací future `SendFut`.
- `src/async_rx.rs`: asynchronní přijímací koncové body `AsyncRx`, `MAsyncRx` a bezkrabicové přijímací future `RecvFut`.
- `src/local.rs`: jednovláknové koncové body `LocalTx`, `LocalRx` a `!Send` future `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: konstruktor pro jednoho výrobce a jednoho spotřebitele, aliasy variant `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: konstruktory pro více producentů a jednoho konzumenta, jakož i aliasy typů `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: konstruktory pro více producentů a více konzumentů, jakož i aliasy typů `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: definice statických variant `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: jádro `ChanShared`, 128bytový cache řádek od sebe odděluje frontu a studený referenční počet.
- `src/wait/`: registr čekání `WaitReg`, blokovaný uzel `BlockNode`, asynchronní uzel `WaitNode`, který lze pevně ukotvit v budoucnu, a inline `SingleWait`.
- `src/wait_multi.rs`: rejstřík více čekajících `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` a `SelectRx`, včetně asynchronních vstupů a implementace slotů.
- `src/typed.rs`: `TypedSelect` a `TypedToken` – obal pro stejný typ jako u `Select`, typové parametry fixují příjemce v době kompilace.
- `src/sel_state.rs`: sdílená bezuzamínková bitmapa příchodu a stav čekání pro `Select` i `Multiplex`.
- `src/mux.rs`: vážená dávkové vyprazdňování `Multiplex`, `Mux` a `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: jednorázový kanál `OneshotTx`, `OneshotRx` a pool jáder `OneshotPool`.
- `src/null.rs`: nulobufferová fronta pro rozesílání uzavření `NullQueue` a `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` a `WaitGuard`.
- `src/stream.rs`: pomocníci pro časové závěry a opakovatelný pollovací stav `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: privátní modul pod featurem `rt`, poskytující `TrimSpare` a háček pro recyklaci volných bloků; přes kořen crate se exportuje pouze `TrimSpare`.
- `src/ui_wake.rs`: jednosměrný spínač probuzení uživatelského rozhraní `ChanUiGate` pod vlastností `rt`, znovu využívá `SleepGate` z [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul lokálního počítání voliče pro vlákno pod feature `spin-stats` (`Stats`, `take` a `record_*`).
- `examples/basic.rs`: kompletní ukázka blokujícího směrování a přepisu z blokujícího do asynchronního režimu.
- `examples/typed_select.rs`: ukázka blokujícího směrování se `TypedSelect` pro stejně typované kanály.
- `examples/mem_audit.rs`: statistika trvalé paměti prázdného kanálu, hlášení alokačních událostí ve třech kategoriích: po konstrukci, po jediném odeslání a po vyprazdnnění.

## Použití a rozhraní

Následující kompletní příklad odpovídá `examples/basic.rs`:

```rust
//! Ukázka kombinace blokujícího a asynchronního hio_chan, směrování Select a časových limitů rt.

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
  // 1. Blokující MPSC a vícekanaľové Select přes operační systémová vlákna.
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

  // 2. Blokující výrobce -> asynchronní přijímací konec hio_exec s 4KB sdíleným časovačem.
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

Demo vypíše dva řádky: `blocking select received: ["alpha", "beta"]` (pořadí závisí na tom, které ze dvou vláknen producenta běží první) a `hybrid async value: 42`. Druhý řádek vyžaduje zapnutí feature `rt`.

### Konstruktoři

`hio_chan::spsc`, `mpsc`, `mpmc` exportují následující funkce:

- `bounded_block(cap)`: omezený prstenec, blokující odesílací i přijímací konec.
- `bounded_async(cap)`: omezený prstenec, asynchronní odesílací i přijímací konec.
- `bounded_block_async(cap)`: omezený prstenec, blokující odesílací konec a asynchronní přijímací konec.
- `bounded_async_block(cap)`: omezený prstenec, asynchronní odesílací konec a blokující přijímací konec.
- `one_block()`, `one_async()`: fronta předávání s kapacitou 1.
- `unbounded_block()`, `unbounded_async()`: neomezená segmentová fronta.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: globální FIFO varianta neomezené segmentové fronty (`SegFifo`); pořadí dle čísla lístku zajišťuje přijímací pořadí přes všechny výrobce i po přesunutí handle do jiného vlákna; cena je sdílení jednoho cache řádku čísel lístků mezi více výrobci. K dispozici u `mpmc` i `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: jednovláknové kanály `spsc` a `mpsc`, vrací `LocalTx` a `LocalRx`.
- `mpsc` i `mpmc` nabízejí navíc `null_block()`, `null_async()`: kanál pro rozesílání uzavření, vrací `CloseHandle` a přijímací konec.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` a `new::<F, S, R>()`: konstruuje koncové body z vlastního `Flavoru`; `build_sc` vynucuje protokol probuzení na obou koncích.

Konstruktor vrací aliasy páru koncových bodů: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` a `AsyncBlockPair<F>`; pro `spsc` a `mpsc` existuje navíc `LocalPair<F>` ve stejném vlákně.

`Seg` u `mpsc::unbounded_block()`, `mpsc::unbounded_async()` a `mpsc::unbounded_local_async()` je neomezená fronta s rozdělením podle vlákna výrobce: odesílání ve stejném výrobním vlákně je striktně FIFO, mezi různými výrobci není žádné pořadové záruka. Rozdělení je podle vlákna, ne podle odesílacího handle; pokud se handle `MTx` či `MAsyncTx` přesune do jiného vlákna, jeho dřívější zprávy mohou dorazit později než zprávy nového vlákna. Pokud je nutné po přesunu mezi vlákny zachovat pořadí jednoho handle, odesílejte tím handle vždy ve stejném vlákně nebo odesílání synchronizujte sami.

Pro globální pořadí použijte místo toho `mpsc::unbounded_block_fifo()` nebo `mpsc::unbounded_async_fifo()` (`SegFifo`): zachovává jedinou řetězec lístků, přijímací konec vidí zprávy všech výrobců v pořadí odeslání a přesun handle mezi vlákny neporuchuje pořadí; cena je závod o jeden cache řádek lístků u každé odeslané zprávy mezi více výrobci, throughput klesá s počtem výrobců. Pokud je throughput prioritou a stačí pořadí v rámci jednoho vlákna, použijte výchozí `Seg`.

`Seg` u `mpmc::unbounded_block()` a `mpmc::unbounded_async()` se rovněž rozděluje podle vlákna výrobce: 16 nezávislých drah `MpmcSeg` obsluhuje každý více výrobců a více spotřebitelů, spotřebitelé rotují mezi drahami. Ve stejném výrobním vlákně je FIFO, mezi různými výrobci není pořadí; vliv přesunu handle mezi vlákny je stejný jako u `mpsc`. Pokud je potřeba pořadí jednoho handle přes vlákna nebo globální pořadí lístků, přepněte na `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`), který se vrací k jediné řetězci `tail`/`head`; cena je závod všech vláken o stejný cache řádek lístků.

Dva výchozí `Seg` mají 16 drah instalovaných na požadání, každá cache 1–2 záložní bloky; prázdný kanál zabírá cca 1,2 KB (MPSC) a 0,9 KB (MPMC), jednodrahá `SegFifo` cca 2,0 KB a 1,4 KB (payload `u64`). Nevyužitá dráha nealokuje bloky zpráv; obal se instaluje a první blok se alokuje až při prvním odeslání dané výrobní dráhy (pro `u64` obal 512 B, blok 2072 / 1024 B); spotřebitel skenuje bitmapu `used`, jediný výrobce na vyšší dráze vyžaduje jen jedno prozkoumání. Při velkém počtu kanálů a malém počtu odesílacích vláken použijte raději `Ring` nebo `SegFifo`.

### Blokující koncové body

`Tx` a `MTx` poskytují `try_send`, `send`, `send_timeout`, `send_batch` a `send_batch_vec`; `Rx` a `MRx` poskytují `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter` a `iter`.

Oba konce mají dotazy `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` přemění na asynchronní konec. `downgrade` u `MTx`, `MRx` vrací `WeakTx`, `WeakRx`; slabé handle neprodlužují životnost kanálu.

### Asynchronní koncové body

`AsyncTx`, `MAsyncTx`, `AsyncRx` a `MAsyncRx` poskytují `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch` oraz `send_with_timer` a `recv_with_timer`. Po aktivaci `rt` jsou k dispozici navíc `send_timeout`, `recv_timeout`, `bind_ui_wake` a `register_reclaim`. Voláním `downgrade` na `MAsyncTx` a `MAsyncRx` vznikne `WeakAsyncTx` resp. `WeakAsyncRx`; slabý referent neprodlužuje životnost kanálu.

`AsyncTx` a `AsyncRx` používají registraci s jedním čekajícím slotem; `send`, `recv` a jejich časované varianty exkluzivně půjčují `&mut self`, takže na jednom konci může být pouze jeden pozastavený future; `MAsyncTx` a `MAsyncRx` používají registraci s více čekajícími a nadále používají `&self`, takže mohou čekat souběžně.

`AsyncStream` a `AsyncSink` při konstrukci exkluzivně půjčují `AsyncRx` respektive `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), ukládají stav future napříč dotazami a umožňují cyklu select opakovaně dotazovat příjem i odesílání.

### Jednovláknové kanály

Když se oba konce používají ve stejném vlákně, bariéry probuzovacího protokolu jsou jen zbytečný náklad. Konstruktoři jako `spsc::bounded_local_async`, `mpsc::bounded_local_async` vrací `LocalTx`, `LocalRx`; jejich `PhantomData<Rc<()>>` dělá koncové body i future generované `send` a `recv` typem `!Send`, kompilátor zamítne přesun mezi vlákny a jádro díky tomu přeskočí `sc_fence`, `light_barrier` a bariéry na straně čekání.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// Ve stejném vlákně lze přímo bez blokujících operací odesílat i přijímat; při střídání se nikdy nezmrazí.
tx.try_send(1).expect("je volné místo");
assert_eq!(rx.try_recv().expect("zapsáno do fronty"), 1);

// Když je prstenec plný, send future se zaregistruje pro probuzení a čeká, dokud protější konec ve stejném vlákně neodebere zprávu.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` poskytuje `try_send`, `send`, `try_send_batch` a dotazy na stav; `LocalRx` poskytuje `try_recv`, `recv`, `try_recv_batch` a dotazy na stav. `LocalTx` u `mpsc` lze ve stejném vlákně klonovat, u `spsc` ne.

Jednovláknové koncové body neposkytují blokující odesílání/přijímání, `into_blocking`, slabé handle, registraci do `Select` ani `register_reclaim`: tato rozhraní by předala jádro jinému vlákně nebo zavedla mezivláknovou hranici, což je v rozporu s předpokladem bez bariér.

### Probuzovací protokol

Mezivláknové konce mají dvě cesty uzavření Dekkerovy hrany; při konstrukci se podle platformy a kapacity vybírá jedna z nich (`shared::async_sc` / `shared::async_sc_bounded`); blokovací a asynchronní konce dodržují stejné pravidlo, pouze smíšená konstrukce pevně nastavuje blokovací konec jako asymetrický:

- Asymetrický: na horké cestě výrobce provádí jen `light_barrier`; na Linuxu s registrovaným `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (nebo na Windows) jde o `compiler_fence`, tedy nula hardwarových bariér na zprávu; na straně čekání se platí jednou procesním `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Symetrický SC: oba konce provedou mezi publikací a detekcí po jedné `fence(SeqCst)`, cca 7,5 ns na zprávu, ale čekající strana nevyžaduje procesní překreslení.

Asymetrické řešení na každou zprávu ušetří dva ploty; cena se projeví pouze při skutečném parkování. Při nízké míře parkování je rychlejší (scénáře throughputu −25 % až −44 %), ale při hustém parkování prohrává o 1,5–1,6× (ping-pong s kapacitou 1). Výchozí pro omezené konce je tedy: `cap <= ASYNC_SC_MAX_BOUND` (256) používá SC, `cap > 256` i neomezené konce používají výchozí asymetrický protokol platformy; `Multiplex` volí stranu pro každý proud dle vlastní kapacity. Scénáře `chan/rt_*_park` mají referenční řádky `_asym`, scénáře `chan/rt_*_b100` mají referenční řádky `_sc`, `./tool/benchGuard.js` pomocí mediánu poměrů chrání oba konce tohoto pravidla.

### Směrování

`Select::new(mode)` vytváří volič; `add` vrací `Result<usize, SelectError>`, přičemž úspěch obsahuje číslo slotu; `remove` odvolává registraci a `active_cnt` počítá registrované kanály. Stejný příjemný konec může ve voliči zabírat nejvýše jeden slot; příjemný konec s jedním čekajícím (SPSC/MPSC) může být v daném okamžiku svázán pouze s jedním voličem; porušení kteréhokoli z omezení vrací `SelectError::AlreadySelected` a původní svázání zůstává zachováno. Příjemné konce s více čekajícími (MPMC) mohou sdílet více voličů. Volič může registrovat nejvýše `sel_state::SLOT_CAP` slotů; při překročení tohoto limitu vrací `add` `SelectError::Full`; odmítnutý `add` nemění bitmapu připravenosti a náklady na registraci nezávisí na počtu již registrovaných kanálů.

Blokující čekání používá `try_select`, `select`, `select_timeout`; asynchronní čekání používá `select_async`, `select_with_timer`; `select_timeout_async` pod `rt` využívá sdílený časovač. `Rr`, `Rand`, `Bias` v `SelectMode` určují pořadí skenování, když je více kanálů připraveno současně.

`SelectToken::slot_idx` vrací index slotu; `recv` vezme zprávu z příslušného přijímacího konce; pokud se token zlikviduje bez spotřeby, uvolní se předem zabráný slot.

`state` vrací `sel_state::SelState`, kterou volič sdílí s jednotlivými kanály; jiná vlákna ji mohou použít ke sledování stavu čekání (`is_waiting_sc`), protože samotný volič není mezi vlákny sdílen.

Když mají přijímači stejný typ, lze použít `TypedSelect`: v podpisu pevně určuje typ přijímače, za běhu funguje jako `Select` s `SelectMode::Rr`; sloty, bitové masky, skenování stejného typu i protokol probuzení jsou zcela shodné. Typový parametr pouze v době kompilace odmítá přijímače jiného typu. Rozhraní je stejné jako u `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; pod `rt` je navíc `select_timeout_async`. `TypedToken::slot_idx` vrací slot, `recv(&R)` odebere zprávu.

Následující ukázka odpovídá `examples/typed_select.rs`:

```rust
//! Ukázka použití `TypedSelect` s pevným typem na kanálech stejného druhu.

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

`Multiplex::new()` vytvoří isomorfní multiplexor více toků; `bounded_tx` a `bounded_tx_with_weight` napojí odesílací konec a vrátí `MTx`. Blokující vyprazdňování používá `try_recv`, `recv`, `recv_timeout`; asynchronní vyprazdňování používá `recv_async`, `recv_with_timer`; `recv_timeout_async` pod `rt` využívá sdílený časovač. Každý kanál se za kolo vyprázdní maximálně o tolik zpráv, kolik odpovídá váze; `DEFAULT_WEIGHT` je 128.

### Jednorázové kanály

`oneshot::channel()` vrací `(OneshotTx, OneshotRx)`. Odesílací `send(self, val)` lze zavolat pouze jednou; přijímač čte blokovací pomocí `try_recv`, `recv`, `recv_timeout`, nebo lze přímo použít jako `Future` či asynchronně čekat voláním `recv_with_timer`; po povolení `rt` jsou k dispozici `recv_timeout_async` a `bind_ui_wake`.

`OneshotPool::new(cap)` ukládá v cache až `cap` jáder; `channel()` je vyzuje a po dokončení vrací; následující žádosti mají přednost k opětovnému využití cachovaných jáder.

### Rozesílání uzavření

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` vrací `CloseHandle` a přijímací konec.

`CloseHandle` lze klonovat; `tx_cnt` vrací počet zbývajících handleů a `close` explicitně spotřebuje aktuální handle; `is_closed` u handleu odesílače hlásí, zda všechny příjemné konce již ukončily činnost. Při uvolnění posledního handleu vrací `recv` na příjemném konci chybu uzavření.

### Čekací skupiny

`WaitGroup::new`, `with_data`, `with_threshold` vytvoří čekací skupinu; `guard` odvozuje `WaitGuard`, jeho destruktor sníží počítadlo o jedničku; `set_threshold` dynamicky upravuje práh probuzení; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` slouží k dotazování a čekání; po povolení `rt` je navíc `bind_ui_wake`.

`InlineWaitGroup` bere práh jako konstantní generic, poskytuje `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` a lze ho přímo vložit do struktury.

### Měření paměti

`examples/mem_audit.rs` nainstaluje počítací alokační a pro každý typ kanálu výtiskuje přesně tři haldové alokační události: po konstrukci, po odeslání jedné zprávy a volné bloky držované po vyprazdnnění.

```sh
cargo run -p hio_chan --example mem_audit
```

Inlinovaná část se samostatně vypisuje přes `size_of`. Omezené prstence a bloky zpráv tvoří převážně haldovou část; handle a pole drah rozdělení tvoří převážně inlinovanou část.

### Unifikované operace a chyby

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` umožňují generickému kódu jednotně zpracovávat stejné typy konců.

Chyby se rozlišují podle operace: `TrySendErr` má `Full`, `Closed`; `SendErr` znamená, že všechny přijímací konce byly uzavřeny; `SendTimeoutErr` má `Timeout`, `Closed`; `TryRecvErr` má `Empty`, `Closed`; `RecvErr` znamená, že všechny odesílací konce byly uzavřeny; `RecvTimeoutErr` má `Timeout`, `Closed`. Zprávu lze ze všech chyb odeslání získat zpět přes `into_inner`.

## Podrobnosti testu výkonu

${ ./bench/detail.md }
