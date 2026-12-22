//! 在进程内可写切片上初始化共享内存环。
//!
//! 真实跨进程场景里这块内存来自 `mmap` 或 `MapViewOfFile`；这里用 128 字节
//! 对齐的栈缓冲区演示同一套 `init_in_slice` / `attach_raw` 接口。

use core::mem::MaybeUninit;

use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Region([MaybeUninit<u8>; 8192]);

fn main() {
  let mut region = Region([MaybeUninit::uninit(); 8192]);
  let cap = 8;
  let need = ShmSpscRing::<u64>::required_byte_len(cap).unwrap();
  assert!(need <= region.0.len());

  let ring = ShmSpscRing::<u64>::init_in_slice(&mut region.0, cap).unwrap();
  ring.try_push(7).unwrap();
  assert_eq!(ring.try_pop(), Some(7));
  assert!(ring.is_empty());
}
