# hio_buf

Die Puffer-Grundlage des hio-Runtimes: stellt der Single-Core-Event-Loop alignierte Speicher, kompakte Views, nicht-atomare lokale Ownership, seitenalignierte Block-Pools und unboxende Read/Write-Kombinatoren zur Verfügung.

Bei Completion-Read-/Write-Calls darf User Space während des Kernel-Besitzes des Buffers keine exklusiven Pointer zurücklassen; nach der Rückkehr muss der Buffer unverändert übergeben werden. `hio_buf` verankert diese Einschränkungen als Typ: Adressen sind für die gesamte Lebensdauer stabil, Ownership wird komplett übergeben und wiederhergestellt, weder Fehler noch Abbruch leaken Allokationen.

## Performance-Benchmark

${ ./bench.md }

## Kernmerkmale

- Kein Alias bei Übergabe: Der Token hält den gesamten Block als Owner, während der Kernel ihn verwendet, besteht keine hängende Referenz.
- Stabile Adresse: Die Inline-Payload wird vor der Übergabe an den Kernel in einen Shared-Block gehoben, das Abnehmen des Tokens lässt Zeiger nicht ungültig werden.
- Kompakte Ansichten: Offsets werden in `u32` gespeichert, wiederholte Zuschneidungen verursachen keine weitere Allokation.
- Nicht-atomare Zählung: Innerhalb eines Single-Cores wird die Owner-Anzahl mit gewöhnlichen Ganzzahlen geführt, atomare Instruktionen entfallen.
- Kompakter veränderlicher Owner: `LocalBufMut` verwendet einen tagged `Backing`, um „rohe Allokation" und „geteilten Header" in 32 Bytes zu komprimieren; die Front-Reclaim benötigt kein separates Basis-Adressfeld mehr.
- Einzelallokations-Freeze: `LocalBufMut::with_shared_cap` alloziert Header und Payload in einem Rutsch; `freeze` überträgt danach nur den vorhandenen Header, wodurch die zweite Allokation entfällt.
- Aktive Block-Statistik: `BufPool::total_live_block_cnt` summiert die Anzahl aktiver Blöcke über alle fünf Size-Classes.
- Zero-Copy-Pooling: Beim Einfrieren wird lediglich die Ownership übergeben; der Block wird zurückgegeben, wenn die letzte View freigegeben wird. Der Header wird im Pool zwischengespeichert und wiederverwendet; im stabilen Zustand werden beim Einfrieren keine Allokationen vorgenommen.
- Kompakte Pooling-Handles: `PooledBuf` und `ManagedBuf` belegen jeweils genau 24 Byte. Länge, Stufe und Slot-Marker werden in einem einzigen `u32` zusammengefasst.
- Idle-Reclaiming: Je nach aktivem Hochwasserpegel wird entschieden, ob die Abbildung gelöst oder persistente Seiten vor Ort verworfen werden.
- Einheitliche Seitengröße: `page_byte` liest die Prozesstabellenseite; `io_align` nimmt das Maximum aus Tabellenseite und `ALIGN_4K`; `page_round_up` / `page_round_down` dienen der Block-Mapping- und Reclaim-Span-Berechnung. Apple-Silicon-16-KiB-Seiten werden nicht als 4 KiB behandelt.
- Bei Fehlschlag kein Pufferverlust: Der Kombinator gibt Fehler und Puffer gemeinsam zurück.
- Standardmäßig `no_std` + `alloc`: kompiliert auch für No-OS-Targets; `std` ergänzt lediglich Standardlibrary-Error-Konvertierungen.

## Dateistruktur

