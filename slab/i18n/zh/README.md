# hio_slab

hio 运行时的低内存基础层，为单核事件循环提供侵入式等待链、分页管理的在途槽、边沿后端共享的就绪键，以及信号订阅槽表。

完成型系统调用在返回前一直持有缓冲区与平台结构，任务却可能先被取消；调度器还要按先进先出顺序排空唤醒器，并把内核只报告一次的边沿事件留在用户侧。这些结构都只属于一个核心，不跨线程共享。

## 性能评测

${ ./bench.md }

## 核心特点

- 侵入式等待链：`LinkNode` 占 16 字节，由前后指针与固定偏移定位；链表不持有元素，`DrainGuard` 用哨兵实现重入安全的先进先出排空，回调可以在哨兵之后继续入队。
- 在途槽：`InFlightSlot` 恰好 64 字节，`SlotCtx` 位于偏移 0，平台覆盖结构可以把槽地址直接交给内核。
- 孤儿载荷：取消时尺寸不超过 24 字节且对齐不超过 8 字节的载荷内联存放，其余载荷装箱；两者都在完成到达时才释放，析构仍留在属主核。
- 分页板：每页 4KB、容纳 64 个槽，`hio_trait::BitDir` 把首个位图字内联，各用一次 `trailing_zeros` 找到空页与空槽。
- 自适应回收：`PagedSlab::reclaim_idle` 用 `hio_trait::EwmaWatermark` 估计活跃槽数，只释放掩码全满的页。
- 防 ABA：回收页时按回绕规则推进 `gen_floor`，新页从更新的代号开始，迟到完成不会命中复用槽。
- 分代稠密槽表：`GenSlab<T>` 用 `entry_li` 稠密存值，空闲索引作为链表串入空槽自身，`u64` 载荷时每槽只占 16 字节；按键 O(1) 解析。`iter` / `iter_mut` 带键遍历；代号到顶后回绕到 1，槽位永远可复用，`reset` / `drain` 为每个索引保留独立的下一世代，重建时旧键失效。
- 扁平槽表：`Slab<T>` 用 `u32` 下标寻址，值连续存放，空闲索引串入空槽自身，插入复用最近的洞；`with_capacity` 预分配容量，`drain_vec` 一次取出全部在用值并重置槽表；句柄不带代号，交给已有引用计数保护的属主使用，稳态不分配。
- 弱钩子表：`WeakHookList<T>` 把弱钩子升级到复用的强句柄缓冲区，稳态轮次不分配；`take_live` / `give_back` 让回调在借用之外执行，`has_reclaim` 让空闲循环判断是否仍要唤醒。
- 缓冲恢复守卫：`RawGuard` 与各类型化守卫位于 `hio_trait`，在析构或显式复原时重建令牌；槽表本身不依赖缓冲契约的实现。
- 延后工作队列：`DeferQueue<O, T>` 用 `RefCell` 保存本核待执行项，句柄在循环被借用时析构，就把释放工作排到下一轮；排空先整体取出队列，回调可重入入队。
- 就绪键：`ReadyKey` 把槽索引与代号压进一个 64 位字，`encode` / `decode` 是 epoll `udata`、kqueue `udata` 与完成键共享的 ABI；`GEN_MAX` 与 `READY_PER_SEG` 固定代号上限与每段槽数。
- 信号槽表：`SignalTable` 用 8 字节 `ReadyKey` 复用槽位，按信号种类维护本核 arm 计数，并缓存待投递信号、错误与唤醒器；释放只需一次查找。
- 可移植底座：以 `#![no_std]` + `alloc` 编译，除 `hio_trait` 外不引入任何锁、原子或跨核共享类型；只有 Unix 与 Windows 使用平台分配和虚拟内存提交，无操作系统目标回退到全局分配器。
- 分页代际对象槽表：`PagedGenSlab<T>` 以 `[MaybeUninit<T>; 64]`、64 位占用位图 `occ` 与层级位图 `hole`（`BitDir`）存放任意值 `T`，省去 `Option<T>` 判别式开销；`reclaim_idle` 与 `PagedSlab` 共用 EWMA 水位，突发负载后保留页而不是立即反复开关。
- 编译期布局：关键结构由 `assert_size!` 与 `assert_align!` 固定字节尺寸与对齐。

