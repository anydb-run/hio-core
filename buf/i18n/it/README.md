# hio_buf

Layer di buffer di base del runtime hio, che fornisce storage allineato, viste compatte, proprietà locale non atomica, pool di blocchi allineati a pagina e combinatore di lettura/scrittura senza boxing per un event loop monocore.

Le chiamate di lettura/scrittura a completamento impongono che, mentre il kernel detiene il buffer, lo spazio utente non trattiene un puntatore esclusivo; al ritorno il buffer va riconsegnato invariato. `hio_buf` cristallizza questi vincoli nel tipo: l'indirizzo resta stabile per l'intera lifetime, la proprietà viene ceduta per intero e poi ricostruita, e né un fallimento né un annullamento producono perdite di allocazione.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Nessun alias alla consegna: il token detiene la proprietà dell'intero blocco; durante l'uso da parte del kernel non vi sono riferimenti pendenti.
- Indirizzo stabile: il payload inline viene promosso a blocco condiviso prima della consegna al kernel; il trasferimento del token non invalida i puntatori.
- Vista compatta: gli offset sono conservati in `u32`; i tagli ripetuti non allocano.
- Conteggio non atomico: all'interno di una singola core si usa un intero normale per mantenere il numero di proprietari, evitando istruzioni atomiche.
- Proprietario mutabile compatto: `LocalBufMut` usa un `Backing` con tag per comprimere "allocazione nuda" e "header condiviso" in 32 byte; il reperimento della frontiera non richiede più un campo base separato.
- Freeze con singola allocazione: `LocalBufMut::with_shared_cap` alloca header e payload in un colpo; il successivo `freeze` trasferisce semplicemente l'header già esistente, eliminando la seconda allocazione.
- Statistiche dei blocchi attivi: `BufPool::total_live_block_cnt` aggrega il numero di blocchi in uso tra le cinque classi di dimensione.
- Pooling a copia zero: il congelamento trasferisce solo la proprietà; i blocchi vengono restituiti al rilascio dell'ultima vista, le intestazioni sono cacheate e riusate all'interno del pool; in condizioni stazionarie il congelamento non comporta allocazioni.
- Handle di pooling compatti: `PooledBuf` e `ManagedBuf` occupano sempre 24 byte; lunghezza, livello e marcatore dello slot vengono compressi in un unico `u32`.
- Recupero delle aree inattive: in base al picco attivo si decide se dissociare la mappatura o scartare le pagine residenti in loco.
- Dimensione pagina unificata: `page_byte` legge la pagina base del processo; `io_align` sceglie il maggiore tra la pagina base e `ALIGN_4K`; `page_round_up` / `page_round_down` servono al mapping dei blocchi pagina e agli span di reperimento; le pagine da 16 KiB di Apple Silicon non vengono trattate come 4 KiB.
- Il fallimento non perde il buffer: i combinatori restituiscono errore e buffer insieme.
- Di default `no_std` + `alloc`: compila anche per target bare-metal (senza SO); `std` aggiunge solo le conversioni di errore della standard library.

## Disposizione dei file

- `src/lib.rs`: esportazione dei moduli; tutti i tipi pubblici sono importati dalla radice del crate.
- `src/error.rs`: `BufError` e la conversione verso `io::Error`.
- `src/sys.rs`: syscalls private e cache della dimensione pagina, hint per pagine grandi, mapping e rilascio dei blocchi pagina, scarto delle pagine residenti.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e i trait di estensione per il taglio su entrambi i lati di lettura/scrittura, `IoBufExt` e `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` e i token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` e `ManagedBuf` per il riuso dei buffer di ricezione gestiti nei backend di rete; `new` risolve `buf_len` in una classe di dimensione alla costruzione e la memorizza; `acquire` prende in prestito un blocco direttamente da quella classe e segnala "non supportato" se si supera la classe massima.
- `src/comb.rs`: quattro trait di combinatore, oltre a `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: dimostrazione completa ed eseguibile.

## Utilizzo e interfacce

