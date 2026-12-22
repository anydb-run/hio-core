# hio_buf

Capa básica de búferes do tempo de execución de hio: ofrece almacenamento aliñado, vistas compactas, propietarios locais non atómicos, unha piscina de blocos de páxina aliñados e un combinador de lectura/escrita sen empaquetamento.

Nas chamadas completas de lectura/escrita, mentres o núcleo retén o búfer, o espazo de usuario non pode deixar apuntas exclusivas; ao devolverse, o búfer debe entregarse intacto. `hio_buf` fixa esas restricións en tipos: o enderezo é estable durante o ciclo de vida, a propiedade entégrase e reconstrúese, e nin un fallo nin unha cancelación fican fugas de asignación.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- A entrega non deixa alias: o token retén a propiedade de todo o bloque, e durante o uso do núcleo non hai referencias pendentes.
- Enderezo estable: a carga en liña promóvese a un bloque compartido antes de entregala ao núcleo; retirar o token non invalida o punteiro.
- Vistas compactas: os offsets gárdanse en `u32`, e a reposición non asigna memoria.
- Conteo non atómico: nun só núcleo mantense o número de propietarios con enteiros ordinarios, evitando instrucións atómicas.
- Propietario mutable compacto: `LocalBufMut` usa un `Backing` con marca para axitar a «asignación a pinga» e a «cabeza compartida» en 32 bytes; a recollida na fronte xa non require un campo de enderezo base independente.
- Xela cunha soa asignación: `LocalBufMut::with_shared_cap` asigna directamente a cabeza e a carga; despois, `freeze` só transmite a cabeza existente, evitando a segunda asignación.
- Estatísticas de blocos activos: `BufPool::total_live_block_cnt` resume o número de blocos en uso nas cinco clases de tamaño.
- Agrupación con copia cero: a conxelación só transfire a propiedade; o bloque devólvese cando se libera a última vista, a cabeceira almacénase en caché no conxunto para reutilizala, e a conxelación en condicións estables non asigna memoria.
- Manillares compactos de conxunto: `PooledBuf` e `ManagedBuf` ocupan fixamente 24 bytes; a lonxitude, o nivel e a marca da ranura comprímense nun único `u32`.
- Recollida inactiva: segundo o nivel alto de actividade decídese se se desmapea ou se descartan as páxinas residentes in situ.
- Unificación do tamaño de páxina: `page_byte` le a páxina base do proceso, `io_align` toma o maior entre a páxina base e `ALIGN_4K`, `page_round_up` / `page_round_down` serven para o mapeo de blocos de páxina e a lonxitude de recollida; as páxinas de 16 KiB en Apple Silicon non se tratan como 4 KiB.
- A falla non perde o búfer: os combinadores devolven o erro xunto co búfer.
- Por defecto `no_std` + `alloc`: compila tamén en obxectivos sen sistema operativo; `std` só engade conversións de erros da biblioteca estándar.

## Disposición de ficheiros

- `src/lib.rs`: exportación de módulos; todos os tipos públicos impórtanse da raíz da crate.
- `src/error.rs`: `BufError` e a conversión a `io::Error`.
- `src/sys.rs`: chamadas de sistema privadas e caché de tamaño de páxina, suxestións de páxina grande, mapeo e liberación de blocos de páxina, descarte de páxinas residentes.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e as traits de extensión de partición para lectura e escrita `IoBufExt` e `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` e os tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` e `ManagedBuf`, para o reuso de búferes de recepción xestionados nos backends de rede; `new` resolve `buf_len` nunha clase de tamaño no construtor e fíaa en caché, `acquire` xera un bloque dese grao directamente, e informa de non soporte ao superar o grao máximo.
- `src/comb.rs`: as catro traits de combinador, así como `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostración completa e executábel.

## Uso e interfaces

