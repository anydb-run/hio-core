# hio_buf

Capa de bufferes de base del runtime de hio; proporciona almacenamiento alineado, vistas compactas, dueños locales no atómicos, pools de bloques de página alineados a página y un combinador de lectura/escritura sin empaquetado, para el bucle de eventos de un solo núcleo.

Las llamadas de lectura/escritura de tipo completas exigen que, mientras el kernel retiene el buffer, el espacio de usuario no pueda dejar punteros exclusivos; al regresar, el buffer debe devolverse tal cual. `hio_buf` solidifica estas restricciones en tipos: la dirección es estable durante todo el ciclo de vida, la propiedad se cede íntegramente y se reconstruye, y ni el fallo ni la cancelación filtran asignaciones.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- La entrega no deja alias: el token mantiene la propiedad del bloque completo y durante el uso del kernel no hay referencias colgantes.
- Dirección estable: la carga en línea se promueve a un bloque compartido antes de entregarla al kernel; retirar el token no invalida el puntero.
- Vista compacta: los desplazamientos se guardan en `u32`; los cortes repetidos no generan nuevas asignaciones.
- Conteo no atómico: dentro de un solo núcleo se usa un entero ordinario para mantener el número de propietarios, ahorrando instrucciones atómicas。
- Dueño mutable compacto: `LocalBufMut` usa un `Backing` marcado para comprimir «asignación cruda» y «cabecera compartida» en 32 bytes; la recuperación por delante ya no requiere un campo de dirección base separado.
- Congelación con asignación única: `LocalBufMut::with_shared_cap` asigna directamente la cabecera y la carga; luego `freeze` solo transfiere la cabecera existente, ahorrando la segunda asignación.
- Estadísticas de bloques activos: `BufPool::total_live_block_cnt` agrega la cantidad de bloques en uso de las cinco clases de tamaño.
- Cero copia con agrupación: al congelar solo se transfiere la propiedad; el bloque se devuelve cuando se libera la última vista, y el encabezado se reutiliza desde la caché del grupo. En régimen estable, la congelación no realiza asignaciones.
- Descriptores agrupados de forma compacta: `PooledBuf` y `ManagedBuf` ocupan 24 bytes fijos; longitud, nivel y marcador de ranura se comprimen en un único `u32`.
- Reclamación de inactividad: según el nivel máximo de actividad, se decide si se desmapea o se descartan las páginas residentes in situ.
- Tamaño de página unificado: `page_byte` lee la página base del proceso; `io_align` toma el mayor entre la página base y `ALIGN_4K`; `page_round_up` / `page_round_down` se usan para el mapeo de bloques de página y el alcance de recuperación; las páginas de 16 KiB de Apple Silicon no se tratan como 4 KiB.
- Fallo sin pérdida de búfer: el compositor devuelve el error junto con el búfer.
- Por defecto `no_std` + `alloc`: compila incluso para objetivos sin sistema operativo; `std` solo añade la conversión de errores de la biblioteca estándar.

## Estructura de archivos

- `src/lib.rs`: exportación de módulos; todos los tipos públicos se importan desde la raíz del crate.
- `src/error.rs`: `BufError` y la conversión a `io::Error`.
- `src/sys.rs`: llamadas al sistema privadas y caché del tamaño de página; indicios de páginas grandes, mapeo y liberación de bloques de página; descarte de páginas residentes.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` y `AlignedBuf`.
- `src/slice.rs`: `Slice` y los rasgos de extensión de corte para lectura `IoBufExt` y escritura `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` y los tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` y `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` y `ManagedBuf`, para reutilizar buffers de recepción administrados en backends de red; `new` resuelve `buf_len` a una clase de tamaño en el momento de la construcción y la cachea; `acquire` toma un bloque directamente de ese nivel y, al superar el nivel máximo, reporta que no está soportado.
- `src/comb.rs`: cuatro rasgos de compositor, además de `copy_managed` y `copy_managed_pooled`.
- `examples/buf_basic.rs`: demostración completa y ejecutable.

## Uso e interfaz

