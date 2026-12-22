[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Purong contract layer ng hio runtime, na sumasaklaw sa paglipat ng buffer, scatter-gather, datagram batching, hardware topology, cross-core wakeup, at mga interface ng platform, protocol, at file driver.

Ang completion-type na system call ay kailangan pa ring humawak ng buffer habang in flight, kaya hinahati ng `IoBuf` ang buffer sa owner token at sa address at haba na kailangan ng kernel, at ibinabalik ito mula sa token kapag bumalik na ang call.

Kapag pareho ang layout ng token, direktang nire-rewrite ang orihinal na heap buffer, at walang dagdag na allocation sa paghahati at pagbabalik; kapag iba ang layout ng token, gumagamit ng hiwalay na token table, at ibinabalik ang mga nahating elemento kapag nag-unwind.

## Mga Pangunahing Katangian

- Walang external dependency: standard library lang, ang mga error at diagnostic ay manu-manong isinulat, para transparent na maipasa ng upper layer.
- Zero na dagdag na allocation para sa isang buffer: ang paghahati ng `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, at custom fixed-length frame ay naglilipat lang ng ownership.
- Pag-rewrite ng container in-place: kapag pareho ang layout ng token at elemento, direktang nire-rewrite ng `Vec<B>` at `Box<[B]>` ang orihinal na heap buffer; kapag iba ang layout, doon lang nag-allocate ng hiwalay na token table; kung mag-panic unwind sa gitna ng paghahati, ibinabalik ang mga token na nagawa na, at hindi tumatagas ang mga elemento.
- Walang platform branch: walang anumang platform-specific na conditional compilation, ang probing, core pinning, at wakeup ay ipinapatupad ng bawat system backend.
- Single-path export: lahat ng public type ay direktang ini-import mula sa crate root, hal. `hio_trait::UdpBatch`.
- Compile-time layout assertion: ginagamit ang `assert_size!` at `assert_align!` para i-fix ang byte size at alignment ng mga kritikal na structure.

## Paggamit at Interface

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

Ang kumpletong demo ay nasa [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interface

Ang buffer, scatter-gather, at batch na trait ay lahat `unsafe`: dapat tiyakin ng implementer na stable ang address sa buong borrow period, at ganap na hawak ng token ang ownership ng allocation.

### Paglipat ng Buffer

`IoBuf` ay read-only na buffer.

- `as_init`: ang na-initialize na prefix.
- `buf_ptr` / `buf_len` / `is_empty`: address, haba, at empty check ng prefix.
- `into_raw`: hinahati sa owner token, address, at haba.
- `from_raw`: ibinabalik ang buffer mula sa token, at tinatanggap ang mga token na nagmula sa dalawang path ng paghahati—read at write.

`IoBufMut` ay writable buffer, nagmamana sa `IoBuf` at `SetLen`.

- `as_uninit`: uninitialized na view ng buong capacity.
- `buf_mut_ptr` / `buf_cap`: writable address at kabuuang capacity.
- `into_raw_mut`: hinahati sa token, writable address, at buong capacity.

Ina-adjust ng `SetLen` ang visible na na-initialize na haba.

- `set_len`: hindi dapat lumampas ang bagong haba sa capacity, at dapat na-initialize ang mga byte sa ilalim nito; ang buffer na walang natitirang capacity ay nananatiling buong visible.

Ipinapatupad ang `IoBuf` sa `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]`, at `&'static str`; ang `IoBufMut` at `SetLen` ay ipinapatupad lamang sa unang tatlo.

### Scatter-Gather

Ang `IoSliceRaw` at `IoSliceMutRaw` ay `#[repr(C)]` na entry na katumbas ng `iovec`, bawat isa ay may constant na `EMPTY` para sa empty entry; iba ang layout ng `WSABUF`, kaya kailangan ang field-by-field conversion.

`IoVecBuf` ay read-only na buffer vector.

- `vec_len` / `total_len`: bilang ng elemento at kabuuan ng na-initialize na haba.
- `into_raw_vec`: nagsusulat ng `min(vec_len, dst_li.len())` na entry, at ibinabalik ang bilang ng naisulat.
- `from_raw`: ibinabalik ang container mula sa token.

`IoVecBufMut` ay writable na buffer vector.

- `vec_len` / `total_cap`: bilang ng elemento at kabuuan ng capacity.
- `into_raw_mut_vec`: nagsusulat ng `min(vec_len, dst_li.len())` na writable entry.
- `from_raw`: ibinabalik ang container mula sa token.
- `set_vec_len`: inilalaan ang kabuuang haba ayon sa pagkakasunod-sunod, at zini-zero ang mga sumunod na elemento.

