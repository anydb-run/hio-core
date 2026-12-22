# hio_buf

Camada base de buffer do runtime hio, que fornece armazenamento alinhado, vistas compactas, propriedade local não atômica, pool de blocos de página alinhados por página e compositores de leitura/escrita sem boxing.

Em chamadas de leitura/escrita de estilo completado, enquanto o kernel retém o buffer, o espaço do usuário não pode manter ponteiros exclusivos; após o retorno, o buffer deve ser devolvido intacto. `hio_buf` codifica essas restrições em tipos: o endereço é estável durante o ciclo de vida, a propriedade é transferida integralmente e reconstruída, e falhas ou cancelamentos não vazam alocações.

## Avaliação de Desempenho

${ ./bench.md }

## Características principais

- Transições sem aliasing: o token detém a posse integral do bloco; durante o uso pelo núcleo, não há referências penduradas.
- Endereços estáveis: a carga embutida é promovida a um bloco compartilhado antes de ser entregue ao núcleo; a remoção do token não invalida ponteiros.
- Vistas compactas: deslocamentos são armazenados em `u32`; subdivisões repetidas não alocam.
- Contagem não atômica: em núcleo único, a contagem de proprietários usa inteiros comuns, evitando instruções atômicas.
- Proprietário mutável compacto: `LocalBufMut` usa um `Backing` com marca para comprimir "alocação nua" e "cabeçalho compartilhado" em 32 bytes, eliminando a necessidade de um campo separado de endereço base na recuperação frontal.
- Congelamento em única alocação: `LocalBufMut::with_shared_cap` aloca diretamente o cabeçalho e a carga; em seguida, `freeze` apenas transfere o cabeçalho existente, economizando a segunda alocação.
- Estatística de blocos ativos: `BufPool::total_live_block_cnt` agrega a contagem de blocos em uso das cinco classes de tamanho.
- Pooling zero-copy: ao congelar, apenas a propriedade é transferida; o bloco é devolvido quando a última visualização é liberada; o cabeçalho é reutilizado a partir do cache do pool; em estado estável, o congelamento não realiza alocações.
- Handles de pooling compactos: `PooledBuf` e `ManagedBuf` têm tamanho fixo de 24 bytes; o comprimento, o nível e o marcador de slot são compactados em um único `u32`.
- Reciclagem ociosa: a decisão entre desmapear ou descartar páginas residentes in loco é baseada no nível alto ativo.
- Unificação do tamanho de página: `page_byte` lê a página base do processo, `io_align` adota o maior entre a página base e `ALIGN_4K`, `page_round_up` / `page_round_down` servem para mapeamento de blocos de página e faixas de reutilização; páginas de 16 KiB no Apple Silicon não serão tratadas como 4 KiB.
- Falhas não perdem o buffer: o compositor devolve o erro junto com o buffer.
- Padrão `no_std` + `alloc`: compila para alvos sem sistema operacional; `std` apenas acrescenta a conversão de erros da biblioteca padrão.

## Layout de arquivos

- `src/lib.rs`: exportação de módulos; todos os tipos públicos são importados da raiz do crate.
- `src/error.rs`: `BufError` e a conversão para `io::Error`.
- `src/sys.rs`: chamadas de sistema privadas e cache de tamanho de página, dicas de página grande, mapeamento e liberação de blocos de página, descarte de páginas residentes.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` e `AlignedBuf`.
- `src/slice.rs`: `Slice` e as traits de extensão de subdivisão para leitura e escrita, `IoBufExt` e `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` e os tokens `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` e `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` e `ManagedBuf`, para reuso de buffers de recepção gerenciados por backends de rede; `new` resolve `buf_len` em classe de tamanho e faz cache na construção, `acquire` pega diretamente um bloco daquela classe; excedida a classe máxima, relata não suportado.
- `src/comb.rs`: quatro traits de compositor, além de `copy_managed` e `copy_managed_pooled`.
- `examples/buf_basic.rs`: demonstração completa e executável.

## Uso e interface

```rust
//! Percorrendo o núcleo de `hio_buf`: armazenamento alinhado e vistas compactas, propriedade local não atômica,
//! pool de blocos de página alinhados por página e compositores de fluxo por empréstimo,
//! tudo dirigido por um executor monoficheiro simples sobre transferência simulada por fragmentos.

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

