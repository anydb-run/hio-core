# hio_chan

hio-ის არხის ბიბლიოთეკა: ერთი და იმავე lock-free რიგის ბირთვი ერთდროულად უზრუნველყოფს ბლოკირებადი და ასინქრონული ბოლო წერტილებს.

არხის შექმნისას სტატიკური სახეობა განისაზღვრება, ბოლო წერტილებს ზერო-კოპირვით მიმართულების ცვლილება შეუძლიათ. შეკავებულობისა და გამოღვიძების მოლოდინის კვები მომავალზე (future) ან გამარჯვებლის სტეკის რემაზეა ფიქსირებული, ჩვეულებრივი მიღებისა/გაგზავნისას ჰეპის მეხსიერების გამოყოფა არ ხდება.

## შესრულების შეფასება

${ ./bench.md }

## ძირითადი მახასიათებლები

- სტეკზე ფიქსირებული მოლოდინის კვები: `SingleWait` არხის ბირთვშია ინლაინებული, `WaitNode` პირდაპირ `RecvFut`-ისა და `SendFut`-ის ველს წარმოადგენს, ასინქრონული და ბლოკირებადი შეკავებულობა ერთსა და იმავე მდგომარეობის ავტომატს იზიარებს, მოლოდინის გზაზე boxing არ ხდება.
- სტატიკური სახეობა: `spsc`, `mpsc`, `mpmc` კომპილირების დროს აირჩევს რიგის ინტერფეიუსს, მწარმოებლისა და მომხმარებლის მრავალრიცხოვანობასა და მოლოდინის რეესტრს; `Single` და `Multi` მუშაობს, შეუძლია თუ არა ხელმომწერს კლონირება და მულტი-thread გაზიარება.
- ბლოკირებადი და ასინქრონული ბოლო წერტილების ურთიერთკავშირი: ოთხი კონსტრუქციული კომბინაცია ფარავს ბლოკირებად მიღება/გაგზავნას, ასინქრონულ მიღება/გაგზავნას და ნარჩუდ მიღება/გაგზავნას; `into_async`, `into_blocking` ბირთვის საკუთრებას პირდაპირ გადაწერს, მონაცემების კოპირებას არ ახდენს.
- ერთი ატომური წაკითხვა/გადაწერის ერთჯერადი არხი: `oneshot` მოგზავნისა და მიღების მხარის შესაბამისი გასვლის დროშებით განსაზღვრავს ბირთვის მფლობელობას, დასრულებული ციკლი მიღების მხარეს ატომური ოპერაციის გარეშეა; `OneshotPool` ბირთვების ხელახლა გამოყენებით თავს იყვანს განმეორებითი გამოყოფისგან.
- დახურვის ხმაურობა: `NullQueue` შეტყობინებებს არ ინახავს, მხოლოდ აკრევეს, რომ ყველა მოგზავნი დაიხურა; `CloseHandle` კლონირებადია, ბოლო ხელმომწერის გათავისუფლების ან ექსპლიციური `close`-ისას მიღების მხარეს გამოღვიძებს.
- კომპაქტური მოლოდინის ჯგუფი: `WaitGroup` მოლოდინის ბიტს, გარდის რაოდენობასა და მფლობელის მთვლელს ერთ 64-ბიტიან ატომურ სიტში აჭერს, `guard` და გარდის დესტრუქტორი თითო ატომური განახლება ერთხელ ასრულებს; `InlineWaitGroup` პირდაპირ ჩასმადია.
- გარჩევის პრიმიტივი: `Select` ბიტმაპით რეგისტრირებს მაქსიმუმ 64 არხის შემოსვლის მოვლენებს, ზღვარის გადაჭარბების შემდეგ საჭიროებისამებრ მიერთს ჭარბის სიტყვას, მხარდაჭერს ბლოკირებასა და ასინქრონულ მოლოდინს; აქტიური სლოტების ტიპობრივი ერთნაირებისას მთელი რაუნდის სკანირება მონომორფულ ფუნქციაში მიმდინარეობს. `TypedSelect` ხელმოწერაში განსაზღვრავს მიღების მხარის ტიპს, მუშაობისას იყენებს `Select`-ის იმავე რაუნდულ გარჩევას, მხოლოდ ტიპის პარამეტრით კომპილაციის დროს უარს სთქვამს განსხვავებული ტიპის მიღებაზე; `Multiplex` არხის წონის მიხედვით ამოწმებს ჰომოგენურ არხებს.
- Same-thread არხები: `*_local_async` `!Send` ბოლო წერტილებს ბრუნვს, კომპილერი უზრუნველყოფს, რომ ორივე ბოლო წერტილი იმავე thread-ზე დარჩეს, ბირთვი ამიტომ გამორთავს ყველა cross-core გამოღვიძების ხეზს.
- აღვიძების პროტოკოლი აირჩევა პლატფორმისა და მოცულობის მიხედვით: თრედიშორისი ენდპოინტის კონსტრუქციისას პროტოკოლი განისაზღვრება `barrier::light_barrier_free()`-ისა და მოცულობის მიხედვით. Linux-ზე დარეგისტრირებულია აჩქარებული `membarrier`; Windows-ზე დიდი მოცულობისა და შეუზღუდავი ენდპოინტებისთვის გამოიყენება „ცხელი გზის ნულოვანი აპარატურული ბარიერისა და პარკირების მხარეს ერთჯერადი პროცესულ დონის განახლების" ასიმეტრიული პროტოკოლი; მცირე მოცულობისთვის (`cap <= ASYNC_SC_MAX_BOUND`, 256) და დანარჩენ პლატფორმებზე სიმეტრიული SC შენარჩუნებულია; იხ. `shared::async_sc_bounded`.
- ვალდა რუნტაიმის ინტეგრაცია: `rt`-ის ჩართვის შემდეგ same-core გამოღვიძება 0 ატომური LIFO-ში ეტყობება, timeout 4KB ტაიმერის ციკლს ხელახლა იყენებს, 1Hz hook-ით სეგმენტირებული რიგის ცარიელ ბლოკებს ათავისუფლებს.

## ფუნქციის მართვა

- ნაგულისხმევი შედგენა (ცარიელი მახასიათებლები): არხები, ბლოკირებადი და ასინქრონული ენდპოინტები, მარშრუტიზაცია, დალოდვის ჯგუფები, ერთჯერადი არხები და დახურვის ბროდკასტი
- `rt` (არანაგულისხმევი): შემოდის [hio_exec](https://docs.rs/hio_exec); ასინქრონული ენდპოინტისთვის დაემატა `send_timeout` და `recv_timeout`, ასევე `select_timeout_async`, `recv_timeout_async`, `bind_ui_wake`, `register_reclaim`, `TrimSpare` და UI-ის აღვიძების კარიბჭე
- `spin-stats` (არანაგულისხმევი): თრედიდამოკიდებული სელექტორის მთვლლები (`spin_stat::Stats`, `take` და `record_*`) და გადატანა `hio_queue/spin-stats`-ში; მარშრუტიზატორი თრედიდამოკიდებულად ითვლის სლოტების გამოვლენის რაოდენობას; ნაგულისხმევად გამორთვისას დათვლის დანახარჯი ნულს უდრის

`rt` მოდული თავად `pub(crate)`-ია და გარს არ ღია; გააქტიურების შემდეგ მხოლოდ crate root-ის მეშვეობით ექსპორტდება `TrimSpare`, UI-ის გამოღვიძების gate `ui_wake` მოდულისა და `ChanUiGate`-ის მეშვეობით ექსპორტდება.

ასინქრონული ბოლო წერტილი `rt`-ზე არ არის დამოკიდებული: `send`, `recv` zero-boxing future-ს ქმნის, `send_with_timer`, `recv_with_timer` ნებისმიერ ტაიმერის future-ს იღებს.

## ფაილების განლაგება

- `src/lib.rs`: მოდულის დეკლარაცია, ბოლო წერტილებისა და შეცდომის ტიპების გამოeksportირება, ასევე `BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ერთიანი trait-ები.
- `src/error.rs`: არხის ოპერაციისა და ტაიმ-აუტის შეცდომის ტიპები.
- `src/block_tx.rs`: ბლოკირებული მოგზავნის ბოლო წერტილები `Tx`, `MTx` და `WeakTx`.
- `src/block_rx.rs`: ბლოკირებული მიღების ბოლო წერტილები `Rx`, `MRx`, `WeakRx` და იტერატორის ხედვები.
- `src/async_tx.rs`: ასინქრონული მოგზავნის ბოლო წერტილები `AsyncTx`, `MAsyncTx` და zero-boxing გაგზავნის future `SendFut`.
- `src/async_rx.rs`: ასინქრონული მიღების ბოლო წერტილები `AsyncRx`, `MAsyncRx` და zero-boxing მიღების future `RecvFut`.
- `src/local.rs`: same-thread ბოლო წერტილები `LocalTx`, `LocalRx` და `!Send` future-ები `LocalSendFut`, `LocalRecvFut`.
- `src/spsc.rs`: single-producer single-consumer კონსტრუქტორები, ასევე `Ring`, `One`, `Seg` სახეობის ალიასები.
- `src/mpsc.rs`: მრავალმწარმოებლური ერთმომხმარებლური კონსტრუქტორი, ასევე `Ring`, `One`, `Seg`, `SegFifo`, `Null` სახეობების ალიასები.
- `src/mpmc.rs`: მრავალმწარმოებლური მრავალმომხმარებლური კონსტრუქტორი, ასევე `Ring`, `One`, `Seg`, `SegFifo`, `Null` სახეობების ალიასები.
- `src/flavor.rs`: `Flavor`, `FlavorMp`, `FlavorMc`, `FlavorSelect`, `Single`, `Multi` სტატიკური სახეობის განმარტებები.
- `src/shared.rs`: `ChanShared` ბირთვი, 128-ბაითიანი cache line-ით იზოლირებული რიგი და ცივი reference counting.
- `src/wait/`: await registry `WaitReg`, blocking node `BlockNode`, async node `WaitNode` (რომელიც future-ში შეიძლება გაფიქსირდეს) და inline `SingleWait`.
- `src/wait_multi.rs`: მრავალმოლოდინის რეესტრი `MultiWait`.
- `src/select/`: `Select`, `SelectMode`, `SelectToken` და `SelectRx`, async entry point-ით და slot-ის implementation-ით.
- `src/typed.rs`: `Select`-ის ტიპობრივი ქუსლი `TypedSelect` და `TypedToken`, ტიპის პარამეტრით კომპილაციის დროს განსაზღვრავს მიღების მხარეს.
- `src/sel_state.rs`: `Select`-ისა და `Multiplex`-ის საერთო lock-free მისვლის ბიტური რუკა და მოლოდინის მდგომარეობა.
- `src/mux.rs`: წონის მიხედვით batch drain-ის `Multiplex`, `Mux` და `DEFAULT_WEIGHT`.
- `src/oneshot.rs`: ერთჯერადი არხი `OneshotTx`, `OneshotRx` და ბირთვების პული `OneshotPool`.
- `src/null.rs`: zero-buffer დახურვის broadcast რიგი `NullQueue` და `CloseHandle`.
- `src/wg.rs`: `WaitGroup`, `InlineWaitGroup` და `WaitGuard`.
- `src/stream.rs`: ტაიმერის race დახმარებები და ხელახლა გამოყენებადი `AsyncStream`, `AsyncSink` პოლინგის მდგომარეობა.
- `src/rt.rs`: `rt` feature-ის ქვეშ private მოდული, რომელიც მოწოდებს `TrimSpare`-ს და idle-block reclaim hook-ს; მხოლოდ crate root-ის მეშვეობით ექსპორტდება `TrimSpare`.
- `src/ui_wake.rs`: `rt` დამატებითი შესაძლებლობის ქვეშ ერთი მხრიანი UI გამოღვიძების გეიტი `ChanUiGate`, ხელახლა იყენებს [hio_queue](https://atomgit.com/anydb/hio-core/blob/main/queue/src/lib.rs)-ის `SleepGate`-ს.
- `src/spin_stat.rs`: `spin-stats` მახასიათებლის ქვეშ თრედიდამოკიდებული სელექტორის დათვლის მოდული (`Stats`, `take` და `record_*`).
- `examples/basic.rs`: ბლოკირებული მარშრუტირებისა და ბლოკირებიდან async-ზე გადასვლის სრული დემო.
- `examples/typed_select.rs`: ერთსი არხის `TypedSelect` ბლოკირებული მარშრუტირების დემო.
- `examples/mem_audit.rs`: ცარიელი არხის permanent მეხსიერების სტატისტიკა, ალوكაციის ინტერენების ანგარიში სამ ეტაპში: კონსტრუქცია, ერთი გაგზავნა და drain-ის შემდეგ.

## გამოყენება და ინტერფეისი

ქვემოთ მოცემული სრული მაგალითი შეესაბამება `examples/basic.rs`-ს:

```rust
//! ბლოკირებული და ასინქრონული ნარჩუდ hio_chan-ის, Select მარშრუტირებისა და rt ტაიმ-აუტის დემონსტრაცია.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its results to stdout"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the example runs the blocking endpoint on real threads"
)]
#[cfg(feature = "rt")]
use core::time::Duration;
use std::thread;

