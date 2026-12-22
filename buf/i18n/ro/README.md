# hio_buf

Stratul de bază al buferelelor din runtime-ul hio, care furnizează stocare aliniată, vizualizări compacte, proprietari locali non-atomici, un pool de blocuri de pagini aliniate la pagină și un combinor de citire/scriere fără alocare pe stivă.

Apelurile de citire/scriere de tip complet: în timp ce nucleul deține bufferul, starea de utilizator nu poate lăsa un pointer exclusiv; după returnare, bufferul trebuie restituit intact. `hio_buf` cristalizează aceste constrângeri în tipuri: adresa este stabilă pe parcursul ciclului de viață, proprietatea este cedată integral și reconstruită, iar eșecul sau anularea nu scapă alocări.

## Evaluarea performanței

${ ./bench.md }

## Puncte cheie

- Predarea nu lasă alias-uri: jetonul deține proprietatea peste blocul integral, fără referințe dândalânde pe durata utilizării de către nucleu.
- Adrese stabile: sarcina inline este promovată într-un bloc partajat înainte de predarea către nucleu; mutarea jetonului nu invalidează indicatorii.
- Vederi compacte: deplasările sunt stocate ca `u32`; tăieturile repetate nu mai alocă.
- Numărare neatomică: într-un singur nucleu, numărul de proprietari este menținut cu întregi obișnuiți, eliminând instrucțiunile atomice.
- Proprietar mutabil compact: `LocalBufMut` folosește un `Backing` cu marcă pentru a comprima alocarea „nudă" și „antetul partajat" în 32 de octeți; recuperarea frontului nu mai necesită un câmp de adresă de bază separată.
- Înghețare cu alocare unică: `LocalBufMut::with_shared_cap` alocă direct antetul și încărcătura, apoi `freeze` transferă doar antetul existent, eliminând a doua alocare.
- Statistici blocuri active: `BufPool::total_live_block_cnt` adună numărul de blocuri în utilizare din cele cinci clase de dimensiuni.
- Pooling fără copiere: înghețarea transferă doar proprietatea; blocul este eliberat la distrugerea ultimei vizualizări, iar antetul este reutilizat din cache-ul pool-ului; în regim stabil, înghețarea nu alocă memorie.
- Handle-uri de pooling compacte: `PooledBuf` și `ManagedBuf` au o dimensiune fixă de 24 de octeți; lungimea, nivelul și markerul slotului sunt împachetați într-un singur `u32`.
- Recuperare a paginilor inacti: pe baza nivelului maxim de activitate, se decide între dezmapare sau abandonare pe loc a paginilor rezidente.
- Unificare dimensiunea paginii: `page_byte` citește pagina de bază a procesului, `io_align` ia valoarea maximă dintre pagina de bază și `ALIGN_4K`, `page_round_up` / `page_round_down` servesc mapării blocurilor de pagini și recuperării; paginile de 16 KiB de pe Apple Silicon nu sunt tratate ca 4 KiB.
- Eșecul nu pierde tamponul: combinatoarele returnează eroarea împreună cu tamponul.
- Implicit `no_std` + `alloc`: se compilează și pentru ținte fără sistem de operare; `std` adaugă doar conversia erorilor din biblioteca standard.

## Structura fișierelor

- `src/lib.rs`: exportarea modulor; toate tipurile publice sunt importate din rădăcina crate-ului.
- `src/error.rs`: `BufError` și conversia spre `io::Error`.
- `src/sys.rs`: apeluri de sistem private și cache pentru dimensiunea paginii, indicii pentru pagini mari, mapare și eliberare a blocurilor de pagini, abandonarea paginilor rezidente.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` și `AlignedBuf`.
- `src/slice.rs`: `Slice` și trăsăturile de extensie pentru tăiere pe ambele laturi, de citire și scriere: `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` și tokenii `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` și `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` și `ManagedBuf`, pentru reutilizarea buferelelor de recepție gestionate de backend-ul rețelei; `new` rezolvă `buf_len` în clasa de dimensiune la construcție și o cachează, `acquire` împrumută direct un bloc de la acea clasă, raportând ne-suportat când se depășește clasa maximă.
- `src/comb.rs`: cele patru trăsături de combinatoare, precum și `copy_managed` și `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstrativ complet, rulabil.

