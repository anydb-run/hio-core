# hio_buf

Couche fondamentale de tamponnement du runtime hio, fournissant un stockage aligné, des vues compactes, des propriétaires locaux non atomiques, un pool de blocs de pages alignées, ainsi qu'un combinatiseur de lecture/écriture sans boîte, pour une boucle d'événements à noyau unique.

Lors d'un appel de lecture/écriture de type complété, pendant que le noyau détient le tampon, l'espace utilisateur ne peut laisser aucun pointeur exclusif ; à son retour, le tampon doit être restitué tel quel. `hio_buf` fige ces contraintes dans les types : l'adresse reste stable sur tout le cycle de vie, la propriété est cédée en bloc puis reconstruite, et ni un échec ni un annulation ne fuient d'allocation.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Aucun alias lors de la remise : le jeton détient l'unique propriétaire du bloc entier, et aucune référence pendante n'existe pendant que le noyau l'utilise.
- Adresse stable : une charge utile en ligne est promue vers un bloc partagé avant d'être remise au noyau ; déplacer le jeton n'invalide pas le pointeur.
- Vues compactes : les décalages sont stockés en `u32`, et les découpages répétés n'allouent plus.
- Comptage non atomique : sur un seul cœur, le nombre de propriétaires est maintenu par un entier ordinaire, ce qui évite les instructions atomiques.
- Propriétaire mutable compact : `LocalBufMut` utilise un `Backing` marqué pour compresser « l'allocation brute » et « l'en-tête partagé » en 32 octets ; la réclamation du front ne nécessite plus de champ d'adresse de base séparé.
- Gel en une seule allocation : `LocalBufMut::with_shared_cap` alloue directement l'en-tête et la charge, puis `freeze` ne fait que transférer l'en-tête existant, évitant une deuxième allocation.
- Statistique des blocs actifs : `BufPool::total_live_block_cnt` agrège le nombre de blocs en usage sur les cinq classes de taille.
- Poolisation sans copie : le gel ne transfère que la propriété ; les blocs sont restitués lors de la libération de la dernière vue, les en-têtes sont mis en cache et réutilisés au sein du pool, et le gel en état stable n'entraîne aucune allocation.
- Poignées de pool compactes : `PooledBuf` et `ManagedBuf` occupent exactement 24 octets ; la longueur, le niveau et le marqueur de créneau sont compressés dans un seul `u32`.
- Récupération des ressources inactives : selon le pic d'activité, on choisit de démapper ou d'abandonner sur place les pages résidentes.
- Unification de la taille de page : `page_byte` lit la page de base du processus, `io_align` prend le plus grand entre la page de base et `ALIGN_4K`, `page_round_up` / `page_round_down` servent au mappage des blocs de pages et aux portées de réclamation ; les pages de 16 Ko sur puce Apple ne sont pas traitées comme des pages de 4 Ko.
- Un échec ne perd pas le tampon : le combinateur renvoie l'erreur avec le tampon.
- Par défaut `no_std` + `alloc` : compilation possible sur les cibles sans système d'exploitation ; `std` n'ajoute que la conversion des erreurs de la bibliothèque standard.

## Organisation des fichiers

- `src/lib.rs` : exports de modules ; tous les types publics s'importent depuis la racine du crate.
- `src/error.rs` : `BufError` et sa conversion vers `io::Error`.
- `src/sys.rs` : appels système privés et cache de la taille de page, indices de grandes pages, mappage et libération de blocs de pages, abandon de pages résidentes.
- `src/raw.rs` : `IoPair`.
- `src/aligned.rs` : `ALIGN_4K` et `AlignedBuf`.
- `src/slice.rs` : `Slice` et les traits d'extension de découpage côté lecture et côté écriture `IoBufExt`, `IoBufMutExt`.
- `src/local/` : `LocalBuf`, `LocalBufMut` et les jetons `LocalRaw`, `LocalMutRaw`.
- `src/pool/` : `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` et `CLASS_CNT`.
- `src/managed.rs` : `ManagedBufPool` et `ManagedBuf`, pour la réutilisation de tampons de réception gérés par les backends réseau ; `new` résout `buf_len` en classe de taille lors de la construction et la met en cache, `acquire` emprunte directement un bloc de ce niveau, et signale un non-support lorsque la taille dépasse le niveau maximal.
- `src/comb.rs` : les quatre traits de combinateur, ainsi que `copy_managed` et `copy_managed_pooled`.
- `examples/buf_basic.rs` : démonstration complète exécutable.