```rust
//! Repaso do núcleo de `hio_buf`: almacenamento aliñado e vistas compactas, propietarios locais non atómicos,
//! unha piscina de blocos de páxina aliñados e un combinador de fluxo por préstamo,
//! todo impulsado por un executor de ficheiro único e sinxelo sobre transmisións simuladas en fragmentos.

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

/// Impulsa `fut` ata a súa finalización no fío actual.
///
/// Ningunha das transmisións simuladas de abaixo espera un desesperto antes de rematar; un bucle ocupado abonda.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Orixe en fragmentos: unha `read` entrega como máximo `frag` bytes.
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
    // SEGURIDADE: a copia seguinte inicializa exactamente `0..take` e `set_len` publica o mesmo intervalo.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: a partir de `pos` na carga hai `take` bytes lexibles,
    // o búfer de destino retén `buf_cap()` bytes gravables.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: a copia de arriba inicializou xusto os primeiros `take` bytes.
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

/// Destino en fragmentos: unha `write` recibe como máximo `frag` bytes.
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
      // SAFETY: despois do particionamento, cada búfer propio corresponde a unha entrada válida,
      // `take` segue caendo dentro dese intervalo lexible.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` é o único token non devolto nesta chamada.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Orixe xestionada: `fill_buf` presta unha xanela de ata `frag` bytes.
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
  // Almacenamento aliñado e vistas compactas. `slice_mut` abre unha xanela gravable,
  // `read_exact` chea, `into_inner` devolve o propietario, e despois `slice`
  // le o prefixo xa inicializado, sen segunda asignación.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dous búferes propios combínanse nun vector de dispersión e agregación, para unha soa chamada.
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

  // Propietario local. O prefixo xelado e a cola xelada comparten a mesma asignación,
  // as fendas non xeran copias; o bloque recóllense cando se converte en propietario único.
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

  // Piscina de blocos de páxina. Tócase o bloque do grao mínimo adecuado, enchese con lecturas en fragmentos e xélase sen copia;
  // ao destruírse a vista xelada o bloque devólvese, e a rexión de páxinas en baleiro desmapease na seguinte poda.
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

  // Combinador por préstamo. `read_exact` enche a orixe en fragmentos, `write_all` baleira o destino en fragmentos,
  // `copy_managed_pooled` fai pasar a xanela do lector xestionado polo mesmo bloque da piscina.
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

