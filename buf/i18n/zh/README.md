# hio_buf

hio 运行时的缓冲区基础层，为单核事件循环提供对齐存储、紧凑视图、非原子本地属主、页对齐页块池，以及免装箱的读写组合器。

完成型读写调用在内核持有缓冲区期间，用户态不能留下独占指针，返回后缓冲区还要原样交回。`hio_buf` 把这些约束固化成类型：地址在生命周期内稳定，所有权整体交出再重建，失败或取消都不泄漏分配。

## 性能评测

${ ./bench.md }

## 核心特点

- 交接不留别名：令牌持有整块属主，内核使用期间没有悬空引用。
- 地址稳定：内联负载在交给内核前提升到共享块，移走令牌不会让指针失效。
- 紧凑视图：偏移用 `u32` 保存，重复切分不再分配。
- 非原子计数：单核内用普通整数维护属主数，省掉原子指令。
- 紧凑可变属主：`LocalBufMut` 用带标记的 `Backing` 把“裸分配”与“共享头”压在 32 字节内，前沿回收不再需要单独的基址字段。
- 单次分配冻结：`LocalBufMut::with_shared_cap` 直接分配头与负载，之后 `freeze` 只移交已有头，省掉第二次分配。
- 活跃块统计：`BufPool::total_live_block_cnt` 汇总五个尺寸类的在用块数。
- 池化零拷贝：冻结只移交所有权，块在最后一个视图释放时归还，头部在池内缓存复用，稳态冻结不分配。
- 紧凑池化句柄：`PooledBuf` 与 `ManagedBuf` 固定 24 字节，长度与档位、槽位标记压进一个 `u32`。
- 空闲回收：按活跃高水位决定解除映射还是就地丢弃常驻页。
- 页大小统一：`page_byte` 读取进程基页，`io_align` 取基页与 `ALIGN_4K` 的较大者，`page_round_up` / `page_round_down` 供页块映射与回收跨度使用；Apple Silicon 的 16 KiB 页不会被当成 4 KiB。
- 失败不丢缓冲区：组合器把错误与缓冲区一起交回。
- 默认 `no_std` + `alloc`：无操作系统目标也能编译，`std` 只追加标准库错误转换。

## 文件布局

- `src/lib.rs`：模块导出，全部公开类型从 crate 根导入。
- `src/error.rs`：`BufError` 与到 `io::Error` 的转换。
- `src/sys.rs`：私有系统调用与页大小缓存，大页提示、页块映射与释放、常驻页丢弃。
- `src/raw.rs`：`IoPair`。
- `src/aligned.rs`：`ALIGN_4K` 与 `AlignedBuf`。
- `src/slice.rs`：`Slice` 与读写两侧的切分扩展特征 `IoBufExt`、`IoBufMutExt`。
- `src/local/`：`LocalBuf`、`LocalBufMut` 与令牌 `LocalRaw`、`LocalMutRaw`。
- `src/pool/`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` 与 `CLASS_CNT`。
- `src/managed.rs`：`ManagedBufPool` 与 `ManagedBuf`，供网络后端的托管接收缓冲复用；`new` 在构造时把 `buf_len` 解析成尺寸类并缓存，`acquire` 直接用该档借块，超出最大档位时报告不支持。
- `src/comb.rs`：四个组合器特征，以及 `copy_managed` 与 `copy_managed_pooled`。
- `examples/buf_basic.rs`：完整可运行演示。

## 使用与接口

```rust
//! 走查 `hio_buf` 的核心：对齐存储与紧凑视图、非原子本地属主、
//! 页对齐的页块池，以及租借式流组合器，
//! 全部由分片模拟传输上的简易单文件执行器驱动。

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

/// 在当前线程把 `fut` 驱动到完成。
///
/// 下面的每个模拟传输都不等唤醒就结束，一个忙循环足够。
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// 分片来源：单次 `read` 最多交出 `frag` 字节。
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
    // SAFETY: 下面的复制恰好初始化 `0..take`，并由 `set_len` 发布同一范围。
    let head = unsafe { buf.as_uninit().as_mut_ptr().cast::<u8>() };
    // SAFETY: 从载荷内 `pos` 起有 `take` 个可读字节，
    // 目标缓冲持有 `buf_cap()` 个可写字节。
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: 上面的复制恰好初始化了前 `take` 个字节。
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

