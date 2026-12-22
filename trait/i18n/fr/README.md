[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

Couche pure de contrats du runtime hio, couvrant le transfert de tampons, le scatter-gather, le traitement par lots de datagrammes, la topologie matérielle, le réveil inter-cœurs, ainsi que les interfaces de pilotes de plateforme, de protocole et de fichiers.

Les appels système à complétion doivent encore conserver leur tampon pendant qu'ils sont en cours ; c'est pourquoi `IoBuf` décompose le tampon en un jeton propriétaire et en l'adresse et la longueur requises par le noyau, le tampon étant reconstruit à partir du jeton une fois l'appel revenu.

Un jeton de même disposition réécrit directement le tampon de tas d'origine, le démontage et la restauration n'entraînant aucune allocation supplémentaire ; lorsque la disposition du jeton diffère, une table de jetons indépendante est utilisée, et les éléments déjà démontés sont restaurés lors du déroulement.

## Caractéristiques principales

- Aucune dépendance externe : uniquement la bibliothèque standard, erreurs et diagnostics écrits à la main, transmis de manière transparente aux couches supérieures.
- Zéro allocation supplémentaire pour un tampon unique : le démontage de `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String` et de trames personnalisées à longueur fixe ne fait que transférer la propriété.
- Réécriture en place des conteneurs : `Vec<B>` et `Box<[B]>` réécrivent directement le tampon de tas d'origine lorsque le jeton et l'élément ont la même disposition ; seule une disposition différente entraîne l'allocation d'une table de jetons séparée. Un déroulement de panique pendant le démontage restaure les jetons déjà produits, sans fuite d'éléments.
- Aucune branche de plateforme : aucune compilation conditionnelle liée à la plateforme n'apparaît ; la détection, l'épinglage des cœurs et le réveil sont implémentés par les backends de chaque système.
- Export par un chemin unique : tous les types publics s'importent directement depuis la racine du crate, par exemple `hio_trait::UdpBatch`.
- Assertions de disposition à la compilation : `assert_size!` et `assert_align!` fixent la taille en octets et l'alignement des structures critiques.

## Utilisation et interface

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

Démonstration complète dans [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs).

## Interface

Les traits de tampon, de scatter-gather et de traitement par lots sont tous `unsafe` : l'implémenteur doit garantir que les adresses restent stables pendant la durée de l'emprunt et que le jeton détient intégralement la propriété de l'allocation.

### Transfert de tampons

`IoBuf` : tampon en lecture seule.

- `as_init` : préfixe initialisé.
- `buf_ptr` / `buf_len` / `is_empty` : adresse, longueur et test de vacuité du préfixe.
- `into_raw` : décompose en jeton propriétaire, adresse et longueur.
- `from_raw` : restaure le tampon à partir du jeton ; accepte les jetons produits par les deux chemins de démontage, en lecture et en écriture.

`IoBufMut` : tampon modifiable, hérite de `IoBuf` et de `SetLen`.

- `as_uninit` : vue non initialisée de toute la capacité.
- `buf_mut_ptr` / `buf_cap` : adresse modifiable et capacité totale.
- `into_raw_mut` : décompose en jeton, adresse modifiable et capacité totale.

`SetLen` ajuste la longueur initialisée visible.

- `set_len` : la nouvelle longueur ne doit pas dépasser la capacité, et les octets situés en dessous doivent être initialisés ; un tampon sans capacité restante reste entièrement visible.

`IoBuf` est implémenté pour `Vec<u8>`, `Box<[u8]>`, `Box<[u8; N]>`, `String`, `&'static [u8]` et `&'static str` ; `IoBufMut` et `SetLen` ne sont implémentés que pour les trois premiers.

### Scatter-gather

`IoSliceRaw` et `IoSliceMutRaw` sont des entrées `#[repr(C)]` correspondant à `iovec`, chacune fournissant la constante d'entrée vide `EMPTY` ; la disposition de `WSABUF` étant différente, une conversion champ par champ est nécessaire.

`IoVecBuf` : vecteur de tampons en lecture seule.

- `vec_len` / `total_len` : nombre d'éléments et somme des longueurs initialisées.
- `into_raw_vec` : écrit `min(vec_len, dst_li.len())` entrées et renvoie le nombre d'entrées écrites.
- `from_raw` : restaure le conteneur à partir du jeton.

`IoVecBufMut` : vecteur de tampons modifiable.

- `vec_len` / `total_cap` : nombre d'éléments et somme des capacités.
- `into_raw_mut_vec` : écrit `min(vec_len, dst_li.len())` entrées modifiables.
- `from_raw` : restaure le conteneur à partir du jeton.
- `set_vec_len` : attribue la longueur totale dans l'ordre, les éléments suivants étant mis à zéro.

`[B; N]` place les jetons sur la pile ; `Vec<B>` et `Box<[B]>` sont réécrits en place lorsque jetons et éléments ont la même disposition, et ne construisent une table de jetons séparée qu'en cas de disposition différente.

### Traitement par lots de datagrammes

`UdpBatch` : lot de datagrammes envoyés en un seul appel.

- `batch_len` / `batch_cap` : nombre actuel de datagrammes et nombre maximal d'emplacements.
- `into_raw_batch` : écrit simultanément les entrées de charge utile et les adresses de destination ; le nombre écrit est le minimum de `batch_len`, de la table des charges utiles et de la table des adresses.
- `from_raw_batch` : restaure le lot à partir du jeton.

`UdpBatchMut` : lot de datagrammes reçus en un seul appel.

- `batch_len` / `batch_cap` : nombre d'emplacements et nombre maximal d'emplacements.
- `into_raw_mut_batch` : écrit des entrées de charge utile modifiables.
- `from_raw_mut_batch` : restaure le lot à partir du jeton.
- `set_batch_len` : applique les métadonnées dans l'ordre, met à zéro les emplacements de queue non signalés et ne modifie pas `batch_len`.

`UdpPktMeta` : métadonnées de complétion d'un datagramme unique.

- `addr` : adresse source à la réception ou adresse de destination à l'envoi.
- `len` : longueur de la charge utile.
- `gso_seg` : taille en octets des segments rapportée par l'offload côté réception, et non le nombre de segments.
- `ecn` : bit de notification explicite de congestion (ECN) du datagramme.

### Topologie matérielle et épinglage des cœurs

`Topology` décrit les cœurs logiques disponibles pour le processus et sélectionne les cibles d'épinglage selon une politique de placement.

- `probe` : détecte la topologie de la machine locale.
- `allowed_cpu_li` : sous-ensemble de cœurs sur lesquels le processus peut s'exécuter, reflétant déjà les restrictions `cpuset` du conteneur et celles de `taskset`.
- `select_core_li` : sélectionne au plus `cnt` cœurs selon `Placement` ; renvoie une liste vide si `cnt` vaut 0 ou si l'ensemble disponible est vide.
- `pin_current` / `pin_verify` : épingle le thread courant au cœur spécifié et vérifie par relecture.

`Placement` vaut `PerfCoreFirst` par défaut : prend d'abord les threads principaux de tous les cœurs de performance, puis les threads principaux des cœurs d'efficacité, et enfin complète avec les frères SMT des deux types de cœurs ; `Auto` remplit d'abord les cœurs physiques puis utilise les cœurs frères, sans distinction performance/efficacité ; `PinList` conserve l'ordre de l'appelant, écarte les numéros hors de l'ensemble disponible et ne garde que la première occurrence des numéros en double.

`CpuInfo` enregistre `id`, `kind` (`Perf` / `Eff`), `numa` et `smt_group` ; les threads d'un même cœur physique partagent `smt_group`. `CoreId` et `NumaId` sont les types d'identifiants correspondants.

### Réveil inter-cœurs et tickets de destruction

Chaque cœur possède exclusivement son propre état de tâche `!Send` ; un autre cœur ou un thread externe ne peut pas le libérer. `DropTicket` renvoie uniquement le pointeur et sa fonction de libération au cœur créateur, où le thread de ce cœur les exécute.

- `RemoteWake` : `wake` interrompt la boucle d'événements du cœur cible ; `wake_from_core` se contente par défaut de transmettre à `wake`, le backend pouvant le spécialiser pour emprunter un chemin d'envoi direct.
- `DropReturn::send_ticket` : le producteur renvoie le ticket au cœur cible ; en cas d'échec, le ticket est récupéré ; l'envoi peut être retenté, ou le ticket conservé jusqu'à ce que le cœur propriétaire soit joignable pour le libérer.
- `WakeSink` : file de tickets côté cœur cible ; `drop_return` obtient le handle du producteur, `drain_ticket_li` exécute les tickets un par un et renvoie leur nombre, et `has_pending` permet à la boucle principale de déterminer s'il faut les vider. La fermeture doit exécuter ou conserver le ticket ; l'abandonner fuit l'allocation qu'il protège.
- `DropTicket` : `new` non sûr encapsule un pointeur et une fonction de libération, `exec_on_owner` exécute sur le cœur propriétaire ; il n'est ni `Copy` ni `Drop`, un même ticket ne peut pas être exécuté deux fois, et l'abandonner est une fuite explicite plutôt qu'une libération silencieuse sur un mauvais thread.

### Plateforme et réseau public

`Platform` choisit un backend une fois et associe `Topo`, `Wake` et `Driver`.

- `probe_topo` : détecte la topologie matérielle.
- `new_driver` : crée un pilote de boucle d'événements et un handle de réveil selon `DriverCfg` ; le pilote est renvoyé via `Rc` et reste sur le thread qui l'a créé.

`IoDriver` est piloté par un thread mono-cœur.

- `flush_submit` : soumet les opérations en file d'attente et renvoie le nombre remis au noyau ; le nombre soumis par tour est déterminé par `submit_all`.
- `submit_wait` : soumet puis attend une complétion ; `None` attend une complétion, un réveil ou un signal, `Some` limite la durée d'attente.
- `reclaim_idle` : hook de récupération au repos, environ une fois par seconde, implémentation vide par défaut.
- `local_wake` : obtient le handle de réveil de cette boucle.

`DriverCfg` décrit la capacité des anneaux et est commun à tous les backends.

- Par défaut, `sq_cap` vaut 256, `cq_mult` vaut 2, `fixed_fd_cap` vaut 0 et `submit_all` vaut `true`.
- `cq_mult` est le multiplicateur de la file de complétions par rapport à la file de soumissions ; une valeur supérieure à 1 permet d'absorber les complétions arrivant lorsque la boucle est occupée.
- Lorsque `fixed_fd_cap` vaut 0, l'enregistrement fixe des descripteurs est désactivé et le backend revient à la soumission des descripteurs opération par opération.
- Lorsque `submit_all` est vrai, toutes les opérations en file sont soumises à chaque tour ; sinon, elles sont soumises par lots.

`NetDriver` ne définit au-dessus de `IoDriver` que les handles et les pools de tampons.

- Types associés : `UnboundSock` déplaçable entre threads, `Sock` et `BufPool` détenus par le pilote, et `ManagedBuf` extrait du pool.
- `sock_open` / `sock_adopt` : le premier ouvre et configure un handle non enregistré sur le thread du pilote, et le `UnboundSock` renvoyé est déplaçable entre threads ; le second est pris en charge sur le thread du cœur cible, chaque handle ne pouvant être pris en charge qu'une seule fois.
- `sock_from_std_tcp` / `sock_from_std_udp` : prennent en charge un handle de la bibliothèque standard déjà connecté ou lié, sans rouvrir le descripteur.
- `buf_pool_new` : crée un pool de `buf_cap` tampons de `buf_len` octets.
- `sock_close` : ferme le handle et se termine après que le noyau a libéré le descripteur.
- `sock_drop` : contrat de destruction synchrone, par défaut le handle est simplement abandonné. La destruction au niveau supérieur libère sans allocation sur le thread appelant via ce contrat, sans mettre de tâches en file, et n'exige pas que la boucle d'événements soit en cours d'exécution ; le back-end peut le surcharger pour restituer immédiatement le registre ou le slot de disponibilité.

`Domain` vaut `V4` / `V6`, et `from_addr` déduit la famille de l'adresse. `SockType` vaut `Stream` / `Dgram`. `SockCfg` décrit les options d'ouverture : `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` et `v6_only` ; par défaut, toutes sont désactivées ou `None`, selon le système.

### Pilotes orthogonaux de protocole et de fichiers

`TcpDriver` fournit des opérations de flux d'octets au-dessus de `NetDriver`.

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`.
- `tcp_accept_unbound` : renvoie un handle non enregistré et l'adresse du pair ; le handle est ensuite pris en charge par `sock_adopt`.
- `tcp_connect` / `tcp_connect_with` : le second peut transporter une première charge utile dans la poignée de main ; les backends qui ne le peuvent pas l'envoient une fois la connexion établie.
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed` : le dernier récupère directement un `ManagedBuf` depuis le pool et ne renvoie plus de nombre d'octets.
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc` : lorsque la copie nulle n'est pas disponible, retour à l'envoi ordinaire ; renvoie le nombre d'octets remis au noyau, sans garantir l'absence de copie.
- `tcp_shutdown` : fermeture partielle ou complète selon `Shutdown`.

`AsDriverSock<D>` expose le pilote et le handle depuis un wrapper de socket : `driver` renvoie `&Rc<D>`, `driver_sock` renvoie `&D::Sock`.

`KtlsKey` conserve le matériel de clé pour l'offload TLS du noyau : `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` et `seq` ; `key_slice` / `iv_slice` ne renvoient que les octets valides ; `Debug` masque la clé ; le destructeur remet à zéro par écriture volatile. `KtlsVersion` vaut `Tls12` / `Tls13`, `KtlsCipher` vaut `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`.

`AsKtlsFd` fournit un offload optionnel : par défaut, `ktls_raw_fd` renvoie `None` et `install_ktls` renvoie non pris en charge ; `&T` et `&mut T` sont transmis automatiquement.

`UdpDriver` fournit à la fois un chemin asynchrone et un chemin non bloquant.

- `udp_bind` / `udp_connect` / `udp_local_addr` ; après connexion, des appels de datagrammes connectés moins coûteux sont disponibles.
- `set_gro` / `gso_max_seg` / `set_tos_ecn` : le backend peut les accepter puis les ignorer ; `gso_max_seg` est le nombre d'octets de charge utile par segment, 1 signifiant indisponible.
- `udp_recv_from` / `udp_send_to` : datagramme unique.
- `udp_recv_batch` / `udp_send_batch` : renvoient le nombre de datagrammes, et non le nombre d'octets.
- `udp_send_gso` : découpe en segments contigus selon `seg_size` et renvoie le nombre total d'octets de charge utile, et non le nombre de segments.
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso` : n'essaient qu'une seule fois ; seuls `WouldBlock` ou `EAGAIN` renvoient `None`.

`UdsDriver` unifie les flux locaux au moyen de chemins.

- `uds_bind` : crée et lie un handle d'écoute, détenu directement par le pilote.
- `uds_listen` / `uds_accept_unbound` / `uds_connect`.
- `uds_recv` / `uds_send` / `uds_shutdown`.
- `UdsHandlePassDriver` : envoie et reçoit de manière atomique les listes de poignées natives en même temps que le message.

`WatchDriver` et `MountWatchDriver` intègrent la surveillance du système et les modifications de montage des volumes dans une même boucle d'événements.

- `WatchDriver` : `dir_watch_open`/`dir_watch_next`/`dir_watch_close`, `proc_wait_exit` et `raw_fd_wait`.
- `MountWatchDriver` : `mount_watch_open`/`mount_watch_next`/`mount_watch_close` et `mount_list` (`Mounted`/`Unmounted`/`Remounted`/`Overflow`).

`ProcSpawnDriver` et `TtyDriver` fournissent des contrats interplateformes de déclenchement de processus et de mode terminal, parmi lesquels `ProcSignal` englobe `Interrupt`, `Terminate`, `Kill`, `Suspend` et `Resume`.

`FsDriver` fournit des opérations de fichiers et de répertoires au-dessus de `IoDriver`.

- `direct_supported` : `false` par défaut ; lorsqu'il est vrai, l'appelant ne tente `OpenOpt::direct` qu'à ce moment-là.
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`.
- `file_close` : consomme le handle ; toute utilisation après fermeture est une erreur de compilation.
- `file_drop` : contrat de destruction synchrone, par défaut le handle est simplement abandonné. Lors de la destruction de `File`, il libère sans allocation sur le thread appelant, constituant un double circuit avec `file_close` ; le back-end peut le surcharger pour restituer de manière synchrone le descripteur et l'état du verrou.
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`.

`OpenOpt` décrit les options d'ouverture : `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` et `mode` ; aucun droit n'est demandé par défaut, et `mode` vaut `0o666`. Si le backend ne peut pas satisfaire `direct`, l'ouverture échoue au lieu de mettre en mémoire tampon silencieusement ; `no_cache` peut être ignoré.

`SyncMode` vaut `Data`, `Barrier` et `Full`, ce dernier étant le plus fort ; si le périphérique est plus faible, il effectue le vidage le plus fort disponible et rapporte un succès. `Advise` vaut `DontNeed`, `Sequential` et `Random`.

`FileStat` contient `size`, `is_file`, `is_dir` et `mtime_ns` ; le temps de modification est exprimé en nanosecondes signées et peut être antérieur à l'époque. `DirEntry` contient `name`, `is_file` et `is_dir` ; `name_str` renvoie `None` lorsque le nom n'est pas en UTF-8.

`AsDriverFile<D>` expose `driver` et `driver_file`. `SendFileDriver` exige à la fois `TcpDriver` et `FsDriver` ; `send_file_raw` envoie une plage de fichier vers un handle de flux et renvoie le nombre d'octets transférés.

### Traits de flux et hooks d'ordonnancement

Les traits de flux ne prêtent que la propriété ; les futures renvoyés ne portent aucune contrainte `Send`, et `use<..>` capture précisément les emprunts ; ainsi, les types enveloppants peuvent conserver un `&mut` à travers un `.await`.

`AsyncReadRent` lit séquentiellement dans son propre tampon.

- `read` : en cas de succès, `Ok(n)` est compris dans `0..=buf_cap()`, le tampon ayant ces `n` octets comme préfixe initialisé ; `Ok(0)` indique la fin de l'entrée ou l'absence de capacité fournie.
- `read_vec` : écrit dans les éléments dans l'ordre, ce qui équivaut à exécuter un seul `read` sur la concaténation des tampons.
- `&mut T` : transmission automatique.

`AsyncWriteRent` écrit séquentiellement depuis son propre tampon.

- `write` : au plus une soumission par appel, les comptes courts sont normaux ; `Ok(0)` indique un tampon vide ou que le récepteur n'accepte plus.
- `write_vec`, `flush`, `shutdown`.
- `&mut T` : transmission automatique.

`AsyncReadAtRent` lit à un décalage avec `&self`, sans avancer le curseur de fichier ; `&T` et `&mut T` sont tous deux transmis.

`AsyncWriteAtRent` écrit à un décalage avec `&mut self`, de manière exclusive pour éviter les entrelacements ; `&mut T` est transmis.

`AsyncReadManaged` prête une fenêtre en lecture seule pour éviter les copies octet par octet.

- `fill_buf` : renvoie une fenêtre immédiatement lisible ; une fenêtre vide indique la fin de l'entrée, et le flux ne doit plus être manipulé pendant l'emprunt.
- `consume` : retire `amt` octets depuis la tête de la fenêtre précédente ; `amt` ne doit pas dépasser la longueur de cette fenêtre, l'implémentation pouvant tronquer ou paniquer.
- `&mut T` : transmission automatique.

`LocalSpawn` met en file une tâche boxée sur le cœur auquel il appartient ; la tâche n'est pas `Send` et peut capturer des états mono-thread tels que `Rc` et `RefCell` ; `&T` et `Rc<T>` sont transmis.

`Clock` lit des nanosecondes monotones sur le cœur auquel il appartient, avec une origine arbitraire, et ne peut être comparé qu'à des lectures de la même horloge ; `&T` et `Rc<T>` sont transmis.

`ReclaimHook` s'abonne à la récupération d'inactivité à basse fréquence de la boucle ; `on_reclaim` reçoit `now_ns` et le hook décide de la quantité d'état à libérer ; la méthode prend `&self`, et le hook peut être enregistré directement via `Rc<dyn ReclaimHook>` ; `&T` et `Rc<T>` sont transmis.

### Erreurs et résultats

`BufResult<T, B>` est `(io::Result<T>, B)` ; le tampon est renvoyé avec le résultat même en cas d'échec, et peut être déstructuré directement avec `let (res, buf)`.

`TraitError` couvre `Io`, `Unsupported`, `Canceled`, `Closed`, `InvalidLen { len, cap }` et `InvalidArg`, et peut être converti en `io::Error` : `Io` est transmis tel quel, les autres variantes sont respectivement mappées sur `Unsupported`, `Interrupted`, `BrokenPipe`, `InvalidData` et `InvalidInput`.

`assert_size!` fixe la taille en octets à la compilation : `assert_size!(T, 64)` exige exactement 64, `assert_size!(T <= 24)` interdit seulement de dépasser 24.

`assert_align!` fixe l'alignement à la compilation : `assert_align!(T, 64)` exige un alignement exactement de 64 octets.