## Utilisation et interface

```rust
//! Parcours du cœur de `hio_buf` : stockage aligné et vues compactes, propriétaire local non atomique,
//! pool de blocs de pages alignées, ainsi que le combinatiseur de flux par emprunt,
//! le tout piloté par un exécuteur monofichier simple sur un transport simulé par tranches.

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

/// Conduit `fut` jusqu'à son achèvement sur le thread courant.
///
/// Chaque transport simulé ci-dessous se termine sans attendre de réveil ; une boucle de travail suffit.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Source par tranches : un `read` unitaire livre au plus `frag` octets.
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
    // SÉCURITÉ : la copie ci-dessous initialise précisément `0..take`, et `set_len` publie la même plage.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY : à partir de `pos` dans la charge utile, `take` octets sont lisibles,
    // le tampon cible détient `buf_cap()` octets écritables.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY : la copie ci-dessus initialise exactement les `take` premiers octets.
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

/// Destination par tranches : un `write` unitaire accepte au plus `frag` octets.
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
      // SAFETY : après découpage, chaque tampon propriétaire correspond à une entrée valide,
      // `take` reste dans cette plage lisible.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY : `raw` est le seul jeton non restitué dans cet appel.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Source gérée : `fill_buf` emprunte une fenêtre d'au plus `frag` octets.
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
  // Stockage aligné et vues compactes. `slice_mut` ouvre une fenêtre writable,
  // `read_exact` la remplit, `into_inner` restitue le propriétaire, puis `slice`
  // lit le préfixe déjà initialisé, sans nouvelle allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Deux tampons propriétaires fusionnés en un vecteur de diffusion/agrégation, pour un appel unique.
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

  // Propriétaire local. Le préfixe gelé et la fin gelée partagent la même allocation,
  // les tranches ne produisent pas de copie ; le bloc est réclamé lorsqu'il redevient le propriétaire unique.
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

  // Pool de blocs de pages. On prend le bloc de la plus petite classe suffisante, on le remplit par lecture en tranches et on le gèle sans copie ;
  // à la destruction de la vue gelée, le bloc est restitué ; les zones de blocs de pages libres sont démmappées au prochain élagage.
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

  // Combinatiseur par emprunt. `read_exact` remplit la source par tranches, `write_all` vide la destination par tranches,
  // `copy_managed_pooled` fait transiter la fenêtre du lecteur géré à travers le même bloc du pool.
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

Pour une démonstration complète et exécutable, consultez [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Interface

### Stockage aligné

L'adresse de début de `AlignedBuf` est alignée sur `ALIGN_4K` (4096 octets reviennent) ; la structure occupe 24 octets et sert à la lecture/écriture directe ; elle est l'unique propriétaire de l'allocation entière, peut être déplacée entre threads, mais ne partage jamais ses octets inscriptibles.

- `try_with_cap` / `with_cap` : allouent `cap` octets, la longueur visible étant nulle ; lorsque la disposition ne peut pas être représentée, la première renvoie `BufError::CapOverflow`, la seconde panique directement.
- `with_zeroed` : alloue `cap` octets et les initialise à zéro, la longueur visible étant égale à la capacité.
- `from_slice` : alloue et copie `src`, la longueur visible étant égale à la longueur de la tranche.
- `cap` / `len` / `is_empty` : capacité, longueur visible et test de vacuité.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice` : adresse du premier octet et préfixe visible.
- `clear` / `truncate` / `set_len` : masquent l'ensemble des octets, troncature, ajustement de la longueur visible ; `set_len` est `unsafe`, l'appelant doit garantir que la nouvelle longueur ne dépasse pas la capacité.