Ang `[B; N]` ay naglalagay ng token sa stack; ang `Vec<B>` at `Box<[B]>` ay in-place na nire-rewrite kapag pareho ang layout ng token at elemento, at hiwalay na token table lang ang ginagawa kapag iba ang layout.

### Datagram Batching

`UdpBatch` ay batch ng datagram na ipinapadala sa isang call.

- `batch_len` / `batch_cap`: kasalukuyang bilang ng datagram at maximum na bilang ng slot.
- `into_raw_batch`: sabay na nagsusulat ng mga payload entry at mga destination address, at ang bilang ng naisulat ay ang pinakamaliit sa `batch_len`, payload table, at address table.
- `from_raw_batch`: ibinabalik ang batch mula sa token.

`UdpBatchMut` ay batch ng datagram na tinatanggap sa isang call.

- `batch_len` / `batch_cap`: bilang ng slot at maximum na bilang ng slot.
- `into_raw_mut_batch`: nagsusulat ng writable payload entry.
- `from_raw_mut_batch`: ibinabalik ang batch mula sa token.
- `set_batch_len`: inilalapat ang metadata ayon sa pagkakasunod-sunod, zini-zero ang mga tail slot na hindi nai-report, at hindi binabago ang `batch_len`.

`UdpPktMeta` ay completion metadata ng isang datagram.

- `addr`: source address kapag tumatanggap o destination address kapag nagpapadala.
- `len`: haba ng payload.
- `gso_seg`: byte size ng segment na ini-report ng receive-side offload, hindi bilang ng segment.
- `ecn`: explicit congestion notification bit ng datagram.

### Hardware Topology at Core Pinning

`Topology` ay naglalarawan ng mga logical core na available sa process, at pumipili ng core pinning target ayon sa placement policy.

- `probe`: tinitiktikan ang topology ng lokal na makina.
- `allowed_cpu_li`: subset ng core na puwedeng patakbuhin ng process, na sinasalamin na ang `cpuset` at `taskset` na limitasyon ng container.
- `select_core_li`: pumipili ng hanggang `cnt` na core ayon sa `Placement`; kapag 0 ang `cnt` o walang laman ang available set, ibinabalik ang empty table.
- `pin_current` / `pin_verify`: ipinipin ang kasalukuyang thread sa tinukoy na core, at binabasa muli ito para i-verify.

Default ng `Placement` ay `PerfCoreFirst`: kunin muna lahat ng performance core main thread, pagkatapos efficiency core main thread, at sa huli punan ang hyperthread sibling ng dalawang uri ng core; ang `Auto` ay pinupuno muna ang physical core bago gamitin ang sibling core, at hindi pinag-iiba ang malaki at maliit na core; ang `PinList` ay pinapanatili ang order ng caller, tinatapon ang numero na labas sa available set, at ang duplicate na numero ay first occurrence lang ang itinatabi.

Ang `CpuInfo` ay nagtatala ng `id`, `kind` (`Perf` / `Eff`), `numa`, at `smt_group`; ang mga thread ng isang physical core ay nagbabahagi ng `smt_group`. Ang `CoreId` at `NumaId` ay ang kaukulang identifier type.

### Cross-Core Wakeup at Drop Ticket

Exclusive ng bawat core ang sarili nitong `!Send` na task state, at hindi ito puwedeng i-release ng ibang core o external thread. Ang `DropTicket` ay nagpapabalik lang ng pointer at release function nito sa core na gumawa, at doon ito ipinapatupad ng thread ng core.

- `RemoteWake`: ang `wake` ay nag-interrupt sa event loop ng target core; ang `wake_from_core` ay default na nagfo-forward sa `wake`, at puwedeng i-specialize ng backend sa direct na path.
- `DropReturn::send_ticket`: ibinabalik ng producer ang ticket sa target core; kapag nabigo, kinukuha muli ang ticket, at maaaring i-retry o iwanan hanggang ma-reach ang owner core bago i-release.
- `WakeSink`: ang ticket queue sa side ng target core, kumukuha ang `drop_return` ng producer handle, isa-isang ipinapatupad ng `drain_ticket_li` at ibinabalik ang bilang, at ang `has_pending` ay para sa main loop upang magpasya kung kailangang mag-drain; dapat ipatupad o hawakan ng closure ang ticket, at kapag itinapon ito ay nagle-leak ang allocation na binabantayan nito.
- `DropTicket`: unsafe na `new` na nagbabalot ng pointer at release function, at ipinapatupad ng `exec_on_owner` sa owner core; hindi `Copy` at hindi rin `Drop`, kaya hindi maisasagawa nang dalawang beses ang isang ticket, at ang pagtapon dito ay explicit na leak, hindi silent release sa maling thread.

