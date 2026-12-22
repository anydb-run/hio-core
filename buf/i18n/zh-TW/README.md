# hio_buf

hio 執行時的緩衝區基礎層，為單核事件迴圈提供對齊儲存、緊湊檢視、非原子本地屬主、頁對齊頁塊池，以及免裝箱的讀寫組合器。

完成型讀寫調用在核心持有緩衝區期間，使用者態不能留下獨佔指標，回傳後緩衝區還要原樣交回。`hio_buf` 把這些約束固化成型別：位址在生命週期內穩定，所有權整體交出再重建，失敗或取消都不洩漏分配。

## 效能評測

${ ./bench.md }

## 核心特點

- 交接不留別名：令牌持有整塊屬主，核心使用期間沒有懸空參照。
- 位址穩定：內聯負載在交給核心前提升到共享塊，移走令牌不會讓指標失效。
- 緊湊視圖：偏移用 `u32` 保存，重複切分不再分配。
- 非原子計數：單核內用普通整數維護屬主數，省掉原子指令。
- 緊湊可變屬主：`LocalBufMut` 用帶標記的 `Backing` 把「裸分配」與「共用頭」壓在 32 位元組內，前沿回收不再需要單獨的基底位址欄位。
- 單次分配凍結：`LocalBufMut::with_shared_cap` 直接分配頭與負載，之後 `freeze` 只移交既有頭，省下第二次分配。
- 活躍塊統計：`BufPool::total_live_block_cnt` 彙總五個尺寸類的在用塊數。
- 池化零拷貝：凍結僅移交所有權，區塊在最後一個視圖釋放時歸還，頭部於池內快取複用，穩態凍結不分配。
- 緊湊池化句柄：`PooledBuf` 與 `ManagedBuf` 固定 24 位元組，長度與檔位、槽位標記壓進同一個 `u32`。
- 閒置回收：按活躍高水位決定解除映射還是就地丟棄常駐頁。
- 頁大小統一：`page_byte` 讀取行程基頁，`io_align` 取基頁與 `ALIGN_4K` 的較大者，`page_round_up` / `page_round_down` 供頁塊映射與回收跨度使用；Apple Silicon 的 16 KiB 頁不會被當成 4 KiB。
- 失敗不丟緩衝區：組合器把錯誤與緩衝區一起交回。
- 預設 `no_std` + `alloc`：無作業系統目標也能編譯，`std` 只追加標準函式庫錯誤轉換。

## 檔案配置

- `src/lib.rs`：模組匯出，全部公開型別從 crate 根匯入。
- `src/error.rs`：`BufError` 與到 `io::Error` 的轉換。
- `src/sys.rs`：私有系統呼叫與頁大小快取，大頁提示、頁塊映射與釋放、常駐頁丟棄。
- `src/raw.rs`：`IoPair`。
- `src/aligned.rs`：`ALIGN_4K` 與 `AlignedBuf`。
- `src/slice.rs`：`Slice` 與讀寫兩側的切分擴充特徵 `IoBufExt`、`IoBufMutExt`。
- `src/local/`：`LocalBuf`、`LocalBufMut` 與權杖 `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` 與 `CLASS_CNT`。
- `src/managed.rs`：`ManagedBufPool` 與 `ManagedBuf`，供網路後端的託管接收緩衝重用；`new` 在構建時把 `buf_len` 解析成尺寸類並快取，`acquire` 直接以該檔借塊，超出最大檔位時回報不支援。
- `src/comb.rs`：四個組合器特徵，以及 `copy_managed` 與 `copy_managed_pooled`。
- `examples/buf_basic.rs`：完整可執行示範。

## 使用與介面

```rust
//! 走查 `hio_buf` 的核心：對齊儲存與緊湊檢視、非原子本地屬主、
//! 頁對齊的頁塊池，以及租借式流組合器，
//! 全部由分片模擬傳輸上的簡易單檔案執行器驅動。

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

/// 在當前執行緒把 `fut` 驅動到完成。
///
/// 下面的每個模擬傳輸都不等喚起就結束，一個忙迴圈足夠。
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// 分片來源：單次 `read` 最多交出 `frag` 位元組。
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
    // SAFETY: 以下的複製恰好初始化 `0..take`，並由 `set_len` 發布同一範圍。
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: 從負載內 `pos` 起有 `take` 個可讀位元組，
    // 目標緩衝持有 `buf_cap()` 個可寫位元組。
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: 上面的複製恰好初始化了前 `take` 個位元組。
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

/// 分片去向：單次 `write` 最多接收 `frag` 位元組。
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
      // SAFETY: 拆分為每個自有緩衝對應一個有效表項，
      // `take` 仍落在該可讀區間內。
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` 是本次呼叫中唯一未還原的代幣。
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// 託管來源：`fill_buf` 借出至多 `frag` 位元組的視窗。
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
  // 對齊儲存與緊湊檢視。`slice_mut` 開啟可寫視窗，
  // `read_exact` 填滿它，`into_inner` 歸還屬主，隨後 `slice`
  // 讀取已初始化前綴，不再二次分配。
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // 兩個自有緩衝合併成一個分散聚集向量，供單次呼叫使用。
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

  // 本地屬主。凍結的前綴與凍結尾部共用同一次分配，
  // 切片不產生複製，塊在成為唯一屬主時被收歸。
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

  // 頁塊池。取最小合適檔位的一塊，用分片讀取填滿並免複製凍結；
  // 凍結檢視析構時塊歸還，閒置頁塊區在下一次修剪時解除映射。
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

  // 租借式組合器。`read_exact` 填滿分片來源，`write_all` 排空分片去向，
  // `copy_managed_pooled` 讓託管讀取器的視窗流經同一個池化塊。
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

完整可執行示範見 [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs)。

## 介面

### 對齊儲存

`AlignedBuf` 的起始位址按 `ALIGN_4K`（4096 位元組）對齊，結構體佔 24 位元組，供直接讀寫使用；它獨佔整塊分配，可以跨執行緒移動，但不會共享可寫位元組。

- `try_with_cap` / `with_cap`：分配 `cap` 位元組，可見長度為零；配置無法表示時前者回傳 `BufError::CapOverflow`，後者直接恐慌。
- `with_zeroed`：分配 `cap` 位元組並零初始化，可見長度等於容量。
- `from_slice`：分配並複製 `src`，可見長度等於切片長度。
- `cap` / `len` / `is_empty`：容量、可見長度與判空。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`：首位元組位址與可見前綴。
- `clear` / `truncate` / `set_len`：隱藏全部位元組、截斷、調整可見長度；`set_len` 為 `unsafe`，呼叫端必須保證新長度不超過容量。

空值使用位址為 `ALIGN_4K` 的懸空指標，零長度切片仍然合法；`Deref`、`AsRef` 與 `AsMut` 都指向可見前綴。`IoBuf` 令牌是位址、容量與長度，`IoBufMut` 另把整段容量交給核心。

### 緊湊視圖

`Slice<B>` 在底層緩衝區之上儲存 `start..end`，兩個偏移壓成 `u32`，`Slice<Vec<u8>>` 在 64 位目標恰好 32 位元組、32 位目標 20 位元組，再次切分不分配。

- `Slice::new` / `new_mut`：分別按已初始化前綴與可寫容量檢查範圍；越界回傳 `BufError::SliceOutOfBound`，末端偏移放不進 `u32` 時回傳 `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`：取回或借用屬主，後兩者會跳出視圖。
- `start` / `end` / `range`：視圖在底層緩衝區中的絕對偏移。
- `flatten`：把兩層檢視合併成一層，偏移相對於最外層緩衝。
- `IoBufExt::try_slice` / `slice`：為每個唯讀緩衝區切出視圖，`slice` 越界時恐慌。
- `IoBufMutExt::try_slice_mut` / `slice_mut`：為每個可寫緩衝區切出可寫視圖。

`Slice` 實作 `IoBuf`、`IoBufMut` 與 `SetLen`：拆解時把底層位址前移到可見起點，令牌持有整塊分配，還原時按令牌重建同一視圖。

### 雙段向量

`IoPair<A, B>` 是兩個緩衝區的二元組，欄位公開，一次調用即可提交兩段。

- `new` / `into_inner`：包裝與取回兩個屬主。
- `IoVecBuf`：`vec_len` 恆為 2，`total_len` 為兩個已初始化長度之和，`into_raw_vec` 至多寫兩個表項。
- `IoVecBufMut`：`total_cap` 為兩個容量之和，`into_raw_mut_vec` 至多寫兩個可寫表項，`set_vec_len` 先填滿第一段再分配第二段。

拆解第一個緩衝區後先由守衛持有令牌，第二個拆解恐慌時守衛把第一個還原，既不洩漏也不重複釋放。

### 本機屬主

`LocalBuf` 與 `LocalBufMut` 只屬於一個核，參照計數放在 `Cell<u32>` 中，型別標記為既不 `Send` 也不 `Sync`。

`LocalBuf` 有三種儲存方式：不超過 `INLINE_CAP`（23 位元組）的負載放在值內；靜態負載借用 `&'static [u8]`；更大的負載放進共享區塊。共享區塊有兩種頭：普通區塊把 16 位元組 `RcShared` 與負載放在同一分配裡，分離頭 `DetachedShared` 單獨分配，指向一塊精確大小的裸區塊。只有 `LocalBuf` 實作 `Clone`：內聯負載逐位元組複製，靜態負載共享，共享區塊加一。

`LocalBuf` 實作 `Deref<Target = [u8]>` 與 `AsRef<[u8]>`，`LocalBufMut` 另加 `DerefMut` 與 `AsMut<[u8]>`。

- `INLINE_CAP`：內聯負載上限，常數 23。
- `new` / `from_static`：空值不分配，靜態負載不複製。
- `copy_from_slice`：把負載複製進內嵌值或普通共享塊。
- `from_vec`：不超過 `INLINE_CAP` 的負載複製內嵌；更大的負載直接接管 `Vec` 的堆分配，不複製也不重新分配；空向量按普通複製處理並自行釋放。
- `len` / `is_empty` / `as_slice`：可見位元組。
- `slice`：內聯負載複製成新的內聯值；靜態與共享塊零複製共享，共享塊先加一再前移指標。
- `split_to` / `split_off`：在指定位置把可見位元組一分為二，共享塊只加參照並移動指標，內聯負載就地複製。
- `try_into_mut`：僅當負載是普通共享塊或分離頭塊且 `ref_cnt == 1` 時成功；內嵌、靜態、仍有其他屬主，以及池化塊都原樣回傳。分離頭塊會同時脫離頭部，按原始基址與容量恢復為無頭可寫緩衝。成功時 `len > 0` 從 `ptr` 到塊尾都可寫，`len == 0` 直接回收前綴。

`LocalBuf` 的 `IoBuf::into_raw` 把非空內聯負載先提升到共享塊，移走令牌不會讓交給核心的位址失效；空內聯回傳長度為零的懸空位址。令牌 `LocalRaw` 完整持有原值，`from_raw` 直接取回。

`LocalBufMut` 沒有內嵌路徑，也不實作 `Clone`：`with_cap` 在 `cap > 0` 時直接分配恰好 `cap` 位元組的無頭裸塊，不加任何頭部，所以 4 KiB 請求正好命中分配器的 4 KiB 尺寸類；`cap == 0` 與 `new` 一樣不分配。獨享析構直接釋放裸塊。

- `new` / `with_cap` / `with_shared_cap`：建立空值、分配恰好 `cap` 位元組的裸區塊，或一次性分配共享頭與負載，供隨後的 `freeze` 直接移交。
- `len` / `cap` / `is_empty` / `remaining_mut`：可見長度、容量、判空與剩餘可寫。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：可見位元組的讀寫與長度調整，`set_len` 為 `unsafe`。
- `clear`：隱藏全部位元組，並在它是唯一屬主時把塊首空出的前綴算回容量；分離頭塊同時脫離頭部，恢復為無頭狀態。
- `reserve`：剩餘容量足夠時不分配；是唯一屬主且整塊夠用時把前綴搬回塊首並回收前綴；否則分配新的裸塊，容量取 `len + additional`、`GROW_MIN`（64）與舊容量兩倍三者的最大值，再複製前綴。
- `put_slice` / `put_u8`：先確保空間再追加。
- `split_to_frozen` / `freeze`：把前 `at` 位元組或整段凍結成唯讀 `LocalBuf`，與可變值共用同一塊且範圍不重疊；無頭塊首次共享時補上分離頭，`freeze` 對不超過 `INLINE_CAP` 的負載改為複製內嵌並釋放裸塊。

`LocalMutRaw` 是交給核心的令牌；`LocalBufMut` 的 `into_raw` 交出其可見前綴，`into_raw_mut` 交出整段容量。

### 頁大小與對齊

`ALIGN_4K`（4096）只是直接 I/O 的最小對齊，不等於核心基頁：Apple Silicon 的基頁是 16 KiB，部分 arm64 Linux 是 64 KiB。`PageArena` 的映射長度、`discard_range` 的回收跨度以及後端的 `F_NOCACHE`/直寫偏移都必須按基頁計算。