La valeur vide utilise un pointeur pendant dont l'adresse est `ALIGN_4K`, et une tranche de longueur nulle reste valide ; `Deref`, `AsRef` et `AsMut` pointent tous vers le préfixe visible. Le jeton `IoBuf` est l'adresse, la capacité et la longueur ; `IoBufMut` confie en plus toute la capacité au noyau.

### Vues compactes

`Slice<B>` conserve `start..end` au-dessus du tampon sous-jacent, les deux décalages compressés en `u32` ; `Slice<Vec<u8>>` fait exactement 32 octets sur cible 64 bits, 20 octets sur cible 32 bits, et les re-découpes ne déclenchent aucune allocation.

- `Slice::new` / `new_mut` : vérifient la plage respectivement selon le préfixe initialisé et la capacité inscriptible ; un dépassement de bornes renvoie `BufError::SliceOutOfBound`, et si le décalage de fin ne tient pas dans un `u32`, renvoie `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut` : récupèrent ou empruntent le propriétaire, les deux derniers sortant de la vue.
- `start` / `end` / `range` : décalages absolus de la vue dans le tampon sous-jacent.
- `flatten` : fusionne deux niveaux de vue en un seul, les décalages étant relatifs au tampon le plus extérieur.
- `IoBufExt::try_slice` / `slice` : découpent une vue pour chaque tampon en lecture seule ; `slice` panique en cas de dépassement de bornes.
- `IoBufMutExt::try_slice_mut` / `slice_mut` : découpent une vue inscriptible pour chaque tampon inscriptible.

`Slice` implémente `IoBuf`, `IoBufMut` et `SetLen` : au démontage, elle avance l'adresse sous-jacente jusqu'au début visible, le jeton détient l'allocation entière, et à la restauration elle reconstruit la même vue à partir du jeton.

### Vecteur à deux segments

`IoPair<A, B>` est un couple de deux tampons, à champs publics, permettant de soumettre les deux segments en un seul appel.

- `new` / `into_inner` : encapsulent et récupèrent les deux propriétaires.
- `IoVecBuf` : `vec_len` vaut toujours 2, `total_len` est la somme des deux longueurs initialisées, et `into_raw_vec` écrit au plus deux entrées.
- `IoVecBufMut` : `total_cap` est la somme des deux capacités, `into_raw_mut_vec` écrit au plus deux entrées inscriptibles, et `set_vec_len` remplit d'abord le premier segment puis alloue le second.

Après démontage du premier tampon, un garde détient d'abord le jeton ; si le démontage du second panique, le garde restaure le premier, sans fuite ni double libération.

### Propriétaires locaux

`LocalBuf` et `LocalBufMut` n'appartiennent qu'à un seul cœur, leur compteur de références est placé dans un `Cell<u32>`, et le type est marqué comme n'étant ni `Send` ni `Sync`.

`LocalBuf` dispose de trois modes de stockage : les charges utiles ne dépassant pas `INLINE_CAP` (23 octets) sont placées dans la valeur elle-même ; les charges statiques empruntent `&'static [u8]` ; les charges plus grandes sont placées dans un bloc partagé. Les blocs partagés ont deux types d'en-tête : le bloc ordinaire place un `RcShared` de 16 octets et la charge dans la même allocation ; l'en-tête détaché `DetachedShared` est alloué séparément et pointe vers un bloc brut de taille exacte. Seul `LocalBuf` implémente `Clone` : les charges en ligne sont copiées octet par octet, les charges statiques sont partagées, et le compteur de référence du bloc partagé est incrémenté de un.

`LocalBuf` implémente `Deref<Target = [u8]>` et `AsRef<[u8]>` ; `LocalBufMut` ajoute en outre `DerefMut` et `AsMut<[u8]>`.

