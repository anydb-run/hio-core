# hio_buf

Capa bàsica de bufers del runtime hio; proveeix emmagatzematge alineat, vistes compactes, propietari local no atòmic, piscina de blocs de pàgina amb alineació de pàgina i combinadors de lectura/escriptura sense empaquetat per a bucles d'esdeveniments monocnucl.

En crides de lectura/escriptura completives, mentre el nucli reté el bufer, l'usuari no pot deixar punteres exclusives; en tornar, el bufer ha de ser entregat tal com era. `hio_buf` converteix aquestes restriccions en tipus: l'adreça és estable durant el cicle de vida, la propietat es transmet íntegrament i es reconstrueix, i ni el fracàs ni la cancel·lació produeixen fugues de memòria.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Lliurament sense àlies: el testimoni reté la propietat del bloc sencer, i durant la utilització pel nucli no hi ha referències pendents.
- Estabilitat d'adreça: la càrrega en línia es promou a un bloc compartit abans de lliurar-la al nucli; treure el testimoni no invalida els punyers.
- Vistes compactes: els desplaçaments es guarden en `u32`; el re-tallat no genera assignacions.
- Compte no atòmic: dins d'un sol nucli es manté el nombre de propietaris amb enters normals, eliminant instruccions atòmiques。
- Propietari mutable compacte: `LocalBufMut` utilitza un `Backing` amb marcador per empaquetar «assignació nua» i «capçalera compartida» dins de 32 bytes; la recuperació per fronta ja no requereix un camp d'adreça base independent.
- Congelació amb assignació única: `LocalBufMut::with_shared_cap` assigna directament la capçalera i la càrrega; després, `freeze` només transmet la capçalera ja existent, estalviant una segona assignació.
- Estadística de blocs actius: `BufPool::total_live_block_cnt` suma els blocs en ús de les cinc classes de mida.
- Copiat-zero amb pooling: el congelat només transfereix la propietat; el bloc es retorna quan es destrueix l'última vista, l'encapçalament es reutilitza des de la memòria cau del pool, i el congelat en estat estable no fa assignacions.
- Manegadors de pool compactes: `PooledBuf` i `ManagedBuf` tenen una mida fixa de 24 bytes; la longitud, el nivell i el marcador de ranura s'empaqueten en un sol `u32`.
- Recuperació d'inactius: en funció de la marca d'aigua alta d'activitat, es decideix si es desfà el mapeig o si es descarten in situ les pàgines residents.
- Unificació de la mida de pàgina: `page_byte` llegeix la pàgina base del procés; `io_align` pren el valor més gran entre la pàgina base i `ALIGN_4K`; `page_round_up` / `page_round_down` s'utilitzen per al mapeig de blocs de pàgina i l'abast de recuperació; les pàgines de 16 KiB de Apple Silicon no es tractaran com a 4 KiB.
- Error sense pèrdua de buffer: els combinadors retornen l'error juntament amb el buffer.
- Per defecte `no_std` + `alloc`: compila fins i tot per a destinacions sense sistema operatiu; `std` només afegeix conversions d'errors de la biblioteca estàndard.

## Disposició dels fitxers

- `src/lib.rs`: exportació de mòduls; tots els tipus públics s'importen des de l'arrel del crate.
- `src/error.rs`: `BufError` i la conversió cap a `io::Error`.
- `src/sys.rs`: crides de sistema privades i caché de mida de pàgina, indicacions de pàgines grans, mapeig i alliberament de blocs de pàgina, i descart de pàgines residents.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` i `AlignedBuf`.
- `src/slice.rs`: `Slice` i els trets d'extensió de tallat per a les bandes de lectura i escriptura, `IoBufExt` i `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` i el token `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` i `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` i `ManagedBuf`, per al reús de bufers d'entrada gestionats pels fins de xarxa; `new` resol `buf_len` en una classe de mida durant la construcció i el desa a la memòria cau; `acquire` pretén directament un bloc d'aquella mida, i informa que no és suportat en excés de la mida màxima.
- `src/comb.rs`: els quatre trets de combinador, i `copy_managed` i `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostració completa i executable.

## Ús i interfície