```rust
//! Recorrido del núcleo de `hio_buf`: almacenamiento alineado y vistas compactas,
//! dueños locales no atómicos, pools de bloques de página alineados a página
//! y un combinador de flujos por préstamo; todo impulsado por un sencillo executor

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

/// de archivo único sobre una simulación de transferencia por fragmentos.
///
/// Impulsa `fut` hasta su completion en el hilo actual.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Ninguna de las simulaciones de transferencia siguientes espera un despertar para terminar; un bucle de ocupación basta.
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
    // SEGURIDAD: la copia siguiente inicializa exactamente `0..take` y `set_len` publica el mismo rango.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // Origen por fragmentos: una sola `read` entrega a lo sumo `frag` bytes.
    // El buffer destino mantiene `buf_cap()` bytes escribibles.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // y el buffer destino dispone de `buf_cap()` bytes de escritura.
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

/// SAFETY: La copia de arriba inicializa exactamente los primeros `take` bytes.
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
      // Destino por fragmentos: una sola `write` acepta a lo sumo `frag` bytes.
      // SAFETY: Tras la división, cada buffer propio corresponde a una entrada válida,
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // y `take` cae dentro de ese intervalo legible.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Origen administrado: `fill_buf` presta una ventana de hasta `frag` bytes.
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
  // Almacén alineado y vista compacta. `slice_mut` abre una ventana escribible,
  // `read_exact` la rellena, `into_inner` devuelve la propiedad, luego `slice`
  // `read_exact` la rellena, `into_inner` devuelve el dueño y luego `slice`
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // lee el prefijo inicializado, sin asignación secundaria.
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

  // Dos buffers propios se fusionan en un vector de dispersión-reunión para una sola llamada.
  // Dueño local. El prefijo congelado y la cola congelada comparten la misma asignación;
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

  // las rebanadas no producen copias y el bloque se recupera al convertirse en dueño único.
  // Pool de bloques de página. Toma un bloque del nivel adecuado más pequeño, lo rellena con lecturas por fragmentos y lo congela sin copia;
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

  // combinador por préstamo. `read_exact` llena la fuente de fragmentos, `write_all` vacía el destino de fragmentos,
  // `copy_managed_pooled` hace que la ventana del lector administrado fluya a través del mismo bloque acopiado.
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

Para una demostración completa y ejecutable, véase [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interfaz

### Almacenamiento alineado

La dirección inicial de `AlignedBuf` está alineada a `ALIGN_4K` (4096 bytes); la estructura ocupa 24 bytes y está pensada para lectura/escritura directa. Detenta la asignación del bloque completo; puede moverse entre hilos, pero no comparte bytes escribibles.

- `try_with_cap` / `with_cap`: asigna `cap` bytes; la longitud visible es cero. Si el layout no puede representarse, el primero devuelve `BufError::CapOverflow` y el segundo lanza un pánico.
- `with_zeroed`: asigna `cap` bytes con inicialización a cero; la longitud visible es igual a la capacidad.
- `from_slice`: asigna y copia `src`; la longitud visible es igual a la longitud del fragmento.
- `cap` / `len` / `is_empty`: capacidad, longitud visible y comprobación de vacío.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: dirección del primer byte y prefijo visible.
- `clear` / `truncate` / `set_len`: ocultan todos los bytes, truncan o ajustan la longitud visible; `set_len` es `unsafe` y el llamador debe garantizar que la nueva longitud no exceda la capacidad.

El valor vacío usa un puntero colgante con dirección `ALIGN_4K`; un fragmento de longitud cero sigue siendo válido. `Deref`, `AsRef` y `AsMut` apuntan al prefijo visible. El token de `IoBuf` es una dirección, capacidad y longitud; `IoBufMut` además entrega la capacidad completa al kernel.

### Vistas compactas

`Slice<B>` guarda `start..end` sobre el buffer subyacente; las dos offsets se comprimen a `u32`, de modo que `Slice<Vec<u8>>` ocupa exactamente 32 bytes en objetivos de 64 bits y 20 bytes en objetivos de 32 bits; las subdivisiones no asignan.

- `Slice::new` / `new_mut`: comprueban el rango contra el prefijo inicializado y la capacidad escribible, respectivamente. Un desborde devuelve `BufError::SliceOutOfBound`; si el desplazamiento final no cabe en `u32`, devuelve `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recuperan o prestan el propietario; los dos últimos salen de la vista.
- `start` / `end` / `range`: desplazamientos absolutos de la vista dentro del búfer subyacente.
- `flatten`: fusiona dos niveles de vista en uno solo; las offsets se refieren al buffer más externo.
- `IoBufExt::try_slice` / `slice`: crean una vista para cada búfer de solo lectura; `slice` lanza pánico ante un desborde.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: crean una vista escribible para cada búfer escribible.