```rust
//! Panoramica del nucleo di `hio_buf`: storage allineato e viste compatte, proprietà locale non atomica,
//! pool di blocchi allineati a pagina e combinatore di flusso in regime di prestito,
//! il tutto guidato da un semplice executor single-file su un trasporto simulato a frammenti.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Guida `fut` a completamento sul thread corrente.
///
/// Ogni trasporto simulato qui sotto termina senza attendere una wake; un busy loop è sufficiente.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fonte a frammenti: una singola `read` produce al massimo `frag` byte.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    // SAFETY: la copia sottostante inizializza esattamente `0..take` e il medesimo intervallo viene esposto da `set_len`.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: a partire da `pos` nel payload ci sono `take` byte leggibili,
    // e il buffer di destinazione contiene `buf_cap()` byte scrittabili.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: la copia qui sopra ha inizializzato esattamente i primi `take` byte.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Destinatario a frammenti: una singola `write` accetta al massimo `frag` byte.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: dopo lo split ogni buffer proprietario corrisponde a una voce valida,
      // e `take` cade ancora all'interno dell'intervallo leggibile.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` è l'unico token non restituito in questa chiamata.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Fonte gestita: `fill_buf` concede in prestito una finestra di al massimo `frag` byte.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Storage allineato e viste compatte. `slice_mut` apre una finestra scrivibile,
  // `read_exact` la riempie, `into_inner` restituisce la proprietà, poi `slice`
  // legge il prefisso inizializzato senza una seconda allocazione.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Due buffer proprietari vengono uniti in un vettore scatter-gather per una singola chiamata.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, cnt, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(cnt, 12);
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Proprietà locale. Il prefisso congelato e la coda congelata condividono la stessa allocazione,
  // il slicing non produce copie; il blocco viene recuperato quando diventa l'unico proprietario.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Pool di blocchi pagina. Prendere il blocco della classe più piccola adatta, riempirlo con letture a frammenti e congelare senza copia;
  // alla dismissione della vista congelata il blocco viene restituito; le regioni di blocchi pagina inattive vengono smappate al prossimo trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Combinatore in prestito. `read_exact` riempie la fonte a frammenti, `write_all` svuota il destinatario a frammenti,
  // `copy_managed_pooled` fa transitare la finestra del lettore gestito sullo stesso blocco pool.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