```rust
//! Recorreguda del nucli de `hio_buf`: emmagatzematge alineat i vistes compactes, propietari local no atòmic,
//! piscina de blocs de pàgina amb alineació de pàgina i combinadors de flux per prèstec,
//! tot impulsat per un executor simple de fitxer únic sobre transmissions simulades per fragments.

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

/// Impulsa `fut` fins a la seva finalització en el fil actual.
///
/// Cada transmissió simulada de més avall finalitza sense esperar una despertada; un bucle d'empenyida n'és prou.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Origen per fragments: una `read` única entrega com a màxim `frag` bytes.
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
    // SAFETY: la còpia següent inicialitza exactament `0..take`, i `set_len` publica el mateix rang.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SEGURO: des de `pos` dins la càrrega hi ha `take` bytes llegibles,
    // el bufer de destí conté `buf_cap()` bytes escripturables.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SEGURO: la còpia de dalt ha inicialitzat exactament els primers `take` bytes.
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

/// Destí per fragments: una `write` única rep com a màxim `frag` bytes.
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
      // SEGURO: després de la divisió, cada bufer propi correspon a un element vàlid de la taula,
      // `take` segueix sent dins d'aquest interval llegible.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SEGURO: `raw` és l'únic testimoni no restaurat d'aquesta crida.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Origen gestionat: `fill_buf` pretén una finestra de com a màxim `frag` bytes.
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
  // Emmagatzematge alineat i vista compacta. `slice_mut` obre una finestra escripturable,
  // `read_exact` la omple, `into_inner` retorna el propietari, i després `slice`
  // llegeix el prefix inicialitzat sense una segona assignació.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dos bufer propis es fusionen en un vector dispers-agregat per a una única crida.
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

  // Propietari local. El prefix congelat i la cua congelada comparteixen la mateixa assignació,
  // el tallat no produeix còpies i el bloc es recull quan esdevé l'únic propietari.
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

  // Piscina de blocs de pàgina. S'agafa un bloc de la mida mínima adequada, s'omple per lectura de fragments i es congela sense còpia;
  // en la destrucció de la vista congelada el bloc es retorna, i les regions de pàgines lliures es desmapen en el següent retall.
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

  // Combinador per prèstec. `read_exact` omple l'origen per fragments, `write_all` buida el destí per fragments,
  // `copy_managed_pooled` fa que la finestra del lector gestionat flueixi a través del mateix bloc de la piscina.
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

Per a una demostració completa i executable, vegeu [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfície

### Emmagatzematge alineat

L'adreza inicial d'`AlignedBuf` està alineada a `ALIGN_4K` (4096 bytes); l'estructura ocupa 24 bytes i permet lectura/escriptura directa. Reté l'assignació sencera en exclusiva, es pot moure entre fils, però no comparteix bytes escripturables.

- `try_with_cap` / `with_cap`: assignen `cap` bytes amb longitud visible zero; si el disseny no el pot representar, el primer retorna `BufError::CapOverflow` i el segon provoca un pànic.
- `with_zeroed`: assigna `cap` bytes i els inicialitza a zero; la longitud visible és igual a la capacitat.
- `from_slice`: assigna i copia `src`; la longitud visible és igual a la longitud de la rodona.
- `cap` / `len` / `is_empty`: capacitat, longitud visible i comprovació de buit.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: adreza del primer byte i prefix visible.
- `clear` / `truncate` / `set_len`: amaguen tots els bytes, retallen o ajusten la longitud visible; `set_len` és `unsafe` i qui l'anomena ha de garantir que la nova longitud no superi la capacitat.

El valor buit utilitza un punyer pendent a l'adreça `ALIGN_4K`; una rodona de longitud zero segueix sent vàlida. `Deref`, `AsRef` i `AsMut` apunten tots al prefix visible. El testimoni `IoBuf` conté adreça, capacitat i longitud; `IoBufMut` a més lliura la capacitat sencera al nucli.

### Vistes compactes

`Slice<B>` desa `start..end` per sobre del bufer subjacent; els dos desplaçaments s'empaqueten en `u32`; `Slice<Vec<u8>>` ocupa exactament 32 bytes en destinacions de 64 bits i 20 bytes en destinacions de 32 bits; retallar de nou no assigna memòria.

- `Slice::new` / `new_mut`: verifiquen el rang segons el prefix inicialitzat i la capacitat escripturable respectivament; fora de límits retorna `BufError::SliceOutOfBound`, i si el desplaçament final no encaixa en `u32` retorna `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperen o presten el propietari; les dues darreres surten de la vista.
- `start` / `end` / `range`: desplaçaments absoluts de la vista dins del buffer subjacent.
- `flatten`: fusiona dues capes de vistes en una; els desplaçaments són relatius al bufer més extern.
- `IoBufExt::try_slice` / `slice`: tallen una vista per a cada buffer de només lectura; `slice` provoca pànic en cas de sortir de límits.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: tallen vistes escripturables per a cada buffer escripturable.

