# hio_buf

Βασικό στρώμα buffer του hio runtime: παρέχει ευθυγραμμισμένη αποθήκευση, συμπαγείς προβολές, μη-ατομικούς τοπικούς owners, pool σελιδοευθυγραμμισμένων μπλοκ σελίδας και συνδυαστές read/write χωρίς boxing, για μονοπύκληρο event loop.

Στις ολοκληρωτικές κλήσεις read/write, ενώ ο πυρήνας κατέχει το buffer, στο user space δεν επιτρέπεται να απομείνει αποκλειστικός δείκτης· κατά την επιστροφή, το buffer πρέπει να παραδοθεί αμετάβλητο. Το `hio_buf` κωδικοποιεί αυτούς τους περιορισμούς σε τύπους: η διεύθυνση παραμένει σταθερή καθ' όλη τη διάρκεια ζωής, η ιδιοκτησία παραδίδεται ολόκληρη και ξαναδημιουργείται, και ούτε αποτυχία ούτε ακύρωση δεν διαρρέουν alloc.

## Αξιολόγηση Απόδοσης

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Η παράδοση δεν αφήνει ψευδώνυμα: το token κρατά ολόκληρο τον ιδιοκτήτη του μπλοκ, και κατά τη χρήση από τον πυρήνα δεν υπάρχουν αιωρούμενες αναφορές.
- Σταθερή διεύθυνση: το inline φορτίο προάγεται σε κοινόχρηστο μπλοκ πριν παραδοθεί στον πυρήνα· η μετακίνηση του token δεν ακυρώνει τον δείκτη.
- Συμπαγής προβολή: οι μετατοπίσεις αποθηκεύονται ως `u32`, και οι επαναλαμβανόμενοι τεμαχισμοί δεν δεσμεύουν ξανά μνήμη.
- Μη ατομική καταμέτρηση: σε έναν μόνο πυρήνα CPU ο αριθμός ιδιοκτητών διατηρείται με συνηθισμένους ακέραιους, παρακάμπτοντας ατομικές εντολές.
- Συμπαγής μεταβλητός owner: το `LocalBufMut` χρησιμοποιεί `Backing` με tag για να συμπαρέσει «raw alloc» και «shared header» σε 32 byte, ώστε η frontend reclaim να μην χρειάζεται πλέον ξεχωριστό πεδίο βασικής διεύθυνσης.
- Μία alloc, άκαμπτο freeze: το `LocalBufMut::with_shared_cap` διαμορφώνει header και payload σε μία alloc, και το `freeze` μεταφέρει απλώς το ήδη υπάρχον header, εξοικονομώντας τη δεύτερη alloc.
- Στατιστικά ενεργών μπλοκ: το `BufPool::total_live_block_cnt` αθροίζει τα χρησιμοποιούμενα μπλοκ σε πέντε κλάσεις μεγέθους.
- Zero-copy pool: το πάγωμα μεταβιβάζει μόνο την ιδιοκτησία, τα μπλοκ επιστρέφονται όταν απελευθερωθεί η τελευταία προβολή, οι κεφαλίδες αποθηκεύονται και επαναχρησιμοποιούνται στον pool, σε σταθερή κατάσταση το πάγωμα δεν κατανοεί.
- Συμπαγείς pool handles: τα `PooledBuf` και `ManagedBuf` καταλαμβάνουν σταθερά 24 bytes, το μήκος, η τάξη και το σήμα θήκης συμπιέζονται σε ένα `u32`.
- Ανάκτηση ελεύθερου χώρου: ανάλογα με το ενεργό υψηλό σημείο αποφασίζεται αν θα γίνει unmap ή αν θα απορριφθούν επί τόπου οι σελίδες που παραμένουν στη μνήμη.
- Ενοποιημένο μέγεθος σελίδας: το `page_byte` διαβάζει το βασικό μέγεθος σελίδας της διεργασίας, το `io_align` παίρνει το μέγιστο του βασικού μεγέθους σελίδας και του `ALIGN_4K`, τα `page_round_up` / `page_round_down` εξυπηρετούν την αποτύπωση σελιδομπλοκ και τα spans reclaim· σελίδες 16 KiB στο Apple Silicon δεν αντιμετωπίζονται ως 4 KiB.
- Σε αποτυχία το buffer δεν χάνεται: ο συνδυαστής επιστρέφει το σφάλμα μαζί με το buffer.
- Προεπιλεγμένο `no_std` + `alloc`: μεταγράφεται και σε targets χωρίς λειτουργικό, το `std` προσθέτει απλώς μετατροπές σφαλμάτων της standard library.

## Διάταξη αρχείων