### Platform at Public Network

`Platform` ay pumipili ng backend nang isang beses, at nag-uugnay sa `Topo`, `Wake`, at `Driver`.

- `probe_topo`: minamapa ang hardware topology.
- `new_driver`: gumagawa ng event loop driver at wakeup handle ayon sa `DriverCfg`; ibinabalik ang driver bilang `Rc` at nananatili ito sa thread na gumawa.

`IoDriver` ay pinapatakbo ng single-core na thread.

- `flush_submit`: isinusumite ang mga queued na operasyon, at ibinabalik ang bilang na ipinasa sa kernel; ang bilang na isinusumite bawat round ay depende sa `submit_all`.
- `submit_wait`: magsusumite muna at maghihintay ng completion; ang `None` ay naghihintay hanggang sa completion, wakeup, o signal, habang ang `Some` ay naglilimita sa tagal ng paghihintay.
- `reclaim_idle`: idle reclaim hook, mga isang beses bawat segundo, default ay empty implementation.
- `local_wake`: kinukuha ang wakeup handle ng loop na iyon.

`DriverCfg` ay naglalarawan ng ring capacity, at common sa lahat ng backend.

- Default: `sq_cap` ay 256, `cq_mult` ay 2, `fixed_fd_cap` ay 0, at `submit_all` ay `true`.
- `cq_mult` ay ang multiplier ng completion queue kumpara sa submission queue; kapag mas mataas sa 1, nasasipsip nito ang mga completion na dumarating kapag abala ang loop.
- Kapag 0 ang `fixed_fd_cap`, patay ang fixed descriptor registration, at bumabalik ang backend sa per-operation na pagsumite ng descriptor.
- Kapag true ang `submit_all`, isinusumite lahat ng queued na operasyon bawat round; kung hindi, batching ang pagsusumite.

`NetDriver` sa ibabaw ng `IoDriver` ay nagtatakda lamang ng handle at buffer pool.

- Associated type: ang `UnboundSock` na naipapasa sa ibang thread, ang `Sock` at `BufPool` na hawak ng driver, at ang `ManagedBuf` na kinukuha sa pool.
- `sock_open` / `sock_adopt`: binubuksan at kinokonfigura ng una ang unregistered na handle sa thread ng driver, at ang ibinabalik na `UnboundSock` ay maaaring ilipat sa ibang thread; ang pangalawa ay nag-aampon sa thread ng target core, at isang beses lang inaampon ang bawat handle.
- `sock_from_std_tcp` / `sock_from_std_udp`: inaampon ang connected o bound na standard library handle, at hindi muling binubuksan ang descriptor.
- `buf_pool_new`: gumagawa ng buffer pool na may `buf_cap` na buffer na tig-`buf_len` byte.
- `sock_close`: isinasara ang handle, at nagtatapos pagkarelease ng kernel sa descriptor.
- `sock_drop`: synchronous na kontrata ng destructor, sa default ay direktang tinatanggal ang handle. Ang upper-level destructor, sa pamamagitan nito, ay nagre-release sa calling thread nang zero-allocation, hindi nag-queue ng tasks, at hindi nangangailangan na running ang event loop; maaaring i-override ng backend upang agad na ibalik ang registration table o ready slots.

