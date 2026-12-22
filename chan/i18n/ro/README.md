# hio_chan

Biblioteca de canale hio: același nucleu de cozi fără blocare oferă simultan puncte finale de blocare și puncte finale asincrone.

Tipul static este determinat la crearea canalului, iar punctele finale pot comuta direcția fără copiere. Nodurile de așteptare pentru suspendare și activare sunt fixate în viitoare sau în cadrele de stivă ale apelantului; trimiterea și primirea obișnuite nu alocă memorie de heap.

## Evaluarea performanței

${ ./bench.md }

## Caracteristici esențiale

- Nod de așteptare fixat pe stivă: `SingleWait` este încorporat în nucleul canalului; `WaitNode` apare direct ca câmp al `RecvFut` și `SendFut`; suspendarea asincronă și suspendarea blocantă împart aceeași mașină de stări, iar calea de așteptare nu empașetează.
- Tip static: `spsc`, `mpsc`, `mpmc` selectează la timpul de compilare implementarea cozii, cardinalitatea producției și a consumării, precum și registru de așteptare; `Single` și `Multi` marchează dacă mânerul poate fi clonat și partajat între fire.
- Interoperabilitate între puncte finale de blocare și asincrone: cele patru combinații de construcție acoperă trimitere/primire blocantă, asincronă și mixtă; `into_async`, `into_blocking` transferă direct proprietatea nucleului, fără copiere de date.
- Canal de unică utilizare cu o singură citire-scriere atomică: `oneshot` determină apartenența nucleului prin flagurile de ieșire ale emițătorului și receptorului; o rundă finalizată nu implică operații atomice la recepție; `OneshotPool` reutilizează nucleele pentru a evita alocări duplicate.
- Difuzare de închidere: `NullQueue` nu poartă mesaje, doar difuzează închiderea tuturor emițătorilor; `CloseHandle` este clonabil, iar eliberarea ultimului mâner sau un `close` explicit activează receptorul.
- Grup de așteptare compact: `WaitGroup` împachetează biții de așteptare, numărul de paze și contorul proprietar într-un singur cuvânt atomic de 64 de biți; `guard` și distrugerea pazei execută câte o actualizare atomică; `InlineWaitGroup` poate fi încorporat direct.
- Primitivă de rutare: `Select` înregistrează cu un bitmap evenimentele de sosire pentru cel mult 64 de canale; la depășirea acestei limite, atașează cuvinte de depășire pe măsură ce este necesar, suportând atât așteptare blocantă, cât și asincronă; când sloturile active sunt de același tip, scanarea completă a unei runde se realizează într-o funcție monomorfă. `TypedSelect` fixează tipurile receptorului în semnătură, iar la runtime parcurge aceeași rutare round-robin ca `Select`, utilizând parametrii de tip doar pentru a respinge la compilare receptoarele de tipuri incompatibile; `Multiplex` golește canalele izomorfe conform ponderii fiecărui canal.
- Canale în același fir: `*_local_async` returnează puncte finale `!Send`; compilatorul garantează că ambele capete rămân în același fir, iar nucleul dezactivează astfel toate gardurile de activare inter-nucleară.
- Protocolul de trezire este ales în funcție de platformă și capacitate: la construirea endpoint-urilor inter-thread, protocolul este determinat de `barrier::light_barrier_free()` și de capacitate; Linux înregistrează `membarrier` pentru accelerare, pe Windows endpoint-urile de mare capacitate și fără limită folosesc un protocol asimetric de tip „cale fierbinte cu zero bariere hardware + o singură reîmprospătare la nivel de proces pe partea de repaus", capacitățile mici (`cap <= ASYNC_SC_MAX_BOUND`, 256) și celelalte platforme păstrează SC simetric, a se vedea `shared::async_sc_bounded`.
- Integrare opțională în runtime: cu `rt` activat, activarea în același nucleu se face prin inserare LIFO cu 0 atomice, expirările reutilizează roata de timer de 4 KB, iar un cârlig la 1 Hz recuperează blocurile libere ale cozilor segmentate.

## Poarte de funcții