- `src/lib.rs`: εξαγωγές μονάδων· όλοι οι δημόσιοι τύποι εισάγονται από τη ρίζα του crate.
- `src/error.rs`: το `BufError` και η μετατροπή σε `io::Error`.
- `src/sys.rs`: ιδιωτικές syscalls και cache μεγέθους σελίδας, υποδείξεις huge pages, αποτύπωση και απελευθέρωση σελιδομπλοκ, απόρριψη resident σελίδας.
- `src/raw.rs`: `IoPair`.
- `src/aligned.rs`: `ALIGN_4K` και `AlignedBuf`.
- `src/slice.rs`: `Slice` και τα χαρακτηριστικά επέκτασης τεμαχισμού για τις δύο πλευρές ανάγνωσης/εγγραφής `IoBufExt`, `IoBufMutExt`.
- `src/local/`: `LocalBuf`, `LocalBufMut` και τα τοκέν `LocalRaw`, `LocalMutRaw`.
- `src/pool/`: `BufPool`, `PoolCfg`, `PooledBuf`, `PooledRaw`, `SizeClass` και `CLASS_CNT`.
- `src/managed.rs`: `ManagedBufPool` και `ManagedBuf`, για επαναχρησιμοποίηση managed receive buffers σε network backends· το `new` ανιχνεύει το `buf_len` σε κλάση μεγέθους κατά τη δημιουργία και το αποθηκεύει σε cache, το `acquire` δανείζει απευθείας μπλοκ από αυτήν την κλάση· όταν υπερβαίνει το μέγιστο tier, αναφέρει unsupported.
- `src/comb.rs`: τέσσερα χαρακτηριστικά συνδυαστών, καθώς και `copy_managed` και `copy_managed_pooled`.
- `examples/buf_basic.rs`: πλήρες εκτελέσιμο παράδειγμα.

## Χρήση και διεπαφή

```rust
//! Οδηγός μέσω του `hio_buf` – τα βασικά: ευθυγραμμισμένη αποθήκευση και συμπαγείς προβολές, μη-ατομικοί τοπικοί owners,
//! σελιδοευθυγραμμισμένο pool σελιδομπλοκ, και loan-style stream combinator,
//! όλα οπώνονται από έναν απλό single-file executor πάνω σε fragmented mock transport.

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

/// Οδηγεί το `fut` μέχρι ολοκλήρωσης στην τρέχουσα thread.
///
/// Κάθε mock transport πιο κάτω τελειώνει χωρίς να περιμένει wakeup· ένας busy loop αρκεί.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: μία `read` παρέχει το πολύ `frag` byte.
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
    // SAFETY: Η παρακάτω αντιγραφή αρχικοποιεί ακριβώς το `0..take` και ο `set_len` δημοσιεύει το ίδιο εύρος.
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: από το `pos` στο payload υπάρχουν `take` διαβασίμα byte,
    // το προορισμού buffer έχει `buf_cap()` γραψίμα byte.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: το παραπάνω copy αρχικοποίησε ακριβώς τα πρώτα `take` byte.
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

/// Fragmented sink: μία `write` δέχεται το πολύ `frag` byte.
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
      // SAFETY: μετά από split, κάθε owned buffer αντιστοιχεί σε ένα έγκυρο entry,
      // το `take` πέφτει εντός του αναγνώσιμου interval.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: το `raw` είναι το μοναδικό token που δεν αποκαταστάθηκε σε αυτήν την κλήση.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: το `fill_buf` δανείζει window έως `frag` byte.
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
  // Ευθυγραμμισμένη αποθήκευση και συμπαγείς προβολές. Το `slice_mut` ανοίγει writable window,
  // το `read_exact` το γεμίζει, το `into_inner` επιστρέφει τον owner, και το `slice`
  // διαβάζει το αρχικοποιημένο πρόθεμα χωρίς δεύτερη alloc.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Δύο owned buffers συνδέονται σε ένα scatter-gather vector για μία κλήση.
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

  // Τοπικός owner. Το frozen πρόθεμα και το frozen όψιμο μοιράζονται την ίδια alloc,
  // τα slices δεν παράγουν copy, και το μπλοκ παραλαμβάνεται όταν γίνει μοναδικός owner.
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

  // Pool σελιδομπλοκ. Πάρε το ελάχιστο αρμόδιο tier, γεμίστε με fragmented reads και freeze χωρίς copy·
  // κατά την αποσυστροφή του frozen view, το μπλοκ επιστρέφει, και τα idle σελιδομπλοκ unmapped στην επόμενη trim.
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

  // Loan-style combinator. Το `read_exact` γεμίζει το fragmented source, το `write_all` αδειάζει το fragmented sink,
  // το `copy_managed_pooled` αφήνει το window του managed reader να διασχίσει το ίδιο pooled μπλοκ.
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

Για πλήρες εκτελέσιμο demo, δείτε [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs).

## Διεπαφή

### Ευθυγραμμισμένη αποθήκευση

Η αρχική διεύθυνση του `AlignedBuf` είναι ευθυγραμμισμένη με `ALIGN_4K` (4096 bytes), η δομή καταλαμβάνει 24 bytes και χρησιμοποιείται για άμεση ανάγνωση/εγγραφή· κατέχει αποκλειστικά ολόκληρη τη δέσμευση, μπορεί να μετακινηθεί μεταξύ νημάτων, αλλά δεν μοιράζεται εγγράψιμα bytes.

- `try_with_cap` / `with_cap`: δεσμεύει `cap` bytes, με ορατό μήκος μηδέν· όταν η διάταξη δεν μπορεί να αναπαρασταθεί, το πρώτο επιστρέφει `BufError::CapOverflow`, ενώ το δεύτερο πανικοβάλλεται απευθείας.
- `with_zeroed`: δεσμεύει `cap` bytes και τα αρχικοποιεί σε μηδέν· το ορατό μήκος ισούται με τη χωρητικότητα.
- `from_slice`: δεσμεύει και αντιγράφει το `src`· το ορατό μήκος ισούται με το μήκος του slice.
- `cap` / `len` / `is_empty`: χωρητικότητα, ορατό μήκος και έλεγχος κενού.
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`: διεύθυνση πρώτου byte και ορατό πρόθεμα.
- `clear` / `truncate` / `set_len`: αποκρύπτουν όλα τα bytes, περικόπτουν, προσαρμόζουν το ορατό μήκος· το `set_len` είναι `unsafe`, ο καλών πρέπει να διασφαλίζει ότι το νέο μήκος δεν υπερβαίνει τη χωρητικότητα.