`Slice` implementa `IoBuf`, `IoBufMut` i `SetLen`: en descomposar, l'adreza subjacent s'avança fins al començament visible; el testimoni reté l'assignació sencera, i en reconstruir es restaura la mateixa vista a partir del testimoni.

### Vector de dos segments

`IoPair<A, B>` és un parell de dos buffers amb camps públics; una sola crida permet enviar dos segments.

- `new` / `into_inner`: envolten i recuperen dos propietaris.
- `IoVecBuf`: `vec_len` és sempre 2, `total_len` és la suma de les dues longituds inicialitzades, i `into_raw_vec` escriu com a molt dos elements.
- `IoVecBufMut`: `total_cap` és la suma de les dues capacitats, `into_raw_mut_vec` escriu com a molt dos elements escripturables, i `set_vec_len` omple el primer segment abans d'assignar el segon.

Després de descompondre el primer buffer, la guàrdia reté el testimoni; si el desmuntatge del segon provoca pànic, la guàrdia restaura el primer, sense fugi ni alliberament doble.

### Propietat local

`LocalBuf` i `LocalBufMut` només pertanyen a un sol nucli; el comptador de referències resideix en `Cell<u32>` i el tipus està marcat com a ni `Send` ni `Sync`.

`LocalBuf` té tres modalitats d'emmagatzematge: les càrregues útils que no superen `INLINE_CAP` (23 bytes) es desen dins del valor; les càrregues útils estàtiques emprunten `&'static [u8]`; i les càrregues útils més grans es desen en un bloc compartit. Els blocs compartits tenen dos tipus de capçalera: els blocs normals col·loquen `RcShared`, de 16 bytes, i la càrrega útil en la mateixa assignació, mentre que la capçalera separada `DetachedShared` s'assigna per separat i apunta a un bloc en brut de mida exacta. Només `LocalBuf` implementa `Clone`: les càrregues útils en línia es copien byte a byte, les càrregues útils estàtiques es comparteixen i els blocs compartits incrementen el comptador de referències en una unitat。

`LocalBuf` implementa `Deref<Target = [u8]>` i `AsRef<[u8]>`, i `LocalBufMut` hi afegeix `DerefMut` i `AsMut<[u8]>`。

- `INLINE_CAP`: mida màxima de la càrrega útil en línia; la constant val 23。
- `new` / `from_static`: el valor buit no assigna; la càrrega estàtica no es copia.
- `copy_from_slice`: copia la càrrega al valor en línia o al bloc compartit normal.
- `from_vec`: les càrregues que no superin `INLINE_CAP` es copien en línia; les càrregues més grans prenen directament l'assignació de pila del `Vec`, sense còpia ni reassignació; el vector buit es tracta com a còpia normal i es llibera per si mateix.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: la càrrega en línia es copia a un nou valor en línia; les estàtiques i els blocs compartits es comparteixen sense còpia, i els blocs compartits primer incrementen el compte i després avancen el punyer.
- `split_to` / `split_off`: divideixen els bytes visibles en dos a la posició indicada; els blocs compartits només incrementen la referència i mouen el punyer, i les càrregues en línia es copien in situ.
- `try_into_mut`: només té èxit quan la càrrega és un bloc compartit normal o un bloc amb capçalera separada i `ref_cnt == 1`; en línia, estàtic, amb altres propietaris o blocs de pool es retornen sense canvis. El bloc amb capçalera separada també es desliga de la capçalera i es recupera com a buffer escripturable sense capçalera segons la base i la capacitat originals. En tenir èxit, amb `len > 0`, des de `ptr` fins al final del bloc és escripturable; amb `len == 0`, el prefix es recupera directament.

El `IoBuf::into_raw` de `LocalBuf` primer promou la càrrega en línia no buida a un bloc compartit; treure el testimoni no invalida l'adreza lliurada al nucli. Una càrrega en línia buida retorna una adreza pendent de longitud zero. El testimoni `LocalRaw` reté íntegrament el valor original; `from_raw` el recupera directament.

`LocalBufMut` no té camí en línia ni implementa `Clone`: `with_cap`, quan `cap > 0`, assigna directament un bloc nu sense capçalera de just `cap` bytes, sense afegir cap capçalera, de manera que una sol·licitud de 4 KiB encertarà exactament la classe de mida de 4 KiB de l'assignador; `cap == 0` no assigna, igual que `new`. La destrucció exclusiva allibera el bloc nu directament.

- `new` / `with_cap` / `with_shared_cap`: creen un valor buit, assignen un bloc en brut d'exactament `cap` bytes, o bé assignen en una sola operació la capçalera compartida i la càrrega útil, perquè el `freeze` posterior pugui fer-ne directament el traspàs。
- `len` / `cap` / `is_empty` / `remaining_mut`: longitud visible, capacitat, comprovació de buit i rest escripturable.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escriptura dels bytes visibles i ajust de longitud; `set_len` és `unsafe`.
- `clear`: amaga tots els bytes i, si és l'únic propietari, torna a comptar el prefix buidat al capdavant del bloc cap a la capacitat; el bloc amb capçalera separada també es desliga de la capçalera i recupera l'estat sense capçalera.
- `reserve`: si la capacitat restant n'és prou, no s'assigna; si és l'únic propietari i tot el bloc n'és prou, es mou el prefix al capdavant del bloc i es recupera el prefix; altrament, s'assigna un bloc nu nou, amb la capacitat presa com a màxim de `len + additional`, `GROW_MIN` (64) i el doble de la capacitat antiga, i després es copia el prefix.
- `put_slice` / `put_u8`: primer assegura l'espai i després hi afegeix darrere.
- `split_to_frozen` / `freeze`: congela els primers `at` bytes o el segment sencer en un `LocalBuf` només de lectura, comparteix el mateix bloc amb el valor mutable i els rangs no se solapen; els blocs sense capçalera hi afegeixen una capçalera separada en compartir-se per primer cop; `freeze`, per a càrregues que no superin `INLINE_CAP`, canvia a còpia en línia i allibera el bloc nu.

`LocalMutRaw` és el testimoni que es lliura al nucli; `into_raw` de `LocalBufMut` lliura el seu prefix visible, i `into_raw_mut` lliura la capacitat sencera.

### Mida de pàgina i alineació

`ALIGN_4K` (4096) és només l'alineació mínima per a E/S directa, no equival a la pàgina base del nucli: a Apple Silicon la pàgina base és de 16 KiB, i en alguns Linux arm64 és de 64 KiB. La longitud del mapeig de `PageArena`, l'abast de recuperació de `discard_range` i els desplaçaments d'escriptura directa / `F_NOCACHE` dels fins han de calcular-se segons la pàgina base.

- `page_byte`: la pàgina base del procés actual; a Unix es resol amb `sysconf(_SC_PAGESIZE)`; amb `feature = "std"` es desa a la memòria cau un cop amb `OnceLock`, mentre que les compilacions `no_std + alloc` consulten cada vegada sense usar `OnceLock`; a Windows, Miri i bare-metal es recua a `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; tant la E/S directa com la transmissió sense memòria cau a nivell de descriptor utilitzen aquesta granularitat.
- `page_round_up` / `page_round_down`: arrodoneixen la longitud cap amunt/avall a pàgines base completes; en cas de desbordament en l'arrodoniment cap amunt, se satura a `usize::MAX`; si cal assignar, el control de disposició el rebutja igualment.
- `PageArena`: `try_new` arrodoneix la capacitat cap amunt a pàgines base completes; `len` és sempre un múltiple sencer de la pàgina base; `discard_range` només redueix cap a dins a pàgines completes, de manera que un interval que travessa pàgines no danyarà per error dades de subpàgines encara vives.