- Construire implicită (fără funcționalități): canale, endpoint-uri de blocare și asincrone, rutare, grupuri de așteptare, canale de o singură utilizare și broadcast la închidere
- `rt` (neimplicit): introduce [hio_exec](https://docs.rs/hio_exec); adaugă `send_timeout` și `recv_timeout` pentru endpoint-urile asincrone, precum și `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` și poarta de trezire UI
- `spin-stats` (neimplicit): contor local pe thread pentru selector (`spin_stat::Stats`, `take` și `record_*`), cu redirecționare către `hio_queue/spin-stats`; rutatorul înregistrează pe thread numărul de sonde de slot; când este dezactivat implicit, overhead-ul de contorizare este zero

Modulul `rt` în sine este `pub(crate)`, nefiind expus extern; după activare, doar `TrimSpare` este exportat prin rădăcina crate-ului, iar poarta de trezire UI este exportată prin modulul `ui_wake` și `ChanUiGate`.

Punctele finale asincrone nu depind de `rt`: `send` și `recv` produc viitoare fără empașare, iar `send_with_timer` și `recv_with_timer` acceptă orice viitor cu timer.

## Așezarea fișierelor

- `src/lib.rs`: declarații de module, reexporturi pentru puncte finale și tipuri de eroare, precum și trait-uri unificate `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp`.
- `src/error.rs`: tipuri de eroare pentru operații de canal și expirări.
- `src/block_tx.rs`: puncte finale de trimitere blocantă `Tx`, `MTx` și `WeakTx`.
- `src/block_rx.rs`: puncte finale de primire blocantă `Rx`, `MRx`, `WeakRx` și vederi de iterator.
- `src/async_tx.rs`: puncte finale de trimitere asincronă `AsyncTx`, `MAsyncTx` și viitorul de trimitere fără empașare `SendFut`.
- `src/async_rx.rs`: puncte finale de primire asincronă `AsyncRx`, `MAsyncRx` și viitorul de primire fără empașare `RecvFut`.
- `src/local.rs`: puncte finale în același fir `LocalTx`, `LocalRx` și viitoare `!Send` `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: constructor pentru un singur producător și un singur consumator, precum și aliazele de tip `Ring`, `One`, `Seg`.
- `src/mpsc.rs`: constructor pentru multi-producător, consumator unic, precum și aliasuri pentru tipurile `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/mpmc.rs`: constructor pentru multi-producător, multi-consumator, precum și aliasuri pentru tipurile `Ring`, `One`, `Seg`, `SegFifo`, `Null`.
- `src/flavor.rs`: definițiile statice de tip `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi`.
- `src/shared.rs`: nucleul `ChanShared`, izolează coada de contorul de referințe rece printr-o linie de memorie-cash de 128 de octeți.
- `src/wait/`: registrul de așteptare `WaitReg`, nodul de blocare `BlockNode`, nodul asincron `WaitNode` care poate fi fixat în viitor și `SingleWait` inline.
- `src/wait_multi.rs`: registru de așteptare pentru mai mulți așteptători `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` și `SelectRx`, inclusiv puncte de intrare asincrone și implementarea sloturilor.
- `src/typed.rs`: coaja de tip izomorfă `TypedSelect` și `TypedToken` pentru `Select`, care fixează receptorul cu parametri de tip la compilare.
- `src/sel_state.rs`: harta de biți fără blocare pentru sosire și starea de așteptare, partajate între `Select` și `Multiplex`.
- `src/mux.rs`: golire în lot ponderată `Multiplex`, `Mux` și `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: canal de unică utilizare `OneshotTx`, `OneshotRx` și piscina de nuclee `OneshotPool`.
- `src/null.rs`: coadă de difuzare de închidere fără memorie tampon `NullQueue` și `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` și `WaitGuard`.
- `src/stream.rs`: utilitare de curse cronometrate și stări de pollare reutilizabile `AsyncStream`, `AsyncSink`.
- `src/rt.rs`: modul privat sub trăsătura `rt`, oferă `TrimSpare` și cârlige de recuperare a blocurilor libere; doar `TrimSpare` este exportat prin rădăcina crate-ului.
- `src/ui_wake.rs`: `ChanUiGate`, poarta unidirecțională de trezire a interfeței utilizator sub caracteristica `rt`, reutilizează `SleepGate` din [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs).
- `src/spin_stat.rs`: modul de contorizare locală pe thread pentru selector în cadrul funcționalității `spin-stats` (`Stats`, `take` și `record_*`).
- `examples/basic.rs`: demonstrație completă de selecție blocantă și conversie din blocant în asincron.
- `examples/typed_select.rs`: demonstrație de selecție blocantă cu `TypedSelect` pentru canale de același tip.
- `examples/mem_audit.rs`: statistică a memoriei rezidente pentru canalele în repaus, raportând evenimente de alocare în trei categorii: după construcție, după o singură trimitere și după golire.

## Utilizare și interfață

Următorul exemplu complet corespunde `examples/basic.rs`:

```rust
//! Demonstrează hio_chan mixt blocant/asincron, selecția Select și expirările rt.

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
  // 1. MPSC blocant și Select multi-canal între fire de sistem.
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

  // 2. Producător blocant -> receptor asincron hio_exec, cu expirare pe roata de timer de 4 KB.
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

Ieșirea demonstrației produce două rânduri: `blocking select received: ["alpha", "beta"]` (ordinea depinde de secvența celor două fire de producție) și `hybrid async value: 42`. Al doilea segment necesită activarea funcției `rt`.

### Constructori

`hio_chan::spsc`, `mpsc`, `mpmc` exportează fiecare următoarele funcții:

- `bounded_block(cap)`: inel cu limită, trimitere blocantă și primire blocantă.
- `bounded_async(cap)`: inel cu limită, trimitere asincronă și primire asincronă.
- `bounded_block_async(cap)`: inel cu limită, trimitere blocantă și primire asincronă.
- `bounded_async_block(cap)`: inel cu limită, trimitere asincronă și primire blocantă.
- `one_block()`, `one_async()`: coadă de predare cu capacitatea 1.
- `unbounded_block()`, `unbounded_async()`: coadă segmentată fără limită.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: varianta FIFO globală a cozii segmentate fără limită (`SegFifo`), garantată prin număr de bilet, care asigură ordinea de primire indiferent de toți producătorii și după mutarea mânerului în alt fir; prețul este o singură linie de bilet partajată de mai mulți producători. Disponibilă în `mpmc` și `mpsc`.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: canale în același fir pentru `spsc` și `mpsc`, care returnează `LocalTx` și `LocalRx`.
- `mpsc` și `mpmc` oferă în plus `null_block()`, `null_async()`: canal de difuzare de închidere, care returnează `CloseHandle` și punctul final de primire.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` și `new::<F, S, R>()`: construiesc un endpoint dintr-un `Flavor` personalizat; `build_sc` impune protocolul de trezire pe ambele capete.

Constructorii returnează aliasuri pentru perechile de endpoint-uri: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` și `AsyncBlockPair<F>`; `spsc` și `mpsc` au în plus `LocalPair<F>` pentru același thread.

`Seg` din `mpsc::unbounded_block()`, `mpsc::unbounded_async()` și `mpsc::unbounded_local_async()` este o coadă fără limită partajată pe fire de producere: trimiterea în interiorul aceluiași fir de producător este strict FIFO, iar între producători diferiți nu există nicio garanție de ordine. Divizarea se face pe fir, nu pe mâner de trimitere, deci după mutarea unui mâner `MTx` sau `MAsyncTx` într-un alt fir, mesajele anterioare ale acelui mâner pot fi primite după cele emise de firul nou. Pentru a păstra ordinea per mâner după o mutare între fire, fie fixați mânerul într-un singur fir pentru trimitere, fie sincronizați trimiterile în mod explicit.

Pentru ordonare globală, folosiți `mpsc::unbounded_block_fifo()` sau `mpsc::unbounded_async_fifo()` (`SegFifo`): păstrează un singur lanț de bilete, receptorul vede mesajele tuturor producătorilor în ordinea trimiterii, iar mutarea mânerului între fire nu produce dezordine; prețul este faptul că fiecare trimitere de la orice producător concurează pe aceeași linie de memorie-cash a biletelor, iar throughput-ul scade odată cu numărul de producători. Dacă priorizați throughput-ul și depindeți doar de ordinea internă a unui fir, folosiți `Seg` implicit.

`Seg` din `mpmc::unbounded_block()` și `mpmc::unbounded_async()` este de asemenea împărțit pe benzi după thread-ul producător: 16 benzi independente `MpmcSeg` gestionează fiecare mai mulți producători și mai mulți consumatori, iar consumatorii scanează ciclic între benzi. În cadrul aceluiași thread producător ordinea este FIFO, între producători diferiți nu există ordine; efectul mutării handle-ului între thread-uri este același ca la `mpsc`. Când este nevoie de ordine între thread-uri pentru un singur handle sau de ordine globală a numerelor de tichet, se folosesc `mpmc::unbounded_block_fifo()` și `mpmc::unbounded_async_fifo()` (`SegFifo`), care revine la un singur lanț `tail`/`head`, cu prețul că toate thread-urile concurează pe aceeași linie de numere de tichet.

Cele 16 benzi ale celor două `Seg` implicite sunt instalate la cerere, fiecare cache-uind doar 1 / 2 blocuri de rezervă; un canal gol reședă aproximativ 1,2 KB (MPSC) și 0,9 KB (MPMC), iar o singură bandă `SegFifo` ocupă aproximativ 2,0 KB și 1,4 KB (încărcătură `u64`). Benzile nefolosite nu alocă blocuri de mesaje; fiecare bandă de producător instalează carcasa și alocă primul bloc abia la prima trimitere (în cazul `u64`: carcasă de 512 octeți, bloc de 2072 / 1024 octeți); consumatorii scanează pe baza hărții de biți `used`, iar un producător aflat pe o bandă cu număr mare este sondat doar pe acea bandă. Când există multe canale și puține fire de trimitere, preferați `Ring` sau `SegFifo`.

### Puncte finale de blocare

`Tx`, `MTx` oferă `try_send`, `send`, `send_timeout`, `send_batch` și `send_batch_vec`; `Rx`, `MRx` oferă `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

Ambele capete au interogări de stare `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt`; `into_async` convertește în punct final asincron. `downgrade` pentru `MTx`, `MRx` produce `WeakTx`, `WeakRx`; mânerul slab nu prelungește durata de viață a canalului.

### Puncte finale asincrone

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` oferă `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, precum și `send_with_timer`, `recv_with_timer`. După activarea `rt`, există în plus `send_timeout`, `recv_timeout`, `bind_ui_wake` și `register_reclaim`. `downgrade` de la `MAsyncTx`, `MAsyncRx` produce `WeakAsyncTx`, `WeakAsyncRx`; mâinile slabe nu prelungesc durata de viață a canalului.

`AsyncTx` și `AsyncRx` folosesc un registru cu un singur slot de așteptare; `send`, `recv` și variantele lor cu temporizare împrumută exclusiv `&mut self`, astfel încât același endpoint poate avea un singur `future` suspendat; `MAsyncTx` și `MAsyncRx` folosesc un registru cu mai mulți așteptători, dar rămân pe `&self`, permițând așteptarea concurentă.

`AsyncStream` și `AsyncSink` împrumută exclusiv, la construcție, `AsyncRx`, respectiv `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`), păstrând starea `future` între apeluri de polling, pentru ca bucla `select` să o interogheze repetat pentru trimitere și primire.