`Slice` implementa `IoBuf`, `IoBufMut` y `SetLen`: al desmontar, desplaza la dirección subyacente al inicio visible; el token detenta el bloque completo y, al reconstruir, restaura la misma vista según el token.

### Vector de dos segmentos

`IoPair<A, B>` es una pareja de dos búferes; sus campos son públicos y una sola llamada permite enviar los dos segmentos.

- `new` / `into_inner`: envuelven y recuperan los dos propietarios.
- `IoVecBuf`: `vec_len` es siempre 2, `total_len` es la suma de las dos longitudes inicializadas y `into_raw_vec` escribe a lo sumario dos entradas.
- `IoVecBufMut`: `total_cap` es la suma de las dos capacidades; `into_raw_mut_vec` escribe a lo sumario dos entradas escribibles y `set_vec_len` completa primero el primer segmento antes de asignar el segundo.

Tras desmontar el primer búfer, un guardián retiene el token; si el desmontaje del segundo lanza pánico, el guardián restaura el primero: ni fuga ni doble liberación.

### Propietarios locales

`LocalBuf` y `LocalBufMut` pertenecen a un solo núcleo; el recuento de referencias se guarda en `Cell<u32>` y los tipos están marcados como ni `Send` ni `Sync`.

`LocalBuf` tiene tres formas de almacenamiento: las cargas que no superan `INLINE_CAP` (23 bytes) se guardan dentro del valor; las cargas estáticas toman prestado `&'static [u8]`; las cargas más grandes van en un bloque compartido. Los bloques compartidos tienen dos tipos de cabecera: el bloque normal coloca un `RcShared` de 16 bytes y la carga en la misma asignación; la cabecera separada `DetachedShared` se asigna por separado y apunta a un bloque crudo de tamaño exacto. Solo `LocalBuf` implementa `Clone`: las cargas en línea se copian byte a byte, las cargas estáticas se comparten y los bloques compartidos se incrementan en uno.

`LocalBuf` implementa `Deref<Target = [u8]>` y `AsRef<[u8]>`; `LocalBufMut` añade además `DerefMut` y `AsMut<[u8]>`.

- `INLINE_CAP`: límite superior de la carga en línea, constante 23.
- `new` / `from_static`: el valor vacío no asigna; la carga estática no se copia.
- `copy_from_slice`: copia la carga en el valor en línea o en un bloque compartido común.
- `from_vec`: las cargas de no más de `INLINE_CAP` se copian en línea; las cargas más grandes toman directamente la asignación en el montón de `Vec`, sin copiar ni reasignar; los vectores vacíos se tratan como una copia normal y se liberan por sí solos.
- `len` / `is_empty` / `as_slice`: bytes visibles.
- `slice`: la carga en línea se copia en un nuevo valor en línea; las cargas estáticas y compartidas se comparten sin copia; en el bloque compartido, primero se incrementa el contador y luego se avanza el puntero.
- `split_to` / `split_off`: dividen los bytes visibles en dos en la posición indicada; en un bloque compartido solo se incrementa la referencia y se mueve el puntero, en la carga en línea se copia in situ.
- `try_into_mut`: solo tiene éxito cuando la carga es un bloque compartido común o un bloque con cabecera separada y `ref_cnt == 1`; las cargas en línea, las estáticas, las que aún tienen otros propietarios y los bloques de la pool se devuelven tal cual. El bloque con cabecera separada se desprende simultáneamente de la cabecera y se restaura como un búfer sin cabecera y escribible, usando la dirección base y la capacidad originales. En caso de éxito, si `len > 0`, desde `ptr` hasta el final del bloque todo es escribible; si `len == 0`, se recicla directamente el prefijo.

`IoBuf::into_raw` de `LocalBuf` promueve una carga en línea no vacía a un bloque compartido antes de entregarla; retirar el token no invalida la dirección cedida al kernel. Una carga en línea vacía devuelve una dirección colgante de longitud cero. El token `LocalRaw` retiene el valor original completo; `from_raw` lo recupera directamente.

`LocalBufMut` no tiene un camino en línea ni implementa `Clone`: `with_cap`, cuando `cap > 0`, asigna directamente un bloque sin cabecera de exactamente `cap` bytes, sin añadir ninguna cabecera, de modo que una solicitud de 4 KiB encaja justo en la clase de tamaño de 4 KiB del asignador; `cap == 0` no asigna, al igual que `new`. El destructor exclusivo libera directamente el bloque sin cabecera.