/// Impulsiona `fut` até a conclusão na thread atual.
///
/// Cada transferência simulada abaixo termina sem aguardar despertar; um loop de espera basta.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Origem de fragmentos: uma única `read` entrega no máximo `frag` bytes.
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
    // SAFETY: a cópia abaixo inicializa exatamente `0..take` e o mesmo intervalo é publicado por `set_len`.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: a partir de `pos` na carga há `take` bytes legíveis,
    // o buffer de destino tem `buf_cap()` bytes graváveis.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: a cópia acima inicializou exatamente os primeiros `take` bytes.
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

/// Destino de fragmentos: uma única `write` recebe no máximo `frag` bytes.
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
      // SAFETY: após a divisão, cada buffer próprio corresponde a um item válido,
      // `take` ainda cai dentro desse intervalo legível.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` é o único token não restaurado nesta chamada.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Origem gerenciada: `fill_buf` empresta uma janela de no máximo `frag` bytes.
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
  // Armazenamento alinhado e vista compacta. `slice_mut` abre uma janela gravável,
  // `read_exact` a preenche, `into_inner` devolve a propriedade, e então `slice`
  // lê o prefixo inicializado, sem realocação.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Dois buffers próprios são mesclados em um vetor de dispersão/agregação, para uso em chamada única.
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

  // Propriedade local. O prefixo congelado e a cauda congelada compartilham a mesma alocação,
  // fatiar não gera cópia; o bloco é recuperado ao se tornar o único proprietário.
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

  // Pool de blocos de página. Pega o bloco da menor classe adequada, preenche por leitura em fragmentos e congela sem cópia;
  // ao destruir a vista congelada o bloco é devolvido; a região de blocos de página ociosos é desmapeada na próxima poda.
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

  // Compositor por empréstimo. `read_exact` enche a origem de fragmentos, `write_all` esvazia o destino de fragmentos,
  // `copy_managed_pooled` faz a janela do leitor gerenciado fluir pelo mesmo bloco poolizado.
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