`Domain` ay `V4` / `V6`, at ang `from_addr` ay kumukuha ng family mula sa address. `SockType` ay `Stream` / `Dgram`. Ang `SockCfg` ay naglalarawan ng mga option sa pagbukas: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf`, at `v6_only`; default ay sarado lahat o `None`, ayon sa system.

### Orthogonal Protocol at File Driver

`TcpDriver` ay nagbibigay ng byte stream operations sa ibabaw ng `NetDriver`.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: ibinabalik ang unregistered na handle at peer address; ang handle ay ia-adopt ng `sock_adopt` mamaya.
- `tcp_connect` / `tcp_connect_with`: ang pangalawa ay puwedeng magdala ng unang payload segment sa loob ng handshake; ang mga backend na hindi kaya ito ay ipapadala ito pagkatapos ng connection.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ang huli ay direktang kumukuha ng `ManagedBuf` mula sa pool at hindi na nagbabalik ng byte count.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: kapag hindi available ang zero-copy, bumabalik sa ordinaryong send, at ibinabalik ang bilang ng byte na ipinasa sa kernel, na walang garantiya na hindi na-copy.
- `tcp_shutdown`: half-close o full close ayon sa `Shutdown`.

`AsDriverSock<D>` ay naglalabas ng driver at handle mula sa socket wrapper: ibinabalik ng `driver` ang `&Rc<D>`, at ibinabalik ng `driver_sock` ang `&D::Sock`.

`KtlsKey` ay nag-iimbak ng key material para sa kernel TLS offload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt`, at `seq`; ang `key_slice` / `iv_slice` ay nagbabalik lang ng valid na byte; itinatago ng `Debug` ang key; at ang destructor ay nag-zero gamit ang volatile write. Ang `KtlsVersion` ay `Tls12` / `Tls13`, at ang `KtlsCipher` ay `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` ay nagbibigay ng optional na offload: default, ibinabalik ng `ktls_raw_fd` ang `None` at ibinabalik ng `install_ktls` ang unsupported; awtomatikong nagfo-forward ang `&T` at `&mut T`.

`UdpDriver` ay nagbibigay ng parehong async at non-blocking na path.

- `udp_bind` / `udp_connect` / `udp_local_addr`; pagkatapos ng connect, puwedeng gumamit ng mas murang connected datagram call.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: maaaring tanggapin at balewalain ng backend; ang `gso_max_seg` ay byte count ng payload bawat segment, at ang 1 ay nangangahulugang hindi available.
- `udp_recv_from` / `udp_send_to`: isang datagram.
- `udp_recv_batch` / `udp_send_batch`: ibinabalik ang bilang ng datagram, hindi byte count.
- `udp_send_gso`: hinahati sa magkakasunod na segment ayon sa `seg_size`, at ibinabalik ang kabuuang byte count ng payload, hindi bilang ng segment.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: isang beses lang sumusubok, at `None` lang ang ibinabalik kapag `WouldBlock` o `EAGAIN`.

`UdsDriver` ay nagkakaisa ng local na stream gamit ang path.

- `uds_bind`: gumagawa at nagbibigkis ng listening handle, na direktang hawak ng driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Atomikong pagpapadala at pagtanggap ng listahan ng native handle kasama ang mensahe.

Ang `WatchDriver` at `MountWatchDriver` ay pagsasama ng system monitoring at mga pagbabago sa pag-mount ng volume sa iisang event loop.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` at `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` at `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

Ang `ProcSpawnDriver` at `TtyDriver` ay nagbibigay ng cross-platform na process spawning at terminal mode contract, kung saan ang `ProcSignal` ay naglalaman ng `Interrupt`, `Terminate`, `Kill`, `Suspend` at `Resume`.

`FsDriver` ay nagbibigay ng file at directory operations sa ibabaw ng `IoDriver`.