- `INLINE_CAP` : limite supérieure des charges en ligne, constante de 23.
- `new` / `from_static` : une valeur vide n'alloue pas, une charge utile statique n'est pas copiée.
- `copy_from_slice` : copie la charge utile dans une valeur inline ou un bloc partagé normal.
- `from_vec` : une charge utile n'excédant pas `INLINE_CAP` est copiée en inline ; une charge plus volumineuse reprend directement l'allocation pile du `Vec`, sans copie ni réallocation ; un vecteur vide est traité comme une copie normale puis libéré.
- `len` / `is_empty` / `as_slice` : octets visibles.
- `slice` : une charge utile en ligne est copiée en une nouvelle valeur en ligne ; les charges utiles statiques et les blocs partagés sont partagés sans copie, le bloc partagé étant d'abord incrémenté puis le pointeur avancé.
- `split_to` / `split_off` : coupent les octets visibles en deux à la position indiquée ; pour un bloc partagé, seule la référence est incrémentée et le pointeur déplacé ; une charge utile en ligne est copiée sur place.
- `try_into_mut` : ne réussit que lorsque la charge utile est un bloc partagé normal ou un bloc à en-tête détaché avec `ref_cnt == 1` ; les charges inline, statiques, encore possédées par d'autres, ainsi que les blocs en pool sont renvoyées en l'état. Le bloc à en-tête détaché détache l'en-tête simultanément et est restauré en tampon écrivable sans en-tête, à l'adresse de base et à la capacité d'origine. En cas de succès, si `len > 0`, de `ptr` à la fin du bloc est écrivable ; si `len == 0`, le préfixe est directement récupéré.

`IoBuf::into_raw` de `LocalBuf` promeut d'abord une charge utile en ligne non vide vers un bloc partagé, de sorte que déplacer le jeton n'invalide pas l'adresse remise au noyau ; une charge utile en ligne vide renvoie une adresse pendante de longueur nulle. Le jeton `LocalRaw` détient la valeur d'origine dans son intégralité, et `from_raw` la récupère directement.

`LocalBufMut` ne possède pas de chemin inline et n'implémente pas `Clone` : `with_cap` alloue directement un bloc nu sans en-tête de exactement `cap` octets lorsque `cap > 0`, sans aucun en-tête ajouté, si bien qu'une requête de 4 KiB cible exactement la classe de taille de 4 KiB de l'allocateur ; `cap == 0` ne déclenche aucune allocation, tout comme `new`. Le destructeur exclusif libère directement le bloc nu.

- `new` / `with_cap` / `with_shared_cap` : créer une valeur vide, allouer un bloc brut de exactement `cap` octets, ou allouer en une seule fois l'en-tête partagé et la charge, en vue d'un transfert direct par le `freeze` suivant.
- `len` / `cap` / `is_empty` / `remaining_mut` : longueur visible, capacité, test de vacuité et espace inscriptible restant.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len` : lecture/écriture et ajustement de la longueur des octets visibles ; `set_len` est `unsafe`.
- `clear` : masque tous les octets et, lorsqu'il est le seul propriétaire, remet le préfixe libéré en tête de bloc dans la capacité ; le bloc à en-tête détaché détache l'en-tête simultanément et est restauré à l'état sans en-tête.
- `reserve` : n'alloue pas si la capacité restante suffit ; s'il est le seul propriétaire et que le bloc entier est suffisant, déplace le préfixe en tête de bloc et récupère le préfixe ; sinon, alloue un nouveau bloc nu, la capacité étant le maximum de `len + additional`, `GROW_MIN` (64) et le double de l'ancienne capacité, puis copie le préfixe.
- `put_slice` / `put_u8` : garantissent d'abord l'espace, puis ajoutent.
- `split_to_frozen` / `freeze` : fige les premiers `at` octets ou l'intégralité en `LocalBuf` en lecture seule, partageant le même bloc que la valeur mutable avec des plages non chevauchantes ; le bloc sans en-tête se voit ajouter un en-tête détaché lors du premier partage, et `freeze` pour une charge utile ne dépassant pas `INLINE_CAP` bascule en copie inline et libère le bloc nu.

`LocalMutRaw` est le jeton remis au noyau ; `into_raw` de `LocalBufMut` cède son préfixe visible, et `into_raw_mut` cède toute la capacité.

### Taille de page et alignement

`ALIGN_4K` (4096) n'est que l'alignement minimal de l'E/S directe ; il ne correspond pas à la page de base du noyau : la page de base est de 16 Ko sur puce Apple et de 64 Ko sur certains arm64 Linux. La longueur de mappage de `PageArena`, la portée de réclamation de `discard_range` ainsi que les décalages `F_NOCACHE`/écriture directe des backends doivent tous être calculés selon la page de base.

- `page_byte` : page de base du processus courant, résolue par `sysconf(_SC_PAGESIZE)` sur Unix ; avec `feature = "std"`, `OnceLock` met en cache la valeur une seule fois ; en `no_std + alloc`, chaque interrogation est résolue à l'appel, sans `OnceLock` ; sous Windows, Miri et en bare-metal, repli sur `ALIGN_4K`.
- `io_align` : `ALIGN_4K.max(page_byte())`, granularité commune à l'E/S directe et aux transferts sans cache au niveau descripteur.
- `page_round_up` / `page_round_down` : arrondit une longueur au-dessus/en-dessous à des multiples entiers de la page de base ; en cas de débordement dans l'arrondi supérieur, saturation à `usize::MAX`, l'allocation étant tout de même refusée par la vérification de disposition.
- `PageArena` : `try_new` arrondit la capacité au-dessus à des multiples entiers de page de base ; `len` est toujours un multiple entier de la page de base ; `discard_range` ne rétrécit qu'au-dedans vers des multiples entiers de page, une portée inter-pages ne peut endommager des données de sous-pages toujours vivantes.

### Pool de blocs de pages

`SizeClass` est constitué de cinq classes de taille de bloc, et `CLASS_CNT` vaut 5.

- `K1` / `K2` / `K4` / `K16` / `K64` : `block_size` vaut respectivement 1, 2, 4, 16 et 64 Ko.
- `block_per_arena` : 64 blocs par arène pour les trois premières classes, 32 pour `K16` et 16 pour `K64`.
- `arena_byte_len` : taille de bloc multipliée par le nombre de blocs, toujours un multiple entier de 4 Ko.
- `for_size` : la plus petite classe pouvant contenir cette taille ; zéro ou au-delà de 64 Ko renvoie `None`.

`PoolCfg` décrit la politique de récupération ; `new` ne conserve par défaut aucune arène et ne récupère qu'après deux battements d'inactivité consécutifs.

- `with_min_keep_arena` / `min_keep_arena` : nombre minimal d'arènes conservées par classe lorsqu'elle est inactive.
- `with_idle_tick_min` / `idle_tick_min` : nombre de battements d'inactivité consécutifs à partir duquel la récupération est autorisée.

`BufPool` détient cinq zones de blocs-page en mono-noyau, chaque zone étant mappée directement depuis le noyau, l'état des blocs étant compressé dans une carte binaire `u64` : les 64 premières zones de blocs-page ont leurs bits de disponibilité inline sur le seau, les suivantes dans une carte binaire supplémentaire. L'allocation et la restitution sont des chemins chauds inline ; à la restitution, seul le passage d'une zone de blocs-page du plein à disponible écrit un bit de disponibilité, les autres cas ne touchent pas la carte. L'état du seau est placé dans `UnsafeCell` ; chaque opération prend un unique emprunt exclusif dans le même appel puis le termine immédiatement, évitant tout conflit d'emprunt et les vérifications temps réel de `RefCell` ; `handle_cnt` est le premier champ de la structure, partageant la première ligne de cache avec le compteur de `Rc` et les champs chauds du premier seau, le chemin de restitution le lit d'abord avant de décider de toucher l'état de libération.

- `new` / `with_cfg` / `cfg` : créent le pool et lisent ou définissent la politique.
- `alloc` / `alloc_for` : prêtent un bloc de la classe indiquée ou de la plus petite classe pouvant le contenir ; ce dernier renvoie `None` pour zéro et pour une taille excessive.
- `trim_idle_rss` : reçoit une lecture en nanosecondes monotone, estime le niveau haut par moyenne mobile exponentielle pondérée à entiers, délie les zones de blocs de pages inactives ou abandonne sur place les pages résidentes, libère en même temps les en-têtes gelés mis en cache, et renvoie la quantité récupérée.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt` : nombre de blocs actifs par classe ou au total, nombre d'arènes actives par classe ou au total, et nombre d'octets mappés.
- Le clonage n'incrémente que le compteur de handles ; à la libération du dernier handle, une arène totalement inactive est immédiatement démapée, et une arène occupée se libère d'elle-même au retour du dernier bloc.
- `PoolInner` implémente `ReclaimHook` ; `on_reclaim` de `BufPool` redirige vers `trim_idle_rss` ; les critères de `has_reclaim` sont alignés sur la marge d'état stable de `trim_idle_rss` : les blocs de pages conservés en état stable et ayant déjà libéré leurs pages résidentes ne sont pas considérés comme récupérables, la boucle inoccupée peut donc s'endormir à long terme.
- `reclaim_weak` : renvoie un `Weak<dyn ReclaimHook>` lié à l'état partagé du pool. L'accroche vit aussi longtemps que la zone de blocs de pages ; le pilote n'a pas à conserver de `Rc<BufPool>` existant uniquement pour le `Weak` lors de l'enregistrement de l'accroche de réclamation.