## 特性门控

- `std`（默认）：仅透传 `hio_trait/std`，宿主构建行为不变。
- 关闭默认特性后，crate 以 `#![no_std]` + `alloc` 编译，可在 `target_os = "none"` 上复用；平台虚拟内存提交退化为全局分配器。

## 文件布局

- `src/lib.rs`：模块导出，公开类型都从 crate 根导入。
- `src/list.rs`：`LinkNode`、`IntrusiveList` 与 `DrainGuard`。
- `src/slot.rs`：64 字节 `InFlightSlot`、代号键与孤儿载荷上下文。
- `src/paged.rs`：4KB 页、两级位图与页级回收。
- `src/paged_gen.rs`：64 槽 `[MaybeUninit<T>; 64]` 分页代际槽表 `PagedGenSlab<T>` 与 `SlabKey`。
- `src/gen_slab.rs`：代际稠密槽表 `GenSlab<T>`。
- `src/slab.rs`：`u32` 下标寻址的扁平槽表 `Slab<T>`。
- `src/defer.rs`：本核延后工作队列 `DeferQueue` 与属主判定 `DeferOwner`。
- `src/weak_hook.rs`：弱钩子表 `WeakHookList` 与空闲容量阈值 `IDLE_CAP`。
- `src/ready_key.rs`：`ReadyKey`、`GEN_MAX` 与 `READY_PER_SEG`。
- `src/signal.rs`：信号订阅槽表 `SignalTable` 与轮询结果 `SignalPoll`。
- `src/waker.rs`：单槽唤醒器 `WakerSlot`，以纯安全的 `Cell<Option<Waker>>` 供栈上等待节点在借用外替换与取回唤醒器。
- `src/weak_hook.rs`：`WeakHookList<T>` 弱钩子注册表，支持剪除、排空与空闲容量回收。
- `examples/slab_basic.rs`：完整可运行演示。

## 使用与接口

```rust
//! 演练 `hio_slab` 的基础构件：侵入式等待链与分页在途槽。

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::Waker,
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  SLOT_PER_PAGE, SlotState,
};

/// 载荷超过 24 字节的内联孤儿上限，并通过 `Rc` 使其为 `!Send`。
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

/// 在固定偏移处内嵌链接节点的等待者。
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

// SAFETY: `Waiter` 整个生命周期内 `node` 都保持该字节偏移，
// 且每个已链接的等待者都放在固定的 `Box` 中，不会移动。
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // 侵入式链：固定的等待者从尾部入队，守卫按先进先出顺序排空，
  // 析构时把哨兵从链上摘下。
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: 装箱的等待者在整个排空期间保持固定，
    // 且只被链接进此链一次。
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: 哨兵在守卫存活期间保持固定，初始未链接，
  // 且守卫析构时链表不被借用。
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: 被弹出的等待者仍由 `waiter_li` 持有，其生命周期长于循环，
    // 并使其保持固定。
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // 在途槽：独立槽演示 `arm`；分页槽表发放带代际保护的键，
  // 并回收完全空闲的页。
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

  // 丢弃的 future 交出大于内联缓冲的载荷。槽将其装箱，
  // 只在内核完成到达时才释放。
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    let (released, displaced) = slot.abandon(orphan);
    assert!(!released);
    drop(displaced);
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
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );
}
```

完整演示见 [examples/slab_basic.rs](https://atomgit.com/anydb/hio-core/blob/main/slab/examples/slab_basic.rs)。

## 接口

### 侵入式链表

`LinkTarget` 标明内嵌 `LinkNode` 的字节偏移 `NODE_OFFSET`；值一旦入链就必须保持固定地址，演示用 `Box` 加 pin 做到。

`IntrusiveList<T>` 不拥有元素，只改写节点指针。

- `new` / `is_empty`：创建空链与判空。
- `push_back` / `push_front`：在尾部或头部入链，调用方保证目标固定且未链入其他链。
- `peek_front`：读取链首目标而不摘链。
- `pop_front` / `pop_back`：摘链并返回目标。
- `remove`：常数时间摘除指定目标，未入链时返回 `false`。
- `detach_all`：常数时间取走整条链，原链清空。

`DrainGuard::new` 在链尾挂上哨兵，`pop_next` 依次返回哨兵之前的元素；守卫析构时摘掉哨兵。排空期间回调只能 `push_back` 或 `remove`，新元素落在哨兵之后，不会延长本轮。

### 在途槽

`SlotState` 为 `Free`、`Submitted`、`Waiting`、`PendingNotif`、`Completed`、`Orphan` 与 `OrphanNotif`。

`InFlightSlot` 固定 64 字节，状态与孤儿标记压在同一字节。

- `new`：创建指定代号的空闲槽。
- `arm`：槽从空闲进入 `Submitted`，记录操作类型与辅助标记。
- `register_waker` / `complete` / `complete_notif`：登记唤醒器、应用完成；两段式操作先进入 `PendingNotif`，第二段完成再唤醒。
- `take_result`：完成后取出结果码与完成标志。
- `abandon`：任务被丢弃时移交载荷；尺寸不超过 24 字节且对齐不超过 8 字节的载荷内联存放，其余装箱，完成到达才析构。返回 `(可立即释放, 停放唤醒器)`，唤醒器交还调用方在借用外析构。
- `abandon_keep_ctx`：内核仍持有上下文覆盖结构时只改状态，不写载荷；同样返回 `(可立即释放, 停放唤醒器)`。
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`：读取状态、标记与代号。
- `ctx_raw_ptr` / `raw_ctx_ptr`：取得上下文原始地址；`gen_raw` 不形成引用地读取代号。

`SlotCtx` 是 32 字节联合体，偏移 0 与槽地址重合。载荷写入、析构与平台覆盖视图都由 `InFlightSlot` 内部完成。

- `is_inline`：判断载荷能否内联存放。

`SlotKey` 由 `idx` 与 `r#gen` 组成，`encode` / `decode` 在 64 位字与键之间转换。`CompleteAction` 为 `None`、`Wake` 与 `ReleaseSlot`。

### 分页板

`PagedSlab` 以 4KB 页管理 64 个在途槽，`SLOT_PER_PAGE` 为每页槽数，`Page` 是页布局类型，编译期断言为 4096 字节且对齐 4096。

- `new` / `with_min_keep_page`：创建表，并设定至少保留的页数。
- `alloc` / `free` / `free_take_waker`：分配已装载的槽并返回键，或按键释放；取消路径用 `free_take_waker` 取回停放唤醒器，在借用外析构。释放后代号回绕推进，槽位总会回到空闲位图。
- `get_ptr_checked` / `get_checked` / `get_checked_mut`：按键取得原始指针、共享视图或独占视图；过期键返回 `None`。
- `reclaim_idle`：接收单调纳秒时钟，按 EWMA 目标释放全空页并返回页数。
- `live_slot_cnt` / `live_page_cnt` / `gen_floor`：活跃槽数、活跃页数与新页代号起点。

### 分页代际对象槽表

`PagedGenSlab<T>` 以 `[MaybeUninit<T>; 64]` 配合位图 `occ`、`Page::drop` 析构守卫与层级位图 `hole`（`BitDir`）管理任意对象 `T`，并随页级回收自动释放全空页。

- `new`：创建空表。
- `insert` / `try_insert_with`：分配槽并生成代际保护键 `SlabKey`；后者支持在构造期间按预设键绑定外部资源并在失败时零泄漏回滚。
- `remove` / `get` / `get_mut`：按键检验代际后移出或借用值，旧代际键返回 `None`。
- `reclaim_idle(now_ns)` / `reclaim_idle_with(now_ns, on_free_page)`：按 EWMA 水位释放超出平滑需求的全空页，按回绕规则推进 `gen_floor` 防止 ABA，后者额外向调用方通告已归还页下标。
- `iter_mut` / `len` / `is_empty` / `capacity` / `page_cnt`：遍历活值、查询规模与底层页数。

### 分代稠密槽表

`GenSlab<T>` 按下标稠密存放值，空闲索引串入空槽自身，查找只做一次代号上限检查与一次状态比较。

- `new` / `with_gen` / `with_gen_max`：创建表，可设定新槽的代际下界或回绕上限；下界或上限不在 `1..=GEN_MAX` 内、下界高于上限时在调用点 panic，常量调用在编译期报错。
- `insert` / `remove`：插入返回值与键，或按键取回值；键的代号不匹配时 `remove` 返回 `None`。
- `get` / `get_mut` / `contains`：按键解析到活值；过期键与表外下标都返回 `None`。
- `iter` / `iter_mut`：带键遍历活值。
- `len` / `is_empty` / `slot_cnt`：活值数量、判空与已分配槽数。
- `reset` / `drain`：清空并释放槽数组，同时为每个索引记录独立的下一世代（按索引取用，未重建的尾部保留到该索引重建），重置前仍有效的键在对应索引首次重建时失效。

代号到 `GEN_MAX` 后回绕到 1，槽位始终可复用，不会因代际耗尽而泄漏。

### 扁平槽表

`Slab<T>` 按 `u32` 下标稠密存放值，空闲索引串入空槽自身；句柄不带代号，由属主自己的引用计数保证复用安全。

- `new`：创建空表。
- `insert` / `remove`：绑定值并返回下标，或按取回值；失效下标返回 `None`。
- `get` / `get_mut`：按下标解析到活值。
- `clear`：释放全部值并把槽还回空闲表。
- `len` / `is_empty` / `slot_cnt`：活值数量、判空与已分配槽数。

### 延后工作队列

`DeferOwner` 判定队列项所属的属主：`Weak<T>` 在强计数归零后失效，`Rc<T>` 恒为存活，`()` 表示不区分属主；`is_alive` / `same_owner` 供剪除与排空使用。

`DeferQueue<O, T>` 保存 `(属主, 项)`，以 `Cell<bool>` 镜像非空状态，判空不借用队列。

- `new`：创建不分配的空队列。
- `push`：为指定属主追加一项。
- `is_empty` / `len`：队列是否为空与实际项数。
- `retain_other`：丢弃指定属主的项，保留同一线程上其他循环的项，供循环关闭时使用。
- `drain_with`：整体取出队列，对存活属主逐项执行回调；回调内可再次 `push`，新项留到下一轮。
- `take_all`：取走全部项（含属主已失效的）。

### 弱钩子表

`WeakHookList<T: ?Sized>` 以 `Weak` 注册钩子，支持 `Weak<dyn Trait>`，不延长属主寿命；强句柄缓冲区跨轮复用，仅在列表为空且容量超过 `IDLE_CAP`（8）时释放。

- `new`：创建不分配的空表。
- `register` / `register_rc`：分别从 `Weak<T>` 或 `&Rc<T>` 注册。
- `is_empty` / `len`：注册数量，含已失效项。
- `take_live` / `give_back`：把存活钩子升级进临时缓冲区，并在借用结束后归还；回调可在这两步之间安全地重入循环。
- `drain_with`：在内部完成升级、执行与归还，回调期间不得重入。
- `has_reclaim`（要求 `T: ReclaimHook`）：任一存活钩子仍持有可回收内存，供空闲循环决定是否继续安排回收。
- `has_idle_capacity` / `reclaim_idle`：按 `IDLE_CAP` 报告并释放多余缓冲区；`has_idle_capacity_with` 与 `reclaim_idle_with` 接受自定义阈值。
- `clear`：丢弃全部钩子与缓冲区。

### 就绪键

`ReadyKey` 由 `idx` 与 `r#gen` 组成，`encode` / `decode` 在 64 位字与键之间转换，是 epoll 的 `udata`、kqueue 的 `udata` 与完成键共享的 ABI。

- `new`：打包槽索引与代号。
- `encode` / `decode`：在 `u64` 与键之间转换，代号放在高 32 位。
- `GEN_MAX`：代号上限（2³¹ − 1）；到达后回绕到 1 继续交付，槽位不退役。
- `READY_PER_SEG`：每段 64 个就绪槽，供后端自行分配槽数组时使用。

`SignalTable` 保存信号订阅槽位，`open` / `release` / `poll_next` / `clear_waker` 统一使用 8 字节 `ReadyKey`；`release` 单次查找完成校验与释放，`poll_next` 先交付缓存的信号，再交付错误，最后登记唤醒器并返回 `Pending`。

## 性能评测明细

${ ./bench/detail.md }
