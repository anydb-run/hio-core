[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hio-ajonaikaisen matalan muistinkäytön peruskerros tarjoaa yksiytimiselle tapahtumasilmukalle kolme rakenneosaa: intrusiivisen odotusketjun, sivutetusti hallitut InFlight-paikat ja taulukon, joka välimuistittaa deskriptorien valmiustilan.

Valmistumispohjaiset järjestelmäkutsut pitävät puskurit ja alustarakenteet hallussaan paluuseen asti, mutta tehtävä voi tulla perutuksi ensin; aikatauluttajan on myös purettava herättäjät FIFO-järjestyksessä ja jätettävä käyttäjän puolelle reunatapahtumat, jotka ydin raportoi vain kerran. Kaikki kolme rakenneosaa kuuluvat vain yhdelle ytimelle, eikä niitä jaeta säikeiden välillä.

## Keskeiset ominaisuudet

- Intrusiivinen odotusketju: `LinkNode` vie 16 tavua ja paikannetaan edestä- ja takaaosoittimilla sekä kiinteällä siirtymällä; lista ei omista alkioita. `DrainGuard` toteuttaa sentinelillä uudelleen sisääntuloturvallisen FIFO-tyhjennyksen; takaisinkutsut voivat jatkaa jonoon lisäämistä sentinelin jälkeen.
- InFlight-paikat: `InFlightSlot` on täsmälleen 64 tavua, `SlotCtx` sijaitsee siirtymässä 0, ja alustan overlay-rakenne voi antaa paikan osoitteen suoraan ytimelle.
- Orpo payload: peruutuksen yhteydessä payload, jonka koko on enintään 24 tavua ja alignointi enintään 8 tavua, tallennetaan inline; muut payloadit boxataan. Molemmat vapautetaan vasta, kun valmistuminen saapuu, ja destruktorointi jää omistajaytimelle.
- Sivutettu slab: kukin sivu on 4 kt ja sisältää 64 paikkaa; kaksitasoinen `u64`-bittikartta löytää kummallakin tasolla yhdellä `trailing_zeros`-kutsulla vapaan sivun ja vapaan paikan.
- Mukautuva takaisinotto: `PagedSlab::reclaim_idle` arvioi aktiivisten paikkojen määrän kokonaisluku-EWMA:lla ja vapauttaa vain sivut, joiden maski on kokonaan täynnä.
- ABA-suojaus: kierrätetyn sivun suurin sukupolvinumero nostaa monotonista `gen_floor`-arvoa; uudet sivut alkavat korkeammasta sukupolvesta, eikä myöhässä saapuva valmistuminen osu uudelleenkäytettyyn paikkaan.
- Valmiusvälimuisti: `ReadySlot` on enintään 48 tavua ja tallentaa `ReadyMask`-arvon, luettavien tavujen määrän sekä luku- ja kirjoituspuolten herättäjät; segmentin takaisinotto edellyttää samoin, että kaikki paikat ovat vapaita.
- Yhden vertailun elävyystarkistus: paikka sijoittaa sukupolven sellaisenaan 64-bittisen sanan alimpiin 32 bittiin ja jättää ylimmän bitin vapaaksi merkiksi; `GEN_MAX`-arvon ylittävät avaimet hylätään ensin, ja yksi vertailu riittää elävyyden toteamiseen. Vapaat paikat, käytöstä poistetut paikat ja tyhjät hakemistomerkinnät eivät täsmää mihinkään avaimeen, joten myöhässä saapuvat tapahtumat ja väärennetyt avaimet eivät pääse sisään.
- Viimeisimmän paikan välimuisti: viimeksi luovutettu tai vapautettu paikka osoitteen ja avaimen kanssa jää taulukkoon; sen rekisteröinti ja rekisteristä poisto eivät lue hakemistoa eivätkä kosketa bittikarttaa. Yhteyttä sulkiessa osutaan täsmälleen sille välimuistiriville, joka esilämmitettiin yhteyttä vastaanotettaessa.
- Ei ulkoisia riippuvuuksia: käytetään vain standardikirjastoa ja `hio_trait`-kirjaston layout-väitteitä; lukkoja, atomeja tai ytimien välisiä jaettuja tyyppejä ei oteta käyttöön.
- Käännösaikainen layout: keskeisten rakenteiden tavukoko ja alignointi kiinnitetään `assert_size!`- ja `assert_align!`-makroilla.

## Tiedostorakenne

- `src/lib.rs`: moduulien vienti; julkiset tyypit tuodaan aina crate-juuresta.
- `src/list.rs`: `LinkNode`, `IntrusiveList` ja `DrainGuard`.
- `src/slot.rs`: 64 tavun `InFlightSlot`, sukupolviavain ja orpojen payloadien konteksti.
- `src/paged.rs`: 4 kt:n sivut, kaksitasoinen bittikartta ja sivutason takaisinotto.
- `src/ready.rs`: enintään 48 tavun valmiuspaikat, segmenttihakemisto ja valmiusvälimuisti.
- `examples/slab_basic.rs`: täydellinen ajettava esimerkki.

## Käyttö ja rajapinta

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

Täydellinen esimerkki löytyy täältä: [examples/slab_basic.rs](../../examples/slab_basic.rs).

## Rajapinta

### Intrusiivinen lista

`LinkTarget` ilmaisee upotetun `LinkNode`-solmun tavusiirtymän `NODE_OFFSET`; kun arvo on lisätty listaan, sen osoitteen on pysyttävä kiinteänä — esimerkki toteuttaa tämän `Box`-laatikolla ja pinnauksella.

`IntrusiveList<T>` ei omista alkioita, vaan muokkaa vain solmujen osoittimia.

- `new` / `is_empty`: tyhjän listan luonti ja tyhjyyden tarkistus.
- `push_back` / `push_front`: lisääminen loppuun tai alkuun; kutsuja varmistaa, että kohteen osoite pysyy kiinteänä eikä kohde ole jo ketjutettu toiseen listaan.
- `peek_front` / `peek_back`: ensimmäisen tai viimeisen kohteen lukeminen irrottamatta sitä ketjusta.
- `pop_front` / `pop_back`: irrottaa kohteen ketjusta ja palauttaa sen.
- `remove`: irrottaa annetun kohteen vakioajassa; palauttaa `false`, jos kohde ei ole ketjussa.
- `detach_all`: ottaa koko ketjun talteen vakioajassa ja tyhjentää alkuperäisen ketjun.
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`: sentinel merkitsee ketjun lopussa tämän tyhjennyskierroksen rajan, ja vain sentineliä edeltävät alkiot poistetaan.

`DrainGuard::new` kiinnittää sentinelin ketjun loppuun, ja `pop_next` palauttaa sen edellä olevat alkiot yksi kerrallaan; vartijan destruktori poistaa sentinelin. Tyhjennyksen aikana takaisinkutsut voivat tehdä vain `push_back`- tai `remove`-kutsuja; uudet alkiot päätyvät sentinelin jälkeen eivätkä pidennä tätä kierrosta.

### InFlight-paikat

`SlotState`-tilat ovat `Free`, `Submitted`, `Waiting`, `PendingNotif`, `Completed`, `Orphan` ja `OrphanNotif`.

`InFlightSlot` on kiinteästi 64 tavua, ja tila ja orpo-merkintä on pakattu samaan tavuun.

- `new`: luo vapaan paikan annetulla sukupolvinumerolla.
- `arm`: paikka siirtyy vapaasta tilasta `Submitted`-tilaan ja tallentaa toimintotyypin sekä apumerkinnän.
- `register_waker` / `complete` / `complete_notif`: herättäjän rekisteröinti ja valmistumisen soveltaminen; kaksivaiheinen toiminto siirtyy ensin `PendingNotif`-tilaan ja herättää vasta, kun toinen vaihe valmistuu.
- `take_result`: ottaa valmistumisen jälkeen tulokoodin ja valmistumismerkin.
- `abandon`: kun tehtävä hylätään, payload siirretään; payload, jonka koko on enintään 24 tavua ja alignointi enintään 8 tavua, tallennetaan inline, muut boxataan. Destruktorointi tapahtuu vasta, kun valmistuminen saapuu; `true` tarkoittaa, että paikka voidaan vapauttaa heti.
- `abandon_keep_ctx`: kun ydin pitää yhä kontekstin overlay-rakennetta hallussaan, vain tila muutetaan eikä payloadia kirjoiteta.
- `reset_free`: tyhjentää paikan ja kasvattaa sukupolvinumeroa; sukupolven loppuessa ilmoitetaan, ettei paikkaa voi käyttää uudelleen.
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`: lukee tilan, merkinnät ja sukupolvinumeron.
- `ctx_raw_ptr` / `raw_ctx_ptr`: hakee kontekstin raa'an osoitteen; `gen_raw` / `is_free_raw` lukevat sukupolven ja vapaan tilan muodostamatta viitettä.

`SlotCtx` on 32 tavun union, ja sen siirtymä 0 on sama kuin paikan osoite.

- `empty` / `is_inline`: luo tyhjän kontekstin ja arvioi, voiko payloadin tallentaa inline.
- `raw_ptr`: alustalle annettava raaka 32 tavun näkymä.
- `store_orphan` / `drop_orphan`: kirjoittaa orpo-payloadin ja asentaa destruktorin tai vapauttaa sen omistajaytimellä.

`SlotKey` koostuu kentistä `idx` ja `r#gen`; `encode` / `decode` muuntaa 64-bittisen sanan ja avaimen välillä. `CompleteAction`-variantit ovat `None`, `Wake` ja `ReleaseSlot`.

### Sivutettu slab

`PagedSlab` hallitsee 64:ää InFlight-paikkaa 4 kt:n sivuilla; `SLOT_PER_PAGE` on paikkojen määrä sivua kohden, ja `Page` on sivun layout-tyyppi, jolle käännösaikaisesti varmistetaan 4096 tavun koko ja 4096 tavun alignointi.

- `new` / `with_min_keep_page`: luo taulun ja asettaa vähintään säilytettävien sivujen määrän.
- `alloc` / `free`: varaa paikka, joka on jo ladattu, ja palauttaa avaimen, tai vapauttaa avaimen perusteella; sukupolvensa loppuun käyttänyt paikka poistetaan käytöstä eikä palaa enää vapaaseen bittikarttaan.
- `get_ptr_checked` / `get_checked` / `get_checked_mut`: hakee avaimella raa'an osoittimen, jaetun näkymän tai yksinomaisen näkymän; vanhentunut avain palauttaa `None`.
- `reclaim_idle`: vastaanottaa monotonisen nanosekuntikellon, vapauttaa EWMA-tavoitteen mukaisesti täysin vapaat sivut ja palauttaa sivujen määrän.
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`: aktiivisten paikkojen määrä, aktiivisten sivujen määrä, varatut tavut ja uusien sivujen sukupolven alkuarvo.

### Valmiustaulu

`ReadyTable` tallentaa deskriptorien tilan 64 paikan segmentteihin; `READY_PER_SEG` on paikkojen määrä segmenttiä kohden.

- `new` / `with_min_keep_seg`: luo taulun ja asettaa vähintään säilytettävien segmenttien määrän.
- `register` / `unregister`: rekisteröi deskriptori ja palauttaa `ReadyKey`-avaimen, tai poistaa rekisteröinnin avaimen perusteella ja kasvattaa sukupolvinumeroa; viimeksi vapautettu paikka jaetaan ensisijaisesti, muuten valitaan alin vapaa paikka.
- `mark_ready`: yhdistää valmiusbitit ja luettavien tavujen vihjeen ja palauttaa luku- ja kirjoituspuolilla herätetyt herättäjät.
- `take_rd_hint` / `peek_rd_hint`: ottaa tai lukee luettavien tavujen vihjeen; vanhentunut avain palauttaa `None`.
- `poll_read` / `poll_write`: palauttaa välimuistitetun maskin, jos tila on jo valmis, muuten rekisteröi nykyisen herättäjän ja palauttaa `Pending`; vanhentunut avain palauttaa `Ready(None)`.
- `clear_ready`: poistaa annetun valmiusbitin; kun luettava bitti tyhjennetään, myös tavuvihje hylätään.
- `reclaim_idle`: vapauttaa täysin vapaat segmentit ja palauttaa segmenttien määrän; segmentit, joissa on käytöstä poistettuja paikkoja, säilytetään.
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`: raaka osoitin ja aktiivisuustilastot.

`ReadyMask` on suljettu 4 bitin joukko (tallennetaan `u8`-tyyppinä); `EMPTY`, `READ`, `WRITE`, `EOF` ja `ERR` ovat kiinteitä bittejä. `from_raw` hylkää tuntemattomat bitit, ja `raw`, `is_empty`, `has`, `has_any`, `union` sekä `without` tarjoavat bittioperaatiot; lisäksi on toteutettu `BitOr`, `BitOrAssign` ja `BitAnd`.

`ReadyKey` koostuu kentistä `idx` ja `r#gen`; `encode` / `decode` muuntaa 64-bittisen sanan ja avaimen välillä. Sukupolvi ei ylitä arvoa `GEN_MAX` (2³¹ − 1); katon saavuttaneet paikat poistuvat käytöstä eikä niitä enää jaeta. `ReadySlot` tarjoaa metodit `new`, `r#gen`, `rd_hint` ja `ready_mask`.