Per una demo completa ed eseguibile, consultare [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfacce

### Storage allineato

L'indirizzo iniziale di `AlignedBuf` è allineato a `ALIGN_4K` (4096 byte); la struct occupa 24 byte ed è destinata a letture e scritture dirette. Detiene l'allocazione dell'intero blocco, può essere spostata tra thread, ma non condivide byte scrivibili.

- `try_with_cap` / `with_cap`: alloca `cap` byte con lunghezza visibile nulla; quando il layout non è rappresentabile, il primo restituisce `BufError::CapOverflow`, il secondo panica.
- `with_zeroed`: alloca `cap` byte e li inizializza a zero; la lunghezza visibile è pari alla capacità.
- `from_slice`: alloca e copia `src`; la lunghezza visibile è pari alla lunghezza della slice.
- `cap` / `len` / `is_empty`: capacità, lunghezza visibile e verifica dell'essere vuoto.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: indirizzo del primo byte e prefisso visibile.
- `clear` / `truncate` / `set_len`: nascondono tutti i byte, troncano o regolano la lunghezza visibile; `set_len` è `unsafe` e il chiamante deve garantire che la nuova lunghezza non superi la capacità.

Il valore vuoto usa un puntatore pendente con indirizzo `ALIGN_4K`; una slice di lunghezza zero è comunque legittima. `Deref`, `AsRef` e `AsMut` puntano tutti al prefisso visibile. Il token `IoBuf` è composto da indirizzo, capacità e lunghezza; `IoBufMut` trasferisce al kernel anche l'intera capacità.

### Vista compatta

`Slice<B>` conserva `start..end` sul buffer sottostante; i due offset sono compressi in `u32`. `Slice<Vec<u8>>` occupa esattamente 32 byte su target a 64 bit e 20 byte su target a 32 bit; il rislicing non alloca.

- `Slice::new` / `new_mut`: verificano l'intervallo rispettivamente rispetto al prefisso inizializzato e alla capacità scrivibile; al di fuori dei limiti restituisce `BufError::SliceOutOfBound`, se l'offset finale non rientra in `u32` restituisce `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperano o prendono in prestito il proprietario; le ultime due escono dalla vista.
- `start` / `end` / `range`: offset assoluti della vista nel buffer sottostante.
- `flatten`: fonde due livelli di vista in uno, con offset relativi al buffer più esterno.
- `IoBufExt::try_slice` / `slice`: estrae una vista da ogni buffer di sola lettura; `slice` panica se l'intervallo è fuori limiti.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: estrae una vista scrivibile da ogni buffer scrivibile.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: alla disassemblazione l'indirizzo sottostante viene portato all'inizio visibile, il token detiene l'allocazione dell'intero blocco e al restauro la stessa vista viene ricostruita dal token.

### Vettore a due segmenti

`IoPair<A, B>` è una coppia di due buffer con campi pubblici; un'unica chiamata consente di inviare entrambi i segmenti.

- `new` / `into_inner`: incapsula e recupera i due proprietari.
- `IoVecBuf`: `vec_len` è sempre 2; `total_len` è la somma delle due lunghezze inizializzate; `into_raw_vec` scrive al massimo due voci.
- `IoVecBufMut`: `total_cap` è la somma delle due capacità; `into_raw_mut_vec` scrive al massimo due voci scrivibili; `set_vec_len` riempie prima il primo segmento e poi alloca il secondo.

Dopo la disassemblazione del primo buffer, il token è tenuto da una guardia; se la disassemblazione del secondo panica, la guardia ripristina il primo, senza perdite né rilasci duplicati.

### Proprietario locale

`LocalBuf` e `LocalBufMut` appartengono a una singola core; il conteggio di riferimento è in `Cell<u32>` e i tipi sono marcati come né `Send` né `Sync`.

`LocalBuf` ha tre modalità di archiviazione: i payload non superiori a `INLINE_CAP` (23 byte) risiedono inline nel valore; i payload statici prendono in prestito `&'static [u8]`; i payload più grandi vengono collocati in un blocco condiviso. I blocchi condivisi hanno due tipi di header: il blocco normale colloca i 16 byte di `RcShared` e il payload nella stessa allocazione, mentre l'header separato `DetachedShared` viene allocato a parte e punta a un blocco grezzo di dimensione esatta. Solo `LocalBuf` implementa `Clone`: i payload inline vengono copiati byte per byte, quelli statici sono condivisi, e i blocchi condivisi incrementano il contatore di uno.

`LocalBuf` implementa `Deref<Target = [u8]>` e `AsRef<[u8]>`, mentre `LocalBufMut` aggiunge anche `DerefMut` e `AsMut<[u8]>`.

- `INLINE_CAP`: limite massimo del payload inline, costante 23.
- `new` / `from_static`: il valore vuoto non alloca; il payload statico non viene copiato.
- `copy_from_slice`: copia il payload nel valore inline o in un blocco condiviso normale.
- `from_vec`: i payload non superiori a `INLINE_CAP` vengono copiati inline; i payload più grandi rilevano direttamente l'allocazione heap del `Vec`, senza copia né riallocazione; i vettori vuoti sono trattati come copia ordinaria e rilasciati autonomamente.
- `len` / `is_empty` / `as_slice`: byte visibili.
- `slice`: il payload inline viene copiato in un nuovo valore inline; payload statici e blocchi condivisi sono condivisi senza copia; per il blocco condiviso si incrementa prima e poi si sposta il puntatore.
- `split_to` / `split_off`: divide i byte visibili in due al punto specificato; il blocco condiviso incrementa solo il riferimento e sposta il puntatore, il payload inline viene copiato in loco.
- `try_into_mut`: ha esito positivo solo quando il payload è un blocco condiviso normale o un blocco a intestazione separata con `ref_cnt == 1`; i casi inline, statici, ancora con altri proprietari e i blocchi poolizzati vengono restituiti invariati. Un blocco a intestazione separata si distacca anche dall'intestazione, ripristinandosi come buffer scrivibile senza intestazione all'indirizzo base e alla capacità originali. Al successo, se `len > 0` l'intervallo da `ptr` alla fine del blocco è interamente scrivibile; se `len == 0` il prefisso viene riciclato direttamente.

`IoBuf::into_raw` di `LocalBuf` promuove prima il payload inline non vuoto a blocco condiviso, in modo che il trasferimento del token non invalidi l'indirizzo passato al kernel; l'inline vuoto restituisce un indirizzo pendente di lunghezza zero. Il token `LocalRaw` detiene integralmente il valore originale; `from_raw` lo recupera direttamente.

`LocalBufMut` non prevede un percorso inline né implementa `Clone`: `with_cap`, quando `cap > 0`, alloca direttamente un blocco raw senza intestazione di esattamente `cap` byte, senza alcuna intestazione aggiuntiva, così una richiesta di 4 KiB corrisponde alla classe di dimensione 4 KiB dell'allocatore; con `cap == 0` non alloca, come `new`. La deallocazione esclusiva rilascia il blocco raw direttamente.

- `new` / `with_cap` / `with_shared_cap`: crea un valore vuoto, alloca un blocco grezzo di esattamente `cap` byte, oppure alloca in un'unica operazione l'header condiviso e il payload, da trasferire direttamente alla successiva `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: lunghezza visibile, capacità, verifica dell'essere vuoto e spazio scrivibile residuo.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lettura/scrittura dei byte visibili e regolazione della lunghezza; `set_len` è `unsafe`.
- `clear`: nasconde tutti i byte e, qualora sia l'unico proprietario, accredita il prefisso liberato in testa al blocco alla capacità; un blocco a intestazione separata si distacca anche dall'intestazione, ripristinandosi in stato senza intestazione.
- `reserve`: se la capacità residua è sufficiente, non alloca; se è l'unico proprietario e l'intero blocco basta, riporta il prefisso in testa al blocco e lo ricicla; altrimenti alloca un nuovo blocco raw con capacità pari al massimo tra `len + additional`, `GROW_MIN` (64) e il doppio della capacità precedente, poi copia il prefisso.
- `put_slice` / `put_u8`: assicurano prima lo spazio, poi aggiungono.
- `split_to_frozen` / `freeze`: congela i primi `at` byte oppure l'intero segmento in un `LocalBuf` in sola lettura, condividendo lo stesso blocco con il valore mutabile a intervalli non sovrapposti; un blocco senza intestazione, alla prima condivisione, riceve un'intestazione separata; `freeze`, per payload non superiori a `INLINE_CAP`, passa a una copia inline e rilascia il blocco raw.

`LocalMutRaw` è il token passato al kernel; `into_raw` di `LocalBufMut` trasferisce il prefisso visibile, `into_raw_mut` trasferisce l'intera capacità.

### Dimensione pagina e allineamento

`ALIGN_4K` (4096) è solo l'allineamento minimo per I/O diretto; non è uguale alla pagina base del kernel: su Apple Silicon la pagina base è 16 KiB, su alcune arm64 Linux è 64 KiB. La lunghezza di mapping di `PageArena`, lo span di reperimento di `discard_range` e gli offset `F_NOCACHE`/scrittura diretta nei backend vanno tutti calcolati sulla pagina base.

- `page_byte`: la pagina base del processo corrente, risolta su Unix tramite `sysconf(_SC_PAGESIZE)`; con `feature = "std"` si cachea una sola volta usando `OnceLock`; nelle build `no_std + alloc` viene interrogata a ogni chiamata senza `OnceLock`; su Windows, Miri e bare-metal si fa fallback a `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; I/O diretto e trasferimenti senza cache a livello descrittore usano questa granularità unificata.
- `page_round_up` / `page_round_down`: arrotonda una lunghezza al rialzo/rialzo per intere pagine base; in caso di overflow all'arrotondamento al rialzo il valore satura a `usize::MAX`, e qualsiasi allocazione necessaria viene comunque rifiutata dai controlli di layout。
- `PageArena`: `try_new` arrotonda la capacità al rialzo per intere pagine base; `len` è sempre un multiplo intero della pagina base; `discard_range` restringe solo verso l'interno per intere pagine base, così un range che attraversa pagine non corrompe dati di sottopagine ancora vive.

### Pool di blocchi di pagina

`SizeClass` è un insieme di cinque classi di dimensione blocco; `CLASS_CNT` è 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` è rispettivamente 1, 2, 4, 16 e 64 KB.
- `block_per_arena`: le prime tre classi hanno 64 blocchi per area di pagina, `K16` ne ha 32, `K64` ne ha 16.
- `arena_byte_len`: dimensione del blocco per numero di blocchi, sempre un multiplo intero di 4 KB.
- `for_size`: la classe minima in grado di contenere la dimensione data; restituisce `None` per zero o oltre 64 KB.

`PoolCfg` descrive la strategia di recupero; `new` per impostazione predefinita non conserva aree di blocchi di pagina: si recupera solo dopo due battute consecutive inattive.

- `with_min_keep_arena` / `min_keep_arena`: numero minimo di aree di blocchi di pagina da conservare per classe a riposo.
- `with_idle_tick_min` / `idle_tick_min`: quante battute inattive consecutive sono necessarie prima di consentire il recupero.

`BufPool` detiene, all'interno di un singolo nucleo, cinque ranghi di blocchi di pagina; ogni rango è mappato direttamente dal kernel e lo stato dei blocchi è compresso in una bitmap `u64`: i bit di disponibilità dei primi 64 ranghi sono inline sul bucket, quelli successivi vanno in una bitmap supplementare. Allocazione e rilascio sono sul percorso caldo inline; al rilascio, solo quando un rango passa da completamente pieno ad avere blocchi liberi si scrive il bit di disponibilità, in tutti gli altri casi la bitmap non viene toccata. Lo stato del bucket è custodito in un `UnsafeCell`: ogni operazione prende un prestito esclusivo una sola volta all'interno della stessa chiamata e lo termina immediatamente, senza generare conflitti di prestito né pagare il controllo runtime di `RefCell`; `handle_cnt` è collocato come primo campo della struct, condividendo la prima cache line con il conteggio di `Rc` e il campo caldo del primo bucket; il percorso di rilascio lo legge prima di decidere se accedere allo stato dei liberi.

- `new` / `with_cfg` / `cfg`: crea il pool e legge o imposta la configurazione.
- `alloc` / `alloc_for`: presta un blocco della classe specificata o della classe minima per la dimensione data; quest'ultimo restituisce `None` per zero o dimensioni eccessive.
- `trim_idle_rss`: riceve una lettura monotona in nanosecondi e stima il livello massimo tramite una media mobile esponenziale pesata su interi; rimuove le mappature delle aree di blocchi di pagine inattive oppure scarta in situ le pagine residenti, rilasciando al contempo le intestazioni congelate in cache; restituisce il numero di risorse recuperate.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: conteggio dei blocchi attivi per singolo livello o complessivi, delle arene mappate e dei byte mappati.
- La clonazione incrementa solo il conteggio degli handle; quando l'ultimo handle viene rilasciato, le aree completamente inattive vengono dissociate immediatamente, mentre le aree ancora attive si liberano alla restituzione dell'ultimo blocco.
- `PoolInner` implementa `ReclaimHook`; `on_reclaim` di `BufPool` inoltra a `trim_idle_rss`; il criterio di `has_reclaim` coincide con il margine in steady-state di `trim_idle_rss`: le aree di blocchi di pagine che in steady-state conservano pagine e hanno già scartato le pagine residenti non sono considerate recuperabili, e il ciclo di inattività può andare in sonno prolungato.
- `reclaim_weak`: restituisce un `Weak<dyn ReclaimHook>` legato allo stato condiviso del pool. L'hook vive per la durata della regione di blocchi pagina; quando il driver registra l'hook di reperimento non è più necessario trattenere un `Rc<BufPool>` che esisterebbe solo per il `Weak`.

`PooledBuf` è un blocco scrivibile prestato; la distruzione, il congelamento o il rilascio del token restituiscono il blocco all'area.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lunghezza visibile, dimensione del blocco, classe e regolazione della lunghezza.
- `as_slice` / `as_mut_slice` / `set_len`: byte visibili e regolazione `unsafe` della lunghezza.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: vista non inizializzata dell'intero blocco e indirizzo del primo byte, non soggetta al troncamento di `len`; i chiamanti che preservano headroom/tailroom possono indirizzare direttamente qualsiasi offset anche a `len` pari a zero, senza dover memorizzare autonomamente l'indirizzo di base. `as_uninit_mut` è un metodo `unsafe` e il chiamante deve garantire che il prefisso visibile rimanga inizializzato.
- `open_mut`: estende la lunghezza visibile fino a `offset + need` quando necessario e restituisce una slice scrivibile, omettendo la cancellazione a zero ridondante dei blocchi già completamente inizializzati; pone a zero la regione non scritta in coda solo quando la semantica a blocchi completi è stata precedentemente compromessa da scritture tramite una view non inizializzata.
- `freeze`: congela i byte visibili in un `LocalBuf` e sostituisce l'intestazione con un'intestazione di blocco dotata di callback di rilascio personalizzata; l'intestazione viene prelevata dalla cache del pool e restituita in cache alla distruzione dell'ultima vista; in condizioni stazionarie né il congelamento né il rilascio comportano allocazioni. Anche se tutti gli handle del pool vengono rilasciati, il blocco viene restituito all'area di blocchi di pagine corretta; i valori nulli vengono restituiti direttamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; il token `PooledRaw` detiene l'intero blocco.

### Combinatori

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` sono implementati automaticamente per tutti i flussi corrispondenti; restituiscono `impl Future` nativo, senza boxing.

- `read_exact`: riempie l'intervallo `0..buf_cap()`; la prima passata passa direttamente il buffer al flusso, senza avvolgerlo in `Slice`, e restituisce non appena è pieno: solo una lettura parziale o `Interrupted` fa entrare nel ciclo di ripresa; capacità zero restituisce successo direttamente, un valore superiore a `u32::MAX` viene rifiutato prima della consegna; se la sorgente termina anticipatamente si segnala `UnexpectedEof`, se il flusso riduce il buffer si segnala `InvalidData`.
- `write_all`: scrive l'intero prefisso inizializzato; la prima passata passa direttamente il buffer e restituisce se viene tutto scritto in un colpo; se il ricevente non accetta un singolo byte si segnala `WriteZero`.
- `write_vec_all`: scrive l'intero vettore fino a `total_len`; dopo una scrittura parziale un cursore interno nasconde i byte già accettati e il giro successivo riprende dalla posizione corretta; restituisce `(Result, byte accettati, vettore originale)`—anche in caso di fallimento viene fornito il prefisso già scritto, così il chiamante può decidere se è possibile un replay completo.
- `write_pair_all`: tramite `IoPair` invia in un'unica chiamata due buffer; se lo strato di trasporto non accetta alcun byte e rifiuta le scritture scatter-gather con `Unsupported`, si effettua automaticamente il fallback a due `write_all` sequenziali e si restituiscono i due buffer invariati.
- `read_exact_at`: lettura posizionata continua da `off` tramite `&self`, con avanzamento dell'offset nel progresso; se la somma degli offset supera `u64`, viene restituito `BufError::OffsetOverflow`.
- `write_all_at`: scrive l'intero prefisso inizializzato posizionandosi tramite `&self`, consentendo scritture concorrenti su segmenti non sovrapposti dello stesso handle.

In caso di errore, il buffer viene restituito insieme all'errore.

### Copia gestita

`copy_managed` e `copy_managed_pooled` scrivono nel terminale in uscita la finestra che il lettore gestito presta a ogni ciclo: la finestra viene prima copiata in un'area di stacco, poi ritirata con `consume` e solo allora la scrittura viene inviata, in modo che il terminale in uscita non prenda in prestito il buffer circolare del lettore.

- Entrambi condividono lo stesso loop: il buffer di staging viene riacquisito solo se la sua capacità non è sufficiente per la finestra corrente, altrimenti viene riutilizzato; la finestra viene prima copiata in modo grezzo nello staging e `set_len`'ata, poi ritiriata via `consume`.
- `copy_managed`: al primo giro alloca un `LocalBufMut` senza header di 64 KB fissi come staging.
- `copy_managed_pooled`: al primo ciclo prende dal pool il blocco minimo in grado di contenere la finestra; se la finestra cresce sale al massimo a `K64`; se supera tutte le classi viene restituito `InvalidInput`; il blocco di stacco proviene dal pool e in caso di fallimento o cancellazione viene restituito direttamente.
- Entrambi restituiscono il numero totale di byte accettati dal terminale in uscita; se il conteggio supera `u64`, viene restituito `InvalidData`.

L'unica differenza è la provenienza dello stacco: il primo crea un proprio blocco di heap, il secondo riutilizza un blocco del pool.

### Feature e gating a compile time

`std` è abilitato di default; se disattivato il crate compila con `#![no_std]` + `alloc` ed è utilizzabile su target senza SO come `aarch64-unknown-none` e `x86_64-unknown-none`.

- `default = ["std"]`: mantiene invariato il comportamento host.
- `std`: aggiunge solo la conversione da `std::io::Error` e la propagazione trasparente di `hio_trait/std` e `thiserror/std`.
- La dipendenza `libc` su Unix ha le feature di default disattivate, rendendo possibile la build `#![no_std]` con `--no-default-features`.

Senza `std`, `BufError` è comunque convertibile in `hio_trait::IoError`; solo la conversione a `std::io::Error` è feature-gated. Sui target bare-metal l'allocazione dei blocchi pagina passa per `alloc_zeroed` dell'allocatore globale, il rilascio per `dealloc`, e `discard_chunk` restituisce `false`.

### Errori

`BufError` ha tre varianti: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`. Con `std` abilitato la conversione a `io::Error` mappa uniformemente su `InvalidInput`; con qualsiasi combinazione di feature è convertibile in `hio_trait::IoError`.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }
