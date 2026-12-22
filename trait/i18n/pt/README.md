[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Camada de contrato puro do runtime hio, abrangendo transferência de buffers, scatter-gather, processamento por lotes de dados, topologia de hardware, despertar entre núcleos, bem como interfaces de drivers de plataforma, protocolo e arquivo.

Durante o processamento de chamadas de sistema completivas, o buffer precisa permanecer retido; por isso, `IoBuf` decompõe o buffer em um token de proprietário e no endereço e comprimento necessários ao kernel, sendo reconstruído pelo token após o retorno da chamada.

Tokens de mesmo layout reescrevem diretamente o buffer de heap original; a decomposição e reconstrução não geram alocações extras. Quando os layouts dos tokens diferem, utiliza-se uma tabela de tokens independente, e, ao expandir, os elementos já decompostos são restaurados.

## Características principais

- Zero dependências externas: apenas a biblioteca padrão; erros e diagnósticos escritos à mão, para encaminhamento transparente por camadas superiores.
- Zero alocação extra para um único buffer: a decomposição de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` e quadros de tamanho fixo personalizados apenas transfere a propriedade.
- Reescrita in-place de contêineres: `Vec<B>` e `Box<[B]>` reescrevem diretamente o buffer de heap original quando token e elemento têm o mesmo layout; layouts distintos alocam uma tabela de tokens separada. Uma expansão de pânico no meio da decomposição restaura os tokens já gerados, sem vazar elementos.
- Zero ramificações por plataforma: não há qualquer compilação condicional por plataforma; detecção, fixação de núcleo e despertar são implementados pelos backends de sistema.
- Exportação em caminho único: todos os tipos públicos são importados diretamente da raiz do crate, por exemplo `hio_trait::UdpBatch`.
- Aserções de layout em tempo de compilação: `assert_size!` e `assert_align!` fixam o tamanho em bytes e o alinhamento de estruturas críticas.

## Uso e interface

```rust
use std::slice::from_raw_parts;

use hio_trait::{IoBuf, IoSliceRaw, IoVecBuf};

fn main() {
  // Read side: the kernel gets the address, the token keeps the owner alive.
  let text = String::from("hello");
  let (raw, head, len) = text.into_raw();
  // SAFETY: `head` covers `len` initialized bytes owned by `raw`.
  let seen = unsafe { from_raw_parts(head, len) };
  assert_eq!(seen, b"hello");
  // SAFETY: `raw` came from the matching `into_raw` call on a `String`.
  let text = unsafe { <String as IoBuf>::from_raw(raw) };
  assert_eq!(text, "hello");

  // Scatter/gather: one table entry per buffer, tokens stay on the stack.
  let buf_li = [b"GET ".to_vec(), b"/index HTTP/1.1\r\n\r\n".to_vec()];
  let mut dst_li = [IoSliceRaw::EMPTY; 2];
  let (raw, wrote) = buf_li.into_raw_vec(&mut dst_li);
  assert_eq!(wrote, 2);
  // SAFETY: every entry stays valid while `raw` owns the element allocations.
  let first = unsafe { from_raw_parts(dst_li[0].ptr, dst_li[0].len) };
  assert_eq!(first, b"GET ");
  // SAFETY: `raw` came from the matching `into_raw_vec` call.
  let _buf_li = unsafe { <[Vec<u8>; 2] as IoVecBuf>::from_raw(raw) };
}
```

Demonstração completa em [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interface

Traits de buffer, scatter-gather e processamento por lotes são todas `unsafe`: o implementador deve garantir que o endereço permanece estável durante o período de empréstimo e que o token detém integralmente a propriedade da alocação.

### Transferência de buffer

`IoBuf` buffer somente para leitura.

- `as_init`: prefixo inicializado.
- `buf_ptr` / `buf_len` / `is_empty`: endereço, comprimento e teste de vazio do prefixo.
- `into_raw`: decompõe em token de proprietário, endereço e comprimento.
- `from_raw`: reconstrói o buffer a partir do token, aceitando tokens gerados pelos dois caminhos de decomposição (leitura e escrita).

`IoBufMut` buffer gravável, herdando de `IoBuf` e `SetLen`.

- `as_uninit`: visão não inicializada da capacidade total.
- `buf_mut_ptr` / `buf_cap`: endereço gravável e capacidade total.
- `into_raw_mut`: decompõe em token, endereço gravável e capacidade total.

`SetLen` ajusta o comprimento inicializado visível.

- `set_len`: o novo comprimento não pode exceder a capacidade; os bytes abaixo devem estar inicializados. Buffers sem capacidade remanescente mantêm a extensão total visível.

`IoBuf` é implementado para `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` e `&'static str`; `IoBufMut` e `SetLen` apenas para os três primeiros.

### Scatter-gather

`IoSliceRaw` e `IoSliceMutRaw` são itens `#[repr(C)]` correspondentes a `iovec`, cada um fornecendo a constante de item vazio `EMPTY`. O layout de `WSABUF` difere, exigindo conversão campo a campo.

`IoVecBuf` vetor de buffers somente para leitura.

- `vec_len` / `total_len`: número de elementos e soma dos comprimentos inicializados.
- `into_raw_vec`: escreve `min(vec_len, dst_li.len())` itens e retorna a quantidade escrita.
- `from_raw`: reconstrói o contêiner a partir dos tokens.

`IoVecBufMut` vetor de buffers graváveis.

- `vec_len` / `total_cap`: número de elementos e soma das capacidades.
- `into_raw_mut_vec`: escreve `min(vec_len, dst_li.len())` itens graváveis.
- `from_raw`: reconstrói o contêiner a partir dos tokens.
- `set_vec_len`: distribui o comprimento total em ordem, zerando os elementos subsequentes.

`[B; N]` coloca o token na pilha; `Vec<B>` e `Box<[B]>` reescrevem in-place quando token e elemento têm o mesmo layout; layouts distintos criam uma tabela de tokens separada.

### Processamento por lotes de dados

`UdpBatch` lote de datagramas enviados em uma única chamada.

- `batch_len` / `batch_cap`: número atual de datagramas e quantidade máxima de slots.
- `into_raw_batch`: escreve simultaneamente itens de carga e endereços de destino; a quantidade escrita é o mínimo entre `batch_len`, a tabela de cargas e a tabela de endereços.
- `from_raw_batch`: reconstrói o lote a partir dos tokens.

`UdpBatchMut` lote de datagramas recebidos em uma única chamada.

- `batch_len` / `batch_cap`: quantidade de slots e quantidade máxima de slots.
- `into_raw_mut_batch`: escreve itens de carga graváveis.
- `from_raw_mut_batch`: reconstrói o lote a partir dos tokens.
- `set_batch_len`: aplica metadados em ordem, zerando slots de cauda não reportados; não altera `batch_len`.

`UdpPktMeta` metadados de conclusão de um datograma individual.

- `addr`: endereço de origem na recepção ou endereço de destino no envio.
- `len`: comprimento da carga.
- `gso_seg`: tamanho em bytes do segmento reportado pelo offload no lado receptor, não o número de segmentos.
- `ecn`: bit de notificação de congestionamento explícito do datograma.

### Topologia de hardware e fixação de núcleo

`Topology` descreve os núcleos lógicos disponíveis ao processo e seleciona os alvos de fixação conforme a estratégia de colocação.

- `probe`: detecta a topologia local.
- `allowed_cpu_li`: subconjunto de núcleos em que o processo pode executar, já refletindo as restrições de `cpuset` do contêiner e de `taskset`.
- `select_core_li`: seleciona no máximo `cnt` núcleos conforme `Placement`; retorna tabela vazia se `cnt` for 0 ou o conjunto disponível estiver vazio.
- `pin_current` / `pin_verify`: fixa a thread atual ao núcleo especificado e lê de volta para verificar.

`Placement` padrão `PerfCoreFirst`: primeiro as threads primárias de todos os núcleos de desempenho, depois as threads primárias de núcleos de eficiência, por fim as threads irmãs por hiperthreading dos dois tipos de núcleo; `Auto` preenche primeiro os núcleos físicos e depois usa núcleos irmãos, sem distinção entre núcleos grandes e pequenos; `PinList` preserva a ordem do chamador, descarta numerações fora do conjunto disponível e mantém apenas a primeira ocorrência de numerações repetidas.

`CpuInfo` registra `id`, `kind` (`Perf` / `Eff`), `numa` e `smt_group`; threads do mesmo núcleo físico compartilham `smt_group`. `CoreId` e `NumaId` são os tipos de identificação correspondentes.

### Despertar entre núcleos e ticket de destruição

Cada núcleo detém exclusivamente o próprio estado de tarefa `!Send`; núcleos diferentes e threads externas não podem liberá-lo. `DropTicket` apenas devolve o ponteiro e sua função de liberação ao núcleo criador, que o executa.

- `RemoteWake`: `wake` interrompe o loop de eventos do núcleo destino; `wake_from_core` encaminha por padrão para `wake`, podendo o backend especificar um caminho de envio direto.
- `DropReturn::send_ticket`: o produtor devolve o ticket ao núcleo destino; em caso de falha, retoma o ticket, podendo tentar novamente ou adiar a liberação até o núcleo proprietário estar acessível.
- `WakeSink`: fila de tickets no lado do núcleo destino; `drop_return` obtém o manipulador do produtor, `drain_ticket_li` executa um a um e retorna a quantidade, `has_pending` permite ao loop principal decidir se há tickets a processar. O closure deve executar ou reter o ticket — descartá-lo vaza a alocação que ele protege.
- `DropTicket`: `new` insegura que encapsula ponteiro e função de liberação; `exec_on_owner` executa no núcleo proprietário. Não é `Copy` nem `Drop`; um mesmo ticket não pode ser executado duas vezes — descartar é um vazamento explícito, não uma liberação silenciosa na thread errada.

### Plataforma e rede pública

`Platform` seleciona um backend por vez, associando `Topo`, `Wake` e `Driver`.

- `probe_topo`: detecta a topologia de hardware.
- `new_driver`: cria o driver do loop de eventos e o manipulador de despertar conforme `DriverCfg`; o driver é retornado como `Rc` e permanece na thread que o criou.

`IoDriver` é operado por uma thread mononúcleo.

- `flush_submit`: submete operações enfileiradas e retorna a quantidade entregue ao kernel; quantas por rodada são submetidas é determinado por `submit_all`.
- `submit_wait`: primeiro submete e depois aguarda conclusão; `None` aguarda até conclusão, despertar ou sinal; `Some` limita a duração da espera.
- `reclaim_idle`: gancho de recuperação em ociosidade, aproximadamente uma vez por segundo, com implementação vazia por padrão.
- `local_wake`: obtém o manipulador de despertar deste loop.

`DriverCfg` descreve a capacidade dos anéis, comum a todos os backends.

- Por padrão, `sq_cap` é 256, `cq_mult` é 2, `fixed_fd_cap` é 0 e `submit_all` é `true`.
- `cq_mult` é o multiplicador da fila de conclusão em relação à fila de submissão; valores maiores que 1 absorvem conclusões que chegam quando o loop está ocupado.
- Quando `fixed_fd_cap` é 0, o registro fixo de descritores é desativado e o backend recorre à submissão de descritores operação a operação.
- Quando `submit_all` é verdadeiro, todas as operações enfileiradas são submetidas a cada rodada; caso contrário, são submetidas em lotes.

`NetDriver` sobre `IoDriver` apenas estabelece o contrato para manipuladores e pool de buffers.

- Tipos associados: `UnboundSock` que pode ser movido entre threads, `Sock` e `BufPool` mantidos pelo driver, e `ManagedBuf` retirado do pool.
- `sock_open` / `sock_adopt`: o primeiro abre e configura um manipulador não registrado na thread do driver, retornando `UnboundSock` que pode ser movido entre threads; o segundo assume o controle na thread do núcleo destino, cada manipulador sendo assumido apenas uma vez.
- `sock_from_std_tcp` / `sock_from_std_udp`: assume o controle de manipuladores da biblioteca padrão já conectados ou já vinculados, sem reabrir o descritor.
- `buf_pool_new`: cria um pool com `buf_cap` buffers de `buf_len` bytes.
- `sock_close`: fecha o manipulador e conclui após o kernel liberar o descritor.
- `sock_drop`: contrato de destruição síncrona; por padrão, descarta o manipulador diretamente. A destruição em nível superior, por meio dele, libera com alocação zero na thread de chamada, sem enfileirar tarefas e sem exigir que o loop de eventos esteja ativo; o backend pode reescrevê-lo para devolver imediatamente o registro ou o slot de pronto.

`Domain` é `V4` / `V6`; `from_addr` obtém a família do endereço. `SockType` é `Stream` / `Dgram`. `SockCfg` descreve as opções de abertura: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` e `v6_only`; por padrão, todas desativadas ou `None`, deixando a decisão ao sistema.

### Drivers ortogonais de protocolo e arquivo

`TcpDriver` sobre `NetDriver` oferece operações de stream de bytes.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: retorna um manipulador não registrado e o endereço do par; o manipulador é posteriormente assumido por `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: o segundo pode carregar o primeiro segmento de carga dentro do handshake; backends que não conseguem carregá-lo enviam após a conclusão da conexão.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: o último recupera diretamente um `ManagedBuf` do pool, sem retornar o número de bytes.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: quando zero-copy não está disponível, recorre a envio comum; retorna o número de bytes entregue ao kernel, sem garantir ausência de cópia.
- `tcp_shutdown`: fecha de forma parcial ou total conforme `Shutdown`.

`AsDriverSock<D>` expõe driver e manipulador a partir do wrapper de soquete: `driver` retorna `&Rc<D>`, `driver_sock` retorna `&D::Sock`.

`KtlsKey` guarda o material de chave de offload TLS no kernel: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` e `seq`; `key_slice` / `iv_slice` retornam apenas os bytes válidos; `Debug` oculta a chave; a destruição zera por escrito volátil. `KtlsVersion` é `Tls12` / `Tls13`, `KtlsCipher` é `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` fornece offload opcional: por padrão `ktls_raw_fd` retorna `None` e `install_ktls` retorna não suportado; `&T` e `&mut T` encaminham automaticamente.

`UdpDriver` fornece simultaneamente os caminhos assíncrono e não bloqueante.

- `udp_bind` / `udp_connect` / `udp_local_addr`; após a conexão, são disponíveis chamadas de datagrama conectado de menor custo.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: o backend pode aceitar e ignorar; `gso_max_seg` é o número de bytes de carga por segmento, 1 indica indisponível.
- `udp_recv_from` / `udp_send_to`: um único datograma.
- `udp_recv_batch` / `udp_send_batch`: retorna a quantidade de datagramas, não o número de bytes.
- `udp_send_gso`: divide em segmentos contínuos conforme `seg_size`, retorna o total de bytes de carga, não o número de segmentos.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: tentam apenas uma vez; retornam `None` somente em `WouldBlock` ou `EAGAIN`.

`UdsDriver` unifica streams locais por meio de caminhos.

- `uds_bind`: cria e vincula um manipulador de escuta, mantido diretamente pelo driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: envia e recebe atomicamente a lista de handles nativos junto com a mensagem.

`WatchDriver` e `MountWatchDriver` integram a monitoração do sistema e as alterações de montagem de volumes no mesmo loop de eventos.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` e `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` e `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` e `TtyDriver` fornecem contratos de derivação de processos e modos de terminal entre plataformas, sendo que `ProcSignal` abrange `Interrupt`, `Terminate`, `Kill`, `Suspend` e `Resume`.

`FsDriver` sobre `IoDriver` oferece operações de arquivo e diretório.

- `direct_supported`: por padrão `false`; quando verdadeiro, o chamador tenta `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: consome o manipulador; usá-lo após o fechamento é um erro de compilação.
- `file_drop`: contrato de destruição síncrona; por padrão, descarta o manipulador diretamente. A destruição de `File`, por meio dele, libera com alocação zero na thread de chamada, formando um duplo trilho com `file_close`; o backend pode reescrevê-lo para devolver sincronamente o descritor e o estado do bloqueio.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` descreve as opções de abertura: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` e `mode`; por padrão não solicita nenhuma permissão, `mode` é `0o666` por padrão. Se o backend não puder satisfazer `direct`, a abertura falha sem buffer silencioso; `no_cache` pode ser ignorado.

`SyncMode` é `Data`, `Barrier` e `Full`; o último é o mais forte — quando o dispositivo é mais fraco, executa o flush mais forte disponível e reporta sucesso. `Advise` é `DontNeed`, `Sequential` e `Random`.

`FileStat` contém `size`, `is_file`, `is_dir` e `mtime_ns`; o tempo de modificação é em nanossegundos com sinal, podendo anteceder a época. `DirEntry` contém `name`, `is_file` e `is_dir`; `name_str` retorna `None` quando o nome não é UTF-8.

`AsDriverFile<D>` expõe `driver` e `driver_file`. `SendFileDriver` exige simultaneamente `TcpDriver` e `FsDriver`; `send_file_raw` envia um intervalo de arquivo para o manipulador de stream e retorna o número de bytes transferidos.

### Traits de stream e ganchos de agendamento

As traits de stream apenas emprestam a propriedade; os futures retornados não carregam restrição de `Send`, e `use<..>` captura empréstimos com precisão, permitindo que tipos wrapper mantenham `&mut` através de `.await`.

`AsyncReadRent` lê sequencialmente em um buffer próprio.

- `read`: em sucesso, `Ok(n)` cai em `0..=buf_cap()`, com o buffer tendo esses `n` bytes como prefixo inicializado; `Ok(0)` indica fim de entrada ou ausência de capacidade.
- `read_vec`: escreve em ordem entre elementos, equivalente a um único `read` sobre o buffer concatenado.
- `&mut T` encaminha automaticamente.

`AsyncWriteRent` escreve sequencialmente a partir de um buffer próprio.

- `write`: uma chamada submete no máximo uma vez; contagem curta é normal; `Ok(0)` indica buffer vazio ou que o receptor não aceita mais.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` encaminha automaticamente.

`AsyncReadAtRent` lê a partir de um deslocamento com `&self`, sem avançar o cursor do arquivo; `&T` e `&mut T` encaminham.

`AsyncWriteAtRent` escreve a partir de um deslocamento com `&mut self`, exclusivo para evitar interleaving; `&mut T` encaminha.

`AsyncReadManaged` empresta uma janela somente para leitura, evitando cópia byte a byte.

- `fill_buf`: retorna a janela imediatamente legível; janela vazia indica fim de entrada; durante o empréstimo, o stream não pode ser avançado.
- `consume`: descarta `amt` bytes a partir do início da última janela; não pode exceder o comprimento dessa janela; a implementação pode truncar ou paniquear.
- `&mut T` encaminha automaticamente.

`LocalSpawn` enfileira uma tarefa empacotada no núcleo pertencente; a tarefa não é `Send` e pode capturar estado de thread única como `Rc` e `RefCell`; `&T` e `Rc<T>` encaminham.

`Clock` lê nanossegundos monotônicos do núcleo pertencente; a origem é arbitrária e somente comparável com leituras do mesmo relógio; `&T` e `Rc<T>` encaminham.

`ReclaimHook` assina a recuperação em ociosidade de baixa frequência do loop; `on_reclaim` recebe `now_ns` e o gancho decide quanto estado liberar. O método toma `&self`, podendo ser registrado diretamente como `Rc<dyn ReclaimHook>`; `&T` e `Rc<T>` encaminham.

### Erros e resultados

`BufResult<T, B>` é `(io::Result<T>, B)`: mesmo em falha, o buffer é devolvido junto; pode ser desestruturado diretamente com `let (res, buf)`.

`TraitError` cobre `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` e `InvalidArg`; pode ser convertido em `io::Error`: `Io` é transmitido como está, os demais variantes mapeiam respectivamente para `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` e `InvalidInput`.

`assert_size!` fixa o tamanho em bytes em tempo de compilação: `assert_size!(T, 64)` exige exatamente 64; `assert_size!(T <= 24)` apenas proíbe exceder 24.

`assert_align!` fixa o alinhamento em tempo de compilação: `assert_align!(T, 64)` requer alinhamento de exatamente 64 bytes.