`PooledBuf` est un bloc inscriptible prêté ; sa destruction, son gel ou la libération de son jeton rend le bloc à l'arène.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate` : longueur visible, taille de bloc, classe et ajustement de longueur.
- `as_slice` / `as_mut_slice` / `set_len` : octets visibles et ajustement de longueur `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr` : vue non initialisée du bloc entier et adresse du premier octet, non affectée par la troncature de `len` ; les appelants conservant un headroom/tailroom peuvent adresser directement tout décalage lorsque `len` est nul, sans devoir mettre en cache eux-mêmes l'adresse de base. `as_uninit_mut` est une méthode `unsafe`, l'appelant doit garantir que le préfixe visible reste initialisé.
- `open_mut` : étend au besoin la longueur visible jusqu’à `offset + need` et renvoie une tranche mutable, en évitant les remises à zéro redondantes des blocs déjà entièrement initialisés ; la zone finale non écrite n’est complétée par des zéros, au besoin, que si une écriture antérieure via une vue non initialisée a compromis la sémantique du bloc entier.
- `freeze` : gèle les octets visibles dans un `LocalBuf` et remplace l'en-tête par un en-tête de bloc doté d'un rappel de libération personnalisé ; l'en-tête est extrait du cache du pool, restitué et remis en cache lors de la destruction de la dernière vue, le gel et la libération en état stable n'entraînent aucune allocation. Même si toutes les poignées du pool sont libérées, les blocs sont restitués à la bonne zone de pages ; les valeurs nulles sont rendues directement.
- Implémente `IoBuf`, `IoBufMut` et `SetLen` ; le jeton `PooledRaw` détient le bloc entier.

### Combinateurs

`ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` et `WriteAtRentExt` sont implémentés automatiquement pour tous les flux correspondants, renvoient un `impl Future` natif et n'effectuent aucun boxing.

