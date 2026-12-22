[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_trait

เลเยอร์สัญญาแบบบริสุทธิ์ของ hio runtime ครอบคลุมการส่งมอบบัฟเฟอร์ การกระจาย-รวบรวม การจัดการชุดข้อมูล โทโพโลยีฮาร์ดแวร์ การปลุกข้ามคอร์ ตลอดจนอินเทอร์เฟซแพลตฟอร์ม โปรโตคอล และไดรเวอร์ไฟล์

ระหว่างที่ระบบเรียกแบบเสร็จสิ้นกำลังอยู่ระหว่างทาง บัฟเฟอร์ยังคงต้องถูกถืออยู่ ดังนั้น `IoBuf` จึงแยกบัฟเฟอร์ออกเป็นโทเคนผู้ถือครองกับที่อยู่ที่ความยาวที่เควอร์ต้องการ แล้วจึงสร้างบัฟเฟอร์กลับจากโทเคนเมื่อคำเรียกคืน

โทเคนที่มีโครงสร้างข้อมูลเดียวกันจะเขียนทับบัฟเฟอร์ฮีปเดิมโดยตรง โดยไม่มีการจัดสรรเพิ่มเติมทั้งตอนแยกและตอนสร้างกลับ เมื่อโครงสร้างข้อมูลของโทเคนไม่ตรงกันจะใช้ตารางโทเคนอิสระ และในเวลาวินด์ดาวน์จะกู้คืนข้อมูลที่แยกไปแล้ว

## ฟีเจอร์หลัก

- ตัว зависим нулево: ใช้เฉพาะไลบรารีมาตรฐาน ข้อผิดพลาดและการวินิจฉัยเขียนเอง เพื่อให้เลเยอร์บนส่งต่อได้แบบโปร่งใส
- จัดสรรเพิ่มเติมเป็นศูนย์สำหรับบัฟเฟอร์เดียว: การแยก `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String` และเฟรมความยาวคงที่กำหนดเองจะส่งผ่านสิทธิ์การถือครองเพียงอย่างเดียว
- เขียนทับคอนเทนเนอร์ ณ ที่: `Vec<B>` และ `Box<[B]>` จะเขียนทับบัฟเฟอร์ฮีปเดิมโดยตรงเมื่อโครงสร้างข้อมูลของโทเคนกับสมาชิกตรงกัน จัดสรรตารางโทเคนแยกเฉพาะเมื่อไม่ตรงกัน หากแพนิกในระหว่างแยกจะกู้คืนโทเคนที่เกิดขึ้นแล้วโดยไม่รั่วข้อมูล
- ไม่มีการแยกสาขาตามแพลตฟอร์ม: ไม่มีคอมไพล์แบบมีเงื่อนไขตามแพลตฟอร์ม การตรวจหา การตรึงคอร์ และการปลุก由各ระบบ backend ดำเนินการ
- ส่งออกระบบทางเดียว: ประเภทสาธารณะทั้งหมดนำเข้าจากรากของ crate โดยตรง เช่น `hio_trait::UdpBatch`
- ข้ออ้างเชิงโครงสร้างในเวลานี้คอมไพล์: `assert_size!` และ `assert_align!` ใช้ตรึงขนาดไบต์และ alignment ของโครงสร้างหลัก

## การใช้งานและอินเทอร์เฟซ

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

ดูเดโมเต็มได้ที่ [examples/raw_round_trip.rs](../../examples/raw_round_trip.rs)

## อินเทอร์เฟซ

ฟีเจอร์บัฟเฟอร์ กระจาย-รวบรวม และชุดข้อมูล均为 `unsafe`: ผู้ implement ต้องรับรองว่าที่อยู่นิ่งตลอดระยะเวลาที่กู้ยืม และโทเคนถือครองสิทธิ์การจัดสรรอย่างครบถ้วน

### การส่งมอบบัฟเฟอร์

`IoBuf` บัฟเฟอร์อ่านอย่างเดียว

- `as_init`: ส่วนหัวที่ initialize แล้ว
- `buf_ptr` / `buf_len` / `is_empty`: ที่อยู่ ความยาว และการตรวจสอบว่าว่างเปล่าของส่วนหัว
- `into_raw`: แยกเป็นโทเคนผู้ถือครอง ที่อยู่ และขนาด
- `from_raw`: สร้างบัฟเฟอร์กลับจากโทเคน รับโทเคนจากทั้งเส้นทางแยกแบบอ่านและเขียน

`IoBufMut` บัฟเฟอร์เขียนได้ ยื่นต่อจาก `IoBuf` และ `SetLen`

- `as_uninit`: วิวของ capacity ทั้งหมดที่ยังไม่ได้ initialize
- `buf_mut_ptr` / `buf_cap`: ที่เขียนได้และ capacity รวม
- `into_raw_mut`: แยกเป็นโทเคน ที่อยู่เขียนได้ และ capacity ทั้งหมด

`SetLen` ปรับความยาวที่ initialize แล้วซึ่งมองเห็นได้

- `set_len`: ความยาวใหม่ต้องไม่เกิน capacity และไบต์ที่อยู่ต่ำกว่าต้อง initialize แล้ว; บัฟเฟอร์ที่ไม่มี capacity เหลือจะคงส่วนทั้งหมดให้เห็น

`IoBuf` implement สำหรับ `Vec<u8>`、`Box<[u8]>`、`Box<[u8; N]>`、`String`、`&'static [u8]` และ `&'static str`; `IoBufMut` และ `SetLen` implement เฉพาะสามชนิดแรก

### กระจาย-รวบรวม (Scatter-Gather)

`IoSliceRaw` และ `IoSliceMutRaw` เป็น entry แบบ `#[repr(C)]` ที่ตรงกับ `iovec` แต่ละตัวมีค่าคงที่ entry ว่างชื่อ `EMPTY`; `WSABUF` มี layout ต่างกัน ต้องแปลงเป็นฟิลด์ ๆ

`IoVecBuf` เวกเตอร์บัฟเฟอร์อ่านอย่างเดียว

- `vec_len` / `total_len`: จำนวนสมาชิกและผลรวมความยาวที่ initialize แล้ว
- `into_raw_vec`: เขียน entry จำนวน `min(vec_len, dst_li.len())` คืนจำนวนที่เขียน
- `from_raw`: สร้างคอนเทนเนอร์กลับจากโทเคน

`IoVecBufMut` เวกเตอร์บัฟเฟอร์เขียนได้

- `vec_len` / `total_cap`: จำนวนสมาชิกและผลรวม capacity
- `into_raw_mut_vec`: เขียน entry ที่เขียนได้จำนวน `min(vec_len, dst_li.len())`
- `from_raw`: สร้างคอนเทนเนอร์กลับจากโทเคน
- `set_vec_len`: กระจายความยาวรวมตามลำดับ สมาชิกที่เหลือตั้งเป็นศูนย์

`[B; N]` วางโทเคนบนส택; `Vec<B>` และ `Box<[B]>` เขียนทับที่เดิมเมื่อ layout ของโทเคนกับสมาชิกตรงกัน สร้างตารางโทเคนแยกเฉพาะเมื่อไม่ตรงกัน

### การจัดการชุดข้อมูล

`UdpBatch` ชุดของ data packet ที่ส่งในคำเรียกเดียว

- `batch_len` / `batch_cap`: จำนวน data packet ปัจจุบันและจำนวน slot สูงสุด
- `into_raw_batch`: เขียน entry.Payload และที่อยู่อะдресพร้อมกัน จำนวนที่เขียนคือค่าต่ำสุดของ `batch_len`, ตาราง payload และตารางที่อยู่อะдрес
- `from_raw_batch`: สร้างชุดข้อมูลกลับจากโทเคน

`UdpBatchMut` ชุด data packet ที่รับในคำเรียกเดียว

- `batch_len` / `batch_cap`: จำนวน slot และจำนวน slot สูงสุด
- `into_raw_mut_batch`: เขียน entry.Payload ที่เขียนได้
- `from_raw_mut_batch`: สร้างชุดข้อมูลกลับจากโทเคน
- `set_batch_len`: ประยุกต์ metadata ตามลำดับ slot ท้ายที่ยังไม่ได้รายงานตั้งเป็นศูนย์ โดยไม่เปลี่ยน `batch_len`

`UdpPktMeta` metadata การเสร็จสิ้นของ data packet หนึ่ง

- `addr`: ที่อยู่อุปกรณ์ต้นทางเมื่อรับ หรือที่อยู่อะдресปลายทางเมื่อส่ง
- `len`: ความยาวของ payload
- `gso_seg`: ขนาดไบต์ต่อ segment ที่ offload ข้างรับรายงาน ไม่ใช่จำนวน segment
- `ecn`: บิต Explicit Congestion Notification ของ data packet

### โทโพโลยีฮาร์ดแวร์และการตรึงคอร์

`Topology` บรรยายคอร์โลจิกที่ process ใช้งานได้อย่างตามนโยบายการวางตำแหน่ง

- `probe`: ตรวจหาโทโพโลยีของเครื่อง
- `allowed_cpu_li`: เซตย่อยของคอร์ที่ process รันได้ สะท้อนข้อจำกัด `cpuset` และ `taskset` ของ container แล้ว
- `select_core_li`: เลือกคอร์ไม่เกิน `cnt` ตาม `Placement`; คืนตารางว่างเมื่อ `cnt` เป็น 0 หรือเซตที่ใช้ได้ว่าง
- `pin_current` / `pin_verify`: ตรึงเธรดปัจจุบันไปยังคอร์ที่ระบุ แล้วอ่านกลับเพื่อตรวจสอบ

`Placement` ค่าเริ่มต้นเป็น `PerfCoreFirst`: นำเธรดหลักของคอร์ประสิทธิภาพทั้งหมดก่อน แล้วจึงคอร์พลังงาน แล้วเติม SMT siblings ของทั้งสองประเภท; `Auto` เติมคอร์ก่อนใช้ sibling cores โดยไม่แยกคอร์ใหญ่เล็ก; `PinList` รักษาลำดับของผู้เรียก ตัดหมายเลขนอกเซตที่ใช้ได้ และเก็บเฉพาะการปรากฏครั้งแรกของเลขซ้ำ

`CpuInfo` บันทึก `id`, `kind` (`Perf` / `Eff`), `numa` และ `smt_group`; เธรดบนคอร์กายภาพเดียวกันใช้ `smt_group` ร่วมกัน `CoreId` และ `NumaId` เป็นประเภทตัวระบุที่สอดคล้องกัน

### การปลุกข้ามคอร์และตั๋วทำลาย (Drop Ticket)

แต่ละคอร์ถือครองสถานะงาน `!Send` ของตนแต่เพียงผู้หนึ่ง คอร์อื่นและเธรดภายนอกไม่สามารถปล่อยได้ `DropTicket` ส่ง pointer กับฟังก์ชันปล่อยกลับไปยังคอร์ที่สร้าง แล้วให้เธรดของคอร์นั้นดำเนินการ

- `RemoteWake`: `wake` คั่นวงจรเหตุการณ์ของคอร์เป้าหมาย; `wake_from_core` ค่าเริ่มต้นส่งต่อให้ `wake` backend สามารถ specialize ใช้เส้นทางส่งตรงได้
- `DropReturn::send_ticket`: ผู้ผลิตส่งตั๋วกลับไปยังคอร์เป้าหมาย; เมื่อล้มเหลวจะดึงตั๋วคืน สามารถลองใหม่หรือรอก่อนจะปล่อยเมื่อถึงคอร์เจ้าของได้
- `WakeSink`: คิวตั๋วฝั่งคอร์เป้าหมาย `drop_return` รับ handler ของผู้ผลิต `drain_ticket_li` ทำทีละใบและคืนจำนวน `has_pending` ให้ลูปหลักตัดสินใจว่าต้อง drain หรือไม่; closure ต้องดำเนินการหรือถือตั๋วไว้ ถ้าทิ้งจะรั่วการจัดสรรที่มันดูแล
- `DropTicket`: `new` แบบ unsafe ห่อ pointer กับฟังก์ชันปล่อย `exec_on_owner` ดำเนินการบนคอร์เจ้าของ; ไม่ใช่ทั้ง `Copy` และ `Drop` ตั่วใบเดียวกันไม่สามารถ execute ได้สองครั้ง การทิ้งคือ leak ชัดเจน ไม่ใช่การปล่อยแบบเงียบบนเธรดที่ผิด

### แพลตฟอร์มและเครือข่ายร่วม

`Platform` เลือก backend ครั้งเดียว และเชื่อมโยง `Topo`, `Wake` กับ `Driver`

- `probe_topo`: ตรวจหาโทโพโลยีฮาร์ดแวร์
- `new_driver`: สร้าง driver วงจรเหตุการณ์และ handle ปลุกตาม `DriverCfg` driver คืนกลับเป็น `Rc` และอยู่บนเธรดที่สร้างมัน

`IoDriver` ถูกขับเคลื่อนโดยเธรดคอร์เดียว

- `flush_submit`: ส่งคำขอที่ค้างในคิว คืนจำนวนที่ส่งให้ kernel; จำนวนที่ส่งต่อรอบกำหนดโดย `submit_all`
- `submit_wait`: ส่งก่อนแล้วรอจนเสร็จ `None` รอจนเสร็จ ปลุก หรือรับสัญญาณ `Some` กำหนดเวลา等待
- `reclaim_idle`: hook ทดสอบ reclaim ขณะว่าง ประมาณวินาทีละครั้ง ค่าเริ่มต้นคือ implementation ว่าง
- `local_wake`: รับ handle ปลุกของวงจรนี้

`DriverCfg` ระบุ capacity ของ ring ใช้ร่วมกันข้าม backend

- ค่าเริ่มต้น `sq_cap` เป็น 256 `cq_mult` เป็น 2 `fixed_fd_cap` เป็น 0 `submit_all` เป็น `true`
- `cq_mult` คืออัตราส่วน completion queue ต่อ submission queue; ค่ามากกว่า 1 ช่วยดูดซับ completion ที่เข้ามาเมื่อลูปกำลังยุ่ง
- เมื่อ `fixed_fd_cap` เป็น 0 จะปิด fixed registration ของ descriptor และ backend ย้ายไปใช้การส่ง descriptor ต่อ operation
- เมื่อ `submit_all` เป็น true จะส่งคำขอทั้งหมดในคิวต่อรอบ ไม่งั้นจะส่งเป็นชุด

`NetDriver` อยู่บน `IoDriver` ระบุเฉพาะ handle และ pool บัฟเฟอร์

- ประเภทที่เชื่อมโยง: `UnboundSock` (ย้ายข้ามเธรดได้), `Sock` และ `BufPool` (ที่ driver ถือไว้), `ManagedBuf` (ที่ดึงจาก pool)
- `sock_open` / `sock_adopt`: ตัวแรกเปิดและตั้งค่า handle ที่ยังไม่ได้ลงทะเบียนบนเธรดของ driver คืน `UnboundSock` ที่ย้ายข้ามเธรดได้; ตัวหลังรับต่อบนเธรดของคอร์เป้าหมาย แต่ละ handle รับต่อได้เพียงครั้งเดียว
- `sock_from_std_tcp` / `sock_from_std_udp`: รับต่อ handle จาก stdlib ที่เชื่อมต่อหรือ bind ไว้แล้ว โดยไม่เปิด descriptor ใหม่
- `buf_pool_new`: สร้าง pool บัฟเฟอร์จำนวน `buf_cap` แต่ละตัวความยาว `buf_len` ไบต์
- `sock_close`: ปิด handle เสร็จสมบูรณ์เมื่อ kernel ปล่อย descriptor แล้ว
- `sock_drop`: สัญญาการสลายตัวแบบซิงโครนัส ค่าเริ่มต้นจะทิ้ง handle ตรงๆ การสลายตัวระดับบนใช้ฟังก์ชันนี้ปลดปล่อยแบบ zero-allocation ใน thread ที่เรียกใช้ โดยไม่ต้องจัดคิวงาน และไม่บังคับให้ event loop ต้องทำงานอยู่; backend สามารถ override เพื่อคืน registry หรือ ready slot ได้ทันที

`Domain` เป็น `V4` / `V6` และ `from_addr` หาครอบครัวจากที่่ `SockType` เป็น `Stream` / `Dgram` `SockCfg` ระบุตัวเลือกตอนเปิด: `reuse_addr`, `reuse_port`, `nodelay`, `snd_buf`, `rcv_buf` และ `v6_only` ค่าเริ่มต้นทั้งหมดปิดหรือ `None` ให้ระบบตัดสิน

### โปรโตคอลอิสระเชิงตั้งฉากและไดรเวอร์ไฟล์

`TcpDriver` อยู่บน `NetDriver` ให้การใช้งานแบบสตรีมไบต์

- `tcp_bind` / `tcp_listen` / `tcp_local_addr` / `tcp_peer_addr` / `tcp_set_nodelay`
- `tcp_accept_unbound`: คืน handle ที่ยังไม่ได้ลงทะเบียนและที่อยู่ปลายทาง handle จะถูก `sock_adopt` รับต่อภายหลัง
- `tcp_connect` / `tcp_connect_with`: ตัวหลังอาจบรรทุก payload ส่วนแรกใน handshake; backend ที่ไม่รองรับจะส่งหลังเชื่อมต่อเสร็จ
- `tcp_recv` / `tcp_recv_vec` / `tcp_recv_managed`: ตัวสุดท้ายดึง `ManagedBuf` จาก pool โดยตรง ไม่คืนจำนวนไบต์แล้ว
- `tcp_send` / `tcp_send_vec` / `tcp_send_zc`: เมื่อ zero-copy ใช้ไม่ได้จะ fallback ไปส่งแบบปกติ คืนจำนวนไบต์ที่ส่งให้ kernel โดยไม่รับประกันว่าไม่คัดลอก
- `tcp_shutdown`: ปิดครึ่งหนึ่งหรือปิดทั้งตาม `Shutdown`

`AsDriverSock<D>` เปิด driver และ handle จาก wrapper socket: `driver` คืน `&Rc<D>` ส่วน `driver_sock` คืน `&D::Sock`

`KtlsKey` เก็บ key material สำหรับ kernel TLS offload: `version`, `cipher`, `key`, `key_len`, `iv`, `iv_len`, `salt` และ `seq`; `key_slice` / `iv_slice` คืนเฉพาะไบต์ที่ถูกต้อง; `Debug` ซ่อน key; ตอนทำลายเขียนศูนย์แบบ volatile `KtlsVersion` เป็น `Tls12` / `Tls13` และ `KtlsCipher` เป็น `Aes128Gcm` / `Aes256Gcm` / `Chacha20Poly1305`

`AsKtlsFd` ให้ offload แบบตัวเลือก: ค่าเริ่มต้น `ktls_raw_fd` คืน `None` และ `install_ktls` คืนว่าไม่รองรับ `&T` กับ `&mut T` ส่งต่ออัตโนมัติ

`UdpDriver` ให้ทั้งเส้นทาง async และ non-blocking

- `udp_bind` / `udp_connect` / `udp_local_addr`; หลัง connect สามารถใช้คำเรียก data packet แบบ connected ที่ประหยัดกว่า
- `set_gro` / `gso_max_seg` / `set_tos_ecn`: backend สามารถรับแล้วเพิกเฉยได้; `gso_max_seg` คือจำนวนไบต์ payload ต่อ segment ที่ 1 หมายถึงไม่พร้อมใช้
- `udp_recv_from` / `udp_send_to`: data packet เดียว
- `udp_recv_batch` / `udp_send_batch`: คืนจำนวน data packet ไม่ใช่จำนวนไบต์
- `udp_send_gso`: ตัดเป็น segment ต่อเนื่องตาม `seg_size` คืนจำนวนไบต์ payload รวม ไม่ใช่จำนวน segment
- `try_recv_from` / `try_send_to` / `try_recv_batch` / `try_send_batch` / `try_send_gso`: พยายามเพียงครั้งเดียว คืน `None` เฉพาะเมื่อ `WouldBlock` หรือ `EAGAIN`

`UdsDriver` รวมสตรีมภายในผ่าน path

- `uds_bind`: สร้างและ bind handle แบบ listen driver ถือไว้โดยตรง
- `uds_listen` / `uds_accept_unbound` / `uds_connect`
- `uds_recv` / `uds_send` / `uds_shutdown`
- `UdsHandlePassDriver`：ส่งและรับรายการ handle ระดับ native แบบอะตอมมิกพร้อมข้อความ.

`WatchDriver` และ `MountWatchDriver` รวมการเฝ้าระวังระบบและการเปลี่ยนแปลงการ mount โวลุ่มเข้าใน event loop เดียวกัน.

- `WatchDriver`：`dir_watch_open`/`dir_watch_next`/`dir_watch_close`、`proc_wait_exit` และ `raw_fd_wait`.
- `MountWatchDriver`：`mount_watch_open`/`mount_watch_next`/`mount_watch_close` และ `mount_list`（`Mounted`/`Unmounted`/`Remounted`/`Overflow`）.

`ProcSpawnDriver` และ `TtyDriver` ให้สัญญาการ spawn กระบวนการข้ามแพลตฟอร์มและโหมดเทอร์มินัล โดย `ProcSignal` ครอบคลุม `Interrupt`、`Terminate`、`Kill`、`Suspend` และ `Resume`.

`FsDriver` อยู่บน `IoDriver` ให้การใช้งานไฟล์และไดเรกทอรี

- `direct_supported`: ค่าเริ่มต้น `false`; เมื่อเป็น true ผู้เรียกจึงจะลองใช้ `OpenOpt::direct`
- `file_open` / `file_read_at` / `file_write_at` / `file_sync` / `file_set_len` / `file_alloc` / `file_advise` / `file_stat`
- `file_close`: 消费 handle การใช้หลังปิดเป็นข้อผิดพลาดในขณะคอมไพล์
- `file_drop`: สัญญาการสลายตัวแบบซิงโครนัส ค่าเริ่มต้นจะทิ้ง handle ตรงๆ เมื่อ `File` สลายตัว จะใช้ฟังก์ชันนี้ปลดปล่อยแบบ zero-allocation ใน thread ที่เรียกใช้ เป็นสองช่องทางคู่กับ `file_close`; backend สามารถ override เพื่อคืน descriptor และสถานะ lock แบบซิงโครนัส
- `fs_stat` / `fs_mkdir` / `fs_mkdir_all` / `fs_unlink` / `fs_rmdir` / `fs_rename` / `fs_sync_dir` / `fs_read_dir`

`OpenOpt` ระบุตัวเลือกการเปิด: `read`, `write`, `create`, `create_new`, `truncate`, `append`, `direct`, `no_cache` และ `mode` ค่าเริ่มต้นไม่ขอสิทธิ์ใด `mode` เริ่มต้น `0o666` เมื่อ backend ตอบสนอง `direct` ไม่ได้ การเปิดจะล้มเหลว ไม่ buffer แบบเงียบ; `no_cache` สามารถเพิกเฉยได้

`SyncMode` เป็น `Data`, `Barrier` และ `Full` (เข้มที่สุด); เมื่ออุปกรณ์อ่อนกว่าจะ execute การ flush ที่เข้มที่สุดที่ทำได้และรายงานสำเร็จ `Advise` เป็น `DontNeed`, `Sequential` และ `Random`

`FileStat` ประกอบด้วย `size`, `is_file`, `is_dir` และ `mtime_ns` (เวลาแก้ไขเป็นนาโนวินาทีแบบ signed อาจก่อน epoch) `DirEntry` ประกอบด้วย `name`, `is_file` และ `is_dir`; `name_str` คืน `None` เมื่อชื่อไม่ใช่ UTF-8

`AsDriverFile<D>` เปิด `driver` และ `driver_file` `SendFileDriver` ต้องการทั้ง `TcpDriver` และ `FsDriver`; `send_file_raw` ส่งช่วงไฟล์ไป handle สตรีม คืนจำนวนไบต์ที่ส่ง

### ฟีเจอร์สตรีมและ hook จัดตาราง

ฟีเจอร์สตรีมยืมสิทธิ์การถือครองเท่านั้น future ที่คืนไม่มีข้อจำกัด `Send` และ `use<..>` จับ borrow ได้อย่างแม่นยำ ทำให้ wrapper type ถือ `&mut` ข้าม `.await` ได้

`AsyncReadRent` อ่านเรียงลำดับเข้าบัฟเฟอร์ของตน

- `read`: เมื่อสำเร็จ `Ok(n)` อยู่ในช่วง `0..=buf_cap()` บัฟเฟอร์มีไบต์ `n` ตัวแรกเป็น prefix ที่ initialize แล้ว; `Ok(0)` หมายถึงสิ้นสุด input หรือไม่ได้ระบุ capacity
- `read_vec`: เขียนข้ามสมาชิกตามลำดับ เทียบเท่า `read` หนึ่งครั้งบนบัฟเฟอร์ที่ต่อประสานกัน
- `&mut T` ส่งต่ออัตโนมัติ

`AsyncWriteRent` เขียนเรียงลำดับจากบัฟเฟอร์ของตน

- `write`: คำเรียกหนึ่งครั้งส่งได้ไม่เกินครั้งเดียว short count เป็นเรื่องปกติ; `Ok(0)` หมายถึงบัฟเฟอร์ว่างหรือปลายทางไม่รับแล้ว
- `write_vec`, `flush`, `shutdown`
- `&mut T` ส่งต่ออัตโนมัติ

`AsyncReadAtRent` อ่านที่ offset ด้วย `&self` โดยไม่เลื่อน cursor ไฟล์; ทั้ง `&T` และ `&mut T` ส่งต่อ

`AsyncWriteAtRent` เขียนที่ offset ด้วย `&mut self` แบบ exclusive เพื่อเลี่ยงการตัดสลับ; `&mut T` ส่งต่อ

`AsyncReadManaged` ให้หน้าต่างอ่านอย่างเดียวหลีกเลี่ยงการคัดลอกทีละไบต์

- `fill_buf`: คืนหน้าต่างที่อ่านได้ทันที หน้าต่างว่างหมายถึงสิ้นสุด input ช่วงที่ borrow อยู่สตรีมไม่สามารถขยับได้
- `consume`: ระบุ `amt` ไบต์จากหัวของหน้าต่างก่อนหน้า ห้ามเกินความยาวของหน้าต่าง implementation สามารถตัดสั้นหรือ panic ได้
- `&mut T` ส่งต่ออัตโนมัติ

`LocalSpawn` เรียงคิวงานแบบ boxed บนคอร์ที่สังกัด งานไม่ติด `Send` และจับสถานะเธรดเดียวเช่น `Rc` หรือ `RefCell` ได้; `&T` กับ `Rc<T>` ส่งต่อ

`Clock` อ่านค่านาโนวินาทีแบบ monotonic จากคอร์ที่สังกัด จุดกำเนิดเป็นแบบใดก็ได้ เปรียบเทียบได้กับค่าอ่านของ clock เดียวกันเท่านั้น; `&T` และ `Rc<T>` ส่งต่อ

`ReclaimHook` สมัครรับการ reclaim ขณะว่างความถี่ต่ำของลูป `on_reclaim` รับ `now_ns` และให้ hook กำหนดว่าจะปล่อยสถานะมากน้อยแค่ไหน; เมธอดรับ `&self` ลงทะเบียนตรงด้วย `Rc<dyn ReclaimHook>`; `&T` และ `Rc<T>` ส่งต่อ

### ข้อผิดพลาดและผลลัพธ์

`BufResult<T, B>` คือ `(io::Result<T>, B)` เมื่อล้มเหลวก็คืนบัฟเฟอร์กลับมาด้วยเสมอ สามารถ destructure ตรงด้วย `let (res, buf)`

`TraitError` ครอบคลุม `Io`、`Unsupported`、`Canceled`、`Closed`、`InvalidLen { len, cap }` และ `InvalidArg` แปลงเป็น `io::Error` ได้: `Io` ส่งผ่านเหมือนเดิม ส่วน variant ที่เหลือแมพไป `Unsupported`、`Interrupted`、`BrokenPipe`、`InvalidData` และ `InvalidInput` ตามลำดับ

`assert_size!` ตรึงขนาดไบต์ในเวลาคอมไพล์: `assert_size!(T, 64)` เท่ากับ 64 พอดี, `assert_size!(T <= 24)` ห้ามเกิน 24 เท่านั้น

`assert_align!` ตรึง alignment ในเวลาคอมไพล์: `assert_align!(T, 64)` ต้องการให้ alignment เท่ากับ 64 ไบต์พอดี