Η κενή τιμή χρησιμοποιεί έναν αιωρούμενο δείκτη με διεύθυνση `ALIGN_4K`, και ένα slice μηδενικού μήκους παραμένει νόμιμο· τα `Deref`, `AsRef` και `AsMut` δείχνουν όλα στο ορατό πρόθεμα. Το token `IoBuf` είναι διεύθυνση, χωρητικότητα και μήκος· το `IoBufMut` παραδίδει επιπλέον ολόκληρη τη χωρητικότητα στον πυρήνα.

### Συμπαγής προβολή

Το `Slice<B>` αποθηκεύει `start..end` πάνω από το υποκείμενο buffer· οι δύο offsets συμπιέζονται σε `u32`· το `Slice<Vec<u8>>` είναι ακριβώς 32 byte σε 64-bit target και 20 byte σε 32-bit target· επανα-dicing δεν alloc-άρει.

- `Slice::new` / `new_mut`: ελέγχουν το εύρος αντίστοιχα ως προς το αρχικοποιημένο πρόθεμα και την εγγράψιμη χωρητικότητα· εκτός ορίων επιστρέφουν `BufError::SliceOutOfBound`, και αν η μετατόπιση τέλους δεν χωρά σε `u32` επιστρέφουν `CapOverflow`.
- `into_inner` / `as_inner` / `as_inner_mut`: ανακτούν ή δανείζονται τον ιδιοκτήτη· τα δύο τελευταία βγαίνουν από την προβολή.
- `start` / `end` / `range`: απόλυτες μετατοπίσεις της προβολής μέσα στο υποκείμενο buffer.
- `flatten`: συνδυάζει δύο επίπεδα προβολής σε ένα· τα offsets είναι σε σχέση με το εξωτερικό buffer.
- `IoBufExt::try_slice` / `slice`: κόβουν μια προβολή για κάθε buffer μόνο για ανάγνωση· το `slice` πανικοβάλλεται όταν βγαίνει εκτός ορίων.
- `IoBufMutExt::try_slice_mut` / `slice_mut`: κόβουν μια εγγράψιμη προβολή για κάθε εγγράψιμο buffer.

Το `Slice` υλοποιεί `IoBuf`, `IoBufMut` και `SetLen`: κατά την αποδόμηση μετατοπίζει τη διεύθυνση του υποκείμενου buffer στην αρχή της προβολής, το token κρατά ολόκληρη τη δέσμευση, και κατά την επανασύνθεση ξαναχτίζει την ίδια προβολή από το token.

### Διάνυσμα δύο τμημάτων

Το `IoPair<A, B>` είναι μια δυάδα δύο buffers, με δημόσια πεδία· μία κλήση αρκεί για να υποβληθούν και τα δύο τμήματα.

- `new` / `into_inner`: τυλίγει και ανακτά τους δύο ιδιοκτήτες.
- `IoVecBuf`: το `vec_len` είναι πάντα 2, το `total_len` είναι το άθροισμα των δύο αρχικοποιημένων μηκών, και το `into_raw_vec` γράφει το πολύ δύο καταχωρήσεις.
- `IoVecBufMut`: το `total_cap` είναι το άθροισμα των δύο χωρητικοτήτων, το `into_raw_mut_vec` γράφει το πολύ δύο εγγράψιμες καταχωρήσεις, και το `set_vec_len` γεμίζει πρώτα το πρώτο τμήμα και μετά δεσμεύει το δεύτερο.

Αφού αποδομηθεί ο πρώτος buffer, ένας guard κρατά πρώτα το token· αν η αποδόμηση του δεύτερου πανικοβάλλει, ο guard επαναφέρει τον πρώτο, χωρίς διαρροή ούτε διπλή απελευθέρωση.

### Τοπικός ιδιοκτήτης

Τα `LocalBuf` και `LocalBufMut` ανήκουν μόνο σε έναν πυρήνα CPU· η μέτρηση αναφορών βρίσκεται σε `Cell<u32>` και ο τύπος σημειώνεται ως ούτε `Send` ούτε `Sync`.