#[cfg(feature = "rt")]
use hio_chan::RecvTimeoutErr;
use hio_chan::{Select, SelectMode, mpsc, spsc};
#[cfg(feature = "rt")]
use hio_exec::Executor;
#[cfg(feature = "rt")]
use hio_trait::DriverCfg;

fn main() {
  // 1. ბლოკირებული MPSC და cross-OS thread-ზე multi-channel Select.
  let (tx_a, rx_a) = mpsc::bounded_block::<&'static str>(4);
  let (tx_b, rx_b) = spsc::bounded_block::<&'static str>(4);

  let prod_a = thread::spawn(move || tx_a.send("alpha").expect("send alpha"));
  let prod_b = thread::spawn(move || tx_b.send("beta").expect("send beta"));

  let mut sel = Select::new(SelectMode::Rr);
  let ia = sel.add(&rx_a).expect("add");
  let ib = sel.add(&rx_b).expect("add");
  let mut msg_li = Vec::new();
  while msg_li.len() < 2 {
    let tok = sel.select().expect("select ready");
    if tok.slot_idx() == ia {
      msg_li.push(tok.recv(&rx_a));
    } else if tok.slot_idx() == ib {
      msg_li.push(tok.recv(&rx_b));
    }
  }
  prod_a.join().expect("join a");
  prod_b.join().expect("join b");
  println!("blocking select received: {msg_li:?}");

  // 2. ბლოკირებული მწარმოებელი -> async hio_exec მიღების ბოლო წერტილი, 4KB ტაიმერის ციკლთან timeout-ით.
  #[cfg(feature = "rt")]
  {
    use hio_mock::MockPlatform;
    use hio_trait::Platform;

    let (btx, mut arx) = mpsc::bounded_block_async::<u64>(4);
    let h = thread::spawn(move || btx.send(42).expect("hybrid send"));

    let (drv, _w) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
    let exec = Executor::new(drv);
    let got = exec.block_on(async move {
      let val = arx
        .recv_timeout(Duration::from_millis(50))
        .await
        .expect("async recv");
      assert!(matches!(
        arx.recv_timeout(Duration::from_millis(1)).await,
        Err(RecvTimeoutErr::Timeout) | Err(RecvTimeoutErr::Closed)
      ));
      val
    });
    h.join().expect("join hybrid producer");
    println!("hybrid async value: {got}");
  }
}
```

დემო ორი ხაზს აბეჭდებს: `blocking select received: ["alpha", "beta"]` (თანმიმდევრობა ორ მწარმოებლის thread-ის თანმიმდევრობაზეა დამოკიდებული) და `hybrid async value: 42`. მეორე ნაწილისთვის `rt` ფუნქციის ჩართვაა საჭირო.

### კონსტრუქტორები

`hio_chan::spsc`, `mpsc`, `mpmc` თითოეული ამ ფუნქციებს გაცემს:

- `bounded_block(cap)`: bounded რინგი, ბლოკირებული მოგზავნისა და მიღების ბოლო წერტილები.
- `bounded_async(cap)`: bounded რინგი, ასინქრონული მოგზავნისა და მიღების ბოლო წერტილები.
- `bounded_block_async(cap)`: bounded რინგი, ბლოკირებული მოგზავნისა და ასინქრონული მიღების ბოლო წერტილები.
- `bounded_async_block(cap)`: bounded რინგი, ასინქრონული მოგზავნისა და ბლოკირებული მიღების ბოლო წერტილები.
- `one_block()`, `one_async()`: ტევადობა 1-ის handoff რიგი.
- `unbounded_block()`, `unbounded_async()`: unbounded სეგმენტირებული რიგი.
- `unbounded_block_fifo()`, `unbounded_async_fifo()`: unbounded სეგმენტირებული რიგის globaL FIFO ვარიანტი (`SegFifo`), ticket ნომრით გარანტი, რომ ყველა მწარმოებელს შორის, ასევე handle-ის thread-ზე გადატანის შემდეგაც, მიღების თანმიმდევრობა ინახება; საფასოა მრავალი მწარმოებლის ერთი ticket cache line-ის გაზიარება. `mpmc` და `mpsc` ორივე მისდის.
- `bounded_local_async(cap)`, `one_local_async()`, `unbounded_local_async()`: `spsc` და `mpsc` same-thread არხები, `LocalTx` და `LocalRx` ბრუნვს.
- `mpsc` და `mpmc` ამოწმებული აქვთ `null_block()`, `null_async()`: დახურვის broadcast არხი, `CloseHandle` და მიღების ბოლო წერტილი ბრუნვს.
- `build(flavor)`, `build_sc(flavor, rx_sc, tx_sc)` და `new::<F, S, R>()`: endpoint-ის construction custom `Flavor`-დან; `build_sc` ახვედებს ორივე endpoint-ის wake protocol-ს.

constructor-ები devorts endpoint pair-ის alias-ებს: `BlockPair<F>`, `AsyncPair<F>`, `BlockAsyncPair<F>` და `AsyncBlockPair<F>`; `spsc`-სა და `mpsc`-ს აქვთ additional same-thread `LocalPair<F>`.

`mpsc::unbounded_block()`, `mpsc::unbounded_async()` და `mpsc::unbounded_local_async()`-ის `Seg` thread-split unbounded რიგია: იმავე მწარმოებლის thread-ში გაგზავნა სტრიქტიული FIFO-აა, სხვადასხვა მწარმოებელს შორის თანმიმდევრობის გარანტია არ არის. split-ი thread-ზეა დაფუძნებული და არა გაგზავნის handle-ზე, ამიტომ `MTx`, `MAsyncTx` handle-ის სხვა thread-ზე გადატანის შემდეგ, ამ handle-ის ადრინდელი შეტყობინებები შეიძლება ახალი thread-ის შეტყობინებების შემდეგ მიიღოს. single-handle cross-thread order-ის საჭიროებისას, ამ handle-ს ერთ thread-ზე გაგზავნაზე დაიჯვარეთ, ან საკუთარი გაგზავნის სინქრონიზაცია გააკეთეთ.

globaL თანმიმდევრობის საჭიროებისას `mpsc::unbounded_block_fifo()` ან `mpsc::unbounded_async_fifo()` (`SegFifo`) გამოიყენეთ: იგი ერთი ticket ჯაჭვს ინახავს, მიღების ბოლო წერტილი ყველა მწარმოებლის შეტყობინებებს გაგზავნის თანმიმდევრობაში ხედავს, handle-ის thread-ზე გადატანაც სერიის რღვევას არ ქმნის; საფასოა ყველა მწარმოებელს თითო შეტყობინების გაგზავნისას ერთი ticket cache line-ის contention-ზე კონკურირება, throughput მწარმოებლების რაოდენობასთან ერთად ეცემა. throughput პრიორიტეტულია და მხოლოდ single-thread FIFO-ზეა დამოკიდებული - ნაგულისხმევი `Seg` გამოიყენეთ.

`mpmc::unbounded_block()`, `mpmc::unbounded_async()`-ის `Seg` იმავე მწარმოებლის thread-ზე split-ია: 16 დამოუკიდებელი `MpmcSeg` ლანა თითოეული მრავალ მწარმოებელსა და მომხმარებელს ახელწერს, მომხმარებლები ლანებს შორის round-robin სკანირებას ახდენენ. იმავე მწარმოებლის thread-ში FIFO, სხვადასხვა მწარმოებელს შორის თანმიმდევრობა არ არის; handle-ის thread-ზე გადატანის ეფექტი `mpsc`-თან ერთს არის. single-handle cross-thread order ან globaL ticket order-ის საჭიროებისას `mpmc::unbounded_block_fifo()`, `mpmc::unbounded_async_fifo()` (`SegFifo`) გამოიყენეთ, იგი ერთ `tail`/`head` ჯაჭვზე ბრუნდება, საფასოა ყველა thread-ის ერთი ticket line-ის contention.

ორი ნაგულისხმევი `Seg`-ის 16 ლანა საჭიროებისამებრ ინსტალირდება, თითო მხოლოდ 1/2 spare ბლოკს ინახავს, ცარიელი არხის permanent footprint ~1.2 KB (MPSC) და ~0.9 KB (MPMC)-ია, single-lane `SegFifo` ~2.0 KB და ~1.4 KB (`u64` payload). გამოუყენებელი ლანები შეტყობინების ბლოკებს არ იყენებენ, თითო მწარმოებლის ლანა პირველი გაგზავნისას shell-ს ინსტალირებს და პირველ ბლოკს გამოყოფს (`u64`-ისთვის shell 512 ბაითი, ბლოკი 2072/1024 ბაითი); მომხმარებელი `used` ბიტურ რუკას აკვლევა, ერთი მწარმოებელი მაღალ ნომერულ ლანაში ჩავარდა - მხოლოდ ერთი ლანა იკვლევა. არხების მრავალრიცხოვანობასა და მცირე გაგზავნის thread-ებისას `Ring` ან `SegFifo` პრიორიტეტულია.

### ბლოკირებული ბოლო წერტილები

`Tx`, `MTx` მოწოდებს `try_send`, `send`, `send_timeout`, `send_batch` და `send_batch_vec`; `Rx`, `MRx` მოწოდებს `try_recv`, `recv`, `recv_timeout`, `recv_batch`, `try_iter`, `iter`.

ორივე მხარეს აქვს `len`, `cap`, `is_empty`, `is_full`, `is_closed`, `tx_cnt`, `rx_cnt` სტატუსის ცვლადები, `into_async` async endpoint-ად გარდაქმნის. `MTx`, `MRx`-ის `downgrade` `WeakTx`, `WeakRx`-ს ბრუნვს, weak handle არხის ხანგრძლივობას არ აგრძელებს.

### ასინქრონული ბოლო წერტილები

`AsyncTx`, `MAsyncTx`, `AsyncRx`, `MAsyncRx` მოწოდებს `try_send`, `send`, `try_recv`, `recv`, `try_send_batch`, `try_recv_batch`, ამასთანავე `send_with_timer` და `recv_with_timer`. `rt`-ის გააქტიურების შემდეგ ზემოთ ჩამოთვლილს ჰყავს აგრეთვე `send_timeout`, `recv_timeout`, `bind_ui_wake` და `register_reclaim`. `MAsyncTx`-ისა და `MAsyncRx`-ის `downgrade` იღებს `WeakAsyncTx` და `WeakAsyncRx`; weak handle არ აგრძელებს channel-ის lifetime-ს.

`AsyncTx` და `AsyncRx` იყენებს ერთი მომლოდნე სლოტის რეგისტრს; `send`, `recv` და მათი დროის გაზომვის ვარიანტები ეგავსებენ `&mut self`-ს, შესაბამისად იმავე ენდპოინტს მხოლოდ ერთი ჩამოყრილი future შეუძლია ჰქონდეს; `MAsyncTx` და `MAsyncRx` იყენებს მრავალი მომლოდნის რეგისტრს, ისევ `&self`-ით, პარალელური მოლოდინი შესაძლებელია.

`AsyncStream` და `AsyncSink` კონსტრუქცისას ცალ-ცალკე ეგავსებენ `AsyncRx` და `AsyncTx` (`new(&mut rx)`, `new(&mut tx)`); ინახავს polling-ს შორის future-ს მდგომარეობას, select ციკლისთვის ჯერ-ჯერობით polling გასაგზავნად და მიღებას.

### same-thread არხები

ორივე მხარე ერთი thread-ზე გამოყენებისას, გამოღვიძების პროტოკოლის ხეზები მხოლოდ ხარჯია. `spsc::bounded_local_async`, `mpsc::bounded_local_async` და სხვა კონსტრუქტორები `LocalTx`, `LocalRx` ბრუნვს, მათი `PhantomData<Rc<()>>` endpoint-ებსა და `send`, `recv`-ით შექმნილ future-ებს `!Send`-ს ხდის, კომპილერი cross-thread გადატანას უარს მართავს, ბირთვი ამიტომ გამოტოვებს `sc_fence`, `light_barrier` და park-ის ხეზებს.

```rust
use hio_chan::spsc;

let (mut tx, mut rx) = spsc::bounded_local_async::<u32>(4);

// იმავე thread-ში direct non-blocking მიღება/გაგზავნა, turn-based სცენარში არასოდეს იკავება.
tx.try_send(1).expect("თავისუფალი ადგილია");
assert_eq!(rx.try_recv().expect("რიგშია"), 1);

// რინგი სავსისას send future გამოღვიძების რეგისტრაციას ახდენს, იმავე thread-ის მეორე მხარის dequeue-ს ელოდება.
let send_fut = tx.send(2);
drop(send_fut);
```

`LocalTx` გულისხმობს `try_send`, `send`, `try_send_batch` და სტატუსის ცვლადებს, `LocalRx` გულისხმობს `try_recv`, `recv`, `try_recv_batch` და სტატუსის ცვლადებს. `mpsc`-ის `LocalTx` იმავე thread-ში `clone`-ის საშუალებას აძლევს, `spsc`-ის - არა.

Same-thread endpoint-ები არ გულისხმობენ ბლოკირებულ მიღება/გაგზავნას, `into_blocking`, weak handle, `Select` რეგისტრაციასა და `register_reclaim`-ს: ეს ინტერფეისები ბირთვს სხვა thread-ს გადასცემენ ან cross-thread boundary-ს ქმნის, რაც ხეზების გარეშე წინააღმდეგობას წარმოადგენს.

### გამოღვიძების პროტოკოლი

სხილ-გარე ენდპოინტებს აქვთ ორი დახურული Dekker ზღვრის მარშრუტი; კონსტრუქცისას პлатფორმისა და ქეშის მიხედვით ორისგან ერთი არჩევა (`shared::async_sc` / `shared::async_sc_bounded`; ბლოკირებადი და ასინქრონული ენდპოინტები იმავე წესს აკმაყოფილებენ, მხოლოდ ჰიბრიდული კონსტრუქცია ბლოკირებად მხარეს ასიმეტრიულზე ფიქსირებს):

- ასიმეტრიული: ცხელ გზაზე მწარმოებელი მხოლოდ `light_barrier`-ს ასრულებს, Linux-ზე რეგისტრირებული `MEMBARRIER_CMD_PRIVATE_EXPEDITED` (ან Windows) შემთხვევაში ის `compiler_fence`-ია, ანუ შეტყობინებაზე მასიური ხეზების გარეშე; park მხარეს ერთი პროცესის დონის `heavy_barrier` (`SYS_membarrier` / `FlushProcessWriteBuffers`) ახდენს.
- სიმეტრიული SC: ორივე მხარე publish და probe-ს შორის თითო `fence(SeqCst)` ასრულებს, შეტყობინებაზე ~7.5 ns, მაგრამ park-ისას პროცესის დონის განახლება არ სჭირდება.

არასიმეტრიული სქემა ყოველ შეტყობინებაზე ორ ფენცას ეზოგება, ხარჯი კი მხოლოდ ნამდვილი პარკირებისას მისაა. დაბალი პარკირებისას იგი უფრო სწრაფია (მიმღები სიმძლავრის სცენარში −25% −44%), მაგრამ სიმკვრივე პარკირებისას 1,5–1,6-ჯერ წააგოვს (ტოლერანტობა 1-ი პინგ-პონგის ფორმა). ამიტომ შეზღუდული ტერმინალების ჩვენაღბითი მნიშვნელობაა: `cap <= ASYNC_SC_MAX_BOUND` (256) SC-ზე გადის, `cap > 256` და შეუზღუდვი ტერმინალები პლატფორმის ჩვენაღბითი არასიმეტრიული პროტოკოლით გადიან; `Multiplex` თითოეული ნაკადისთვის საკუთარი ტოლერანტობის მიხედვით ირჩევს მხარეს. `chan/rt_*_park` სცენარებს `_asym` შედარების ხაზი აქვთ, `chan/rt_*_b100` სცენარებს `_sc` შედარების ხაზი აქვთ, `./tool/benchGuard.js` მათ მედიანური თანაფარდობით იქრონებს ამ წესის ორივე ბოლო.

### მარშრუტირება

`Select::new(mode)` ქმნის სელექტორს; `add` დაბრუნებენ `Result<usize, SelectError>`-ს, წარმატებისას ატარებს სლოტის ნომერს; `remove` აუქმებს რეგისტრაციას, `active_cnt` ათვლის რეგისტრირებულ არხებს. იმავე მიღების ენდპოინტი სელექტორში მაქსიმუმ ერთ სლოტს იკავებს; ერთი მომლოდნე (SPSC/MPSC) მიღების ენდპოინტი ერთ დაჯერზე მხოლოდ ერთ სელექტორს შეუძლია მიბმას; ნებისმიერი შეზღუდვის narღვაბა დაბრუნებს `SelectError::AlreadySelected`-ს, ხსოვარი მიბმა უცვლელი რჩება. მრავალი მომლოდნე (MPMC) მიღების ენდპოინტი ორმაგი სელექტორით გაზიარებული შეიძლება იყოს. სელექტორი მაქსიმუმ `sel_state::SLOT_CAP` სლოტს რეგისტრირებს; აღწევამ `add` დაბრუნებს `SelectError::Full`-ს; უარყოფილი `add` არ ცვლის მზადყოფნის ბიტმაპს, რეგისტრაციის ღირებულება რეგისტრირებული არხების რაოდენობას არ ეხება.

ბლოკირებული მოლოდინი `try_select`, `select`, `select_timeout`-ს იყენებს; async მოლოდინი `select_async`, `select_with_timer`-ს, `select_timeout_async` `rt`-ზე ტაიმერის ციკლს ხელახლა იყენებს. `SelectMode`-ის `Rr`, `Rand`, `Bias` მრავალი არხის ერთდროული readiness-ისას სკანირების თანმიმდევრობას განსაზღვრავს.

`SelectToken::slot_idx` slot ნომერს კითხულობს, `recv` შესაბამისი მიღების ბოლო წერტილიდან შეტყობინებას ამოიღებს; token-ის დაუგვიანებელი დაშლისას რეზერვირებული slot გამოთავისუფლდება.

`state` დაბრუნებენ სელექტორსა და არხებს შორის გაზიარებულ `sel_state::SelState`-ს; სხვა სხილი შეუძლია მას დააკვირდეს მოლოდინის მდგომარეობას (`is_waiting_sc`), რადგან სელექტორი თავად არ არის სხილ-გარე.

როდესაც რამდენიმე მიმღები ერთი ტიპისაა, შესაძლებელია `TypedSelect`-ის გამოყენება: ის ხელმოწერაში ფიქსირებს მიმღების ტიპს; შესრულების დროს ეს არის `SelectMode::Rr`-ზე მომუშავე `Select` — სლოტები, ბიტოვანი რვეული, ერთტიპიური სკანირება და აღვიძების პროტოკოლი სრულად ემთხვევა; ტიპის პარამეტრი მხოლოდ კომპილაციის დროს უარყავს განსხვავებული ტიპის მიმღებებს. ინტერფეისი `Select`-ის იდენტურია: `add`, `remove`, `active_cnt`, `try_select`, `select`, `select_timeout`, `select_async`, `select_with_timer`; `rt`-ის ქვეშ დამატებით არის `select_timeout_async`. `TypedToken::slot_idx` აჩვენებს სლოტის იდექსს, `recv(&R)` ამოიღებს შეტყობინებას.

ქვემოთ მოცემული დემონსტრაცია შეესაბამება `examples/typed_select.rs`-ს:

```rust
//! ილუსტრირებს ტიპის ფიქსირებული `TypedSelect`-ის გამოყენებას იმავე ტიპის არხებზე.

use hio_chan::{TypedSelect, mpsc};

fn main() {
  let (tx0, rx0) = mpsc::bounded_block_async::<u32>(4);
  let (tx1, rx1) = mpsc::bounded_block_async::<u32>(4);
  let rx_li = [rx0, rx1];

  let mut sel = TypedSelect::new();
  for rx in &rx_li {
    sel.add(rx).expect("add");
  }

  tx0.send(1).expect("send on first ring");
  tx1.send(2).expect("send on second ring");

  let mut sum = 0;
  for _ in 0..2 {
    let tok = sel.select().expect("one item per ring");
    let idx = tok.slot_idx();
    sum += tok.recv(&rx_li[idx]);
  }
  assert_eq!(sum, 3);
}
```

`Multiplex::new()` isomorphic multi-stream mux-ს ქმნის; `bounded_tx`, `bounded_tx_with_weight` მოგზავნის ბოლო წერტილებს აკავშირებს და `MTx`-ს ბრუნვს. ბლოკირებული drain: `try_recv`, `recv`, `recv_timeout`; async drain: `recv_async`, `recv_with_timer`; `recv_timeout_async` `rt`-ზე ტაიმერის ციკლს ხელახლა იყენებს. თითო არხი თითო ციკლში წონის ტოლ შეტყობინებებს მაქსიმუმ ვარდებს; `DEFAULT_WEIGHT` 128-ია.

### ერთჯერადი არხი

`oneshot::channel()` აბრუნებს `(OneshotTx, OneshotRx)`. გამომგზავნი `send(self, val)` მხოლოდ ერთხელ იწვევება; მიმღები ბლოკირებით კითხვას ახორციელებს `try_recv`, `recv` ან `recv_timeout`-ით, ან პირდაპირ გამოიყენება როგორც `Future`, ან ასინქრონულად ელოდება `recv_with_timer`-ით; `rt`-ის ჩართვის შემდეგ ხელმისაწვდომია `recv_timeout_async` და `bind_ui_wake`.

`OneshotPool::new(cap)` მაქსიმუმ `cap` ბირთვს კეშში ინახავს; `channel()` კეშიდან იღებს და დასრულების შემდეგ უკუნის; შემდეგი მოთხოვნები კეში ბირთვების ხელახლა გამოყენებას უპირატესობას ანიჭებს.

### დახურვის ბროდკასტი

`mpsc::null_block()`, `mpsc::null_async()`, `mpmc::null_block()`, `mpmc::null_async()` `CloseHandle`-სა და მიღების ბოლო წერტილს ბრუნვს.

`CloseHandle` კლონირებადია; `tx_cnt` დაბრუნებენ დარჩენილი ხელსახედების რაოდენობას; `close` ექსპლიციურად ანებს მიმდინარე ხელსახედს. გაგზავნის ხელსახედის `is_closed` აبلغებს ყველა მიღების ენდპოინტის გასვლას. ბოლო ხელსახედის გათავისუფლებისას მიღების ენდპოინტის `recv` დაბრუნებენ დახურვის შეცდომას.

### მოლოდინის ჯგუფი

`WaitGroup::new`, `with_data`, `with_threshold` ქმნის დალოდვის ჯგუფს; `guard`-იდან წარმოიქმნება `WaitGuard` — გარდის დესტრუქციისას მთვლელი ერთით მცირდება; `set_threshold` დინამიკურად ცვლის აღვიძების ზღურბლს; `cnt`, `is_ready`, `data`, `wait`, `wait_timeout`, `wait_async` — მონაცემთა მოთხოვნა და დალოდება; `rt`-ის ჩართვის შემდეგ დამატებით არის `bind_ui_wake`.

`InlineWaitGroup` constant generic-ით threshold-ს განსაზღვრავს; გულისხმობს `add`, `done`, `done_many`, `cnt`, `is_ready`, `wait`, `wait_timeout`; თავად სტრუქტურაში ჩასმადია.

### მეხსიერების გაზომვა

`examples/mem_audit.rs` მრიცხავ ალოკატორს აყენებს; თითო არხისთვის აბეჭდებს სამ ზუსტ ჰეპ ალოკაციის მოვლენას: კონსტრუქციის შემდეგ, ერთი შეტყობინების გაგზავნის შემდეგ, და drain-ის შემდეგ დარჩენილი spare ბლოკები.

```sh
cargo run -p hio_chan --example mem_audit
```

ინლაინი ნაწილი `size_of`-ით ცალკე ბეჭდვით. Bounded რინგი და შეტყობინების ბლოკები ჰეპ ნაწილშია; handle-ები და split-lane მასივები ინლაინი ნაწილშია.

### ერთიანი ოპერაციები და შეცდომები

`BlockTx`, `BlockRx`, `AsyncTxOp`, `AsyncRxOp` ჯენერიკულ კოდს ერთიანულად მართავს ანალოგიურ ბოლო წერტილებს.

შეცდომები ოპერაციის მიხედვით განვავლობს: `TrySendErr`-ს აქვს `Full`, `Closed`; `SendErr` მიღების ყველა ბოლო წერტილის დახურვას ნიშნავს; `SendTimeoutErr`-ს აქვს `Timeout`, `Closed`; `TryRecvErr`-ს აქვს `Empty`, `Closed`; `RecvErr` მოგზავნის ყველა ბოლო წერტილის დახურვას ნიშნავს; `RecvTimeoutErr`-ს აქვს `Timeout`, `Closed`. გაგზავნის უგზოდო შეცდომები `into_inner`-ით შეტყობინებას დააბრუნებენ.

## წარმადობის შეფასების დეტალები

${ ./bench/detail.md }