/// 分片去向：单次 `write` 最多接收 `frag` 字节。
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
      // SAFETY: 拆分后每个自有缓冲对应一个有效表项，
      // `take` 仍落在该可读区间内。
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` 是本次调用中唯一未还原的令牌。
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// 托管来源：`fill_buf` 借出至多 `frag` 字节的窗口。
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
  // 对齐存储与紧凑视图。`slice_mut` 打开可写窗口，
  // `read_exact` 填充它，`into_inner` 归还属主，随后 `slice`
  // 读取已初始化前缀，不再二次分配。
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // 两个自有缓冲合并成一个分散聚集向量，供单次调用使用。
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

  // 本地属主。冻结的前缀与冻结尾部共享同一次分配，
  // 切片不产生复制，块在成为唯一属主时被收回。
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

  // 页块池。取最小合适档位的一块，用分片读取填满并免复制冻结；
  // 冻结视图析构时块归还，空闲页块区在下一次修剪时解除映射。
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

  // 租借式组合器。`read_exact` 填满分片来源，`write_all` 排空分片去向，
  // `copy_managed_pooled` 让托管读取器的窗口流经同一个池化块。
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

完整可运行演示见 [examples/buf_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/buf/examples/buf_basic.rs)。

## 接口

### 对齐存储

`AlignedBuf` 的起始地址按 `ALIGN_4K`（4096 字节）对齐，结构体占 24 字节，供直接读写使用；它独占整块分配，可以跨线程移动，但不会共享可写字节。

- `try_with_cap` / `with_cap`：分配 `cap` 字节，可见长度为零；布局无法表示时前者返回 `BufError::CapOverflow`，后者直接恐慌。
- `with_zeroed`：分配 `cap` 字节并零初始化，可见长度等于容量。
- `from_slice`：分配并复制 `src`，可见长度等于切片长度。
- `cap` / `len` / `is_empty`：容量、可见长度与判空。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`：首字节地址与可见前缀。
- `clear` / `truncate` / `set_len`：隐藏全部字节、截断、调整可见长度；`set_len` 为 `unsafe`，调用方必须保证新长度不超过容量。

空值使用地址为 `ALIGN_4K` 的悬空指针，零长度切片仍然合法；`Deref`、`AsRef` 与 `AsMut` 都指向可见前缀。`IoBuf` 令牌是地址、容量与长度，`IoBufMut` 另把整段容量交给内核。

### 紧凑视图

`Slice<B>` 在底层缓冲区之上保存 `start..end`，两个偏移压成 `u32`，`Slice<Vec<u8>>` 在 64 位目标恰好 32 字节、32 位目标 20 字节，再次切分不分配。

- `Slice::new` 要求范围落在已初始化前缀内。`Slice::new_mut` 允许终点延伸至可写容量，起点仍不能超过已初始化长度。越界返回 `BufError::SliceOutOfBound`，末尾偏移超出 `u32` 时返回 `BufError::CapOverflow`。
- 需要保留池块或复用接收窗口时，用 `Slice::new_keep` 或 `Slice::new_mut_keep`。失败返回 `(BufError, B)`，原缓冲区保持不变。成功后用 `into_inner` 取回缓冲区。
- `start` / `end` / `range`：视图在底层缓冲区中的绝对偏移。
- `flatten`：把两层视图合并成一层，偏移相对最外层缓冲。
- `IoBufExt::try_slice` / `slice`：为每个只读缓冲区切出视图，`slice` 越界时恐慌。
- `IoBufMutExt::try_slice_mut` / `slice_mut`：为每个可写缓冲区切出可写视图。

`Slice` 实现 `IoBuf`、`IoBufMut` 与 `SetLen`：拆解时把底层地址前移到可见起点，令牌持有整块分配，还原时按令牌重建同一视图。

### 双段向量

`IoPair<A, B>` 是两个缓冲区的二元组，字段公开，一次调用即可提交两段。

- `new` / `into_inner`：包装与取回两个属主。
- `IoVecBuf`：`vec_len` 恒为 2，`total_len` 为两个已初始化长度之和，`into_raw_vec` 至多写两个表项。
- `IoVecBufMut`：`total_cap` 为两个容量之和，`into_raw_mut_vec` 至多写两个可写表项，`set_vec_len` 先填满第一段再分配第二段。

拆解第一个缓冲区后先由守卫持有令牌，第二个拆解恐慌时守卫把第一个还原，既不泄漏也不重复释放。

### 本地属主

`LocalBuf` 与 `LocalBufMut` 只属于一个核，引用计数放在 `Cell<u32>` 中，类型标记为既不 `Send` 也不 `Sync`。

`LocalBuf` 有三种存储方式：不超过 `INLINE_CAP`（23 字节）的负载放在值内；静态负载借用 `&'static [u8]`；更大的负载放进共享块。共享块有两种头：普通块把 16 字节 `RcShared` 与负载放在同一分配里，分离头 `DetachedShared` 单独分配，指向一块精确大小的裸块。只有 `LocalBuf` 实现 `Clone`：内联负载逐字节复制，静态负载共享，共享块加一。

`LocalBuf` 实现 `Deref<Target = [u8]>` 与 `AsRef<[u8]>`，`LocalBufMut` 另加 `DerefMut` 与 `AsMut<[u8]>`。

- `INLINE_CAP`：内联负载上限，常量 23。
- `new` / `from_static`：空值不分配，静态负载不复制。
- `copy_from_slice`：把负载复制进内联值或普通共享块。
- `from_vec`：不超过 `INLINE_CAP` 的负载复制内联；更大的负载直接接管 `Vec` 的堆分配，不复制也不重新分配；空向量按普通复制处理并自行释放。
- `len` / `is_empty` / `as_slice`：可见字节。
- `slice`：内联负载复制成新的内联值；静态与共享块零拷贝共享，共享块先加一再前移指针。
- `split_to` / `split_off`：在指定位置把可见字节一分为二，共享块只加引用并移动指针，内联负载就地复制。
- `try_into_mut`：仅当负载是普通共享块或分离头块且 `ref_cnt == 1` 时成功；内联、静态、仍有其他属主，以及池化块都原样返回。分离头块会同时脱离头部，按原始基址与容量恢复为无头可写缓冲。成功时 `len > 0` 从 `ptr` 到块尾都可写，`len == 0` 直接回收前缀。

`LocalBuf` 的 `IoBuf::into_raw` 把非空内联负载先提升到共享块，移走令牌不会让交给内核的地址失效；空内联返回长度为零的悬空地址。令牌 `LocalRaw` 完整持有原值，`from_raw` 直接取回。

`LocalBufMut` 没有内联路径，也不实现 `Clone`：`with_cap` 在 `cap > 0` 时直接分配恰好 `cap` 字节的无头裸块，不加任何头部，所以 4 KiB 请求正好命中分配器的 4 KiB 尺寸类；`cap == 0` 与 `new` 一样不分配。独享析构直接释放裸块。

- `new` / `with_cap` / `with_shared_cap`：创建空值、分配恰好 `cap` 字节的裸块，或一次性分配共享头与负载，供随后的 `freeze` 直接移交。
- 先按协议限制帧长，再用 `try_with_cap` 或 `try_with_shared_cap`。容量无法表示时返回 `BufError::CapOverflow`。共享块的负载长度须能放入 `u32`，头部和负载的总大小还须满足内存布局限制。内存分配失败仍由全局分配器处理。
- `len` / `cap` / `is_empty` / `remaining_mut`：可见长度、容量、判空与剩余可写。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：可见字节的读写与长度调整，`set_len` 为 `unsafe`。
- `clear`：隐藏全部字节，并在它是唯一属主时把块首空出的前缀算回容量；分离头块同时脱离头部，恢复为无头状态。
- `reserve`：剩余容量足够时不分配；是唯一属主且整块够用时把前缀搬回块首并回收前缀；否则分配新的裸块，容量取 `len + additional`、`GROW_MIN`（64）与旧容量两倍三者的最大值，再复制前缀。
- `put_slice` / `put_u8`：先确保空间再追加。
- `split_to_frozen` / `freeze`：把前 `at` 字节或整段冻结成只读 `LocalBuf`，与可变值共用同一块且范围不重叠；无头块首次共享时补上分离头，`freeze` 对不超过 `INLINE_CAP` 的负载改为复制内联并释放裸块。

`LocalMutRaw` 是交给内核的令牌；`LocalBufMut` 的 `into_raw` 交出其可见前缀，`into_raw_mut` 交出整段容量。

### 页大小与对齐