### Canale în același fir

Când ambele capete sunt folosite în același fir, gardurile protocolului de activare reprezintă doar un cost. Constructorii precum `spsc::bounded_local_async`, `mpsc::bounded_local_async` returnează `LocalTx`, `LocalRx`, al căror `PhantomData<Rc<()>>` face ca punctele finale și viitoarele produse de `send`, `recv` să fie `!Send`; compilatorul refuză mutarea între fire, iar nucleul omite astfel `sc_fence`, `light_barrier` și gardurile de margine de așteptare.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// În același fir se poate trimite și primi direct fără blocare; la execuție alternativă nu se suspendă niciodată.
tx.try_send(1).expect("loc liber");
assert_eq!(rx.try_recv().expect("în coadă"), 1);

// Când inelul e plin, viitorul de trimitere înregistrează activare și așteaptă cealalt capăt din același fir să degreueze.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` oferă `try_send`, `send`, `try_send_batch` și interogări de stare; `LocalRx` oferă `try_recv`, `recv`, `try_recv_batch` și interogări de stare. `LocalTx` din `mpsc` poate fi `clone`-at în același fir; cel din `spsc` nu este clonabil.

Punctele finale în același fir nu oferă trimitere/primire blocantă, `into_blocking`, mâneri slabi, înregistrare în `Select` sau `register_reclaim`: aceste interfețe ar transfera nucleul altor fire sau ar introduce o graniță inter-fire, contrar premizei de garduri nule.