- `direct_supported`: default na `false`; kapag true, doon lang susubukan ng caller ang `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: kinokonsumo ang handle, at compile error kung gagamitin muli pagkatapos isara.
- `file_drop`: synchronous na kontrata ng destructor, sa default ay direktang tinatanggal ang handle. Sa pag-destroy ng `File`, sa pamamagitan nito, ay nagre-release sa calling thread nang zero-allocation, at bumubuo ng dual-track kasama ang `file_close`; maaaring i-override ng backend upang ma-sync na ibalik ang descriptors at lock states.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` ay naglalarawan ng open options: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache`, at `mode`; default ay walang hinihiling na permission, at default ang `mode` ay `0o666`. Kapag hindi ma-satisfy ng backend ang `direct`, nabibigo ang open at hindi tahimik na nagbabuffer; maaaring balewalain ang `no_cache`.

`SyncMode` ay `Data`, `Barrier`, at `Full`; pinakamalakas ang huli, at kapag mas mahina ang device, isinasagawa ang pinakamalakas na available na flush at iniuulat na success. Ang `Advise` ay `DontNeed`, `Sequential`, at `Random`.

`FileStat` ay naglalaman ng `size`, `is_file`, `is_dir`, at `mtime_ns`; ang modification time ay signed nanoseconds at puwedeng mas maaga pa sa epoch. Ang `DirEntry` ay naglalaman ng `name`, `is_file`, at `is_dir`; ibinabalik ng `name_str` ang `None` kapag hindi UTF-8 ang pangalan.

`AsDriverFile<D>` ay naglalabas ng `driver` at `driver_file`. Ang `SendFileDriver` ay nangangailangan ng parehong `TcpDriver` at `FsDriver`; ipinapadala ng `send_file_raw` ang file range sa stream handle at ibinabalik ang bilang ng byte na na-transfer.

### Stream Trait at Scheduling Hook

Ang stream trait ay nanghihiram lamang ng ownership, at walang `Send` bound ang lahat ng ibinabalik na future; eksaktong kinukuha ng `use<..>` ang borrow, kaya kayang hawakan ng wrapper type ang `&mut` sa pagtawid ng `.await`.

`AsyncReadRent` ay sunod-sunod na nagbabasa papasok sa sariling buffer.

- `read`: kapag success, ang `Ok(n)` ay nasa `0..=buf_cap()`, at ang buffer ay may na-initialize na prefix na `n` byte; ang `Ok(0)` ay nangangahulugang tapos na ang input o walang ibinigay na capacity.
- `read_vec`: nagsusulat nang sunod-sunod sa mga elemento, katumbas ng isang `read` sa pinagsamang buffer.
- Awtomatikong nagfo-forward ang `&mut T`.

`AsyncWriteRent` ay sunod-sunod na nagsusulat mula sa sariling buffer.

- `write`: isang submission lang bawat call; normal ang short count; ang `Ok(0)` ay nangangahulugang empty ang buffer o hindi na tumatanggap ang receiver.
- `write_vec`, `flush`, at `shutdown`.
- Awtomatikong nagfo-forward ang `&mut T`.

`AsyncReadAtRent` ay nagbabasa sa offset gamit ang `&self` at hindi itu-tulak ang file cursor; parehong nagfo-forward ang `&T` at `&mut T`.

`AsyncWriteAtRent` ay nagsusulat sa offset gamit ang `&mut self`, exclusive para maiwasan ang interleaving; nagfo-forward ang `&mut T`.

Ang `AsyncReadManaged` ay nagpapahiram ng read-only na window para maiwasan ang byte-by-byte na pagkopya.

- `fill_buf`: ibinabalik ang window na puwedeng basahin agad; ang empty na window ay nangangahulugang tapos na ang input; hindi mahahawakan ang stream habang naka-borrow.
- `consume`: nire-retire ang `amt` byte mula sa unahan ng nakaraang window; hindi dapat lumampas sa haba ng window, at maaaring i-truncate o i-panic ito ng implementation.
- Awtomatikong nagfo-forward ang `&mut T`.

`LocalSpawn` ay nag-queue ng boxed na task sa sariling core; walang `Send` ang task, at kayang i-capture ang single-threaded na state gaya ng `Rc` at `RefCell`; nagfo-forward ang `&T` at `Rc<T>`.

Ang `Clock` ay nagbabasa ng monotonic nanoseconds mula sa sariling core, na arbitrary ang origin, at maihahambing lang sa reading ng parehong clock; nagfo-forward ang `&T` at `Rc<T>`.

`ReclaimHook` ay nag-subscribe sa low-frequency idle reclaim ng loop; tumatanggap ang `on_reclaim` ng `now_ns`, at ang hook ang magpapasya kung gaano karaming state ang ire-release; kumukuha ang method ng `&self`, at puwedeng direktang i-register bilang `Rc<dyn ReclaimHook>`; nagfo-forward ang `&T` at `Rc<T>`.

### Error at Result

`BufResult<T, B>` ay `(io::Result<T>, B)`; ibinabalik pa rin ang buffer kahit nabigo, at direktang made-destructure gamit ang `let (res, buf)`.

`TraitError` ay sumasaklaw sa `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }`, at `InvalidArg`, at maaaring i-convert sa `io::Error`: ipinapasa nang as-is ang `Io`, habang ang iba pang variant ay naka-map sa `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData`, at `InvalidInput` ayon sa pagkakasunod.

`assert_size!` ay nagpi-fix ng byte size sa compile time: ang `assert_size!(T, 64)` ay eksaktong 64, at ang `assert_size!(T <= 24)` ay ipinagbabawal lang ang lumalampas sa 24.

`assert_align!` ay nagpi-fix ng alignment sa compile time: ang `assert_align!(T, 64)` ay nangangailangan ng alignment na eksaktong 64 byte.