- `src/lib.rs`: Modul-Exports, alle öffentlichen Typen werden aus der Crate-Wurzel importiert.
- `src/error.rs`: `BufError` und die Umwandlung in `io::Error`.
- `src/sys.rs`: private Syscall-Wrapper und Seiten-Größen-Cache, Huge-Page-Hints, Seitenblock-Mapping und -Freigabe, Verwerfenresident-Seiten.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` und `AlignedBuf`.
- `src/slice.rs`: `Slice` sowie die Zuschneidungs-Extension-Traits `IoBufExt` und `IoBufMutExt` für die Lese- bzw. Schreibroute.
- `src/local/`: `LocalBuf`, `LocalBufMut` und die Token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` und `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` und `ManagedBuf` für die Wiederverwendung verwalteter Empfangspuffer in Netzwerk-Backends; `new` löst `buf_len` bei der Konstruktion in eine Size-Class auf und cached sie; `acquire` leiht direkt aus dieser Klasse einen Block, bei Überschreitung der obersten Klasse wird „nicht unterstützt" gemeldet.
- `src/comb.rs`: Die vier Kombinator-Traits sowie `copy_managed` und `copy_managed_pooled`.
- `examples/buf_basic.rs`: Vollständige, ausführbare Demo.

## Verwendung und Schnittstelle

```rust
//! Rundgang durch den Kern von `hio_buf`: alignierter Speicher und kompakte Views,
//! seitenalignierte Block-Pools sowie ein Lending-Stream-Kombinator,
//! angetrieben von einem simplen Single-File-Executor über einen fragmentierten simulierten Transport.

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

/// Treibt `fut` auf dem aktuellen Thread zu Ende.
///
/// Jeder der folgenden simulierten Transports beendet sich ohne Wake-wait; eine Busy-Loop genügt.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmentierter Source: ein einzelnes `read` liefert höchstens `frag` Bytes.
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
    // SAFETY: Die nachfolgende Kopierung initialisiert exakt `0..take` und wird durch `set_len` im selben Bereich publiziert.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: Ab `pos` im Payload sind `take` Bytes lesbar;
    // das Ziel-Buffer hält `buf_cap()` schreibbare Bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: Die obige Kopie hat genau die ersten `take` Bytes initialisiert.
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

/// Fragmentierter Sink: ein einzelnes `write` akzeptiert höchstens `frag` Bytes.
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
      // SAFETY: Nach dem Splitting entspricht jeder Owned-Buffer einem gültigen Eintrag;
      // `take` liegt weiterhin im lesbaren Bereich.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` ist der einzige nicht zurückgegebene Token in diesem Aufruf.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Verwalteter Source: `fill_buf` leiht ein Fenster von höchstens `frag` Bytes aus.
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
  // Alignierter Speicher und kompakte Views. `slice_mut` öffnet ein schreibbares Fenster;
  // `read_exact` füllt es, `into_inner` gibt die Ownership zurück, danach liest `slice`
  // den initialisierten Präfix ohne zweite Allokation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Zwei Owned-Buffer werden zu einem einzelnen Scatter-Gather-Vektor für einen Aufruf zusammengeführt.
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

  // Lokaler Owner. Der gefrorene Präfix und das gefrorene Tail teilen dieselbe Allokation;
  // Slicing erzeugt keine Kopie; der Block wird rekollekt, wenn er der einzige Owner wird.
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

  // Block-Pool. Ein Block der kleinsten passenden Größe wird per fragmentierter Lesevorgänge gefüllt und kopiefrei gefroren;
  // beim Drop der gefrorenen View wird der Block zurückgegeben; inaktive Seitenblock-Bereiche werden beim nächsten Trim unmapped.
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

  // Lending-Kombinator. `read_exact` füllt den fragmentierten Source, `write_all` leert den fragmentierten Sink;
  // `copy_managed_pooled` leitet das Fenster des verwalteten Readers durch denselben gepoolten Block.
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