`ALIGN_4K`（4096）只是直接 I/O 的最小对齐，不等于内核基页：Apple Silicon 的基页是 16 KiB，部分 arm64 Linux 是 64 KiB。`PageArena` 的映射长度、`discard_range` 的回收跨度以及后端的 `F_NOCACHE`/直写偏移都必须按基页计算。

- `page_byte`：当前进程的基页，Unix 上由 `sysconf(_SC_PAGESIZE)` 解析；`feature = "std"` 时用 `OnceLock` 只缓存一次，`no_std + alloc` 构建每次查询、不使用 `OnceLock`；Windows、Miri 与裸机回退为 `ALIGN_4K`。
- `io_align`：`ALIGN_4K.max(page_byte())`，直接 I/O 与描述符级无缓存传输统一使用该粒度。
- `page_round_up` / `page_round_down`：把长度向上/向下取整到整基页；向上取整溢出时饱和到 `usize::MAX`，需要分配时仍由布局检查拒绝。
- `PageArena`：`try_new` 把容量向上取整到整基页，`len` 总是基页的整数倍；`discard_range` 只向内收缩到整基页，跨页范围不会误伤仍存活的子页数据。

### 页块池

`SizeClass` 是五档块大小，`CLASS_CNT` 为 5。

- `K1` / `K2` / `K4` / `K16` / `K64`：`block_size` 分别为 1、2、4、16 与 64 KB。
- `block_per_arena`：前三档每页块区 64 块，`K16` 为 32 块，`K64` 为 16 块。
- `arena_byte_len`：块大小乘块数，总是 4KB 的整数倍。
- `for_size`：能容纳该尺寸的最小档位，零或超过 64 KB 返回 `None`。

`PoolCfg` 描述回收策略，`new` 默认不保留页块区，连续两个空闲节拍后才回收。

- `with_min_keep_arena` / `min_keep_arena`：每档空闲时至少保留的页块区数量。
- `with_idle_tick_min` / `idle_tick_min`：连续空闲多少节拍后才允许回收。

`BufPool` 在单核内持有五档页块区，每个页块区直接从内核映射，块状态压进 `u64` 位图：前 64 个页块区的可用位内联在桶上，更多的放进补充位图。分配与归还是内联热路径；归还时只有页块区从全满变为有空块才写可用位，其余情况不碰位图。桶状态放在 `UnsafeCell` 中，每次操作只在同一调用内取一次独占借用并立即结束，既不会产生借用冲突，也不付 `RefCell` 的运行时检查；`handle_cnt` 置于结构体首字段，与 `Rc` 计数及首个桶的热字段共享首缓存行，归还路径先读它，再决定是否触碰空闲状态。

- `new` / `with_cfg` / `cfg`：创建池并读取或设定策略。
- `alloc` / `alloc_for`：借出指定档位或最小可容纳尺寸的块，后者对零与超大尺寸返回 `None`。
- `trim_idle_rss`：接收单调纳秒读数，按整数指数加权移动平均估计高水位，解除空闲页块区映射或就地丢弃常驻页，同时释放缓存的冻结头部，返回回收数量。
- `live_block_cnt` / `total_live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`：单档或全部活跃块、映射页块区与映射字节数。
- 克隆只增加句柄计数；最后一个句柄释放时，完全空闲的页块区立即解除映射，忙碌的页块区在最后一块归还时自行释放。
- `PoolInner` 实现 `ReclaimHook`，`BufPool` 的 `on_reclaim` 转发到 `trim_idle_rss`；`has_reclaim` 的判据与 `trim_idle_rss` 的稳态余量一致，稳态保留且已丢弃常驻页的页块区不算可回收，空闲循环可长眠。
- `reclaim_weak`：返回绑定共享池状态的 `Weak<dyn ReclaimHook>`。钩子随页块区存活，驱动注册回收钩子时无需再保留一个只为 `Weak` 而存在的 `Rc<BufPool>`。