- `new` / `with_cap` / `with_shared_cap`: crean un valor vacío, asignan un bloque crudo de exactamente `cap` bytes, o asignan de una vez la cabecera compartida y la carga, para que el `freeze` posterior las transfiera directamente.
- `len` / `cap` / `is_empty` / `remaining_mut`: longitud visible, capacidad, comprobación de vacío y bytes restantes escribibles.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: lectura/escritura de bytes visibles y ajuste de longitud; `set_len` es `unsafe`.
- `clear`: oculta todos los bytes y, si es el único propietario, cuenta el prefijo liberado al inicio del bloque como capacidad; un bloque con cabecera separada se desprende simultáneamente de la cabecera y se restaura al estado sin cabecera.
- `reserve`: si la capacidad restante es suficiente, no se asigna nada; si es el único propietario y el bloque entero es suficiente, se mueve el prefijo de vuelta al inicio del bloque y se recicla; en caso contrario, se asigna un nuevo bloque sin cabecera cuya capacidad es el máximo entre `len + additional`, `GROW_MIN` (64) y el doble de la capacidad anterior, y luego se copia el prefijo.
- `put_slice` / `put_u8`: reservan espacio antes de añadir.
- `split_to_frozen` / `freeze`: congela los primeros `at` bytes o todo el rango en un `LocalBuf` solo de lectura, compartiendo el mismo bloque con el valor mutable sin superposición de rangos; un bloque sin cabecera obtiene una cabecera separada la primera vez que se comparte; `freeze`, para cargas de no más de `INLINE_CAP`, cambia a copia en línea y libera el bloque sin cabecera.

`LocalMutRaw` es el token que se entrega al kernel; `into_raw` de `LocalBufMut` cede su prefijo visible y `into_raw_mut` cede la capacidad completa.

### Tamaño de página y alineación

`ALIGN_4K` (4096) es solo la alineación mínima para E/S directa y no equivale a la página base del kernel: en Apple Silicon la página base es de 16 KiB y en algunos arm64 Linux es de 64 KiB. La longitud de mapeo de `PageArena`, el alcance de recuperación de `discard_range` y las offsets de `F_NOCACHE`/escritura directa del backend deben calcularse según la página base.

- `page_byte`: página base del proceso actual; en Unix se resuelve con `sysconf(_SC_PAGESIZE)`; con `feature = "std"` se cachea una sola vez mediante `OnceLock`, mientras que en builds `no_std + alloc` se consulta en cada llamada sin usar `OnceLock`; en Windows, Miri y bare metal se usa `ALIGN_4K` como valor de referencia.
- `io_align`: `ALIGN_4K.max(page_byte())`; tanto la E/S directa como las transferencias sin caché a nivel de descriptor usan este mismo grano.
- `page_round_up` / `page_round_down`: redondean la longitud hacia arriba/hacia abajo a un múltiplo entero de la página base; el desbordamiento al redondear hacia arriba satura en `usize::MAX`, y si se requiere asignación, la comprobación de layout la rechaza.
- `PageArena`: `try_new` redondea la capacidad hacia arriba a un múltiplo de página base; `len` es siempre un múltiplo entero de la página base; `discard_range` solo contrae hacia dentro a un múltiplo de página base, de modo que un rango que abarca varias páginas no daña datos de subpáginas aún vivas.

### Piscina de bloques de página