## Utilizare și interfață

```rust
//! Parcurgerea nucleului `hio_buf`: stocare aliniată și vizualizări compacte, proprietari locali non-atomici,
//! un pool de blocuri de pagini aliniate la pagină și un combinor de fluxuri de tip împrumut,
//! toate conduse de un executor simplu în fișier unic, pe o simulare de transfer fragmentat.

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

/// Aduce `fut` la completarea pe firul curent.
///
/// Fiecare transfer simulat de mai jos se termină fără a aștepta o trezire; o buclă de așteptare este suficientă.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Sursă fragmentată: un singur `read` poate emite cel mult `frag` octeți.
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
    // SIGURANȚĂ: Copierea de mai jos inițializează exact `0..take`, iar `set_len` publică același interval.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: de la `pos` în încărcătură există `take` octeți citibili,
    // bufferul de destinație deține `buf_cap()` octeți scriibili.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: copierea de mai sus a inițializat exact primii `take` octeți.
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

/// Destinație fragmentată: un singur `write` poate primi cel mult `frag` octeți.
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
      // SAFETY: după împărțire, fiecare buffer propriu corespunde unei intrări valide,
      // iar `take` rămâne în intervalul citibil respectiv.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` este singurul token care nu a fost restaurat în această apelare.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Sursă gestionată: `fill_buf` împrumută o fereastră de cel mult `frag` octeți.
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
  // Stocare aliniată și vizualizări compacte. `slice_mut` deschide o fereastră scriibilă,
  // `read_exact` o completează, `into_inner` restituie proprietarul, apoi `slice`
  // citește prefixul inițializat, fără alocare suplimentară.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Două bufere proprii sunt fuzionate într-un vector scatter-gather pentru o singură apelare.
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

  // Proprietar local. Prefixul înghețat și coada înghețată partajază aceeași alocare,
  // tăieturile nu produc copiere; blocul este recuperat când devine proprietar unic.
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

  // Pool de blocuri de pagini. Se ia cel mai mic bloc potrivit, se completează prin citire fragmentată și se îngheață fără copiere;
  // la distrugerea vizualizării înghețate, blocul este restituit; zona de blocuri de pagini libere este dezmapată la următoarea tundere.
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

  // Combinor de împrumut. `read_exact` completează sursa fragmentată, `write_all` goliștește destinația fragmentată,
  // `copy_managed_pooled` face ca fereastra cititorului gestionat să treacă prin același bloc din pool.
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