`PooledBuf` 是借出的可写块，析构、冻结或令牌释放都会把块还回页块区。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：可见长度、块大小、档位与长度调整。
- `as_slice` / `as_mut_slice` / `set_len`：可见字节与 `unsafe` 长度调整。
- `as_uninit_mut` / `as_ptr` / `as_mut_ptr`：整块的未初始化视图与首字节地址，不受 `len` 截断；保留 headroom/tailroom 的调用方在 `len` 为零时也能直接寻址任意偏移，无需自行缓存基址。`as_uninit_mut` 是 `unsafe` 方法，调用方必须让可见前缀保持已初始化。
- `open_mut`：按需扩展可见长度到 `offset + need` 并返回可写切片，跳过已全块初始化块的重复清零；仅在曾通过未初始化视图写坏整块语义时才按需补零尾部未写区域。
- `freeze`：把可见字节冻结成 `LocalBuf`，头部换成带自定义释放回调的块头；头部从池内缓存取出，最后一个视图析构时归还并缓存，稳态冻结与释放都不分配。即使池句柄全部释放，块仍会还回正确的页块区，空值直接归还。
- 实现 `IoBuf`、`IoBufMut` 与 `SetLen`；令牌 `PooledRaw` 持有整块。

### 组合器

`ReadRentExt`、`WriteRentExt`、`ReadAtRentExt` 与 `WriteAtRentExt` 为所有对应流自动实现，返回原生 `impl Future`，不装箱。

- `read_exact`：把 `0..buf_cap()` 填满；首趟直接把缓冲区交给流、不套 `Slice`，填满即返回，只有部分读或 `Interrupted` 才进入续传循环；容量为零直接成功，超过 `u32::MAX` 在递交前拒绝；源提前结束报 `UnexpectedEof`，流把缓冲区改小报 `InvalidData`。
- `write_all`：写出整个已初始化前缀；首趟同样直接递交缓冲区，一次写完即返回；接收方一个字节都不接受报 `WriteZero`。
- `write_vec_all`：按 `total_len` 写完整个向量，部分写入后由内部游标隐藏已接受字节，下一轮从正确位置继续；返回 `(结果, 已接受字节数, 原向量)`，失败时同样给出已写前缀，调用方据此判断能否整段重放。
- `write_pair_all`：通过 `IoPair` 一次提交两段缓冲区；若传输层未接受任何字节且以 `Unsupported` 拒绝分散聚集写，则自动回退为两次顺序 `write_all` 并原样归还两块缓冲。
- `read_exact_at`：以 `&self` 从 `off` 起连续定位读取，偏移随进度前移；偏移相加超出 `u64` 报 `BufError::OffsetOverflow`。
- `write_all_at`：以 `&self` 定位写入整个已初始化前缀，允许同一句柄上对不相交区段并发写入。

各方法出错时缓冲区随错误一起返回。

### 托管复制

`copy_managed` 与 `copy_managed_pooled` 把托管读取器每次借出的窗口写进写出端，窗口先复制进暂存，再 `consume` 退役，然后才递交写出，因此写出不借用读取器的环形缓冲。

- 两者共用同一循环：暂存容量不足当前窗口时才重新获取，否则复用；窗口先原始复制进暂存并 `set_len`，再 `consume` 退役。
- `copy_managed`：首轮分配固定 64 KB 的无头 `LocalBufMut` 暂存。
- `copy_managed_pooled`：首轮按窗口尺寸从池中取最小可容纳的块，窗口变大时最多升到 `K64`，超出所有档位报 `InvalidInput`；暂存块来自池，失败或取消时直接归还。
- 两者都返回写出端接受的字节总数，计数超出 `u64` 报 `InvalidData`。

两者的区别只在暂存来源：前者自建堆块，后者复用池块。

### 特性与编译门控

默认启用 `std`；关闭后以 `#![no_std]` + `alloc` 编译，可在 `aarch64-unknown-none`、`x86_64-unknown-none` 等无操作系统目标上使用。

- `default = ["std"]`：保持宿主行为不变。
- `std`：仅追加 `std::io::Error` 的转换，以及透传 `hio_trait/std` 与 `thiserror/std`。
- Unix 的 `libc` 依赖关闭默认特性，`--no-default-features` 的 `#![no_std]` 构建因此可用。

无 `std` 时，`BufError` 仍可转换为 `hio_trait::IoError`，只有 `std::io::Error` 的转换被门控。裸机目标的页块分配走全局分配器的 `alloc_zeroed`，释放走 `dealloc`，`discard_chunk` 返回 `false`。

### 错误

`BufError` 有 `CapOverflow { cap }`、`SliceOutOfBound { start, end, limit }` 与 `OffsetOverflow { off, delta }` 三个变体。启用 `std` 时转换为 `io::Error` 统一映射到 `InvalidInput`；任何特性组合下都可转换为 `hio_trait::IoError`。

## 性能评测明细

${ ./bench/detail.md }