### Pool de blocs de pàgina

`SizeClass` són cinc classes de mida de bloc; `CLASS_CNT` és 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` és 1, 2, 4, 16 i 64 KB respectivament.
- `block_per_arena`: les tres primeres classes tenen 64 blocs per arena de pàgines, `K16` n'hi té 32 i `K64` n'hi té 16.
- `arena_byte_len`: mida del bloc multiplicada pel nombre de blocs, sempre un múltiple enter de 4 KB.
- `for_size`: la classe mínima que pot contenir la mida indicada; zero o més de 64 KB retorna `None`.

`PoolCfg` descriu l'estratègia de recuperació; `new` per defecte no retén zones de blocs de pàgina i recupera només després de dos cicles d'inactivitat consecutius.

- `with_min_keep_arena` / `min_keep_arena`: nombre mínim de zones de blocs de pàgina a mantenir per classe quan està inactiva.
- `with_idle_tick_min` / `idle_tick_min`: nombre de cicles d'inactivitat consecutius abans de permetre la recuperació.

`BufPool` manté en un sol nucli cinc zones de blocs de pàgina, cadascuna mapejada directament del nucli; l'estat dels blocs s'empaqueta en un mapa de bits `u64`: els bits de disponibilitat de les primeres 64 zones de pàgines van en línia al gou, i els de més zones van en un mapa de bits complementari. L'assignació i la devolució són camins calents en línia; en la devolució, només s'escriu el bit de disponibilitat quan una zona de pàgines passa de plena a tenir espai lliure, i en els altres casos no es toca el mapa de bits. L'estat del gou es guarda en `UnsafeCell`, i cada operació només pren un préstec exclusiu un cop dins de la mateixa crida i el tanca immediatament, de manera que no es generen conflictes de préstec ni es paga la verificació en temps d'execució de `RefCell`; `handle_cnt` es col·loca com a primer camp de l'estructura, compartint el primer lliní de cau amb el comptador de `Rc` i el camp calent del primer gou; el camí de devolució el llegeix primer i després decideix si ha de tocar l'estat lliure.

- `new` / `with_cfg` / `cfg`: creen el pool i llegeixen o estableixen l'estratègia.
- `alloc` / `alloc_for`: presten un bloc de la classe indicada o de la classe mínima que contingui la mida; el segon retorna `None` per a zero o mides excessives.
- `trim_idle_rss`: rep una lectura monòtona en nanosegons, estima el marc d'aigua alta mitjançant una mitjana mòbil exponencialment ponderada amb enters, allibera el mapament de les regions de blocs de pàgines inactius o descarta les pàgines residents in situ, allibera alhora els encapçalaments congelats en memòria cau i retorna la quantitat recuperada.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: nombre de blocs actius d'una sola classe de mida o de totes, d'àrees de blocs de pàgines mapejades i de bytes mapejats。
- El clonat només incrementa el comptador de mànegues; en alliberar la darrera mànega, les zones de blocs de pàgina totalment inactives es desmapen immediatament, i les zones ocupades s'alliberen elles mateixes quan es retorna l'últim bloc.
- `PoolInner` implementa `ReclaimHook`; el mètode `on_reclaim` de `BufPool` reenvia la crida a `trim_idle_rss`; el criteri de `has_reclaim` és coherent amb el marge en estat estable de `trim_idle_rss`; les zones de blocs de pàgines que, en estat estable, mantenen la reserva i han descartat pàgines resident no es consideren recuperables, de manera que el bucle d'oci pot quedar inactiu durant molt de temps.
- `reclaim_weak`: retorna un `Weak<dyn ReclaimHook>` lligat a l'estat compartit de la piscina. El ganxo és tan viu com la regió de blocs de pàgina; el conductor no ha de retenir un `Rc<BufPool>` que només existeixi per al `Weak` quan registra el ganxo de recuperació.

`PooledBuf` és un bloc escripturable prestat; el destruidor, la congelació o el lliurament del testimoni tornen el bloc a la zona de blocs de pàgina.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: longitud visible, mida del bloc, classe i ajust de longitud.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles i ajust de longitud `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: proporcionen una vista no inicialitzada del bloc sencer i l'adreça del primer byte, no limitades pel retall de `len`; qui manté headroom/tailroom pot adreçar directament qualsevol desplaçament fins i tot quan `len` és zero, sense emmagatzemar l'adreça base per separat. `as_uninit_mut` és un mètode `unsafe` i qui l'anomena ha de mantenir el prefix visible inicialitzat.
- `open_mut`：expandir la longitud visible a la demanda fins a `offset + need` i retornar un tall mutable, omes el neteig redundant a zero dels blocs ja totalment inicialitzats; només es posen a zero les àrees de cua no escrites a la demanda quan la semàntica de bloc complet s'ha vist compromesa per escriptures a través d'una vista no inicialitzada.
- `freeze`: congela els bytes visibles en un `LocalBuf` i substitueix l'encapçalament per una capçalera de bloc amb un callback de lliurament personalitzat; l'encapçalament s'extreu de la memòria cau del pool i es retorna i emmagatzema quan es destrueix l'última vista. Ni el congelat ni el lliurament en estat estable fan assignacions. Fins i tot si es lliuren tots els manegadors del pool, el bloc es retorna a la regió de blocs de pàgines correcta; els valors nuls es retornen directament.
- Implementa `IoBuf`, `IoBufMut` i `SetLen`; el testimoni `PooledRaw` reté el bloc sencer.