- `page_byte`：當前行程的基頁，Unix 上由 `sysconf(_SC_PAGESIZE)` 解析；`feature = "std"` 時用 `OnceLock` 只快取一次，`no_std + alloc` 建置每次查詢、不使用 `OnceLock`；Windows、Miri 與裸機回退為 `ALIGN_4K`。
- `io_align`：`ALIGN_4K.max(page_byte())`，直接 I/O 與描述符級無快取傳輸統一使用該粒度。
- `page_round_up` / `page_round_down`：把長度向上/向下取整到整基頁；向上取整溢出時飽和到 `usize::MAX`，需要分配時仍由佈局檢查拒絕。
- `PageArena`：`try_new` 把容量向上取整到整基頁，`len` 總是基頁的整數倍；`discard_range` 只向內收縮到整基頁，跨頁範圍不會誤傷仍存活的子頁資料。

### 頁塊池

`SizeClass` 是五檔區塊大小，`CLASS_CNT` 為 5。

- `K1` / `K2` / `K4` / `K16` / `K64`：`block_size` 分別為 1、2、4、16 與 64 KB。
- `block_per_arena`：前三檔每頁塊區 64 塊，`K16` 為 32 塊，`K64` 為 16 塊。
- `arena_byte_len`：區塊大小乘區塊數，總是 4KB 的整數倍。
- `for_size`：能容納該尺寸的最小檔位，零或超過 64 KB 回傳 `None`。

`PoolCfg` 描述回收策略，`new` 預設不保留頁塊區，連續兩個閒置節拍後才回收。

- `with_min_keep_arena` / `min_keep_arena`：每檔閒置時至少保留的頁塊區數量。
- `with_idle_tick_min` / `idle_tick_min`：連續閒置多少節拍後才允許回收。

`BufPool` 在單核內持有五檔頁塊區，每個頁塊區直接從核心映射，塊狀態壓進 `u64` 位圖：前 64 個頁塊區的可用位內嵌在桶上，更多的放進補充位圖。分配與歸還是內嵌熱路徑；歸還時只有頁塊區從全滿變為有空塊才寫可用位，其餘情況不碰位圖。桶狀態放在 `UnsafeCell` 中，每次操作只在同一呼叫內取一次獨佔借用並立即結束，既不會產生借用衝突，也不付 `RefCell` 的執行時檢查；`handle_cnt` 置於結構體首欄位，與 `Rc` 計數及首個桶的熱欄位共享首快取行，歸還路徑先讀它，再決定是否觸碰閒置狀態。

- `new` / `with_cfg` / `cfg`：建立池並讀取或設定策略。
- `alloc` / `alloc_for`：借出指定檔位或最小可容納尺寸的區塊，後者對零與超大尺寸回傳 `None`。
- `trim_idle_rss`：接收單調奈秒讀數，依整數指數加權移動平均估計高水位，解除閒置頁區塊映射或就地捨棄駐留頁，同時釋放快取的凍結頭部，回傳回收數量。
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`：單檔或全部活躍區塊、映射頁塊區與映射位元組數。
- 複製只增加句柄計數；最後一個句柄釋放時，完全閒置的頁塊區立即解除映射，忙碌的頁塊區在最後一塊歸還時自行釋放。
- `PoolInner` 實作 `ReclaimHook`，`BufPool` 的 `on_reclaim` 轉發到 `trim_idle_rss`；`has_reclaim` 的判據與 `trim_idle_rss` 的穩態餘量一致，穩態保留且已丟棄常駐頁的頁塊區不算可回收，空閒迴圈可長眠。
- `reclaim_weak`：回傳綁定共用池狀態的 `Weak<dyn ReclaimHook>`。鉤子隨頁塊區存活，驅動註冊回收鉤子時無須再保留一個僅為 `Weak` 而存在的 `Rc<BufPool>`。

`PooledBuf` 是借出的可寫區塊，析構、凍結或令牌釋放都會把區塊還回頁塊區。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：可見長度、區塊大小、檔位與長度調整。
- `as_slice` / `as_mut_slice` / `set_len`：可見位元組與 `unsafe` 長度調整。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`：整塊的未初始化視圖與首位元組位址，不受 `len` 截斷；保留 headroom/tailroom 的呼叫端在 `len` 為零時也能直接定址任意偏移，無需自行快取基底位址。`as_uninit_mut` 是 `unsafe` 方法，呼叫端必須讓可見前綴保持已初始化。
- `open_mut`：依需求擴展可見長度至 `offset + need` 並返回可寫切片，跳過已全塊初始化的區塊以避免重複清零；僅在曾透過未初始化視圖破壞整塊語義時，才依需求補零尾部未寫區域。
- `freeze`：將可見位元組凍結成 `LocalBuf`，頭部換為帶有自訂釋放回調的區塊頭；頭部自池內快取取出，最後一個視圖析構時歸還並快取，穩態凍結與釋放皆不分配。即使池句柄全部釋放，區塊仍會歸還至正確的頁區塊，空值直接歸還。
- 實作 `IoBuf`、`IoBufMut` 與 `SetLen`；令牌 `PooledRaw` 持有整塊。

### 組合器

`ReadRentExt`、`WriteRentExt`、`ReadAtRentExt` 與 `WriteAtRentExt` 為所有對應流自動實作，回傳原生 `impl Future`，不裝箱。

- `read_exact`：把 `0..buf_cap()` 填滿；首趟直接把緩衝區交給流、不套 `Slice`，填滿即回傳，只有部分讀或 `Interrupted` 才進入續傳迴圈；容量為零直接成功，超過 `u32::MAX` 在遞交前拒絕；源提前結束報 `UnexpectedEof`，流把緩衝區改小報 `InvalidData`。
- `write_all`：寫出整個已初始化前綴；首趟同樣直接遞交緩衝區，一次寫完即回傳；接收方一個位元組都不接受報 `WriteZero`。
- `write_vec_all`：依 `total_len` 寫完整個向量，部分寫入後由內部游標隱藏已接受的位元組，下一輪從正確位置繼續；回傳 `(結果, 已接受位元組數, 原向量)`，失敗時同樣給出已寫前綴，呼叫方據此判斷能否整段重放。
- `write_pair_all`：透過 `IoPair` 一次提交兩段緩衝區；若傳輸層未接受任何位元組且以 `Unsupported` 拒絕分散聚集寫，則自動回退為兩次順序 `write_all` 並原樣歸還兩塊緩衝。
- `read_exact_at`：以 `&self` 從 `off` 起連續定位讀取，偏移隨進度前移；偏移相加超出 `u64` 報 `BufError::OffsetOverflow`。
- `write_all_at`：以 `&self` 定位寫入整個已初始化前綴，允許同一句柄上對不相交區段併發寫入。

各方法出錯時緩衝區隨錯誤一起回傳。

### 託管複製

`copy_managed` 與 `copy_managed_pooled` 把託管讀取器每次借出的視窗寫進寫出端，視窗先複製進暫存，再 `consume` 退役，然後才递交寫出，因此寫出不借用讀取器的環形緩衝。

- 兩者共用同一迴圈：暫存容量不足當前視窗時才重新取得，否則重用；視窗先原始複製進暫存並 `set_len`，再 `consume` 退役。
- `copy_managed`：首輪分配固定 64 KB 的無頭 `LocalBufMut` 暫存。
- `copy_managed_pooled`：首輪按視窗尺寸從池中取最小可容納的區塊，視窗變大時最多升到 `K64`，超出所有檔位報 `InvalidInput`；暫存區塊來自池，失敗或取消時直接歸還。
- 兩者都回傳寫出端接受的位元組總數，計數超出 `u64` 報 `InvalidData`。

兩者的區別只在暫存來源：前者自建堆塊，後者重用池塊。

### 特性與編譯門控

預設啟用 `std`；關閉後以 `#![no_std]` + `alloc` 編譯，可在 `aarch64-unknown-none`、`x86_64-unknown-none` 等無作業系統目標上使用。

- `default = ["std"]`：維持宿主行為不變。
- `std`：僅追加 `std::io::Error` 的轉換，以及透傳 `hio_trait/std` 與 `thiserror/std`。
- Unix 的 `libc` 相依性關閉預設特性，`--no-default-features` 的 `#![no_std]` 建置因此可用。

無 `std` 時，`BufError` 仍可轉換為 `hio_trait::IoError`，只有 `std::io::Error` 的轉換被門控。裸機目標的頁塊分配走全域配置器的 `alloc_zeroed`，釋放走 `dealloc`，`discard_chunk` 回傳 `false`。

### 錯誤

`BufError` 有 `CapOverflow { cap }`、`SliceOutOfBound { start, end, limit }` 與 `OffsetOverflow { off, delta }` 三個變體。啟用 `std` 時轉換為 `io::Error` 統一映射到 `InvalidInput`；任何特性組合下都可轉換為 `hio_trait::IoError`。

## 效能評測明細

${ ./bench/detail.md }