Eine vollständige, lauffähige Demonstration finden Sie unter [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Schnittstelle

### Alignierter Speicher

Die Startadresse von `AlignedBuf` ist an `ALIGN_4K` (4096 Bytes) ausgerichtet, der Struct-Layout beträgt 24 Bytes und dient dem direkten Lese-/Schreibzugriff; er beansprucht die Allokation exklusiv, ist über Threads verschiebbar, teilt aber keine schreibbaren Bytes.

- `try_with_cap` / `with_cap`: Allozieren `cap` Bytes, sichtbare Länge ist null; bei nicht darstellbarem Layout gibt ersteres `BufError::CapOverflow` zurück, letzteres panikt direkt.
- `with_zeroed`: Alloziert `cap` Bytes und initialisiert auf Null, sichtbare Länge entspricht der Kapazität.
- `from_slice`: Alloziert und kopiert `src`, sichtbare Länge entspricht der Slice-Länge.
- `cap` / `len` / `is_empty`: Kapazität, sichtbare Länge und Leereprüfung.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: Adresse des ersten Bytes und sichtbares Präfix.
- `clear` / `truncate` / `set_len`: alle Bytes verbergen, Daten kürzen bzw. die sichtbare Länge anpassen. `set_len` ist `unsafe`; der Aufrufer muss sicherstellen, dass die neue Länge die Kapazität nicht überschreitet.

Der leere Wert verwendet einen hängenden Zeiger auf Adresse `ALIGN_4K`, ein Slice mit Null-Länge bleibt gültig; `Deref`, `AsRef` und `AsMut` zeigen jeweils auf das sichtbare Präfix. Der `IoBuf`-Token enthält Adresse, Kapazität und Länge, `IoBufMut` übergibt zusätzlich die gesamte Kapazität an den Kernel.

### Kompakte Ansichten

`Slice<B>` speichert `start..end` über dem zugrunde liegenden Buffer; beide Offsets werden in `u32` komprimiert. `Slice<Vec<u8>>` ist auf 64-Bit-Targets exakt 32 Bytes, auf 32-Bit-Targets 20 Bytes; erneutes Slicing alloziert nicht.

- `Slice::new` / `new_mut`: Prüfen den Bereich anhand des initialisierten Präfixes bzw. der schreibbaren Kapazität; außerhalb des Bereichs wird `BufError::SliceOutOfBound` zurückgegeben, wenn das End-Offset nicht in `u32` passt, `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: Owner zurücknehmen oder leihen, die letzten beiden verlassen die Ansicht.
- `start` / `end` / `range`: Absolute Offsets der Ansicht im zugrunde liegenden Puffer.
- `flatten`: führt zwei View-Ebenen zu einer zusammen, Offsets relativ zum äußersten Buffer.
- `IoBufExt::try_slice` / `slice`: Schneidet für jeden schreibgeschützten Puffer eine Ansicht, `slice` panikt bei Range-Overflow.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: Schneidet für jeden schreibbaren Puffer eine schreibbare Ansicht.

`Slice` implementiert `IoBuf`, `IoBufMut` und `SetLen`: Beim Zerlegen wird die zugrunde liegende Adresse auf den sichtbaren Startpunkt vorverlegt, der Token hält die gesamte Allokation, beim Wiederherstellen wird dieselbe Ansicht anhand des Tokens neu aufgebaut.

### Zweistufiger Vektor

`IoPair<A, B>` ist ein Tuple aus zwei Puffern, die Felder sind öffentlich, zwei Segmente werden in einem Aufruf übermittelt.

- `new` / `into_inner`: Einpacken und Zurücknehmen der beiden Owner.
- `IoVecBuf`: `vec_len` ist konstant 2, `total_len` ist die Summe der zwei initialisierten Längen, `into_raw_vec` schreibt höchstens zwei Einträge.
- `IoVecBufMut`: `total_cap` ist die Summe der zwei Kapazitäten, `into_raw_mut_vec` schreibt höchstens zwei schreibbare Einträge, `set_vec_len` füllt zuerst das erste Segment und alloziert dann das zweite.

Nach dem Zerlegen des ersten Puffers hält ein Guard den Token, panikt das Zerlegen des zweiten, stellt der Guard den ersten wieder her – weder Leck noch Doppel-Freigabe.

### Lokale Owner

`LocalBuf` und `LocalBufMut` gehören ausschließlich zu einem Kern, die Referenzzählung steckt in `Cell<u32>`, die Typen sind weder `Send` noch `Sync`.

`LocalBuf` hat drei Speichervarianten: Nutzdaten bis einschließlich `INLINE_CAP` (23 Byte) werden im Wert selbst abgelegt; statische Nutzdaten entleihen `&'static [u8]`; größere Nutzdaten kommen in einen gemeinsam genutzten Block. Gemeinsam genutzte Blöcke haben zwei Arten von Header: Normale Blöcke legen einen 16 Byte großen `RcShared` und die Nutzdaten in derselben Allokation ab; der abgetrennte Header `DetachedShared` wird separat allokiert und verweist auf einen exakt großen Rohblock. Nur `LocalBuf` implementiert `Clone`: Inline-Nutzdaten werden Byte für Byte kopiert, statische Nutzdaten werden geteilt, und bei gemeinsam genutzten Blöcken wird der Zähler um eins erhöht.

`LocalBuf` implementiert `Deref<Target = [u8]>` und `AsRef<[u8]>`; `LocalBufMut` implementiert zusätzlich `DerefMut` und `AsMut<[u8]>`.

- `INLINE_CAP`: Obergrenze für Inline-Nutzdaten, Konstante 23.
- `new` / `from_static`: Leerer Wert alloziert nicht, statische Payload wird nicht kopiert.
- `copy_from_slice`: Kopiert die Last in einen Inline-Wert oder einen normalen geteilten Block.
- `from_vec`: Lasten bis `INLINE_CAP` werden inline kopiert; größere Lasten übernehmen direkt die Heap-Zuweisung des `Vec` ohne Kopieren oder Neuverteilen; leere Vektoren werden wie eine normale Kopie behandelt und selbstständig freigegeben.
- `len` / `is_empty` / `as_slice`: Sichtbare Bytes.
- `slice`: Inline-Payload wird als neuer Inline-Wert kopiert; statische und Shared-Blöcke werden ohne Kopie geteilt, beim Shared-Block wird zuerst inkrementiert und dann der Zeiger vorverlegt.
- `split_to` / `split_off`: Teilt die sichtbaren Bytes an der angegebenen Position in zwei; der Shared-Block erhält nur eine Referenz mehr und der Zeiger wird verschoben, Inline-Payload wird in-place kopiert.
- `try_into_mut`: Gelingt nur, wenn die Last ein normaler geteilter Block oder ein getrennter Kopfblock mit `ref_cnt == 1` ist; Inline, statisch, mit noch anderen Besitzern sowie gepoolte Blöcke werden unverändert zurückgegeben. Getrennte Kopfblöcke werden gleichzeitig vom Kopf abgekoppelt und an der ursprünglichen Basisadresse mit der ursprünglichen Kapazität als kopffreier schreibbarer Puffer wiederhergestellt. Bei Erfolg ist bei `len > 0` von `ptr` bis zum Blockende beschreibbar, bei `len == 0` wird der Präfix direkt freigegeben.

`IoBuf::into_raw` bei `LocalBuf` hebt nicht-leere Inline-Payload zunächst in einen Shared-Block, das Abnehmen des Tokens lässt die an den Kernel übergebene Adresse nicht ungültig werden; leere Inline-Payload liefert eine hängende Adresse mit Länge null. Der Token `LocalRaw` hält den Originalwert vollständig, `from_raw` nimmt ihn direkt zurück.

`LocalBufMut` hat keinen Inline-Pfad und implementiert kein `Clone`: `with_cap` weist bei `cap > 0` direkt genau `cap` Bytes als kopffreien rohen Block zu, ohne jeglichen Kopf, sodass eine 4-KiB-Anforderung exakt die 4-KiB-Größenklasse des Zuweisers trifft; bei `cap == 0` wird wie bei `new` nicht zugewiesen. Exklusives Destruieren gibt den rohen Block direkt frei.

- `new` / `with_cap` / `with_shared_cap`: erzeugen einen leeren Wert, allokieren einen exakt `cap` Byte großen Rohblock oder allokieren gemeinsam genutzten Header und Nutzdaten in einem Schritt, damit ein nachfolgendes `freeze` sie direkt übernehmen kann.
- `len` / `cap` / `is_empty` / `remaining_mut`: Sichtbare Länge, Kapazität, Leereprüfung und verbleibend schreibbar.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: Lese-/Schreibzugriff und Längenanpassung der sichtbaren Bytes, `set_len` ist `unsafe`.
- `clear`: Versteckt alle Bytes und bucht bei exklusivem Besitz den am Blockanfang freigewordenen Präfix in die Kapazität zurück; getrennte Kopfblöcke werden gleichzeitig vom Kopf abgekoppelt und in den kopffreien Zustand zurückversetzt.
- `reserve`: Bei ausreichender verbleibender Kapazität wird nicht zugewiesen; als exklusiver Besitzer mit hinreichender Gesamtkapazität wird der Präfix zum Blockanfang verschoben und der freigewordene Präfix freigegeben; andernfalls wird ein neuer roher Block zugewiesen, dessen Kapazität den Maximumwert aus `len + additional`, `GROW_MIN` (64) und dem doppelten alten Kapazitätswert annimmt, woraufhin der Präfix kopiert wird.
- `put_slice` / `put_u8`: Stellt zuerst Platz sicher, dann wird angehängt.
- `split_to_frozen` / `freeze`: Die ersten `at` Bytes bzw. der gesamte Abschnitt werden in einen schreibgeschützten `LocalBuf` eingefroren, der denselben Block mit dem mutablen Wert teilt und dessen Bereiche sich nicht überlappen; kopffreie Blöcke erhalten beim ersten Teilen einen getrennten Kopf, `freeze` wechselt bei Lasten bis `INLINE_CAP` zum Inline-Kopieren und gibt den rohen Block frei.

`LocalMutRaw` ist der an den Kernel übergebene Token; `into_raw` bei `LocalBufMut` übergibt das sichtbare Präfix, `into_raw_mut` übergibt die gesamte Kapazität.

### Seitengröße und Ausrichtung

`ALIGN_4K` (4096) ist nur die Mindestausrichtung für Direct I/O, nicht die Kernel-Tabellenseite: Bei Apple Silicon beträgt die Tabellenseite 16 KiB, bei manchen arm64-Linux-Systemen 64 KiB. Die Mapping-Länge von `PageArena`, die Reclaim-Span von `discard_range` sowie die `F_NOCACHE`-/Direct-Write-Offsets der Backends müssen alle anhand der Tabellenseite berechnet werden.

- `page_byte`: die Tabellenseite des aktuellen Prozesses, auf Unix via `sysconf(_SC_PAGESIZE)` aufgelöst; mit `feature = "std"` wird sie per `OnceLock` einmal gecacht, `no_std + alloc`-Builds erfragen sie bei jedem Aufruf ohne `OnceLock`; Windows, Miri und Bare-Metal fallen auf `ALIGN_4K` zurück.
- `io_align`: `ALIGN_4K.max(page_byte())`; Direct I/O und Descriptor-Ebene-No-Cache-Transfers verwenden einheitlich diese Granularität.
- `page_round_up` / `page_round_down`: rundet eine Länge auf/ab auf ganze Tabellenseiten; bei Aufwärts-Overflow wird auf `usize::MAX` saturiert – Allokationsstellen lehnen per Layout-Check weiterhin ab.
- `PageArena`: `try_new` rundet die Kapazität auf ganze Tabellenseiten auf, `len` ist stets ein Vielfaches der Tabellenseite; `discard_range` schrumpft nur nach innen auf ganze Tabellenseiten, seitenübergreifende Bereiche beschädigen keine noch lebenden Sub-Page-Daten。

### Seitenblock-Pool

`SizeClass` ist eine fünfstufige Blockgrößen-Klassifizierung, `CLASS_CNT` beträgt 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` beträgt jeweils 1, 2, 4, 16 und 64 KB.
- `block_per_arena`: Die ersten drei Stufen enthalten je 64 Blöcke pro Arena, `K16` umfasst 32 Blöcke, `K64` umfasst 16 Blöcke.
- `arena_byte_len`: Blockgröße mal Blockanzahl, stets ein Vielfaches von 4 KB.
- `for_size`: Die kleinste Stufe, die die Größe aufnimmt; null oder über 64 KB liefern `None`.

`PoolCfg` beschreibt die Reclaim-Strategie; `new` behält standardmäßig keine Arenen, Reclaiming erfolgt erst nach zwei aufeinanderfolgenden Idle-Ticks.

- `with_min_keep_arena` / `min_keep_arena`: Mindestanzahl an Arenen, die je Stufe im Idle-Zustand beibehalten wird.
- `with_idle_tick_min` / `idle_tick_min`: Anzahl aufeinanderfolgender Idle-Ticks, bevor Reclaiming gestattet ist.

`BufPool` hält innerhalb eines Kerns fünf Stufen von Seitenblockbereichen, wobei jeder Bereich direkt vom Kernel gemappt wird und der Blockstatus in eine `u64`-Bitmaske gepackt ist: Die Verfügbarkeitsbits der ersten 64 Seitenblockbereiche liegen inline im Bucket, weitere werden in eine Ergänzungsbittmaske ausgelagert. Zuweisung und Freigabe sind inline-Hot-Pfade; bei der Freigabe wird nur dann das Verfügbarkeitsbit gesetzt, wenn ein Seitenblockbereich von vollständig belegt auf freie Blöcke wechselt, in allen anderen Fällen bleibt die Bittmaske unangetastet. Der Bucket-Zustand befindet sich in einer `UnsafeCell`, wobei jede Operation innerhalb desselben Aufrufs genau einmal ein exklusives Borrowing übernimmt und es sofort beendet – weder entstehen Borrowing-Konflikte noch werden `RefCell`-Laufzeitprüfungen fällig; `handle_cnt` ist als erstes Strukturfeld positioniert, teilt die erste Cache-Zeile mit der `Rc`-Zählung und dem Heißfeld des ersten Buckets; der Freigabepfad liest es zuerst und entscheidet anschließend, ob der Leerzustand angefasst wird.

- `new` / `with_cfg` / `cfg`: Pool anlegen und Strategie lesen bzw. setzen.
- `alloc` / `alloc_for`: Ein Block der angegebenen Stufe bzw. der minimal passenden Größe wird ausgeliehen; Letzterer liefert bei null und überdimensionierten Größen `None`.
- `trim_idle_rss`: Nimmt eine monotone Nanosekundenmessung entgegen und schätzt den High-Water-Mark mithilfe eines ganzzahlig exponentiell gewichteten gleitenden Durchschnitts. Dabei werden Mappings inaktiver Page-Block-Bereiche aufgehoben oder residente Pages direkt verworfen. Gleichzeitig werden die zwischengespeicherten eingefrorenen Header freigegeben und die Anzahl der zurückgewonnenen Einheiten zurückgegeben.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: aktive Blöcke je Klasse oder insgesamt, gemappte Seitenblockbereiche und gemappte Byteanzahl.
- Clonen erhöht nur die Handle-Anzahl; wird der letzte Handle freigegeben, so werden vollständig idle Arenen sofort abgemappt, aktive Arenen werden bei Rückgabe des letzten Blocks selbstständig freigegeben.
- `PoolInner` implementiert `ReclaimHook`; `on_reclaim` von `BufPool` leitet an `trim_idle_rss` weiter. Das Kriterium für `has_reclaim` stimmt mit dem Quasistationären Spielraum von `trim_idle_rss` überein; Seitenblöcke, die im Quasistationärbestand verbleiben und deren permanente Seiten bereits verworfen wurden, gelten nicht als recycelbar, sodass der Idle-Loop unbegrenzt schlafen kann.
- `reclaim_weak`: liefert einen `Weak<dyn ReclaimHook>`, der an den geteilten Pool-State gebunden ist. Der Hook überlebt so lange wie der Seitenblock-Bereich; Treiber, die Reclaim-Hooks registrieren, müssen nicht mehr ein `Rc<BufPool>` halten, das nur für den `Weak` existiert.

`PooledBuf` ist ein ausgeliehener schreibbarer Block; Destruktion, Freezing oder Token-Freigabe geben den Block an die Arena zurück.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: Sichtbare Länge, Blockgröße, Stufe und Längenanpassung.
- `as_slice` / `as_mut_slice` / `set_len`: Sichtbare Bytes und `unsafe`-Längenanpassung.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: Bieten eine unveränderte View des gesamten Blocks sowie die Adresse des ersten Bytes, unabhängig von einer Kürzung durch `len`. Aufrufer, die Headroom oder Tailroom erhalten möchten, können bei `len == 0` direkt jeden beliebigen Offset ansprechen, ohne die Basisadresse selbst zwischenspeichern zu müssen. `as_uninit_mut` ist eine `unsafe`-Methode; der Aufrufer muss dafür sorgen, dass das sichtbare Präfix initialisiert bleibt.
- `open_mut`: Erweitert die sichtbare Länge bei Bedarf auf `offset + need` und gibt einen schreibbaren Slice zurück, wobei das erneute Nullsetzen bereits vollständig initialisierter Blöcke übersprungen wird; nur wenn die Semantik ganzer Blöcke zuvor durch Schreiben über eine nicht initialisierte Ansicht beschädigt wurde, wird die unbeschriebene Endregion bei Bedarf mit Nullen aufgefüllt.
- `freeze`: Friert die sichtbaren Bytes als `LocalBuf` ein und ersetzt den Header durch einen Blockheader mit benutzerdefiniertem Freigabecallback. Der Header wird aus dem Pool-Cache entnommen; bei der Zerstörung der letzten View wird er zurückgegeben und erneut zwischengespeichert. Im stabilen Zustand werden weder beim Einfrieren noch bei der Freigabe Allokationen vorgenommen. Selbst wenn alle Pool-Handles freigegeben werden, wird der Block weiterhin dem korrekten Page-Block-Bereich zurückgegeben; Nullwerte werden direkt zurückgegeben.
- Implementiert `IoBuf`, `IoBufMut` und `SetLen`; der Token `PooledRaw` hält den gesamten Block.

### Kombinatoren

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` und `WriteAtRentExt` werden für alle entsprechenden Ströme automatisch implementiert und liefern native `impl Future`-Ergebnisse ohne Boxing.

- `read_exact`: Füllt `0..buf_cap()`; der erste Durchgang übergibt den Puffer direkt an den Stream ohne `Slice`-Verhüllung, bei Vollladung wird sofort zurückgegeben, erst Teil-Lesen oder `Interrupted` leiten in die Fortsetzungsschleife; null Kapazität liefert direkt Erfolg, mehr als `u32::MAX` wird vor der Übergabe abgelehnt; ein vorzeitiges Quellenende meldet `UnexpectedEof`, das Verkleinern des Puffers durch den Stream meldet `InvalidData`.
- `write_all`: Schreibt den gesamten initialisierten Präfix; der erste Durchgang übergibt den Puffer ebenfalls direkt, bei einmaligem Vollschreiben wird sofort zurückgegeben; akzeptiert der Empfänger keine einzigen Bytes, wird `WriteZero` gemeldet.
- `write_vec_all`: schreibt den gesamten Vektor gemäß `total_len`; nach einem Teil-Write maskiert ein interner Cursor die akzeptierten Bytes, damit der nächste Durchgang an der korrekten Position weitermacht. Gibt `(Ergebnis, akzeptierte Bytes, Originalvektor)` zurück; bei Fehlschlag wird ebenfalls der bereits geschriebene Präfix gemeldet, wonach der Aufrufer entscheidet, ob ein ganzer Replay möglich ist.
- `write_pair_all`: Leitet zwei Puffersegmente in einem Aufruf über `IoPair` ein; nimmt die Transportebene keine Bytes entgegen und lehnt Scatter-Gather-Write mit `Unsupported` ab, so wird automatisch auf zwei sequentielle `write_all`-Aufrufe zurückgefallen und beide Puffer unverändert zurückgegeben.
- `read_exact_at`: Liest per `&self` fortlaufend ab der Position `off`, das Offset rückt mit dem Fortschritt vor; überschreitet die Offset-Addition `u64`, wird `BufError::OffsetOverflow` gemeldet.
- `write_all_at`: schreibt den gesamten initialisierten Präfix positionsbasiert über `&self` und erlaubt gleichzeitige Schreibzugriffe auf disjunkte Bereiche über dasselbe Handle.

Bei Fehlern in den einzelnen Methoden wird der Puffer zusammen mit dem Fehler zurückgegeben.

### Gemanagtes Kopieren

`copy_managed` und `copy_managed_pooled` schreiben das jeweils vom gemanagten Lese-Reader geliehene Fenster in den Schreib-Endpunkt; das Fenster wird zunächst in einen Staging-Puffer kopiert, dann per `consume` inaktiviert, erst danach wird der Schreibvorgang übermittelt, sodass der Schreibende den Ringpuffer des Lesers nicht entlehnt.

- Beide teilen sich dieselbe Schleife: der Staging-Buffer wird nur neu geholt, wenn seine Kapazität für das aktuelle Fenster unzureichend ist, andernfalls wiederverwendet; das Fenster wird zunächst per Raw-Copy in den Staging kopiert und per `set_len` gesetzt, danach per `consume` außer Dienst gestellt.
- `copy_managed`: die erste Runde alloziert einen festen 64-KiB-headerlosen `LocalBufMut`-Staging-Buffer.
- `copy_managed_pooled`: Die erste Runde holt aus dem Pool den minimalen Block, der das Fenster aufnimmt; wächst das Fenster, wird höchstens bis `K64` aufgestiegen, über allen Stufen wird `InvalidInput` gemeldet; der Staging-Block stammt aus dem Pool und wird bei Fehlschlag oder Abbruch direkt zurückgegeben.
- Beide liefern die Gesamtzahl der vom Schreib-Endpunkt akzeptierten Bytes; überschreitet die Zählung `u64`, wird `InvalidData` gemeldet.

Der Unterschied besteht nur in der Staging-Quelle: ersteres erstellt einen eigenen Heap-Block, letztere rezykliert einen Pool-Block.

### Features und Kompilierungs-Gating

`std` ist standardmäßig aktiviert; deaktiviert wird mit `#![no_std]` + `alloc` kompiliert und auf No-OS-Targets wie `aarch64-unknown-none` oder `x86_64-unknown-none` nutzbar.

- `default = ["std"]`: Host-Verhalten bleibt unverändert.
- `std`: Fügt lediglich die Konvertierung für `std::io::Error` hinzu und leitet `hio_trait/std` sowie `thiserror/std` transparent weiter.
- Die Unix-`libc`-Abhängigkeit hat Default-Features deaktiviert, wodurch `--no-default-features`-`#![no_std]`-Builds funktional sind.

Ohne `std` lässt sich `BufError` weiterhin nach `hio_trait::IoError` konvertieren; nur die `std::io::Error`-Konvertierung ist gated. Auf Bare-Metal-Targets läuft die Seitenblock-Allokation über `alloc_zeroed` des globalen Allocators, die Freigabe über `dealloc`, und `discard_chunk` liefert `false`.

### Fehler

`BufError` besitzt drei Varianten: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` und `OffsetOverflow { off, delta }`. Mit aktivem `std` wird die Konvertierung zu `io::Error` einheitlich auf `InvalidInput` abgebildet; die Konvertierung zu `hio_trait::IoError` ist bei jeder Feature-Kombination verfügbar.

## Details der Leistungsbewertung

${ ./bench/detail.md }