Το `LocalBuf` διαθέτει τρεις τρόπους αποθήκευσης: τα ωφέλιμα φορτία που δεν υπερβαίνουν το `INLINE_CAP` (23 byte) τοποθετούνται εντός της τιμής, τα στατικά ωφέλιμα φορτία δανείζονται ένα `&'static [u8]` και τα μεγαλύτερα ωφέλιμα φορτία τοποθετούνται σε ένα κοινόχρηστο μπλοκ. Τα κοινόχρηστα μπλοκ έχουν δύο είδη κεφαλίδων: στα συνήθη μπλοκ, η `RcShared` των 16 byte και το ωφέλιμο φορτίο τοποθετούνται στην ίδια εκχώρηση μνήμης, ενώ η ξεχωριστή κεφαλίδα `DetachedShared` εκχωρείται ανεξάρτητα και δείχνει σε ένα ακατέργαστο μπλοκ ακριβούς μεγέθους. Μόνο το `LocalBuf` υλοποιεί το `Clone`: το ενσωματωμένο ωφέλιμο φορτίο αντιγράφεται byte προς byte, το στατικό ωφέλιμο φορτίο μοιράζεται και ο μετρητής αναφορών του κοινόχρηστου μπλοκ αυξάνεται κατά ένα.

Το `LocalBuf` υλοποιεί τα `Deref<Target = [u8]>` και `AsRef<[u8]>`, ενώ το `LocalBufMut` υλοποιεί επιπλέον τα `DerefMut` και `AsMut<[u8]>`.

- `INLINE_CAP`: το ανώτατο όριο του ενσωματωμένου ωφέλιμου φορτίου, με σταθερή τιμή 23.
- `new` / `from_static`: κενές τιμές δεν δεσμεύουν· στατικά φορτία δεν αντιγράφονται.
- `copy_from_slice`: αντιγράφει το φορτίο σε ενσωματωμένη τιμή ή συνηθισμένο κοινό μπλοκ.
- `from_vec`: φορτίο που δεν υπερβαίνει το `INLINE_CAP` αντιγράφεται inline· μεγαλύτερο φορτίο αναλαμβάνει απευθείας την 할όγηση στη στοίβα του `Vec`, χωρίς αντιγραφή ούτε επανα할όγηση· το άδειο διάνυσμα επεξεργάζεται ως συνηθισμένη αντιγραφή και αυτοαπελευθερώνεται.
- `len` / `is_empty` / `as_slice`: ορατά bytes.
- `slice`: τα inline φορτία αντιγράφονται σε νέα inline τιμή· τα στατικά και τα κοινόχρηστα μπλοκ μοιράζονται με μηδενική αντιγραφή, και για κοινόχρηστο μπλοκ πρώτα αυξάνεται ο μετρητής κατά ένα και μετά προωθείται ο δείκτης.
- `split_to` / `split_off`: χωρίζουν τα ορατά bytes σε δύο στο καθορισμένο σημείο· για κοινόχρηστο μπλοκ απλώς αυξάνουν την αναφορά και μετακινούν τον δείκτη, ενώ τα inline φορτία αντιγράφονται επί τόπου.
- `try_into_mut`: επιτυχάνει μόνο όταν το φορτίο είναι συνηθισμένο κοινό μπλοκ ή μπλοκ αποκομμένου κεφαλιού με `ref_cnt == 1`· inline, στατικό, που έχει ακόμα άλλους ιδιοκτήτες, και μπλοκ από pool επιστρέφονται ως έχουν. Στα μπλοκ αποκομμένου κεφαλιού, το κεφάλι αποκόπτεται ταυτόχρονα, αποκαθιστώντας γυμνό γραφίμενο buffer με την αρχική βάση και χωρητικότητα. Με επιτυχία, για `len > 0` όλο το διάστημα από `ptr` μέχρι το τέλος του μπλοκ είναι γραφίμενο, για `len == 0` το αρχικό τμήμα αποδεσμεύεται απευθείας.

Το `IoBuf::into_raw` του `LocalBuf` προάγει πρώτα τα μη κενά inline φορτία σε κοινόχρηστο μπλοκ, ώστε η μετακίνηση του token να μην ακυρώνει τη διεύθυνση που παραδόθηκε στον πυρήνα· τα κενά inline επιστρέφουν αιωρούμενη διεύθυνση μηδενικού μήκους. Το token `LocalRaw` κρατά ολόκληρη την αρχική τιμή, και το `from_raw` την ανακτά απευθείας.

`LocalBufMut` δεν έχει inline path και δεν υλοποιεί `Clone`: το `with_cap` εκχωρεί απευθείας γυμνό μπλοκ ακριβώς `cap` bytes χωρίς κεφάλι όταν `cap > 0`, χωρίς κανένα κεφάλι, οπότε ένα αίτημα 4 KiB ταιριάζει ακριβώς στην κλάσα μεγέθους 4 KiB του allocators· το `cap == 0` δεν εκχωρεί, όπως και το `new`. Ο αποκλειστικός destructor απελευθερώνει το γυμνό μπλοκ απευθείας.

- `new` / `with_cap` / `with_shared_cap`: δημιουργούν μια κενή τιμή, εκχωρούν ένα ακατέργαστο μπλοκ ακριβώς `cap` byte ή εκχωρούν με μία ενιαία εκχώρηση την κοινόχρηστη κεφαλίδα και το ωφέλιμο φορτίο, για απευθείας παράδοση από την επακόλουθη `freeze`.
- `len` / `cap` / `is_empty` / `remaining_mut`: ορατό μήκος, χωρητικότητα, έλεγχος κενού και υπόλοιπο εγγράψιμου χώρου.
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`: ανάγνωση/εγγραφή των ορατών bytes και ρύθμιση μήκους· το `set_len` είναι `unsafe`.
- `clear`: κρύβει όλα τα bytes και, όταν είναι ο μόνος ιδιοκτήτης, επιστρέφει το ελεύθερο αρχικό τμήμα στο κεφάλι του μπλοκ στη χωρητικότητα· τα μπλοκ αποκομμένου κεφαλιού αποκομίζουν ταυτόχρονα το κεφάλι, αποκαθιστώντας κατάσταση χωρίς κεφάλι.
- `reserve`: δεν εκχωρεί όταν η υπολειπόμενη χωρητικότητα επαρκεί· όταν είναι ο μόνος ιδιοκτήτης και ολόκληρο το μπλοκ αρκεί, μετακινεί το αρχικό τμήμα πίσω στο κεφάλι του μπλοκ και αποδεσμεύει το αρχικό τμήμα· αλλιώς εκχωρεί νέο γυμνό μπλοκ, με χωρητικότητα ίση με το μέγιστο του `len + additional`, του `GROW_MIN` (64) και του διπλασίου της προηγούμενης χωρητικότητας, και στη συνέχεια αντιγράφει το αρχικό τμήμα.
- `put_slice` / `put_u8`: εξασφαλίζουν πρώτα χώρο και μετά προσθέτουν.
- `split_to_frozen` / `freeze`: παγώνει τα πρώτα `at` bytes ή ολόκληρο το τμήμα σε ανάγνωση-μόνο `LocalBuf`, μοιράζοντας το ίδιο μπλοκ με την μεταβλητή τιμή με μη-επικαλυπτόμενες εκτάσεις· τα γυμνά μπλοκ λαμβάνουν αποκομμένο κεφάλι κατά την πρώτη κοινή χρήση, το `freeze` για φορτίο που δεν υπερβαίνει το `INLINE_CAP` αλλάζει σε inline αντιγραφή και απελευθερώνει το γυμνό μπλοκ.

Το `LocalMutRaw` είναι το token που παραδίδεται στον πυρήνα· το `into_raw` του `LocalBufMut` παραδίδει το ορατό πρόθεμά του, ενώ το `into_raw_mut` παραδίδει ολόκληρη τη χωρητικότητα.

### Μέγεθος σελίδας και ευθυγράμμιση

Το `ALIGN_4K` (4096) είναι μόνο η ελάχιστη ευθυγράμμιση για direct I/O, όχι ίσο με το βασικό μέγεθος σελίδας του kernel: στο Apple Silicon η βασική σελίδα είναι 16 KiB, σε ορισμένα arm64 Linux είναι 64 KiB. Το μήκος αποτύπωσης του `PageArena`, η span reclaim του `discard_range` και τα `F_NOCACHE`/direct-write offsets του backend πρέπει να υπολογίζονται ανά βασική σελίδα.

- `page_byte`: το βασικό μέγεθος σελίδας της τρέχουσας διεργασίας· στο Unix ανιχνεύεται από `sysconf(_SC_PAGESIZE)`· με `feature = "std"` cache-άρει μία φορά με `OnceLock`, σε build `no_std + alloc` ερωτάται κάθε φορά χωρίς `OnceLock`· στο Windows, Miri και bare metal εναλλακτικό `ALIGN_4K`.
- `io_align`: `ALIGN_4K.max(page_byte())`, direct I/O και descriptor-level uncached transfer χρησιμοποιούν ομόσημα αυτό το μέγεθος.
- `page_round_up` / `page_round_down`: στρογγυλοποιεί το μήκος προς τα πάνω/κάτω σε ακέραιο πολλαπλάσιο βασικής σελίδας· σε overflow προς τα πάνω κοκκονίζει σε `usize::MAX`, αν χρειαστεί alloc, το layout check απορρίπτει.
- `PageArena`: το `try_new` στρογγυλοποιεί την χωρητικότητα προς τα πάνω σε ακέραιο πολλαπλάσιο βασικής σελίδας, το `len` είναι πάντα ακέραιο πολλαπλάσιο· το `discard_range` συρρικνώνει μόνο προς τα μέσα σε ακέραιο πολλαπλάσιο, spans που διασχίζουν σελίδες δεν βλάπτουν ζωντανά υπο-σελίδας δεδομένα.

### Δεξαμενή μπλοκ σελίδων

Το `SizeClass` είναι πέντε κατηγορίες μεγέθους μπλοκ· το `CLASS_CNT` είναι 5.

- `K1` / `K2` / `K4` / `K16` / `K64`: τα `block_size` είναι αντίστοιχα 1, 2, 4, 16 και 64 KB.
- `block_per_arena`: για τις τρεις πρώτες κατηγορίες, κάθε περιοχή μπλοκ σελίδων έχει 64 μπλοκ· το `K16` έχει 32 και το `K64` έχει 16.
- `arena_byte_len`: το μέγεθος μπλοκ επί τον αριθμό μπλοκ· είναι πάντα πολλαπλάσιο των 4KB.
- `for_size`: η μικρότερη κατηγορία που μπορεί να χωρέσει αυτό το μέγεθος· επιστρέφει `None` για μηδέν ή πάνω από 64 KB.

Το `PoolCfg` περιγράφει την πολιτική ανάκτησης· το `new` από προεπιλογή δεν διατηρεί περιοχές μπλοκ σελίδων, και ανακτά μόνο μετά από δύο συνεχόμενα idle ticks.

- `with_min_keep_arena` / `min_keep_arena`: ο ελάχιστος αριθμός περιοχών μπλοκ σελίδων που διατηρούνται ανά κατηγορία όταν είναι ελεύθερη.
- `with_idle_tick_min` / `idle_tick_min`: πόσα συνεχόμενα idle ticks πρέπει να περάσουν πριν επιτραπεί η ανάκτηση.

`BufPool` κατέχει πέντε επίπεδα περιοχών σελίδων-μπλοκ εντός ενός πυρήνα, κάθε περιοχή σελίδων-μπλοκ χαρτογραφείται απευθείας από τον πυρήνα, η κατάσταση των μπλοκ συμπιέζεται σε διάγραμμα bits `u64`: τα διαθέσιμα bits των πρώτων 64 περιοχών σελίδων-μπλοκ είναι ενσωματωμένα στον βάρεο, τα περισσότερα μπαίνουν σε συμπληρωματικό διάγραμμα bits. Η 할όγηση και η επιστροφή είναι inline θερμές διαδρομές· κατά την επιστροφή, μόνο όταν μια περιοχή σελίδων-μπλοκ αλλάζει από πλήρη σε με ελεύθερο μπλοκ γράφεται bit διαθεσιμότητας, στις υπόλοιπες περιπτώσεις το διάγραμμα bits δεν αγγίζεται. Η κατάσταση του βαρέου βρίσκεται σε `UnsafeCell`, κάθε λειτουργία λαμβάνει αποκλειστικό δανεισμό μόνο μία φορά εντός της ίδιας κλήσης και τερματίζει άμεσα, όύτε παράγει σύγκρουση δανεισμού όύτε δεν επιβαρύνεται με τους runtime ελέγχους του `RefCell`· το `handle_cnt` τοποθετείται ως πρώτο πεδίο της δομής, μοιράζοντας την πρώτη γραμμή cache με τον αριθμό `Rc` και το θερμό πεδίο του πρώτου βαρέου, η διαδρομή επιστροφής το διαβάζει πρώτο και μετά αποφασίζει αν θα αγγίξει τη κατάσταση διαθεσιμότητας.

- `new` / `with_cfg` / `cfg`: δημιουργούν τη δεξαμενή και διαβάζουν ή ορίζουν την πολιτική.
- `alloc` / `alloc_for`: δανείζουν μπλοκ της καθορισμένης κατηγορίας ή του ελάχιστου μεγέθους που το χωρά· το δεύτερο επιστρέφει `None` για μηδέν ή υπερβολικά μεγάλα μεγέθη.
- `trim_idle_rss`: λαμβάνει μονότονη ανάγνωση σε νανοδευτερόλεπτα, εκτιμά το high-water mark μέσω εκθετικά σταθμισμένου κινητού μέσου, αποσυνδέει τις ανενεργές περιοχές μπλοκ σελίδων ή απορρίπτει επιτόπου τις μόνιμες σελίδες, ταυτόχρονα απελευθερώνει τις προσωρινά αποθηκευμένες παγωμένες κεφαλίδες και επιστρέφει την ανακτηθείσα ποσότητα.
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`: μετρητές ενεργών μπλοκ μίας κατηγορίας μεγέθους ή όλων των κατηγοριών, αντιστοιχισμένων περιοχών μπλοκ σελίδων και αντιστοιχισμένων byte.
- Το clone αυξάνει μόνο τον μετρητή χειριστών· όταν απελευθερωθεί ο τελευταίος χειριστής, μια εντελώς ελεύθερη περιοχή μπλοκ σελίδων κάνει αμέσως unmap, ενώ μια απασχολημένη περιοχή μπλοκ σελίδων απελευθερώνεται μόνη της όταν επιστραφεί το τελευταίο μπλοκ.
- Το `PoolInner` υλοποιεί το `ReclaimHook`· το `on_reclaim` του `BufPool` προωθείται στο `trim_idle_rss`· το κριτήριο του `has_reclaim` είναι σύμφωνο με το αποθεματικό σταθερής κατάστασης του `trim_idle_rss`· περιοχές σελίδων που διατηρούνται σε σταθερή κατάσταση και έχουν ήδη απορρίψει μόνιμες σελίδες δεν υπολογίζονται ως ανακτήσιμες, οπότε ο άδειος κύκλος μπορεί να παραμείνει αδρανής.
- `reclaim_weak`: επιστρέφει `Weak<dyn ReclaimHook>` δεμένο στο shared state του pool. Το hook επιживает το σελιδομπλοκ· ο driver που εγγραφεί reclaim hook δεν χρειάζεται να κρατήσει ένα `Rc<BufPool>` μόνο για το `Weak`.