`SizeClass` define cinco tamaños de bloque; `CLASS_CNT` es 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` son 1, 2, 4, 16 y 64 KB respectivamente.
- `block_per_arena`: las tres primeras clases tienen 64 bloques por área de bloques de página; `K16` tiene 32 y `K64` tiene 16.
- `arena_byte_len`: el tamaño de bloque por el número de bloques; siempre es un múltiplo entero de 4 KB.
- `for_size`: la clase mínima que puede contener ese tamaño; devuelve `None` para cero o superior a 64 KB.

`PoolCfg` describe la estrategia de reclamación; `new` por defecto no retiene áreas de bloques de página y reclama tras dos latidos de inactividad consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de áreas de bloques de página que se retienen por clase cuando está inactiva.
- `with_idle_tick_min` / `idle_tick_min`: número de latidos de inactividad consecutivos antes de permitir la reclamación.

`BufPool` mantiene cinco rangos de zonas de páginas por núcleo; cada zona de páginas se mapea directamente desde el kernel y el estado de los bloques se comprime en un mapa de bits de `u64`: los bits de disponibilidad de las primeras 64 zonas de páginas están en línea en los cubos y las adicionales se colocan en un mapa de bits suplementario. La asignación y el retorno son rutas en línea de alto rendimiento; al devolver, solo se escribe un bit de disponibilidad cuando una zona de páginas pasa de estar completamente llena a tener bloques libres, y en los demás casos no se toca el mapa de bits. El estado de los cubos se guarda en un `UnsafeCell`; cada operación toma un único préstamo exclusivo dentro de la misma llamada y lo termina de inmediato, por lo que no hay conflictos de préstamo ni se paga la comprobación en tiempo de ejecución de `RefCell`; `handle_cnt` se coloca como primer campo de la estructura, compartiendo la primera línea de caché con la cuenta de `Rc` y los campos calientes del primer cubo; la ruta de retorno lo lee primero y luego decide si debe tocar el estado de disponibilidad.

- `new` / `with_cfg` / `cfg`: crea la piscina y lee o fija la estrategia.
- `alloc` / `alloc_for`: presta un bloque de la clase indicada o de la mínima clase que contenga ese tamaño; el segundo devuelve `None` para cero o un tamaño excesivo.
- `trim_idle_rss`: recibe una lectura monótona en nanosegundos y estima el nivel alto mediante una media móvil ponderada exponencialmente sobre enteros; desvincula bloques de páginas inactivos o descarta in situ páginas residentes, además de liberar encabezados congelados en caché, y devuelve la cantidad recuperada.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: bloques activos por nivel o en total, regiones de bloques de páginas mapeadas y número de bytes mapeados.
- Clonar solo incrementa el contador de manejadores; al liberar el último, las áreas de bloques de página completamente inactivas se desmapean de inmediato, mientras las ocupadas se liberan por sí solas al devolver el último bloque.
- `PoolInner` implementa `ReclaimHook`, el `on_reclaim` de `BufPool` reenvía a `trim_idle_rss`; el criterio de `has_reclaim` es coherente con el margen en estado estable de `trim_idle_rss`, los bloques de páginas en estado estable que ya han descartado páginas residentes no se consideran recuperables, y el bucle en espera puede dormir prolongadamente.
- `reclaim_weak`: devuelve un `Weak<dyn ReclaimHook>` vinculado al estado compartido del pool. El hook vive junto al área de bloques de página, de modo que al registrar el hook de recuperación en el driver no es necesario mantener un `Rc<BufPool>` que solo exista por el `Weak`.

`PooledBuf` es un bloque escribible prestado; su destrucción, congelamiento o liberación del token devuelven el bloque al área de bloques de página.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: longitud visible, tamaño del bloque, clase y ajuste de longitud.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visibles y ajuste de longitud `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: proporcionan una vista no inicializada del bloque completo y la dirección del primer byte, sin verse afectados por el recorte de `len`; los llamadores que conservan headroom/tailroom pueden direccionar directamente cualquier desplazamiento incluso cuando `len` es cero, sin necesidad de almacenar la dirección base. `as_uninit_mut` es un método `unsafe` y el llamador debe garantizar que el prefijo visible permanezca inicializado.
- `open_mut`: amplía la longitud visible hasta `offset + need` bajo demanda y devuelve un fragmento mutable, omitiendo el relleno en cero repetido de los bloques ya completamente inicializados; solo si una vista no inicializada ha corrompido previamente la semántica de un bloque completo, se rellenan a cero bajo demanda las zonas no escritas de la parte final.
- `freeze`: congela los bytes visibles en un `LocalBuf` y sustituye el encabezado por uno con devolución de llamada de liberación personalizada; el encabezado se extrae de la caché del grupo y se devuelve y almacena en caché cuando se destruye la última vista. En régimen estable, ni la congelación ni la liberación realizan asignaciones. Incluso si se liberan todos los descriptores del grupo, el bloque sigue devolviéndose al bloque de páginas correcto; los valores nulos se devuelven directamente.
- Implementa `IoBuf`, `IoBufMut` y `SetLen`; el token `PooledRaw` retiene el bloque completo.

### Compositores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` y `WriteAtRentExt` se implementan automáticamente para todas las corrientes correspondientes; devuelven un `impl Future` nativo, sin encajonar.