### Protocol de activare

Endpointurile cross-thread au două rute pentru închiderea marginilor Dekker; la construcție se alege una dintre ele în funcție de platformă și capacitate (`shared::async_sc` / `shared::async_sc_bounded`); endpointurile blocante și cele asincrone respectă aceeași regulă, doar construcția mixtă fixează endpointul blocant pe varianta asimetrică:

- Asimetric: pe calea fierbinte, producătorul execută doar `light_barrier`; pe Linux cu `MEMBARRIER_CMD_PRIVATE_EXPEDITED` înregistrat (sau pe Windows) acesta devine `compiler_fence`, adică zero garduri hardware per mesaj; partea de așteptare suportă un singur `heavy_barrier` la nivel de proces (`SYS_membarrier` / `FlushProcessWriteBuffers`).
- Simetric SC: ambele capete execută câte un `fence(SeqCst)` între publicare și sondare, aproximativ 7,5 ns per mesaj, dar așteptarea nu necesită reîmprospătare la nivel de proces.

Fiecare schemă asimetrică economisește două bariere pe mesaj, cu un preț suportat doar la oprirea efectivă. La rată de oprire scăzută, este mai rapidă (scenariu de debit −25% −44%), dar la oprire densă este mai lentă de 1,5–1,6 ori (forma ping-pong cu capacitatea 1). Prin urmare, valoarea implicită pentru punctele finale limitate este: `cap <= ASYNC_SC_MAX_BOUND` (256) folosește SC, `cap > 256` și punctele finale nelimitate folosește protocolul asimetric implicit al platformei; `Multiplex` alege latura pentru fiecare flux în funcție de propria sa capacitate. Scenariile `chan/rt_*_park` conțin linii de comparație `_asym`, scenariile `chan/rt_*_b100` conțin linii de comparație `_sc`, iar `./tool/benchGuard.js` se folosește de raportul median al acestora pentru a garanta ambele capete ale acestei reguli.

### Selecție

`Select::new(mode)` creează un selector; `add` returnează `Result<usize, SelectError>`, iar în caz de succes include numărul slotului; `remove` anulează înregistrarea, iar `active_cnt` numără canalele înregistrate. Același endpoint de primire poate ocupa cel mult un slot într-un selector; endpointurile de primire cu un singur așteptător (SPSC/MPSC) pot fi legate la un singur selector în același timp; încălcarea oricăreia dintre aceste constrângeri returnează `SelectError::AlreadySelected`, legătura existentă rămânând neschimbată. Endpointurile de primire cu mai mulți așteptători (MPMC) pot fi partajate de mai multe selectoare. Un selector poate înregistra cel mult `sel_state::SLOT_CAP` sloturi; la depășirea acestei limite, `add` returnează `SelectError::Full`; un `add` respins nu modifică bitmap-ul de disponibilitate, iar costul înregistrării este independent de numărul de canale deja înregistrate.

Așteptarea blocantă folosește `try_select`, `select`, `select_timeout`; așteptarea asincronă folosește `select_async`, `select_with_timer`, iar `select_timeout_async` reutilizează roata de timer sub `rt`. `Rr`, `Rand`, `Bias` din `SelectMode` determină ordinea de scanare când mai multe canale sunt gata simultan.

`SelectToken::slot_idx` returnează numărul de slot; `recv` extrage mesajul din punctul final de primire corespunzător; dacă token-ul este distrus neconsumat, slotul rezervat este eliberat.

`state` returnează `sel_state::SelState` partajat între selector și fiecare canal; alte fire îl pot folosi pentru a observa starea de așteptare (`is_waiting_sc`), deoarece selectorul în sine nu este cross-thread.

Când mai multe tipuri de receptoare sunt identice, se poate folosi `TypedSelect`: acesta fixează tipul receptorului în semnătură, iar la rulare este un `Select` care folosește `SelectMode::Rr`; sloturile, bitmap-ul, scanarea pe tipuri identice și protocolul de trezire sunt complet identice; parametrul de tip servește doar la respingerea la compilare a receptorilor de tipuri diferite. Interfața este aceeași cu `Select`: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`, iar în modul `rt` este disponibil și `select_timeout_async`. `TypedToken::slot_idx` returnează slotul, iar `recv(&R)` extrage mesajul.

Demonstrația de mai jos corespunde `examples/typed_select.rs`:

```rust
//! Demonstrație de utilizare a `TypedSelect` cu tip fix pe canale de același tip.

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

`Multiplex::new()` creează un multiplexor de fluxuri izomorfe; `bounded_tx` și `bounded_tx_with_weight` atașează puncte finale de trimitere și returnează `MTx`. Golirea blocantă folosește `try_recv`, `recv`, `recv_timeout`; golirea asincronă folosește `recv_async`, `recv_with_timer`, iar `recv_timeout_async` reutilizează roata de timer sub `rt`. Fiecare canal golește cel mult ponderi mesaje pe rundă; `DEFAULT_WEIGHT` este 128.

### Canal de unică utilizare

`oneshot::channel()` returnează `(OneshotTx, OneshotRx)`. Metoda `send(self, val)` a emițătorului poate fi apelată o singură dată; receptorul poate citi în bloc prin `try_recv`, `recv` și `recv_timeout`, sau poate fi folosit direct ca `Future` ori poate apela `recv_with_timer` pentru așteptare asincronă; după activarea `rt` sunt disponibile `recv_timeout_async` și `bind_ui_wake`.

`OneshotPool::new(cap)` cache-uiază cel mult `cap` nuclee; `channel()` preia un nucleu și îl restituie la finalizare, cererile ulterioare reutilizând preferential nucleele din cache.

### Difuzare de închidere

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` returnează `CloseHandle` și punctul final de primire.

`CloseHandle` poate fi clonat; `tx_cnt` returnează numărul de handle-uri rămase, iar `close` consumă explicit handle-ul curent; `is_closed` al handle-ului de trimitere raportează dacă toate endpointurile de primire s-au închis. La eliberarea ultimului handle, `recv` de pe endpointul de primire returnează o eroare de închidere.

### Grup de așteptare

`WaitGroup::new`, `with_data` și `with_threshold` creează un grup de așteptare; `guard` derivă `WaitGuard`, care decrementează contorul la distrugere; `set_threshold` ajustează dinamic pragul de trezire; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout` și `wait_async` permit interogarea și așteptarea; după activarea `rt` este disponibil și `bind_ui_wake`.

`InlineWaitGroup` specifică pragul printr-un tip generic constant, oferă `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout` și poate fi încorporat direct într-o structură.

### Măsurare a memoriei

`examples/mem_audit.rs` instalează un alocator de numărat și tipărește trei evenimente exacte de alocare de heap pentru fiecare tip de canal: după construcție, după trimiterea unei singure mesaje și blocurile de rezervă încă deținute după golire.

```sh
cargo run -p hio_chan --example mem_audit
```

Părțile încorporate sunt tipărite separat cu `size_of`. Inelele cu limită și blocurile de mesaje sunt predominant în memoria de heap, iar mânerii și array-urile de benzi partajate sunt predominant în memoria încorporată.

### Operații și erori unificate

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` permit codului generic să trateze uniform punctele finale de același tip.

Erorile sunt distincte pe operație: `TrySendErr` are `Full`, `Closed`; `SendErr` indică închiderea tuturor receptorilor; `SendTimeoutErr` are `Timeout`, `Closed`; `TryRecvErr` are `Empty`, `Closed`; `RecvErr` indică închiderea tuturor emițătorilor; `RecvTimeoutErr` are `Timeout`, `Closed`. Toate erorile de trimitere eșuată permit recuperarea mesajului prin `into_inner`.

## Detalii evaluare de performanță

${ ./bench/detail.md }