Το `PooledBuf` είναι ένα δανεισμένο εγγράψιμο μπλοκ· η καταστροφή, το πάγωμα ή η απελευθέρωση του token επιστρέφουν το μπλοκ στην περιοχή μπλοκ σελίδων.

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`: ορατό μήκος, μέγεθος μπλοκ, κατηγορία και ρύθμιση μήκους.
- `as_slice` / `as_mut_slice` / `set_len`: ορατά bytes και ρύθμιση μήκους `unsafe`.
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`: προβολή ολόκληρου του μπλοκ χωρίς αρχικοποίηση και διεύθυνση πρώτου byte, χωρίς περικοπή από το `len`· καλούντες που διατηρούν headroom/tailroom μπορούν ακόμη και με `len` ίσο με μηδέν να απευθύνονται σε οποιαδήποτε μετατόπιση χωρίς να αποθηκεύσουν εαυτοί τη βάση. Το `as_uninit_mut` είναι μέθοδος `unsafe`, ο καλών πρέπει να διασφαλίζει ότι το ορατό πρόθημα παραμένει αρχικοποιημένο.
- `open_mut`: Επέκταση του ορατού μήκους κατά ανάγκη στο `offset + need` και επιστροφή εγγράψιμης τομής, παραλείποντας την επαναλαμβανόμενη μηδενικοποίηση των ήδη πλήρως αρχικοποιημένων μπλοκ· συμπλήρωση με μηδενικά του τελικού μη γραφέντος τμήματος κατά ανάγκη μόνο όταν η σημασιολογία ολόκληρου του μπλοκ έχει κατεστραφεί από εγγραφή μέσω μη αρχικοποιημένης προβολής.
- `freeze`: παγώνει τα ορατά bytes σε `LocalBuf`, αντικαθιστώντας την κεφαλίδα με block header που περιέχει προσαρμοσμένο callback απελευθέρωσης· η κεφαλίδα λαμβάνεται από την προσωρινή μνήμη του pool, επιστρέφεται και αποθηκεύεται κατά την αποσύνθεση της τελευταίας προβολής, σε σταθερή κατάσταση ούτε το πάγωμα ούτε η απελευθέρωση κατανοεί. Ακόμη και αν απελευθερωθούν όλα τα pool handles, το μπλοκ επιστρέφεται στην σωστή περιοχή μπλοκ σελίδων, κενές τιμές επιστρέφονται άμεσα.
- Υλοποιεί `IoBuf`, `IoBufMut` και `SetLen`· το token `PooledRaw` κρατά ολόκληρο το μπλοκ.

### Συνδυαστές

Τα `ReadRentExt`, `WriteRentExt`, `ReadAtRentExt` και `WriteAtRentExt` υλοποιούνται αυτόματα για όλα τα αντίστοιχα streams και επιστρέφουν γηγενή `impl Future`, χωρίς boxing.

- `read_exact`: γεμίζει το `0..buf_cap()`. Η πρώτη διαδρομή παραδίδει απευθείας το buffer στη ροή χωρίς περιβόλιμα `Slice`, επιστρέφει μόλις γεμίσει, μόνο μερική ανάγνωση ή `Interrupted` οδηγεί σε βρόχο συνέχισης· μηδενική χωρητικότητα επιτυγχάνει άμεσα, υπερβάν του `u32::MAX` απορρίπτεται πριν την παράδοση· πρόωρο τέλος πηγής αναφέρει `UnexpectedEof`, ροή που μικραίνει το buffer αναφέρει `InvalidData`.
- `write_all`: γράφει ολόκληρο το πρωτοκολλημένο αρχικό τμήμα. Η πρώτη διαδρομή παραδίδει επίσης απευθείας το buffer, επιστρέφει μόλις γραφεί όλο σε μία· αν ο δέκτης δεν δεχτεί κανένα byte, αναφέρει `WriteZero`.
- `write_vec_all`: γράφει ολόκληρο το vector κατά `total_len`· μετά από partial write, το εσωτερικό cursor κρύβει τα δεχθέντα byte, και η επόμενη γύρο συνεχίζει από τη σωστή θέση· επιστρέφει `(αποτέλεσμα, δεχθέντα byte, αρχικό vector)`· σε αποτυχία επίσης δίνει το γραφόμενο πρόθεμα, ο caller βάσει αυτού κρίνει αν μπορεί να replay ολόκληρο.
- `write_pair_all`: Υποβάλλει δύο αποθηκευτικές ζώνες ταυτόχρονα μέσω του `IoPair`· εάν το στρώμα μεταφοράς δεν έχει δεχτεί κανένα byte και απορρίψει τη διασκορπισμένη-συγκεντρωμένη εγγραφή ως `Unsupported`, γίνεται αυτόματα υποβάθμιση σε δύο διαδοχικές κλήσεις `write_all` με επιστροφή των δύο αποθηκευτικών ζωνών ως έχουν.
- `read_exact_at`: διαβάζει διαδοχικά με τοποθέτηση από το `off` χρησιμοποιώντας `&self`, και η μετατόπιση προχωρά μαζί με την πρόοδο· αν το άθροισμα των μετατοπίσεων υπερβεί το `u64`, επιστρέφεται `BufError::OffsetOverflow`.
- `write_all_at`: γράφει σε συγκεκριμένη θέση ολόκληρο το αρχικοποιημένο πρόθεμα χρησιμοποιώντας το `&self`, επιτρέποντας ταυτόχρονες εγγραφές σε μη επικαλυπτόμενα τμήματα στον ίδιο δείκτη χειρισμού.

Σε κάθε μέθοδο, όταν προκύπτει σφάλμα, το buffer επιστρέφεται μαζί με το σφάλμα.

### Διαχειριζόμενη αντιγραφή

Τα `copy_managed` και `copy_managed_pooled` γράφουν στην πλευρά εγγραφής το παράθυρο που δανείζει κάθε φορά ο διαχειριζόμενος αναγνώστης· το παράθυρο αντιγράφεται πρώτα στο staging, μετά αποσύρεται με `consume`, και μόνο τότε υποβάλλεται η εγγραφή, ώστε η εγγραφή να μη δανείζεται τον κυκλικό buffer του αναγνώστη.

- Και τα δύο μοιράζονται τον ίδιο loop: το staging realloc-άρει μόνο όταν η χωρητικότητα δεν αρκεί για το τρέχον window, αλλιώς επαναχρησιμοποιείται· το window πρώτα raw-copies στο staging και `set_len`, μετά `consume` αποσύρει.
- `copy_managed`: στον πρώτο γύρο alloc-άρει fixed 64 KB headerless `LocalBufMut` staging.
- `copy_managed_pooled`: στον πρώτο γύρο παίρνει από τη δεξαμενή το μικρότερο μπλοκ που χωρά το μέγεθος του παραθύρου· αν το παράθυρο μεγαλώσει, ανεβαίνει το πολύ μέχρι `K64`, και αν ξεπεράσει όλες τις κατηγορίες επιστρέφεται `InvalidInput`· το staging μπλοκ προέρχεται από τη δεξαμενή και επιστρέφεται απευθείας σε περίπτωση αποτυχίας ή ακύρωσης.
- Και τα δύο επιστρέφουν το συνολικό αριθμό bytes που δέχτηκε η πλευρά εγγραφής· αν ο μετρητής υπερβεί το `u64`, επιστρέφεται `InvalidData`.

Η μόνη διαφορά τους είναι η πηγή του staging: το πρώτο δημιουργεί δικό του μπλοκ heap, το δεύτερο επαναχρησιμοποιεί μπλοκ της δεξαμενής.

### Features και compile-time gating

Προεπιλεγμένα το `std`· όταν απενεργοποιηθεί, μεταγράφεται ως `#![no_std]` + `alloc`, χρήσιμο σε no-OS targets όπως `aarch64-unknown-none`, `x86_64-unknown-none`.

- `default = ["std"]`: διατηρεί τη συμπεριφορά του host.
- `std`: προστίθενται μόνο η μετατροπή σε `std::io::Error` καθώς και η διαβίβαση των `hio_trait/std` και `thiserror/std`.
- Η εξάρτηση `libc` στο Unix απενεργοποιεί default features, οπότε build `--no-default-features` με `#![no_std]` είναι διαθέσιμο.

Χωρίς `std`, το `BufError` εξακολουθεί να μετατρέπει σε `hio_trait::IoError`· μόνο η μετατροπή σε `std::io::Error` είναι gated. Σε bare-metal targets, η alloc σελιδομπλοκ πάει μέσω `alloc_zeroed` του global allocator, η dealloc μέσω `dealloc`, και `discard_chunk` επιστρέφει `false`.

### Σφάλματα

Το `BufError` έχει τρεις variant: `CapOverflow { cap }`, `SliceOutOfBound { start, end, limit }` και `OffsetOverflow { off, delta }`. Με `std` ενεργοποιημένο, η μετατροπή σε `io::Error` mapping-άρει ομοιόμορφα σε `InvalidInput`· σε οποιοδήποτε features combination μπορεί να μετατραπεί σε `hio_trait::IoError`.

## Λεπτομέρειες αξιολόγησης απόδοσης

${ ./bench/detail.md }