Para uma demonstração completa e executável, consulte [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Armazenamento alinhado

O endereço inicial de `AlignedBuf` é alinhado a `ALIGN_4K` (4096 bytes); a struct ocupa 24 bytes e permite leitura/escrita direta; ela detém a alocação do bloco inteiro, pode ser movida entre threads, mas não compartilha bytes graváveis.

- `try_with_cap` / `with_cap`: aloca `cap` bytes com comprimento visível nulo; quando o layout não é representável, o primeiro retorna `BufError::CapOverflow` e o segundo entra em pânico.
- `with_zeroed`: aloca `cap` bytes com inicialização em zero; o comprimento visível é igual à capacidade.
- `from_slice`: aloca e copia `src`; o comprimento visível é igual ao comprimento da fatia.
- `cap` / `len` / `is_empty`: capacidade, comprimento visível e verificação de vazio.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: endereço do primeiro byte e prefixo visível.
- `clear` / `truncate` / `set_len`: ocultam todos os bytes, truncam ou ajustam o comprimento visível; `set_len` é `unsafe` e o chamador deve garantir que o novo comprimento não exceda a capacidade.

O valor nulo usa um ponteiro pendurado com endereço `ALIGN_4K`; fatias de comprimento zero ainda são válidas; `Deref`, `AsRef` e `AsMut` apontam para o prefixo visível. O token `IoBuf` é composto por endereço, capacidade e comprimento; `IoBufMut` entrega adicionalmente a capacidade integral ao núcleo.

### Vistas compactas

`Slice<B>` armazena `start..end` sobre o buffer subjacente, os dois deslocamentos comprimidos em `u32`; `Slice<Vec<u8>>` ocupa exatamente 32 bytes em alvos de 64 bits e 20 bytes em alvos de 32 bits; nova fatiagem não aloca.

- `Slice::new` / `new_mut`: verificam a faixa contra o prefixo inicializado e a capacidade gravável, respectivamente; estouro retorna `BufError::SliceOutOfBound`, e deslocamento final que não cabe em `u32` retorna `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: recupera ou empresta o proprietário; os dois últimos saem da vista.
- `start` / `end` / `range`: deslocamentos absolutos da vista no buffer subjacente.
- `flatten`: mescla duas camadas de vista em uma, com deslocamentos relativos ao buffer mais externo.
- `IoBufExt::try_slice` / `slice`: cria vistas para cada buffer de somente leitura; `slice` entra em pânico ao estourar.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: cria vistas graváveis para cada buffer gravável.

`Slice` implementa `IoBuf`, `IoBufMut` e `SetLen`: ao desmontar, o endereço subjacente é avançado para o início visível; o token detém a alocação integral do bloco; ao reconstruir, a mesma vista é recuperada a partir do token.

### Vetor de dois segmentos

`IoPair<A, B>` é um par de buffers com campos públicos; os dois segmentos podem ser submetidos em uma única chamada.

- `new` / `into_inner`: encapsula e recupera os dois proprietários.
- `IoVecBuf`: `vec_len` é sempre 2, `total_len` é a soma dos dois comprimentos inicializados, `into_raw_vec` grava no máximo duas entradas.
- `IoVecBufMut`: `total_cap` é a soma das duas capacidades, `into_raw_mut_vec` grava no máximo duas entradas graváveis, `set_vec_len` preenche o primeiro segmento antes de alocar o segundo.

Após a desmontagem do primeiro buffer, um guardião retém o token; se a desmontagem do segundo entrar em pânico, o guardião restaura o primeiro — sem vazamento nem liberação duplicada.

### Proprietários locais

`LocalBuf` e `LocalBufMut` pertencem a um único núcleo; a contagem de referências fica em `Cell<u32>`; os tipos não são nem `Send` nem `Sync`.

`LocalBuf` tem três modos de armazenamento: cargas úteis que não excedem `INLINE_CAP` (23 bytes) ficam dentro do valor; cargas estáticas tomam emprestado `&'static [u8]`; cargas maiores vão para um bloco compartilhado. Blocos compartilhados têm dois tipos de cabeçalho: o bloco comum coloca os 16 bytes de `RcShared` e a carga útil na mesma alocação, enquanto o cabeçalho separado `DetachedShared` é alocado à parte, apontando para um bloco bruto de tamanho exato. Apenas `LocalBuf` implementa `Clone`: cargas inline são copiadas byte a byte, cargas estáticas são compartilhadas, e blocos compartilhados incrementam em um.

`LocalBuf` implementa `Deref<Target = [u8]>` e `AsRef<[u8]>`, enquanto `LocalBufMut` adiciona também `DerefMut` e `AsMut<[u8]>`.

- `INLINE_CAP`: limite superior de carga inline, constante 23.
- `new` / `from_static`: valor nulo não aloca; carga estática não é copiada.
- `copy_from_slice`: copia a carga para o valor embutido ou para um bloco compartilhado comum.
- `from_vec`: cargas de até `INLINE_CAP` são copiadas de forma embutida; cargas maiores assumem diretamente a alocação na pilha do `Vec`, sem copiar nem realocar; vetores vazios são tratados como cópia comum e liberados por conta própria.
- `len` / `is_empty` / `as_slice`: bytes visíveis.
- `slice`: carga embutida é copiada para um novo valor embutido; cargas estáticas e blocos compartilhados são compartilhados com zero-copy; em blocos compartilhados, a contagem é incrementada antes de avançar o ponteiro.
- `split_to` / `split_off`: divide os bytes visíveis em duas partes na posição indicada; blocos compartilhados apenas incrementam a referência e movem o ponteiro; cargas embutidas são copiadas in loco.
- `try_into_mut`: só tem sucesso quando a carga é um bloco compartilhado comum ou um bloco de cabeçalho destacado com `ref_cnt == 1`; embutida, estática, com outros proprietários ainda remanescentes e blocos de pool são devolvidos sem alteração. Blocos de cabeçalho destacado se desacoplam simultaneamente do cabeçalho, sendo restaurados como buffer escriturável sem cabeçalho, mantendo o endereço base e a capacidade originais. Em caso de sucesso, com `len > 0` a região de `ptr` até o fim do bloco é gravável; com `len == 0` o prefixo é recuperado diretamente.

`IoBuf::into_raw` de `LocalBuf` promove uma carga embutida não nula para um bloco compartilhado antes; a remoção do token não invalida o endereço entregue ao núcleo. Carga embutida vazia retorna um endereço pendurado de comprimento zero. O token `LocalRaw` detém integralmente o valor original; `from_raw` recupera diretamente.

`LocalBufMut` não tem caminho embutido nem implementa `Clone`: `with_cap`, quando `cap > 0`, aloca diretamente um bloco nu sem cabeçalho com exatamente `cap` bytes, sem adicionar qualquer cabeçalho, de modo que um pedido de 4 KiB cai exatamente na classe de tamanho de 4 KiB do alocador; `cap == 0` não aloca, igual a `new`. A destruição em exclusão libera o bloco nu diretamente.

- `new` / `with_cap` / `with_shared_cap`: criam um valor vazio, alocam um bloco bruto com exatamente `cap` bytes, ou alocam de uma vez o cabeçalho compartilhado e a carga útil para entrega direta pelo `freeze` subsequente.
- `len` / `cap` / `is_empty` / `remaining_mut`: comprimento visível, capacidade, verificação de vazio e espaço gravável restante.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: leitura/escrita e ajuste de comprimento dos bytes visíveis; `set_len` é `unsafe`.
- `clear`: esconde todos os bytes e, quando é o único proprietário, devolve o prefixo liberado no início do bloco para a capacidade; blocos de cabeçalho destacado se desacoplam simultaneamente do cabeçalho, voltando ao estado sem cabeçalho.
- `reserve`: quando a capacidade restante é suficiente, não há alocação; se é o único proprietário e o bloco inteiro comporta, o prefixo é movido de volta para o início do bloco e o prefixo é recuperado; caso contrário, aloca-se um novo bloco nu com capacidade igual ao máximo entre `len + additional`, `GROW_MIN` (64) e o dobro da capacidade anterior, e em seguida copia-se o prefixo.
- `put_slice` / `put_u8`: garante espaço antes de acrescentar.
- `split_to_frozen` / `freeze`: congela os primeiros `at` bytes ou a faixa inteira em um `LocalBuf` somente leitura, compartilhando o mesmo bloco com o valor mutável sem sobreposição de faixas; blocos sem cabeçalho ganham um cabeçalho destacado na primeira vez que são compartilhados; `freeze` passa a copiar de forma embutida e libera o bloco nu quando a carga não excede `INLINE_CAP`.

`LocalMutRaw` é o token entregue ao núcleo; `into_raw` de `LocalBufMut` entrega o prefixo visível, e `into_raw_mut` entrega a capacidade integral.

### Tamanho de página e alinhamento

`ALIGN_4K` (4096) é apenas o alinhamento mínimo para I/O direto, não equivale à página base do kernel: a página base no Apple Silicon é 16 KiB, e em alguns Linux arm64 é 64 KiB. O comprimento de mapeamento de `PageArena`, a faixa de reutilização de `discard_range` e os deslocamentos de `F_NOCACHE`/escrita direta dos backends devem ser calculados em página base.

- `page_byte`: a página base do processo atual, resolvida por `sysconf(_SC_PAGESIZE)` em Unix; com `feature = "std"` usa `OnceLock` para cache único; em builds `no_std + alloc` consulta a cada vez, sem `OnceLock`; Windows, Miri e bare-metal caem para `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`; I/O direto e transferência sem cache em nível de descritor usam uniformemente essa granularidade.
- `page_round_up` / `page_round_down`: arredonda o comprimento para cima/para baixo a múltiplos inteiros de página base; em estouro no arredondamento para cima satura em `usize::MAX`, e a alocação ainda é rejeitada pela verificação de layout.
- `PageArena`: `try_new` arredonda a capacidade para cima a múltiplos inteiros de página base, `len` é sempre múltiplo inteiro de página base; `discard_range` só encolhe para dentro a múltiplos inteiros de página base, faixas que cruzam páginas não danificam acidentalmente dados de subpáginas ainda vivas.

### Pool de blocos de página

`SizeClass` são cinco classes de tamanho de bloco; `CLASS_CNT` é 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: `block_size` é, respectivamente, 1, 2, 4, 16 e 64 KB.
- `block_per_arena`: as três primeiras classes têm 64 blocos por arena de página; `K16` tem 32; `K64` tem 16.
- `arena_byte_len`: tamanho do bloco vezes número de blocos, sempre múltiplo inteiro de 4 KB.
- `for_size`: a menor classe que comporta o tamanho; zero ou acima de 64 KB retorna `None`.

`PoolCfg` descreve a política de reciclagem; `new` por padrão não retém arenas de blocos de página; a reciclagem ocorre apenas após dois ciclos ociosos consecutivos.

- `with_min_keep_arena` / `min_keep_arena`: número mínimo de arenas de blocos de página mantidas em repouso por classe.
- `with_idle_tick_min` / `idle_tick_min`: quantos ciclos ociosos consecutivos antes de permitir a reciclagem.

`BufPool` mantém cinco faixas de regiões de blocos de página dentro de um único núcleo; cada região de blocos de página é mapeada diretamente do kernel, e o estado dos blocos é empacotado em um bitmap de `u64`: os bits de disponibilidade das primeiras 64 regiões de blocos de página ficam embutidos no bucket, e os demais vão para um bitmap suplementar. Alocação e devolução são caminhos quentes embutidos; na devolução, apenas quando uma região de blocos de página passa de totalmente cheia a ter blocos livres é que se escreve o bit de disponibilidade — nas demais situações o bitmap não é tocado. O estado do bucket fica em `UnsafeCell`; cada operação toma um empréstimo exclusivo uma única vez dentro da mesma chamada e encerra imediatamente, sem gerar conflitos de empréstimo nem incorrer nas verificações em tempo de execução do `RefCell`; `handle_cnt` fica no primeiro campo da estrutura, compartilhando a primeira linha de cache com o contador do `Rc` e os campos quentes do primeiro bucket; o caminho de devolução o lê primeiro antes de decidir se precisa tocar o estado de ociosidade.

- `new` / `with_cfg` / `cfg`: cria o pool e lê ou define a política.
- `alloc` / `alloc_for`: empresta um bloco da classe indicada ou da menor classe que comporta o tamanho; o segundo retorna `None` para zero e tamanhos excedentes.
- `trim_idle_rss`: recebe uma leitura de nanossegundos monotônica e estima o nível alto por meio de uma média móvel ponderada exponencialmente por inteiros; desmapeia regiões de blocos de páginas ociosas ou descarta no local as páginas residentes, liberando simultaneamente os cabeçalhos congelados em cache, e retorna a quantidade recuperada.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: blocos ativos de uma classe ou de todas, regiões de páginas mapeadas e número de bytes mapeados.
- Clonagem apenas incrementa a contagem de handles; na liberação do último handle, arenas totalmente ociosas são desmapeadas imediatamente, e arenas em uso se liberam sozinhas quando o último bloco é devolvido.
- `PoolInner` implementa `ReclaimHook`; o `on_reclaim` de `BufPool` é encaminhado para `trim_idle_rss`; o critério de `has_reclaim` é consistente com a margem de estado estacionário de `trim_idle_rss` — regiões de blocos de página retidas em estado estacionário, cujas páginas residentes já foram descartadas, não são consideradas recuperáveis; o ciclo de ociosidade pode hibernar por tempo indeterminado.
- `reclaim_weak`: retorna um `Weak<dyn ReclaimHook>` vinculado ao estado compartilhado do pool. O gancho vive junto com a arena de blocos de página; ao registrar o gancho de reutilização, não é mais necessário reter um `Rc<BufPool>` existindo apenas para o `Weak`.

`PooledBuf` é um bloco gravável emprestado; destruição, congelamento ou liberação do token devolvem o bloco à arena.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: comprimento visível, tamanho do bloco, classe e ajustes de comprimento.
- `as_slice` / `as_mut_slice` / `set_len`: bytes visíveis e ajuste de comprimento `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: fornecem uma visualização não inicializada do bloco inteiro e o endereço do primeiro byte, independentemente do truncamento por `len`; os chamadores que preservam headroom/tailroom podem endereçar diretamente qualquer deslocamento mesmo quando `len` é zero, sem precisar fazer cache do endereço base. `as_uninit_mut` é um método `unsafe` e o chamador deve garantir que o prefixo visível permaneça inicializado.
- `open_mut`: expandir o comprimento visível até `offset + need` sob demanda e retornar uma fatia gravável, pular a re-inicialização por zero de blocos já totalmente inicializados; zerar a região não escrita no final somente sob demanda, e apenas quando a semântica de bloco inteiro tiver sido comprometida por escrita através de uma visão não inicializada.
- `freeze`: congela os bytes visíveis em um `LocalBuf`, substituindo o cabeçalho por um cabeçalho de bloco com callback de liberação personalizado; o cabeçalho é retirado do cache do pool e, quando a última visualização é destruída, é devolvido e recacheado; em estado estável, nem o congelamento nem a liberação realizam alocações. Mesmo que todos os handles do pool sejam liberados, o bloco ainda será devolvido à região de blocos de páginas correta; valores nulos são devolvidos diretamente.
- Implementa `IoBuf`, `IoBufMut` e `SetLen`; o token `PooledRaw` detém o bloco integral.

### Compositores

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` e `WriteAtRentExt` são implementados automaticamente para todos os fluxos correspondentes, retornando `impl Future` nativo, sem caixa.

- `read_exact`: preenche `0..buf_cap()`; na primeira passagem, o buffer é entregue diretamente ao stream, sem envolver em `Slice`; preenchido, retorna imediatamente — somente leitura parcial ou `Interrupted` entra no laço de continuação; capacidade zero tem sucesso direto; acima de `u32::MAX` é rejeitado antes de submeter; se a fonte termina antes, retorna `UnexpectedEof`; se o stream reduz o buffer, retorna `InvalidData`.
- `write_all`: escreve todo o prefixo inicializado; na primeira passagem, o buffer é entregue diretamente, e se a escrita for concluída de uma só vez, retorna; se o destinatário não aceitar nenhum byte, retorna `WriteZero`.
- `write_vec_all`: grava o vetor inteiro conforme `total_len`; após escrita parcial, um cursor interno oculta os bytes aceitos e a próxima rodada retoma da posição correta; retorna `(resultado, bytes aceitos, vetor original)`; em falha também informa o prefixo escrito, permitindo ao chamador decidir se pode reproduzir o segmento inteiro.
- `write_pair_all`: submete dois segmentos de buffer em uma única chamada via `IoPair`; caso a camada de transporte não tenha aceito nenhum byte e rejeite a escrita scatter/gather com `Unsupported`, faz fallback automático para duas chamadas sequenciais de `write_all` e devolve os dois buffers inalterados.
- `read_exact_at`: leitura posicionada contínua a partir de `off` com `&self`; o deslocamento avança conforme o progresso; soma de deslocamentos que excede `u64` reporta `BufError::OffsetOverflow`.
- `write_all_at`: escreve todo o prefixo já inicializado com posicionamento via `&self`, permitindo escritas concorrentes em segmentos disjuntos no mesmo handle.

Em caso de erro, o buffer é devolvido junto com o erro em todos os métodos.

### Cópia gerenciada

`copy_managed` e `copy_managed_pooled` escrevem na saída cada janela emprestada pelo leitor gerenciado: a janela é primeiro copiada para um buffer de passagem, depois aposentada via `consume`, e então submetida à escrita — assim a escrita não retém o buffer circular do leitor.

- Ambos compartilham o mesmo loop: reobtem o buffer temporário apenas quando a capacidade for insuficiente para a janela atual, caso contrário reutiliza; a janela é primeiro copiada bruta para o temporário com `set_len`, depois `consume` retira de circulação.
- `copy_managed`: na primeira rodada aloca um `LocalBufMut` temporário sem cabeçalho de 64 KB fixos.
- `copy_managed_pooled`: na primeira rodada busca no pool o menor bloco que comporta a janela; à medida que a janela cresce, escala até `K64`; exceder todas as classes reporta `InvalidInput`; o bloco de passagem vem do pool e é devolvido imediatamente em falha ou cancelamento.
- Ambos retornam o total de bytes aceitos pela saída; contagem que excede `u64` reporta `InvalidData`.

A única diferença entre os dois é a origem do buffer de passagem: o primeiro cria um bloco de heap próprio, o segundo reaproveita blocos do pool.

### Features e gating de compilação

`std` habilitado por padrão; desativado, compila com `#![no_std]` + `alloc`, utilizável em alvos sem sistema operacional como `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: mantém o comportamento do host inalterado.
- `std`: adiciona apenas a conversão para `std::io::Error` e a propagação transparente de `hio_trait/std` e `thiserror/std`.
- A dependência de `libc` em Unix desativa features padrão, tornando builds `#![no_std]` com `--no-default-features` utilizáveis.

Sem `std`, `BufError` ainda pode ser convertido para `hio_trait::IoError`; apenas a conversão para `std::io::Error` fica gated. Em alvos bare-metal, alocação de blocos de página usa `alloc_zeroed` do alocador global, liberação usa `dealloc`, e `discard_chunk` retorna `false`.

### Erros

`BufError` tem três variantes: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` e `OffsetOverflow { off, delta }`. Com `std` habilitado, a conversão para `io::Error` mapeia uniformemente para `InvalidInput`; em qualquer combinação de features, pode ser convertido para `hio_trait::IoError`.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }
