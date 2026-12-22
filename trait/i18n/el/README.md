[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Πυρακοινητικό επιπέδο σύμβασης του hio runtime, καλύπτοντας μεταβίβαση βουφέντα, διασπορά-συγκέντρωση, επεξεργασία παρτίδων δαγκραμμάτων, τοπολογία υλικού, δέξιση μεταξύ πυρήνων, καθώς καιinterfaces πλατφόρμας, πρωτοκόλλου και file driver.

Κατά τη διάρκεια της in-flight εκτέλεσης completion-type system call, ο βουφέντας πρέπει ακόμα να κρατείται, οπότε το `IoBuf` αποσυνθέτει τον βουφέντα σε token ιδιοκτησίας και στη διεύθυνση και το μήκος που απαιτεί ο πυρήνας, ενώ το token τον επαναφέρει μετά την επιστροφή της κλήσης.

Token ίδιας διάταξης μεταγράψουν απευθείας τον αρχικό βουφέντα στο heap· η αποσύνθεση και η επαναφορά δεν παράγουν επιπλέον αлокация. Όταν η διάταξη του token διαφέρει, χρησιμοποιείται ανεξάρτητος πίνακας token, και τα ήδη αποσυντεθειμένα στοιχεία επαναφέρονται κατά το unwinding.

## Βασικά χαρακτηριστικά

- Μηδέν εξωτερικές εξαρτήσεις: μόνο standard library, σφάλματα και διαγνωστικά χειροκίνητα, για διαφανή forwarding στο upper layer.
- Μηδέν επιπλέον αlocation για έναν βουφέντα: η αποσύνθεση `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` και προσαρμοσμένων fixed-length frames μεταβιβάζει μόνο ιδιοκτησία.
- In-place μεταγραφή容器的: τα `Vec<B>` και `Box<[B]>` μεταγράψουν απευθείας τον αρχικό heap βουφέντα όταν token και στοιχείο έχουν ίδια διάταξη· πίνακας token αποδίδεται ξεχωριστά μόνο για διαφορετική διάταξη· mid-decomposition panic unwinding επαναφέρει τα ήδη παραγόμενα token, χωρίς διαρροή στοιχείων.
- Μηδέν platform branch: καμία platform-conditional compilation δεν εμφανίζεται· probe, pinning και wakeup υλοποιούνται από κάθε system backend.
- Μονοπαγής export: όλα τα δημόσια types εισάγονται απευθείας από τη ρίζα του crate, π.χ. `hio_trait::UdpBatch`.
- Compile-time layout assertions: τα `assert_size!` και `assert_align!` χρησιμοποιούνται για τον καθορισμό του byte size και της alignment κρίσιμων δομών.

## Χρήση και διασύνδεση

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

Ολοκλήρωση demo βλ. [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Διασύνδεση

Buffer, scatter-gather και batch traits είναι όλα `unsafe`: ο υλοποιώμενος πρέπει να εγγυάται ότι η διεύθυνση είναι σταθερή καθ' όλη τη διάρκεια του borrow, και ότι το token κατέχει πλήρως την ιδιοκτησία της αlocation.

### Μεταβίβαση βουφέντα

`IoBuf` read-only βουφέντας.

- `as_init`: αρχικό τμήμα (prefix) ήδηinitialized.
- `buf_ptr` / `buf_len` / `is_empty`: διεύθυνση, μήκος και έλεγχος κενότητας του prefix.
- `into_raw`: αποσύνθεση σε owner token, διεύθυνση και μήκος.
- `from_raw`: επαναφορά βουφέντα από token, αποδεχόμενο token από και τις δύο διαδρόμους αποσύνθεσης (read και write).

`IoBufMut` writable βουφέντας, κληρονομώντας από `IoBuf` και `SetLen`.

- `as_uninit`: non-initialized view του συνολικού capacity.
- `buf_mut_ptr` / `buf_cap`: writable διεύθυνση και συνολικό capacity.
- `into_raw_mut`: αποσύνθεση σε token, writable διεύθυνση και πλήρες capacity.

`SetLen` ρυθμίζει το ορατό initialized μήκος.

- `set_len`: το νέο μήκος δεν πρέπει να ξεπεράσει το capacity· τα bytes κάτω από αυτό πρέπει να είναι initialized. Βουφέντας χωρίς εναπομείναν capacity διατηρεί το πλήρες τμήμα ορατό.

`IoBuf` υλοποιείται για `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` και `&'static str`· το `IoBufMut` και το `SetLen` υλοποιούνται μόνο για τα τρία πρώτα.

### Διασπορά-συγκέντρωση (scatter-gather)

`IoSliceRaw` και `IoSliceMutRaw` είναι `#[repr(C)]` entries που αντιστοιχούν στο `iovec`, καθένα παρέχοντας κενή σταθερά `EMPTY`· η διάταξη του `WSABUF` διαφέρει και απαιτεί πεδίο-προς-πεδίο μετατροπή.

`IoVecBuf` read-only buffer vector.

- `vec_len` / `total_len`: αριθμός στοιχείων και άθροισμα initialized μηκών.
- `into_raw_vec`: γράφει `min(vec_len, dst_li.len())` entries και επιστρέφει τον αριθμό γράψεων.
- `from_raw`: επαναφορά container από token.

`IoVecBufMut` writable buffer vector.

- `vec_len` / `total_cap`: αριθμός στοιχείων και άθροισμα capacity.
- `into_raw_mut_vec`: γράφει `min(vec_len, dst_li.len())` writable entries.
- `from_raw`: επαναφορά container από token.
- `set_vec_len`: κατανέμει το συνολικό μήκος σειριακά, μηδενίζοντας τα επόμενα στοιχεία.

`[B; N]` τοποθετεί το token στο stack· τα `Vec<B>` και `Box<[B]>` μεταγράφουν in-place όταν token και στοιχείο έχουν ίδια διάταξη· πίνακας token δημιουργείται ξεχωριστά μόνο για διαφορετική διάταξη.

### Επεξεργασία παρτίδων δαγκραμμάτων

`UdpBatch` παρτίδα δαγκραμμάτων αποστολής σε μία κλήση.

- `batch_len` / `batch_cap`: τρέχων αριθμός δαγκραμμάτων και μέγιστος αριθμός slots.
- `into_raw_batch`: γράφει ταυτόχρονα payload entries και destination addresses· ο αριθμός γράψεων είναι το min του `batch_len`, του πίνακα payload και του πίνακα addresses.
- `from_raw_batch`: επαναφορά batch από token.

`UdpBatchMut` παρτίδα δαγκραμμάτων λήψης σε μία κλήση.

- `batch_len` / `batch_cap`: αριθμός slots και μέγιστος αριθμός slots.
- `into_raw_mut_batch`: γράφει writable payload entries.
- `from_raw_mut_batch`: επαναφορά batch από token.
- `set_batch_len`: εφαρμόζει metadata σειριακά, μηδενίζοντας unreported trailing slots, χωρίς να αλλάζει το `batch_len`.

`UdpPktMeta` completion metadata για ένα δαγκράμμα.

- `addr`: source address κατά τη λήψη ή destination address κατά την αποστολή.
- `len`: μήκος payload.
- `gso_seg`: byte size segment που αναφέρεται από receive-side offload, όχι αριθμός segment.
- `ecn`: bit Explicit Congestion Notification του δαγκράμματος.

### Τοπολογία υλικού και δέσμευση πυρήνων

`Topology` περιγράφει τους logical cores διαθέσιμους για τη διεργασία και επιλέγει targets pinning βάσει στρατηγικής τοποθέτησης.

- `probe`: ανίχνευση της τοπικής τοπολογίας.
- `allowed_cpu_li`: υποσύνολο cores όπου μπορεί να εκτελεστεί η διεργασία, ήδη αντανακλώντας περιορισμούς `cpuset` και `taskset` container.
- `select_core_li`: επιλέγει έως `cnt` cores βάσει `Placement`· επιστρέφει κενή λίστα όταν το `cnt` είναι 0 ή το διαθέσιμο σύνολο είναι κενό.
- `pin_current` / `pin_verify`: δεσμεύει την τρέχουσα thread στον καθορισμένο core και επιβεβαιώνει με read-back.

`Placement` default `PerfCoreFirst`: πρώτα όλα τα primary threads των performance cores, μετά τα primary threads των efficiency cores, και τέλος συμπλήρωση με SMT siblings και των δύο τύπων· `Auto`: γεμίζει πρώτα τους physical cores και μετά χρησιμοποιεί sibling cores, χωρίς διάκριση big/little· `PinList`: διατηρεί τη σειρά του caller, απορρίπτει αριθμούς εκτός διαθέσιμου συνόλου, και διατηρεί μόνο την πρώτη εμφάνιση διπλόβω.getNumber.

`CpuInfo` καταγράφει `id`, `kind` (`Perf` / `Eff`), `numa` και `smt_group`· threads του ίδιου physical core μοιράζονται `smt_group`. `CoreId` και `NumaId` είναι οι αντιστοίχες identifier types.

### Δέξιση μεταξύ πυρήνων και ειρητήρια διάσπασης

Κάθε core κατέχει αποκλειστικά την `!Send` task state του· άλλοι cores και εξωτερικές threads δεν μπορούν να τη free. Το `DropTicket` επιστρέφει μόνο τον pointer και τη dealloc function στον core που το δημιούργησε, όπου εκτελείται από το thread του.

- `RemoteWake`: το `wake` διακόπτει το event loop του target core· το `wake_from_core` κατά default forward στο `wake`· backends μπορούν να specialise direct-send path.
- `DropReturn::send_ticket`: ο producer επιστρέφει το ειρητήριο στον target core· σε αποτυχία το ειρητήριο ανακτάται, και μπορεί να δοκιμαστε ξανά ή να κρατηθεί μέχρι ο owner core να γίνει προσβάσιμος για deallocation.
- `WakeSink`: ουρά ειρητηρίων στο target core· το `drop_return` λαμβάνει producer handle, το `drain_ticket_li` εκτελεί ειρητήριο-προς-ειρητήριο και επιστρέφει αριθμό, το `has_pending` επιτρέπει στον main loop να κρίνει αν χρειάζεται drain· το closure πρέπει να εκτελεστεί ή να κρατήσει το ειρητήριο—η απόρριψη σημαίνει διαρροή της αlocation που προστατεύει.
- `DropTicket`: unsafe `new` που-pack pointer και dealloc function· το `exec_on_owner` εκτελείται στον owner core· ούτε `Copy` ούτε `Drop`· το ίδιο ειρητήριο δεν μπορεί να εκτελεστεί δύο φορές· η απόρριψη είναι ρητή διαρροή, όχι σιωπηρή deallocation σε λάθος thread.

### Πλατφόρμα και κοινό δίκτυο

`Platform` επιλέγει backend μία φορά, συνδέοντας `Topo`, `Wake` και `Driver`.

- `probe_topo`: ανίχνευση hardware topology.
- `new_driver`: δημιουργεί event-loop driver και wake handle βάσει `DriverCfg`· ο driver επιστρέφεται ως `Rc` και παραμένει στο thread που τον δημιούργησε.

`IoDriver` οδήγεται από single-core thread.

- `flush_submit`: υποβάλλει queued operations και επιστρέφει τον αριθμό που δίδεται στον kernel· πόσα υποβάλλονται ανά γύρο καθορίζεται από το `submit_all`.
- `submit_wait`: πρώτα υποβάλλει και μετά περιμένει completion· `None` περιμένει μέχρι completion, wakeup ή signal· `Some` ορίζει διάρκεια αναμονής.
- `reclaim_idle`: hook idle reclamation, περίπου μία φορά το δευτερόλεπτο, με default no-op implementation.
- `local_wake`: αποκτήσει wake handle για αυτό το loop.

`DriverCfg` περιγράφει ring capacity, κοινό σε όλα τα backends.

- Διαφώνως: `sq_cap` 256, `cq_mult` 2, `fixed_fd_cap` 0, `submit_all` `true`.
- `cq_mult` είναι ο συντελεστής του completion queue έναντι του submission queue· τιμή μεγαλύτερη του 1 απορροφά completions που φτάνουν όταν το loop είναι απασχολημένο.
- Όταν το `fixed_fd_cap` είναι 0, η fixed registration descriptor απενεργοποιείται και το backend επιστρέφει σε per-operation descriptor submission.
- Όταν το `submit_all` είναι true, υποβάλλονται όλα τα queued operations κάθε γύρο· αλλιώς υποβάλλονται σε batches.

`NetDriver` πάνω από `IoDriver` ορίζει μόνο handles και buffer pools.

- Associated types: `UnboundSock` μετακινησίμης σε threads, `Sock` και `BufPool` κατεχόμενα από τον driver, `ManagedBuf` λαμβανόμενο από το pool.
- `sock_open` / `sock_adopt`: το πρώτο ανοίγει και διαμορφώνει unregistered handle στο thread του driver· το επιστρεφόμενο `UnboundSock` είναι μετακινήσιμο σε threads. Το δεύτερο adopt στο thread του target core· κάθε handle adopt μία φορά μόνο.
- `sock_from_std_tcp` / `sock_from_std_udp`: adopt already-connected ή already-bound standard library handles, χωρίς επανάνοιγμα descriptor.
- `buf_pool_new`: δημιουργεί buffer pool με `buf_cap` buffers των `buf_len` bytes καθένα.
- `sock_close`: κλείνει το handle και ολοκληρώνει μετά την απελευθέρωση του descriptor από τον kernel.
- `sock_drop`：σύγχρονο συμβόλαιο διάσπασης, εκ προεπιλογής πετάει απευθείας τη λαβή. Η διάσπαση ανώτερου επιπέδου μέσω αυτού απελευθερώνει χωρίς 할lokation στο thread που το κάλεσε, χωρίς να εισάγει καθήκοντα στην ουρά και δεν απαιτεί να λειτουργεί το event loop; το backend μπορεί να το υπερισχύσει για άμεση επιστροφή του μητρώου ή του slot έτοιμότητας.

`Domain` είναι `V4` / `V6`· το `from_addr` παραγωγό family από τη διεύθυνση. `SockType` είναι `Stream` / `Dgram`. `SockCfg` περιγράφει open options: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` και `v6_only`· όλα off ή `None` κατά default, αφεμένα στο system.

### Κάθετα πρωτόκολλα και file driver

`TcpDriver` πάνω από `NetDriver` παρέχει byte-stream operations.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound`: επιστρέφει unregistered handle και peer address· το handle adopt αργότερα από `sock_adopt`.
- `tcp_connect` / `tcp_connect_with`: το δεύτερο μπορεί να μεταφέρει το πρώτο payload segment εντός handshake· backends που δεν μπορούν, στέλνουν μετά το connection completion.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: το τελευταίο λαμβάνει `ManagedBuf` άμεσα από το pool και δεν επιστρέφει πια byte count.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: όταν zero-copy δεν είναι διαθέσιμο, fallback σε κανονική αποστολή· επιστρέφει bytes που δίδονται στον kernel, χωρίς εγγύηση μη-αντιγραφής.
- `tcp_shutdown`: half-close ή full-close βάσει `Shutdown`.

`AsDriverSock<D>` εκθέτει driver και handle από socket wrapper: `driver` επιστρέφει `&Rc<D>`, `driver_sock` επιστρέφει `&D::Sock`.

`KtlsKey` αποθηκεύει key material για kernel TLS offload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` και `seq`· τα `key_slice` / `iv_slice` επιστρέφουν μόνο valid bytes· το `Debug` κρύβει το key· η διάσπαση zero-izes μέσω volatile writes. `KtlsVersion` είναι `Tls12` / `Tls13`· `KtlsCipher` είναι `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` παρέχει optional offload: κατά default το `ktls_raw_fd` επιστρέφει `None` και το `install_ktls` επιστρέφει unsupported· `&T` και `&mut T` forward αυτόματα.

`UdpDriver` παρέχει και async και non-blocking paths ταυτόχρονα.

- `udp_bind` / `udp_connect` / `udp_local_addr`· μετά το connect, υπάρχουν φθηνότερα connected-datagram calls.
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backends μπορούν να αποδεχτούν και να αγνοήσουν· το `gso_max_seg` είναι per-segment payload byte size, 1 σημαίνει unavailable.
- `udp_recv_from` / `udp_send_to`: ένα δαγκράμμα.
- `udp_recv_batch` / `udp_send_batch`: επιστρέφουν αριθμό δαγκραμμάτων, όχι bytes.
- `udp_send_gso`: κόβει σε διαδοχικά segments μεγέθους `seg_size`· επιστρέφει συνολικά payload bytes, όχι αριθμό segments.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: δοκιμή μία φορά· μόνο `WouldBlock` ή `EAGAIN` επιστρέφουν `None`.

`UdsDriver` ενώνει local streams μέσω paths.

- `uds_bind`: δημιουργεί και bind listening handle, κατευθείαν κατεχόμενο από τον driver.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver`: Ατομική αποστολή και λήψη λιστών εγγενών handles μαζί με μηνύματα.

`WatchDriver` και `MountWatchDriver` ενσωματώνουν την παρακολούθηση του συστήματος και τις αλλαγές στοποθέτησης τόμων στον ίδιο βρόχο γεγονότων.

- `WatchDriver`: `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` και `raw_fd_wait`.
- `MountWatchDriver`: `mount_watch_open`/`mount_watch_next`/`mount_watch_close` και `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` και `TtyDriver` παρέχουν δια-πλατφόρμα συμβάσεις δημιουργίας διαδικασιών και λειτουργίας τερματικού, όπου το `ProcSignal` καλύπτει `Interrupt`, `Terminate`, `Kill`, `Suspend` και `Resume`.

`FsDriver` πάνω από `IoDriver` παρέχει file και directory operations.

- `direct_supported`: default `false`· όταν true, ο caller μπορεί να δοκιμάσει `OpenOpt::direct`.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close`: καταναλώνει το handle· χρήση μετά το close είναι compile error.
- `file_drop`：σύγχρονο συμβόλαιο διάσπασης, εκ προεπιλογής πετάει απευθείας τη λαβή. Κατά τη διάσπαση του `File`, μέσω αυτού απελευθερώνει χωρίς 할lokation στο thread που το κάλεσε, σχηματίζοντας διπλή τροχιά με το `file_close`; το backend μπορεί να το υπερισχύσει για συγχρονική επιστροφή του deskriptor και της κατάστασης κλείδωσης.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` περιγράφει open options: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` και `mode`· κατά default δεν ζητούνται δικαιώματα, `mode` default `0o666`. Αν το backend δεν ικανοποιεί το `direct`, το open αποτυγχάνει αντί να buffer σιωπηλά· το `no_cache` μπορεί να αγνοηθεί.

`SyncMode` είναι `Data`, `Barrier` και `Full`· το τελευταίο είναι το ισχυρότερο—όταν η συσκευή είναι πιο αδύναμη, εκτελείται η ισχυρότερη διαθέσιμη flush και αναφέρεται success. `Advise` είναι `DontNeed`, `Sequential` και `Random`.

`FileStat` περιλαμβάνει `size`, `is_file`, `is_dir` και `mtime_ns`· το modification time είναι signed nanoseconds και μπορεί να προηγείται του epoch. `DirEntry` περιλαμβάνει `name`, `is_file` και `is_dir`· το `name_str` επιστρέφει `None` όταν το όνομα δεν είναι UTF-8.

`AsDriverFile<D>` εκθέτει `driver` και `driver_file`. `SendFileDriver` απαιτεί τόσο `TcpDriver` όσο και `FsDriver`· το `send_file_raw` μεταφέρει file region σε stream handle, επιστρέφοντας μεταφερθέντα bytes.

### Stream traits και hooks προγραμματισμού

Stream traits δανείζουν μόνο ownership· τα επιστρεφόμενα futures δεν φέρουν constraint `Send`, το `use<..>` καταγράφει ακριβώς το borrow, οπότε wrapper types μπορούν να κρατήσουν `&mut` δια `.await`.

`AsyncReadRent` διαβάζει σειριακά σε δικό του buffer.

- `read`: σε success το `Ok(n)` πέφτει στο `0..=buf_cap()`· το buffer έχει ως initialized prefix αυτά τα `n` bytes. `Ok(0)` σημαίνει τέλος εισόδου ή μη-παρεχόμενο capacity.
- `read_vec`: γράφει σειριακά δια των στοιχείων, ισοδύναμο με μία `read` στο concatenated buffer.
- `&mut T` forward αυτόματα.

`AsyncWriteRent` γράφει σειριακά από δικό του buffer.

- `write`: το πολύ μία υποβολή ανά κλήση· short count είναι κανονικό. `Ok(0)` σημαίνει κενό buffer ή ότι ο receiver δεν αποδέχεται πλέον.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` forward αυτόματα.

`AsyncReadAtRent` διαβάζει σε offset μέσω `&self` χωρίς προώθηση file cursor· και `&T` και `&mut T` forward.

`AsyncWriteRent` γράφει σε offset μέσω `&mut self`, αποκλειστικά για αποφυγή interleaving· `&mut T` forward.

`AsyncReadManaged` δανείζει read-only window, αποφεύγοντας byte-by-byte copy.

- `fill_buf`: επιστρέφει άμεσα αναγνώσιμο window· κενό window σημαίνει τέλος εισόδου· κατά τη διάρκεια του borrow η ροή δεν επιτρέπεται να κινηθεί.
- `consume`: αποσύρει `amt` bytes από την αρχή του προηγούμενου window· δεν πρέπει να υπερβεί το μήκος του window· η υλοποίηση μπορεί να truncate ή να panic.
- `&mut T` forward αυτόματα.

`LocalSpawn` enqueues boxed task στον owner core· το task δεν είναι `Send` και μπορεί να capture single-thread state όπως `Rc` και `RefCell`· `&T` και `Rc<T>` forward.

`Clock` διαβάζει monotonic nanoseconds από τον owner core· η αρχή είναι αυθαίρετη και συγκρίσιμη μόνο με αναγνώσεις από τον ίδιο ρολόι· `&T` και `Rc<T>` forward.

`ReclaimHook` συνδρομητικό low-frequency idle reclamation του loop· το `on_reclaim` λαμβάνει `now_ns` και το hook αποφασίζει πόση κατάσταση θα free· η μέθοδος λαμβάνει `&self` και μπορεί να register άμεσα ως `Rc<dyn ReclaimHook>`· `&T` και `Rc<T>` forward.

### Σφάλματα και αποτελέσματα

`BufResult<T, B>` είναι `(io::Result<T>, B)`· ακόμα και σε αποτυχία ο buffer επιστρέφει μαζί,可直接 `let (res, buf)` destructuring.

`TraitError` καλύπτει `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` και `InvalidArg`· μετατρέπεται σε `io::Error`: `Io` pass-through unchanged, τα υπόλοιπα variants map σε `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` και `InvalidInput` αντίστοιχα.

`assert_size!` καθορίζει byte size στο compile time: `assert_size!(T, 64)` απαιτεί ακριβώς 64, `assert_size!(T <= 24)` απαγορεύει μόνο υπερβαίνουσα το 24.

`assert_align!` καθορίζει alignment στο compile time: `assert_align!(T, 64)` απαιτεί alignment ακριβώς 64 bytes.