O demonstrație completă, rulabilă, se găsește în [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfață

### Stocare aliniată

Adresa de început a `AlignedBuf` este aliniată la `ALIGN_4K` (4096 octeți); structura ocupă 24 de octeți și este destinată citirii/scrierii directe. Deține exclusiv întreaga alocare, poate fi mutată între fire, dar nu împarte octeți scriibili.

- `try_with_cap` / `with_cap`: alocă `cap` octeți, lungimea vizibilă este zero; când layout-ul nu poate fi reprezentat, prima returnează `BufError::CapOverflow`, a doua panichează.
- `with_zeroed`: alocă `cap` octeți și le inițializează cu zero; lungimea vizibilă este egală cu capacitatea.
- `from_slice`: alocă și copiază `src`; lungimea vizibilă este egală cu lungimea secvenței.
- `cap` / `len` / `is_empty`: capacitate, lungime vizibilă și testare de golire.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adresa primului octet și prefixul vizibil.
- `clear` / `truncate` / `set_len`: ascunde toți octeții, trunchiază sau ajustează lungimea vizibilă; `set_len` este `unsafe`, iar apelantul trebuie să garanteze că noua lungime nu depășește capacitatea.

Valoarea goală utilizează un indicator dândalânde la adresa `ALIGN_4K`; secvența de lungime zero rămâne legală. `Deref`, `AsRef` și `AsMut` indică toate spre prefixul vizibil. Jetonul `IoBuf` conține adresa, capacitatea și lungimea; `IoBufMut` predă în plus întreaga capacitate nucleului.

### Vederi compacte

`Slice<B>` păstrează `start..end` peste bufferul de bază; cele două ofsete sunt comprimate în `u32`; `Slice<Vec<u8>>` ocupă exact 32 de octeți pe ținte de 64 de biți și 20 de octeți pe ținte de 32 de biți; retăierea nu alocă.

- `Slice::new` / `new_mut`: verifică intervalul pe prefixul inițializat, respectiv pe capacitatea scriibilă; depășirea graniței returnează `BufError::SliceOutOfBound`, iar când deplasarea finală nu încape în `u32`, returnează `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperează sau împrumută proprietarul; ultimele două ies din vedere.
- `start` / `end` / `range`: deplasările absolute ale vederii în tamponul de bază.
- `flatten`: unește două niveluri de vizualizări într-unul, cu ofsete relative la bufferul cel mai exterior.
- `IoBufExt::try_slice` / `slice`: taie o vedere pentru fiecare tampon doar-citire; `slice` panichează la depășirea graniței.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: taie o vedere scribilă pentru fiecare tampon scriibil.

`Slice` implementează `IoBuf`, `IoBufMut` și `SetLen`: la dezmembrare, adresa de bază este avansată la începutul vizibil; jetonul deține alocarea integrală, iar la reconstrucție aceeași vedere este recreată după jeton.

### Vector pe două segmente

`IoPair<A, B>` este o pereche de două tamponuri, cu câmpuri publice; un singur apel poate supune ambele segmente.

- `new` / `into_inner`: înmânează și recuperează cei doi proprietari.
- `IoVecBuf`: `vec_len` este constant 2, `total_len` este suma celor două lungimi inițializate, iar `into_raw_vec` scrie cel mult două intrări.
- `IoVecBufMut`: `total_cap` este suma celor două capacități, `into_raw_mut_vec` scrie cel mult două intrări scriibile, iar `set_vec_len` umple întâi primul segment, apoi alocă al doilea.

După dezmembrarea primului tampon, jetonul este ținut de un gardian; dacă dezmembrarea celui de-al doilea panichează, gardianul restaurează primul — fără scurgere și fără eliberare dublă.

### Proprietate locală

`LocalBuf` și `LocalBufMut` aparțin unui singur nucleu; numărul de referințe este stocat într-un `Cell<u32>`, iar tipurile sunt marcate ca nefiind nici `Send`, nici `Sync`.

`LocalBuf` are trei moduri de stocare: payload-urile care nu depășesc `INLINE_CAP` (23 de octeți) sunt plasate în interiorul valorii; payload-urile statice împrumută `&'static [u8]`; payload-urile mai mari sunt plasate într-un bloc partajat. Blocurile partajate au două tipuri de antet: blocul obișnuit plasează `RcShared` de 16 octeți și payload-ul în aceeași alocare, iar antetul detașat `DetachedShared` este alocat separat și indică un bloc brut de dimensiune exactă. Doar `LocalBuf` implementează `Clone`: payload-ul inline este copiat octet cu octet, payload-ul static este partajat, iar blocul partajat primește un increment.

`LocalBuf` implementează `Deref<Target = [u8]>` și `AsRef<[u8]>`, iar `LocalBufMut` adaugă în plus `DerefMut` și `AsMut<[u8]>`.

- `INLINE_CAP`: limita superioară a payload-ului inline, constantă 23.
- `new` / `from_static`: valoarea goală nu alocă; sarcina statică nu este copiată.
- `copy_from_slice`: copiază încărcătura într-o valoare inline sau într-un bloc partajat normal.
- `from_vec`: încărcătura de cel mult `INLINE_CAP` este copiată inline; încărcătura mai mare preia direct alocația de heap a `Vec`-ului, fără copiere și fără realocare; vectorul gol este tratat ca o copiere normală și se eliberează singur.
- `len` / `is_empty` / `as_slice`: octeții vizibili.
- `slice`: sarcina inline este copiată într-o valoare inline nouă; sarcina statică și blocul partajat sunt partajate zero-copy, iar blocul partajat primește +1 înainte de mutarea indicatorului.
- `split_to` / `split_off`: divide octeții vizibili în două la poziția indicată; blocul partajat primește doar o referință suplimentară și mută indicatorul, iar sarcina inline este copiată pe loc.
- `try_into_mut`: reușește doar dacă încărcătura este un bloc partajat normal sau un bloc cu antet detașat și `ref_cnt == 1`; încărcăturile inline, statice, cele încă deținute de alți proprietari, precum și blocurile din pool sunt returnate nealterate. La blocurile cu antet detașat, antetul este detașat simultan, restaurând un buffer scriabil fără antet la adresa de bază și capacitatea originală. La reușită, pentru `len > 0`, toți octeții de la `ptr` până la capătul blocului sunt scriibili; pentru `len == 0`, prefixul este recuperat direct.

`IoBuf::into_raw` pentru `LocalBuf` promovează mai întâi sarcina inline nes goală într-un bloc partajat; mutarea jetonului nu invalidează adresa predată nucleului. Inline-ul gol returnează o adresă dândalânde de lungime zero. Jetonul `LocalRaw` deține integral valoarea originală; `from_raw` o recuperează direct.

`LocalBufMut` nu are cale inline și nu implementează `Clone`: `with_cap` alocă direct, când `cap > 0`, un bloc brut fără antet de exact `cap` octeți, fără niciun antet, astfel încât o cerere de 4 KiB atinge exact clasa de mărime de 4 KiB a alocatorului; `cap == 0` nu alocă, la fel ca `new`. Destructorul exclusiv eliberează direct blocul brut.

- `new` / `with_cap` / `with_shared_cap`: creează o valoare goală, alocă un bloc brut de exact `cap` octeți sau alocă dintr-o dată antetul partajat și payload-ul, pentru ca `freeze` ulterior să le poată transfera direct.
- `len` / `cap` / `is_empty` / `remaining_mut`: lungime vizibilă, capacitate, testare de golire și spațiu scriibil rămas.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: citire/scriere a octeților vizibili și ajustare a lungimii; `set_len` este `unsafe`.
- `clear`: ascunde toți octeții și, când este singurul proprietar, reia prefixul eliberat de la începutul blocului în capacitate; blocurile cu antet detașat deteriază simultan antetul, restaurând starea fără antet.
- `reserve`: nu alocă când capacitatea rămasă este suficientă; când este singurul proprietar și întregul bloc este suficient, mută prefixul la începutul blocului și îl recuperează; în caz contrar, alocă un bloc brut nou, cu capacitatea egală cu maximul dintre `len + additional`, `GROW_MIN` (64) și dublul capacității vechi, apoi copiază prefixul.
- `put_slice` / `put_u8`: asigură mai întâi spațiul, apoi adaugă.
- `split_to_frozen` / `freeze`: îngheață primii `at` octeți sau întreaga porțiune într-un `LocalBuf` în doar-citire, partajând același bloc cu valoarea mutabilă, cu intervale care nu se suprapun; blocurile fără antet primesc un antet detașat la prima partajare, iar `freeze` pentru încărcături de cel mult `INLINE_CAP` trece la copiere inline și eliberează blocul brut.

`LocalMutRaw` este jetonul predat nucleului; `into_raw` pentru `LocalBufMut` predă prefixul vizibil, iar `into_raw_mut` predă întreaga capacitate.

### Dimensiunea paginii și alinierea

`ALIGN_4K` (4096) este doar alinierea minimă pentru I/O direct, nu este egală cu pagina de bază a nucleului: pagina de bază pe Apple Silicon este 16 KiB, pe unele arm64 Linux este 64 KiB. Lungimea de mapare a `PageArena`, recuperarea `discard_range` și ofseturile `F_NOCACHE`/scriere directă ale backendului trebuie calculate pe baza paginii de bază.

- `page_byte`: pagina de bază a procesului curent, pe Unix este rezolvată prin `sysconf(_SC_PAGESIZE)`; cu `feature = "std"` se cachează o singură dată cu `OnceLock`, iar în construcții `no_std + alloc` se interoghează de fiecare dată, fără `OnceLock`; pe Windows, Miri și bare-metal se revine la `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; I/O-ul direct și transferurile fără cachet la nivel de descriptor folosesc în mod unitar această granularitate.
- `page_round_up` / `page_round_down`: rotunjesc lungimea în sus/jos la pagini complete de bază; la depășire la rotunjirea în sus, se saturează la `usize::MAX`; la alocare, verificarea layoutului o respinge totuși.
- `PageArena`: `try_new` rotunjește capacitatea în sus la pagini complete de bază, `len` este mereu multiplu întreg al paginii de bază; `discard_range` se contractează doar în interior la pagini complete de bază; intervalurile care traversează pagini nu vizează accidental datele de pe subpagini încă vii.

### Piscină de blocuri de pagini

`SizeClass` definește cinci clase de mărime a blocurilor; `CLASS_CNT` este 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` este respectiv 1, 2, 4, 16 și 64 KB.
- `block_per_arena`: primele trei clase au câte 64 de blocuri pe zonă, `K16` are 32, iar `K64` are 16.
- `arena_byte_len`: mărimea blocului înmulțită cu numărul de blocuri; întotdeauna multiplu întreg de 4 KB.
- `for_size`: clasa minimă care poate găzdui dimensiunea respectivă; zero sau peste 64 KB returnează `None`.

`PoolCfg` descrie strategia de recuperare; `new` implicit nu menține zone de pagini, iar recuperarea se face abia după două tick-uri consecutive inacti.

- `with_min_keep_arena` / `min_keep_arena`: numărul minim de zone de pagini menținute pentru fiecare clasă în stare inactivă.
- `with_idle_tick_min` / `idle_tick_min`: numărul de tick-uri consecutive inacti după care recuperarea este permisă.

`BufPool` deține, într-un singur nucleu, cinci niveluri de regiuni de pagini; fiecare regiune de pagini este mappată direct de la nucleu, starea blocurilor este împachetată într-o hartă de biți `u64`: biții disponibili ai primelor 64 de regiuni de pagini sunt inline pe coșuri, iar cei în plus sunt plasați într-o hartă de biți suplimentară. Alocarea și returnarea sunt căi calde inline; la returnare, biții disponibili sunt scriși doar când o regiune de pagini trece de la complet ocupată la având cel puțin un bloc liber, în celelalte cazuri harta de biți nu este atinsă. Starea coșurilor este plasată într-un `UnsafeCell`; fiecare operație ia un singur împrumut exclusiv în aceeași apelare și îl încheie imediat, astfel încât nu se generează conflicte de împrumut și nu se plătește costul verificărilor runtime ale `RefCell`; `handle_cnt` este plasat pe primul câmp al structurii, partajând prima linie de cache cu contorul `Rc` și câmpul cald al primului coș; calea de returnare îl citește mai întâi, apoi decide dacă atinge starea liberă.

- `new` / `with_cfg` / `cfg`: creează piscina și citește sau setează strategia.
- `alloc` / `alloc_for`: împrumută un bloc din clasa specificată, respectiv din clasa minimă care poate găzdui dimensiunea; al doilea returnează `None` pentru zero sau dimensiuni excesive.
- `trim_idle_rss`: primește o citire monotonă în nanosecunde, estimează nivelul maxim printr-o medie mobilă ponderată exponențială cu valori întregi, dezmaptează zonele de blocuri de pagini libere sau elimină pe loc paginile rezidente, eliberând în același timp antetele înghețate din cache; returnează numărul de resurse recuperate.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocurile active per nivel sau în total, regiunile de blocuri de pagini mapate și numărul de octeți mapați.
- Clonarea mărește doar numărul de handle-uri; când ultimul handle este eliberat, zonele de pagini complet inactivate sunt dezmapate imediat, iar cele ocupate se eliberează singure la restituirea ultimului bloc.
- `PoolInner` implementează `ReclaimHook`, iar `on_reclaim` din `BufPool` redirecționează către `trim_idle_rss`; criteriul pentru `has_reclaim` este identic cu marja de siguranță în regim staționar a lui `trim_idle_rss` – zonele de pagini care, în regim staționar, păstrează paginile deja eliminate din memoria rezidentă nu sunt considerate recuperabile, astfel încât bucla de eliberare poate intra în repaus prelungit。
- `reclaim_weak`: returnează un `Weak<dyn ReclaimHook>` legat de starea pool-ului partajat. Cârligul supraviețuiește pe durata pool-ului de blocuri de pagini; la înregistrarea cârligului de recuperare, nu este necesar să se păstreze un `Rc<BufPool>` care există doar pentru `Weak`.

`PooledBuf` este un bloc scriibil împrumutat; distrugerea, înghețarea sau eliberarea jetonului returnează blocul în zona de pagini.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lungime vizibilă, mărimea blocului, clasa și ajustarea lungimii.
- `as_slice` / `as_mut_slice` / `set_len`: octeți vizibili și ajustare `unsafe` a lungimii.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: oferă o vizualizare neinițializată a întregului bloc și adresa primului octet, neafectate de trunchierea `len`; apelanții care păstrează headroom/tailroom pot accesa direct orice deplasare chiar și când `len` este zero, fără a stoca singuri adresa de bază. `as_uninit_mut` este o metodă `unsafe`; apelantul trebuie să mențină prefixul vizibil în stare inițializată.
- `open_mut`: extinde la nevoie lungimea vizibilă până la `offset + need` și returnează un slice cu acces de scriere, omitând reinițializarea cu zerouri a blocurilor deja inițializate integral; completează cu zerouri, numai la nevoie, zona nescrisă de la final doar dacă semantica blocului complet a fost anterior compromisă prin scriere printr-o vizualizare neinițializată.
- `freeze`: îngheață octeții vizibili într-un `LocalBuf` și înlocuiește antetul cu un antet de bloc care include un callback personalizat de eliberare; antetul este preluat din cache-ul pool-ului, iar la distrugerea ultimei vizualizări este returnat și recachet; în regim stabil, nici înghețarea, nici eliberarea nu alocă memorie. Chiar dacă toate handle-urile pool-ului sunt eliberate, blocul este returnat în zona corectă de blocuri de pagini; valorile nule sunt eliberate direct.
- Implementează `IoBuf`, `IoBufMut` și `SetLen`; jetonul `PooledRaw` deține blocul integral.

### Combinatoare

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` și `WriteAtRentExt` sunt implementate automat pentru toate fluxurile corespunzătoare, returnează `impl Future` nativ, fără învelire.

- `read_exact`: umple `0..buf_cap()`; prima trecere dă direct bufferul curentului, fără învelitoare în `Slice`, returnând imediat la completare; doar citirea parțială sau `Interrupted` intră în bucla de continuare; capacitatea zero reușește direct, depășirea lui `u32::MAX` este respinsă înainte de predare; finalizarea prematură a sursei raportează `UnexpectedEof`, iar reducerea bufferului de către curent raportează `InvalidData`.
- `write_all`: scrie întregul prefix inițializat; prima trecere predă la fel direct bufferul, returnând la scrierea completă; primitorul care nu acceptă niciun octet raportează `WriteZero`.
- `write_vec_all`: scrie întregul vector conform `total_len`; după scriere parțială, cursorul intern ascunde octeții acceptați, iar runda următoare continuă de la poziția corectă; returnează `(rezultat, octeți acceptați, vector original)`; la eșec indică tot prefixul scris, pentru ca apelatorul să poată decide dacă poate repeta întregul segment.
- `write_pair_all`: trimite simultan două segmente de buffer prin intermediul unui `IoPair`; dacă stratul de transport nu acceptă niciun octet și respinge scrierea dispersată/agregată cu `Unsupported`, se revine automat la două apeluri secvențiale `write_all` și cele două buffere sunt returnate nealterate。
- `read_exact_at`: citește poziționat continuu de la `off` prin `&self`; deplasarea avansează odată cu progresul; adunarea deplasărilor care depășește `u64` raportează `BufError::OffsetOverflow`.
- `write_all_at`: scrie întregul prefix inițializat, poziționându-se prin `&self`, permițând scrieri concurente în segmente disjuncte pe același handle.

La eroare, fiecare metodă returnează tamponul împreună cu eroarea.

### Copiere gestionată

`copy_managed` și `copy_managed_pooled` scriu fereastra împrumutată de fiecare dată de cititorul gestionat în destinatarul de scriere: fereastra este mai întâi copiată într-un tampon intermediar, apoi `consume` o retrage, abia după aceea se transmite scrierea — astfel scrierea nu împrumută tamponul circular al cititorului.

- Cele două împărtășesc aceeași buclă: se realocează spațiul intermediar doar când capacitatea acestuia este insuficientă pentru fereastra curentă, altfel se reutilizează; fereastra se copiază mai întâi brut în spațiul intermediar și se `set_len`, apoi se `consume` pentru retragere.
- `copy_managed`: prima rundă alocă un spațiu intermediar `LocalBufMut` fără antet de 64 KB fix.
- `copy_managed_pooled`: primul ciclu ia din piscină cel mai mic bloc care poate găzdui dimensiunea ferestrei; când fereastra crește, se urcă maxim până la `K64`; depășirea tuturor claselor raportează `InvalidInput`; blocul intermediar provine din piscină și este restituit direct la eșec sau anulare.
- Ambele returnează numărul total de octeți acceptați de destinatar; depășirea contorului peste `u64` raportează `InvalidData`.

Singura diferență este sursa tamponului intermediar: prima construiește un bloc de stivă propriu, a doua reutilizează blocuri din piscină.

### Funcționalități și porți de compilare

Implicit `std` este activat; dezactivat, se compilează cu `#![no_std]` + `alloc`, utilizabil pe ținte fără sistem de operare precum `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: păstrează comportamentul gazdei neschimbat.
- `std`: adaugă doar conversia pentru `std::io::Error` și transmite direct `hio_trait/std` și `thiserror/std`.
- Dependența `libc` pentru Unix are funcționalitățile implicite dezactivate, astfel încât construcția `#![no_std]` cu `--no-default-features` este disponibilă.

Fără `std`, `BufError` se poate converti totuși în `hio_trait::IoError`; doar conversia către `std::io::Error` este portalizată. Pe ținte bare-metal, alocarea blocurilor de pagini merge prin `alloc_zeroed` a alocatorului global, eliberarea prin `dealloc`, iar `discard_chunk` returnează `false`.

### Erori

`BufError` are trei variante: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` și `OffsetOverflow { off, delta }`. Cu `std` activat, conversia în `io::Error` se mapază uniform la `InvalidInput`; în orice combinație de funcționalități se poate converti în `hio_trait::IoError`.

## Detaliile evaluării de performanță

${ ./bench/detail.md }