Para unha demostración completa e executábel, véxase [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfaces

### Almacamento aliñado

O enderezo inicial de `AlignedBuf` alíñase segundo `ALIGN_4K` (4096 bytes), a estrutura ocupa 24 bytes e permítelles lectura/escrita directa; retén en exclusiva todo o bloque asignado, pódese mover entre fios, pero non compite bytes de escritura.

- `try_with_cap` / `with_cap`: asignan `cap` bytes, a lonxitude visible é cero; cando o layout non o pode representar, a primeira devolve `BufError::CapOverflow` e a segunda provoca un pánico.
- `with_zeroed`: asigna `cap` bytes e inicialízaa a cero; a lonxitude visible iguala á capacidade.
- `from_slice`: asigna e copia `src`; a lonxitude visible iguala á da fatía.
- `cap` / `len` / `is_empty`: capacidade, lonxitude visible e comprobación de baleiro.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: enderezo do primeiro byte e prefacio visible.
- `clear` / `truncate` / `set_len`: ocultan todos os bytes, truncan ou axustan a lonxitude visible; `set_len` é `unsafe` e quen a chama debe garantir que a nova lonxitude non supere a capacidade.

O valor baleiro emprega un punteiro pendente cun enderezo de `ALIGN_4K`; unha fatía de lonxitude cero segue sendo lícita; `Deref`, `AsRef` e `AsMut` apuntan todos ao prefacio visible. O token de `IoBuf` é un enderezo, capacidade e lonxitude; `IoBufMut` entrega ademais a capacidade enteira ao núcleo.

### Vistas compactas

`Slice<B>` garda `start..end` sobre o búfer subxacente; as dúas desprazamentos compíñanse nun `u32`; `Slice<Vec<u8>>` ocupa xusto 32 bytes en obxectivos de 64 bits e 20 bytes en obxectivos de 32 bits; re-cortar non asigna.

- `Slice::new` / `new_mut`: compróban a gama segundo o prefacio inicializado e a capacidade escribíbel respectivamente; un desbordamento devolve `BufError::SliceOutOfBound`, e cando o offset final non cabe en `u32` devólvese `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperan ou prestan o propietario; as dúas últimas saen da vista.
- `start` / `end` / `range`: offsets absolutos da vista no búfer subxacente.
- `flatten`: combina dúas capas de vistas nunha soa; as desprazamentos son relativas ao búfer máis externo.
- `IoBufExt::try_slice` / `slice`: crean vistas para cada búfer de só lectura; `slice` provoca un pánico ao desbordar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: crean vistas escribíbeis para cada búfer escribíbel.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: ao desmontar, o enderezo subxacente desprázase ata o inicio visible; o token retén toda a asignación, e ao restaurar reconstrúese a mesma vista segundo o token.

### Vectores de dous segmentes

`IoPair<A, B>` é un par de dous búferes; os campos son públicos e unha chamada basta para enviar dous segmentes.

- `new` / `into_inner`: encapsulan e recuperan dous propietarios.
- `IoVecBuf`: `vec_len` é sempre 2, `total_len` é a suma das dúas lonxitudes inicializadas, `into_raw_vec` escribe no máximo dous elementos.
- `IoVecBufMut`: `total_cap` é a suma das dúas capacidades, `into_raw_mut_vec` escribe no máximo dous elementos escribíbeis, `set_vec_len` enche primeiro o primeiro segmento e despois asigna o segundo.

Ao desmontar o primeiro búfer, o garda retén antes o token; se o desmonte do segundo provoca un pánico, o garda restaura o primeiro, sen fugas nin liberacións duplicadas.

### Propietario local

`LocalBuf` e `LocalBufMut` pertencen só a un núcleo; a contaxe de referencias gardase nun `Cell<u32>`, e os tipos marcanse como nin `Send` nin `Sync`.

`LocalBuf` ten tres formas de almacenamento: as cargas que non superan `INLINE_CAP` (23 bytes) gardanse no propio valor; as cargas estáticas empréstanse `&'static [u8]`; as cargas de maior tamaño colócanse en bloques compartidos. Os bloques compartidos teñen dous tipos de cabeceira: o bloque normal aloxa 16 bytes de `RcShared` e a carga na mesma asignación, mentres que a cabeceira separada `DetachedShared` faise nunha asignación independente, apuntando a un bloque en bruto de tamaño exacto. Só `LocalBuf` implementa `Clone`: as cargas en liña cópianse byte a byte, as cargas estáticas compártese e os bloques compartidos incrementan a referencia.

`LocalBuf` implementa `Deref<Target = [u8]>` e `AsRef<[u8]>`; `LocalBufMut` engade `DerefMut` e `AsMut<[u8]>`.

- `INLINE_CAP`: límite superior da carga en liña, constante 23.
- `new` / `from_static`: o valor baleiro non asigna, a carga estática non se copia.
- `copy_from_slice`: copia a carga nun valor en liña ou nun bloco compartido normal.
- `from_vec`: as cargas non superiores a `INLINE_CAP` cópianse en liña; as cargas maiores recollen directamente a asignación en memoria de apilado do `Vec`, sen copiar nin reasignar; o vector baleiro trátase como copia normal e libérase por si só.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: a carga en liña cópiase a un novo valor en liña; as estáticas e os blocos compartidos compártense sen copia, e ao bloque compartido súmase un antes de avanzar o punteiro.
- `split_to` / `split_off`: parten os bytes visibles nunha posición dada; ao bloque compartido só súmase unha referencia e móvese o punteiro, a carga en liña cópiase in situ.
- `try_into_mut`: só ten éxito cando a carga é un bloco compartido normal ou un bloco de cabeceira desprendida e `ref_cnt == 1`; a carga en liña, a carga estática, a presenza doutros propietarios e os blocos de puzo devólvense intactos. O bloco de cabeceira desprendida desprende a cabeceira á vez e restablecese como buffer escribible sen cabeceira coa base orixinal e a capacidade. Ao ter éxito, se `len > 0`, dende `ptr` ata o final do bloco é escribíbel; se `len == 0`, recóllese o prefijo baleiro.

O `IoBuf::into_raw` de `LocalBuf` promove primeiro a carga en liña non baleira a un bloque compartido; retirar o token non invalida o enderezo entregado ao núcleo; a en liña baleira devolve un enderezo pendente de lonxitude cero. O token `LocalRaw` retén o valor orixinal completo, e `from_raw` recómpoo directamente.

`LocalBufMut` non ten camiño en liña nin implementa `Clone`: `with_cap` cando `cap > 0` asigna directamente un bloco nudo sen cabeceira de exactamente `cap` bytes, sen engadir ningunha cabeceira, polo que unha solicitude de 4 KiB coincide exactamente coa clase de tamaño de 4 KiB do asignador; `cap == 0` non asigna, igual ca `new`. A destrución exclusiva libera directamente o bloco nudo.

- `new` / `with_cap` / `with_shared_cap`: crean un valor baleiro, asignan un bloque en bruto de exactamente `cap` bytes, ou asignan en simultáneo a cabeceira compartida e a carga, para que o posterior `freeze` poida traspasalo directamente.
- `len` / `cap` / `is_empty` / `remaining_mut`: lonxitude visible, capacidade, comprobación de baleiro e restantes escribíbeis.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escrita dos bytes visibles e axuste de lonxitude; `set_len` é `unsafe`.
- `clear`: oculta todos os bytes, e cando é o único propietario, recóllese o prefijo baleiro á fronte do bloco e cómputase de novo na capacidade; o bloco de cabeceira desprendida desprende a cabeceira á vez, restablecendo o estado sen cabeceira.
- `reserve`: se a capacidade restante é suficiente, non se asigna; se é o único propietario e o bloco completo é suficiente, móvese o prefijo á fronte do bloco e recóllese; en caso contrario, asignase un novo bloco nudo, e a capacidade tómase como o máximo de `len + additional`, `GROW_MIN` (64) e o dobre da capacidade anterior, e cópiase o prefijo.
- `put_slice` / `put_u8`: aseguran espazo antes de anadir.
- `split_to_frozen` / `freeze`: conxela os primeiros `at` bytes ou o tramo completo nun `LocalBuf` so de lectura, compartindo o mesmo bloco co valor mutable sen que os intervalos se superpoñan; ao primeiro compartimento dun bloco sen cabeceira engádese unha cabeceira desprendida, e `freeze` para cargas non superiores a `INLINE_CAP` muda á copia en liña e libera o bloco nudo.

`LocalMutRaw` é o token entregado ao núcleo; `into_raw` de `LocalBufMut` entrega o seu prefacio visible, e `into_raw_mut` entrega a capacidade enteira.

### Tamaño de páxina e aliñamento

`ALIGN_4K` (4096) é só o aliñamento mínimo para E/S directa, non equivale á páxina base do núcleo: en Apple Silicon a páxina base é de 16 KiB, en algúns Linux arm64 é de 64 KiB. A lonxitude de mapeo de `PageArena`, a lonxitude de recollida de `discard_range` e as desprazamentos de `F_NOCACHE`/escrita directa dos backends deben calcularse en función da páxina base.

- `page_byte`: a páxina base do proceso actual; en Unix resólvese con `sysconf(_SC_PAGESIZE)`; cando `feature = "std"` úsase `OnceLock` para gardar en caché unha soa vez; nas construcións `no_std + alloc` cúmprese en cada consulta sen `OnceLock`; en Windows, Miri e bare metal rétese a `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; a E/S directa e as transmisións sen caché a nivel de descritor usan uniformemente ese grao.
- `page_round_up` / `page_round_down`: redondean a lonxitude cara arriba/abaixo a páxinas base completas; en caso de desbordamento ao redondear cara arriba satura a `usize::MAX`; cando se require asignación, o control de disposición rexeita.
- `PageArena`: `try_new` redonda a capacidade cara arriba a páxinas base completas; `len` é sempre un múltiplo enteiro da páxina base; `discard_range` só contrae cara dentro a páxinas base completas; un rango que cruza páxinas non danifica por erro os datos de subpáxinas que seguen vivas.

### Piscina de blocos de páxina

`SizeClass` son cinco categorías de tamaño de bloque; `CLASS_CNT` é 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` son 1, 2, 4, 16 e 64 KB respectivamente.
- `block_per_arena`: nas tres primeiras categorías, 64 blocos por zona de páxina; `K16` ten 32 e `K64` ten 16.
- `arena_byte_len`: tamaño de bloque por número de blocos, sempre múltiplo enteiro de 4 KB.
- `for_size`: a mínima categoría que acolla ese tamaño; cero ou máis de 64 KB devolve `None`.

`PoolCfg` describe a estratexia de recollida; `new` por defecto non retén zonas de páxina; recólleses despois de dous tempos de inactividade consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de zonas de páxina a manter en cada categoría cando está inactiva.
- `with_idle_tick_min` / `idle_tick_min`: cantos tempos de inactividade consecutivos antes de permitir a recollida.

`BufPool` mantén dentro dun único núcleo cinco rangos de blocos de páxina, cada rango mapease directamente desde o núcleo, e o estado dos blocos comprímese nun mapa de bits `u64`: os bits de dispoñibilidade dos primeiros 64 rangos van en liña no balde, mentres que os demais van nun mapa de bits complementario. A asignación e a devolución son camiños quentes en liña; á devolución só se escribe o bit de dispoñibilidade cando un rango pasa de completamente cheo a ter un bloco libre, nos demais casos non se toca o mapa de bits. O estado do balde vai nun `UnsafeCell`, cada operación só toma un préstamo exclusivo unha vez dentro da mesma chamada e remátase inmediatamente, polo que non xorde conflito de préstamos nin se paga a verificación en tempo de execución de `RefCell`; `handle_cnt` púxose no primeiro campo da estrutura, comparte a liña de caché principal co recuento de `Rc` e o campo quente do primeiro balde, o camiño de devolución léoo antes de decidir se toca o estado de baleiro.

- `new` / `with_cfg` / `cfg`: crea a piscina e lía ou establece a estratexia.
- `alloc` / `alloc_for`: prestan un bloque da categoría indicada ou da mínima que acolla ese tamaño; a segunda devolve `None` para cero e tamaños excesivos.
- `trim_idle_rss`: recibe lecturas monótonas en nanosegundos e estima o nivel alto mediante unha media móbil ponderada exponencial sobre enteiros; desvincula bloques de páxinas inactivos ou descarta no sitio páxinas residentes, libera ao mesmo tempo as cabeceiras conxeladas almacenadas en caché e devolve a cantidade recuperada.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloques activos dun nivel ou de todos, áreas de páxinas mapeadas e número de bytes mapeados.
- Clonar só incrementa a contaxe de manexas; cando se libere a última manexa, as zonas de páxina totalmente inactivas desmapeanse de inmediato, e as ocupadas libéranse ao devolverse o último bloque.
- `PoolInner` implementa `ReclaimHook`; `on_reclaim` de `BufPool` reenvía a `trim_idle_rss`; o criterio de `has_reclaim` coincide coa marxe de estado estable de `trim_idle_rss`. As zonas de bloques que se conservan no estado estable e xa descartaron páxinas residentes non se consideran recuperables, polo que o bucle de folga pode permanecer inactivo durante períodos prolongados.
- `reclaim_weak`: devolve un `Weak<dyn ReclaimHook>` ligado ao estado compartido da piscina. O gancho sobrevive coa rexión de blocos de páxina; ao rexistrar o gancho de recollida no conductor, non fai falta retener un `Rc<BufPool>` que só existe polo `Weak`.

`PooledBuf` é un bloque escribíbel prestado; o desmonte, o xeo ou a liberación do token devolven o bloque á zona de páxina.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: lonxitude visible, tamaño do bloque, categoría e axuste de lonxitude.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles e axuste de lonxitude `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: proporcionan unha vista non inicializada do bloque completo e o enderezo do primeiro byte, sen verse afectados polo recorte de `len`; quen conserve headroom/tailroom pode acceder directamente a calquera desprazamento cando `len` sexa cero, sen necesidade de almacenar en caché a dirección base. `as_uninit_mut` é un método `unsafe` e quen o chama debe garantir que o prefixo visible permaneza inicializado.
- `open_mut`: amplía a lonxitude visible ata `offset + need` segundo a necesidade e devolve unha fatía escribile; salta a reinicialización a cero duplicada dos bloques xa inicializados por completo; só completará a zona final non escrita con zeros segundo a necesidade se a semántica do bloque completo se corrompeu ao escribir a través dunha vista non inicializada.
- `freeze`: conxela os bytes visibles nun `LocalBuf` e substitúe a cabeceira por unha que inclúa unha devolución de chamada personalizada para a liberación; a cabeceira obtense da caché do conxunto e devólvese e almacénase cando se destrúe a última vista; en condicións estables, nin a conxelación nin a liberación asignan memoria. Aínda que se liberen todos os manillares do conxunto, o bloque segue devolvéndose á zona correcta de bloques de páxinas; os valores nulos devólvense directamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; o token `PooledRaw` retén todo o bloque.

### Combinadores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` implántanse automaticamente para todos os fluxos correspondentes, devolven `impl Future` nativo, sen encaixado.

- `read_exact`: enche `0..buf_cap()`; a primeira pasada entrega o buffer directamente ao fluxo, sen envolver nun `Slice`, cando se enche devolve, só unha lectura parcial ou `Interrupted` entra no bucle de continución; capacidade cero acádese directamente, superar `u32::MAX` recházase antes de entregar; se a fonte remata antes, éronse `UnexpectedEof`, se o fluxo achica o buffer, éronse `InvalidData`.
- `write_all`: escribe todo o prefijo inicializado; a primeira pasada tamén entrega o buffer directamente, cando se escribiu todo á vez devolve; se o receptor non acepta nin un byte, éronse `WriteZero`.
- `write_vec_all`: escribe o vector completo segundo `total_len`; tras unha escritura parcial, o cursor interno oculta os bytes aceptados e a seguinte roldada continúa desde a posición correcta; devolve `(resultado, nº de bytes aceptados, vector orixinal)`; nun fallo tamén presenta o prefixo xa escrito, para que o chamador determine se pode reproducir o tramo completo.
- `write_pair_all`: envía dous búferes dunha soa vez mediante `IoPair`; se a capa de transporte non acepta ningún byte e rexeita as escritas dispersas e agregadas con `Unsupported`, retrocede automaticamente a dúas chamadas secuenciais a `write_all` e devolve os dous búferes tal cal.
- `read_exact_at`: con `&self`, lectura localizada continua desde `off`; o offset avanza co progreso; se a suma de offsets supera `u64` dá `BufError::OffsetOverflow`.
- `write_all_at`: con `&self` localiza e escribe todo o prefixo inicializado, permitindo escritas en paralelo sobre segmentos disxuntos no mesmo manexo.

Cando algún método dá erro, o búfer devólvese xunto co erro.

### Copia xestionada

`copy_managed` e `copy_managed_pooled` escriben na saída cada xanela que o lector xestionado presta; a xanela cópiase primeiro nun almacenamento temporal, despois retírase con `consume`, e só entón envíase á escritura, de modo que a escritura non preste o búfer circular do lector.

- Ambos comparten o mesmo bucle: só se volve a obter o buffer provisional cando a súa capacidade non chegue á xanela actual; en caso contrario, reúsase. A xanela cópiase en bruto ao provisional e aplícase `set_len`; despois, `consume` retírala.
- `copy_managed`: na primeira roldada, asigna un provisional de 64 KB fixos de `LocalBufMut` sen cabeza.
- `copy_managed_pooled`: na primeira volda toma da piscina o bloque mínimo que acolla o tamaño da xanela; cando a xanela crece, sobe ata `K64` como máximo; superar todas as categorías dá `InvalidInput`; o bloque temporal vén da piscina e devólvese directamente en caso de fallo ou cancelación.
- Ambos devolven o total de bytes aceptados pola saída; se a contaxe supera `u64` dá `InvalidData`.

A diferenza entre ambos só está na orixe da temporización: o primeiro crea o seu propio bloque do montón, o segundo reutiliza un bloque da piscina.

### Características e control de compilación

Por defecto actívase `std`; cando se desactiva, compílase con `#![no_std]` + `alloc`, dispoñible en obxectivos sen sistema operativo como `aarch64-unknown-none`, `x86_64-unknown-none`, etc.

- `default = ["std"]`: mantén o comportamento do anfitrión inalterado.
- `std`: só engade a conversión a `std::io::Error` e retransmite `hio_trait/std` e `thiserror/std`.
- A dependencia de `libc` en Unix desactiva as súas características por defecto, polo que as construcións `#![no_std]` con `--no-default-features` resultan viábeis.

Sen `std`, `BufError` segue podendo converterse a `hio_trait::IoError`; só a conversión a `std::io::Error` está controlada por características. En obxectivos bare metal, a asignación de blocos de páxina vai polo `alloc_zeroed` do asignador global, a liberación polo `dealloc`, e `discard_chunk` devolve `false`.

### Erros

`BufError` ten tres variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`. Cando está activado `std`, a conversión a `io::Error` mapea sempre a `InvalidInput`; en calquera combinación de características pode converterse a `hio_trait::IoError`.

## Detalle da avaliación de rendemento

${ ./bench/detail.md }