- `read_exact` : remplit `0..buf_cap()` ; le premier passage remet directement le tampon au flux, sans encapsulation dans `Slice`, et renvoie une fois plein ; seuls une lecture partielle ou `Interrupted` font entrer dans la boucle de reprise ; une capacité nulle réussit directement, une capacité dépassant `u32::MAX` est refusée avant remise ; une fin prématurée de la source signale `UnexpectedEof`, un rétrécissement du tampon par le flux signale `InvalidData`。
- `write_all` : écrit tout le préfixe initialisé ; le premier passage remet également le tampon directement et renvoie une fois entièrement écrit ; si le destinataire n'accepte aucun octet, signale `WriteZero`。
- `write_vec_all` : écrit l'intégralité du vecteur selon `total_len` ; après une écriture partielle, un curseur interne masque les octets déjà acceptés et la itération suivante reprend au bon emplacement ; renvoie `(résultat, nombre d'octets acceptés, vecteur d'origine)`, en cas d'échec fournit également le préfixe écrit, laissant l'appelant déterminer si une rejeu intégral est possible.
- `write_pair_all` : soumet deux segments de tampon en une seule opération via `IoPair` ; si la couche de transport n'accepte aucun octet et rejette les écritures dispersées-rassemblées par `Unsupported`, bascule automatiquement en deux `write_all` séquentiels et rend les deux tampons en l'état.
- `read_exact_at` : lit en positionnement continu à partir de `off` via `&self`, le décalage avançant au rythme de la progression ; si l'addition des décalages dépasse `u64`, renvoie `BufError::OffsetOverflow`.
- `write_all_at` : écrit tout le préfixe initialisé en se positionnant via `&self`, ce qui autorise des écritures concurrentes sur des segments disjoints d'un même handle.

En cas d'erreur, chaque méthode renvoie le tampon avec l'erreur.

### Copie gérée

`copy_managed` et `copy_managed_pooled` écrivent dans le côté écriture chaque fenêtre prêtée par le lecteur géré ; la fenêtre est d'abord copiée dans un tampon temporaire, puis retirée via `consume`, et seulement ensuite soumise à l'écriture, si bien que l'écriture n'emprunte pas le tampon circulaire du lecteur.

- Les deux partagent la même boucle : on réacquiert le tampon intermédiaire seulement si sa capacité est insuffisante pour la fenêtre courante, sinon on le réutilise ; la fenêtre est d'abord copiée brutalement dans le tampon intermédiaire avec `set_len`, puis retirée par `consume`.
- `copy_managed` : la première itération alloue un tampon intermédiaire `LocalBufMut` sans en-tête de 64 Ko fixes.
- `copy_managed_pooled` : au premier tour, prend dans le pool le plus petit bloc pouvant contenir la taille de la fenêtre ; si la fenêtre grandit, monte au plus jusqu'à `K64`, et au-delà de toutes les classes renvoie `InvalidInput` ; le bloc temporaire provient du pool et est directement restitué en cas d'échec ou d'annulation.
- Les deux renvoient le nombre total d'octets acceptés par le côté écriture ; un débordement de `u64` renvoie `InvalidData`.

La seule différence entre les deux réside dans la source du tampon temporaire : le premier crée son propre bloc de tas, le second réutilise un bloc du pool.

### Caractéristiques et portages de compilation

`std` est activé par défaut ; une fois désactivé, compilation en `#![no_std]` + `alloc`, utilisable sur des cibles sans système d'exploitation telles que `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]` : le comportement de l'hôte reste inchangé.
- `std` : n'ajoute que la conversion vers `std::io::Error`, ainsi que le re-maillage de `hio_trait/std` et `thiserror/std`.
- La dépendance `libc` sur Unix a ses caractéristiques par défaut désactivées, ce qui rend le build `#![no_std]` avec `--no-default-features` utilisable.

Sans `std`, `BufError` reste convertible en `hio_trait::IoError` ; seule la conversion en `std::io::Error` est sous porte. Sur cible bare-metal, l'allocation de blocs de pages passe par `alloc_zeroed` de l'allocationnaire global, la libération par `dealloc`, et `discard_chunk` renvoie `false`.

### Erreurs

`BufError` comporte trois variantes : `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` et `OffsetOverflow { off, delta }`. Avec `std` activé, la conversion en `io::Error` mappe uniformément vers `InvalidInput` ; quelle que soit la combinaison de caractéristiques, la conversion en `hio_trait::IoError` reste disponible.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