- `read_exact`: rellena `0..buf_cap()`; en la primera pasada se entrega directamente el búfer al flujo sin envolverlo en `Slice` y se devuelve al estar lleno; solo una lectura parcial o `Interrupted` entra en el bucle de reanudación; si la capacidad es cero, se resuelve directamente con éxito; si supera `u32::MAX`, se rechaza antes de la entrega; si la fuente termina antes de lo previsto, se emite `UnexpectedEof`; si el flujo reduce el búfer, se emite `InvalidData`.
- `write_all`: escribe todo el prefijo inicializado; en la primera pasada se entrega directamente el búfer y se devuelve al escribirlo todo de una vez; si el receptor no acepta ni un solo byte, se emite `WriteZero`.
- `write_vec_all`: escribe el vector completo según `total_len`; tras una escritura parcial, un cursor interno oculta los bytes ya aceptados y la siguiente ronda continúa desde la posición correcta; devuelve `(resultado, bytes aceptados, vector original)` y, en caso de fallo, también proporciona el prefijo escrito para que el llamador decida si puede reintentar el tramo completo.
- `write_pair_all`: envía dos búferes en una única presentación a través de `IoPair`; si la capa de transporte no ha aceptado ningún byte y rechaza la escritura de dispersión-reunificación con `Unsupported`, se recae automáticamente en dos llamadas secuenciales a `write_all` y se devuelven ambos búferes tal cual.
- `read_exact_at`: lectura posicionada continua desde `off` con `&self`; el desplazamiento avanza con el progreso. Si la suma de desplazamientos excede `u64`, se emite `BufError::OffsetOverflow`.
- `write_all_at`: escribe de forma posicionada todo el prefijo ya inicializado con `&self`, lo que permite escrituras concurrentes en segmentos disjuntos sobre el mismo handle.

Cuando un método produce un error, el búfer se devuelve junto con el error.

### Copia administrada

`copy_managed` y `copy_managed_pooled` escriben en el destino la ventana que el lector administrado presta en cada iteración: primero se copia a un área de intercambio, luego se retira con `consume`, y solo después se entrega para escribir, de modo que la escritura no toma prestado el búfer circular del lector.

- Ambos comparten el mismo bucle: solo se reaprovecha el almacenamiento intermedio cuando su capacidad no cubre la ventana actual, de lo contrario se reutiliza; primero se copia bruta la ventana al intermedio y se llama `set_len`, luego se retira con `consume`.
- `copy_managed`: en la primera pasada asigna un almacenamiento intermedio `LocalBufMut` sin cabecera de 64 KB fijos.
- `copy_managed_pooled`: la primera iteración toma de la piscina el bloque de la clase mínima que contenga el tamaño de la ventana; si la ventana crece, sube hasta `K64` como máximo; si excede todas las clases, se emite `InvalidInput`. El bloque de intercambio proviene de la piscina y se devuelve directamente ante un fallo o cancelación.
- Ambas devuelven el número total de bytes aceptados por el destino; si el recuento excede `u64`, se emite `InvalidData`.

La única diferencia es la procedencia del área de intercambio: el primero crea su propio bloque de montón, el segundo reutiliza un bloque de la piscina.

### Características y puertas de compilación

Por defecto se habilita `std`; al desactivarlo, la compilación usa `#![no_std]` + `alloc` y puede usarse en objetivos sin sistema operativo como `aarch64-unknown-none`, `x86_64-unknown-none`, etc.

- `default = ["std"]`: mantiene el comportamiento del host sin cambios.
- `std`: solo añade la conversión a `std::io::Error` y reexpone `hio_trait/std` y `thiserror/std`.
- La dependencia de `libc` en Unix tiene desactivadas sus características por defecto, de modo que la compilación `#![no_std]` con `--no-default-features` es viable.

Sin `std`, `BufError` aún puede convertirse en `hio_trait::IoError`; solo la conversión a `std::io::Error` queda tras la puerta. En objetivos bare metal, la asignación de bloques de página usa `alloc_zeroed` del asignador global y la liberación usa `dealloc`; `discard_chunk` devuelve `false`.

### Errores

`BufError` tiene tres variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` y `OffsetOverflow { off, delta }`. Con `std` habilitado, la conversión a `io::Error` mapea uniformemente a `InvalidInput`; en cualquier combinación de características puede convertirse a `hio_trait::IoError`.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