### Combinadors

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` i `WriteAtRentExt` s'implementen automàticament per a tots els fluxos corresponents i retornen `impl Future` natiu, sense encaixat.

- `read_exact`: omple `0..buf_cap()`; la primera passada entrega el buffer directament al flux, sense embolicar-lo en `Slice`; quan està ple, retorna; només si hi ha una lectura parcial o `Interrupted` s'entra al cicle de continuació; amb capacitat zero té èxit directe; superar `u32::MAX` es rebutja abans de la entrega; si la font acaba abans, es notifica `UnexpectedEof`; si el flux redueix el buffer, es notifica `InvalidData`.
- `write_all`: escriu tot el prefix inicialitzat; la primera passada també entrega el buffer directament, i si s'escriu tot d'un cop, retorna; si el receptor no n'accepta ni un byte, es notifica `WriteZero`.
- `write_vec_all`: escriu el vector sencer segons `total_len`; després d'una escriptura parcial, el cursor intern amaga els bytes acceptats i la següent tornada continua des del punt correcte; retorna `(result, bytes_aceptats, vector_original)`; en cas d'error també proporciona el prefix escrit perquè el cridant decideixi si es pot reemetre el segment sencer.
- `write_pair_all`: envia dos búfers d'una sola vegada mitjançant `IoPair`; si la capa de transport no ha acceptat cap byte i rebutja l'escriptura dispersa i agregada amb `Unsupported`, es retrocedeix automàticament a dues `write_all` seqüencials i es retornen els dos búfers tal com estaven.
- `read_exact_at`: amb `&self` llegeix de manera posicional i contínua des de `off`, i el desplaçament avança amb el progrés; si la suma de desplaçaments supera `u64`, s'informa `BufError::OffsetOverflow`.
- `write_all_at`: fa una escriptura posicionada de tot el prefix inicialitzat amb `&self` i permet escriptures concurrents en seccions disjuntes a través del mateix identificador。

En cas d'error en qualsevol mètode, el buffer es retorna juntament amb l'error.

### Còpia gestionada

`copy_managed` i `copy_managed_pooled` escriuen al punt de sortida cada finestra que pren el lector gestionat: primer la finestra es copia a un espai temporal, després `consume` la jubila, i només aleshores es lliura l'escriptura; per tant, l'escriptura no presta el buffer circular del lector.

- Tots dos comparteixen el mateix bucle: només es reassigna si la capacitat de l'intermediari no cobreix la finestra actual, altrament es reutilitza; la finestra primer es copia en brut a l'intermediari i es crida `set_len`, després `consume` la retira.
- `copy_managed`: la primera tornada assigna un intermediari `LocalBufMut` sense capçalera de 64 KB fixos.
- `copy_managed_pooled`: la primera passada pren del pool el bloc de la classe mínima que contingui la mida de la finestra; si la finestra creix, puja fins a `K64` com a màxim; si supera totes les classes, s'informa `InvalidInput`; el bloc temporal prové del pool i en cas d'error o cancel·lació es retorna directament.
- Ambdós retornen el nombre total de bytes que el punt de sortida ha acceptat; si el comptatge supera `u64`, s'informa `InvalidData`.

L'única diferència entre ells és l'origen de l'espai temporal: el primer crea un bloc de pilota propi, el segon reutilitza blocs del pool.

### Funcions i control de compilació

Per defecte s'activa `std`; en desactivar-lo, es compila amb `#![no_std]` + `alloc` i es pot usar en destinacions sense sistema operatiu com `aarch64-unknown-none`, `x86_64-unknown-none`, etc.

- `default = ["std"]`: manté el comportament de l'host inalterat.
- `std`: només s'hi afegeix la conversió a `std::io::Error` i es retransmeten `hio_trait/std` i `thiserror/std`.
- La dependència `libc` de Unix desactiva les seves funcions per defecte, de manera que les compilacions `#![no_std]` amb `--no-default-features` queden disponibles.

Sense `std`, `BufError` continua podent convertir-se a `hio_trait::IoError`; només la conversió a `std::io::Error` queda controlada. En destinacions bare-metal, l'assignació de blocs de pàgina passa pel `alloc_zeroed` de l'assignador global, l'alliberament pel `dealloc`, i `discard_chunk` retorna `false`.

### Errors

`BufError` té tres variants: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` i `OffsetOverflow { off, delta }`. En activar `std`, la conversió a `io::Error` es mapeja uniformement a `InvalidInput`; en qualsevol combinació de funcions, es pot convertir a `hio_trait::IoError`.

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }
