# hio_macro

crate ຂອງ proc-macro ຊາກ hio, ທີ່ຕັ້ງແຖບ `async fn` ເປັນຈຸດເຂົ້າ ຫຼື ການທົດສອບທີ່ດຳເນີນໄດ້ທັນທີ.

ມາກໂຣກຈະຕີບາດກາວ attribute ແລະ function signature ໃນໄລຍະ compile-time, ແກ້ໄຂກາຍເປັນ wrapper function ທີ່ແອັບພິກ: ພາຍໃນຮັກສາຕົວ function async ເດີມໄວ້, ພາຍນອກຈະກໍ່ສ້າງ runtime ຕາມຈຳນວນ core ແລະ execution mode ແລ້ວຈັດການ. ເມື່ອ attribute ຫຼື signature ບໍ່ຖືກຕ້ອງ, ມາກໂຣກຈະຜະລິດ `compile_error!` ຢູ່ຕຳແໜ່ງ token ທີ່ຜິດ.

## ຂໍ້ເດັ່ນຫຼັກ

- ບໍ່ນຳເຂົ້າ macro library ຈາກພາຍນອກ: ການວິເຄາະ lexical ແລະ ການຕີບາດກາວ recursive-descent ໃຊ້ສະເພາະ standard library `proc_macro`, ບໍ່ອາໄສ library ເຊັ່ນ `syn`, `quote`.
- parser ສາມາດທົດສອບໄດ້ດ້ວຍຕົນເອງ: `src/parse/` ໃຊ້ generic ເພື່ອ abstract span ແລະ raw token, ການທົດສອບຢູ່ `tests/parse.rs`, ດຳເນີນໄດ້ໂດຍບໍ່ຕ້ອງຕິດຕໍ່ `proc_macro` server.
- ການຕີບາດກາວ attribute ໃນ compile-time: `core_cnt`, `mode`, `mock`, `crate` ແຕ່ລະຄ່າຈະຖືກປກວດສອບ, attribute ທີ່ຊ້ງ, ບໍ່ຮູ້ ຫຼື ຄ່າບໍ່ຖືກຕ້ອງ ຈະຜະລິດ error ຢູ່ token ທີ່ກ່ຽວຂ້ອງ.
- ຊ້ຳ core ແລະ symmetric multi-core: `master` drive future ຢູ່ coordinator core ແປ້ງດຽວ ແລະ ປ່ອຍຄ່າກັບຄືນດ້ວຍຮູບແບບເດີມ; `each` ໃຫ້ແຕ່ລະ core ດຳເນີນ future ຕາມຕົວ, ສະຫຼຸບຜົນຂອງແຕ່ລະ core.
- ການທົດສອບດ້ວຍ mock driver: `mock = true` ປ່ຽນໃຊ້ `hio_mock::MockDriver` ທີ່ແນ່ນອນ, ການທົດສອບສາມາດດຳເນີນໄດ້ໂດຍບໍ່ຕ້ອງສຳຜັດ OS scheduler.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ເປັນຈຸດເຂົ້າຂອງ property macros ທັງ 2 ແບບ `main` ແລະ `test`, ວ່າງເປັນຕ້ອງບັນຈຸ, ການແກ້ໄຂ code snippet ແລະ ວິທີການຂະຫຍາຍ.
- `src/parse/`: recursive-descent parser ທີ່ເປັນ pure Rust. `mod.rs` ຫຼັກກຳນົດ token model ແລະ ສິ່ງຊ່ວຍແກ້ໄພສຳຄັນ, `attr.rs` ຕີບາດກາວ attribute parameters, `item.rs` ຕີບາດກາວ `async fn`; ສະໜອງ `AttrCfg` ສຳລັບການກຳນົດ attribute, `FnSpec` ສຳລັບ function description ແລະ `ParseErr` ທີ່ມີ span.

## ການໃຊ້ ແລະ interface

`#[hio::main]` ແລະ `#[hio::test]` ຖືກ re-export ໂດຍ facade crate [hio](https://docs.rs/hio) ບາງໃຕ້ `macro` feature ທີ່ໃຊ້ໂດຍອັດຕະໂນມັດ; ຫຼື ຂຽນໂດຍກົງ `hio_macro::main`, `hio_macro::test`.

ທັງສອງສາມາດໃຊ້ໄດ້ກັບ `async fn` ເທົ່ານັ້ນ, ອະນຸຍາດ context parameter ໄດ້ສູງສຸດ 1 ແປ້ງ, ບໍ່ອະນຸຍາດ generic parameters, `where` clauses, `self` receiver, ແລະ ແປ້ງ `const`, `unsafe`, `extern`.

`#[hio::test]` ຈະເພີ່ມ `#[test]` ອັດຕະໂນມັດເມື່ອບໍ່ມີ, ແລະ ຮັກສາ attribute ແລະ visibility ທີ່ມີຢູ່ລ່ວງໜ້າ, ດັ່ງນັ້ນ `#[should_panic]` ຍັງໃຊ້ງານໄດ້.

### ຂໍ້ຄວາມ attribute

- `core_cnt = N`：ຈຳນວນຄອບເປັນຈຳນວນເຕັມບວກ, ຮອງຮັບພີກໜ້າທົ່ວໄປ, `0x`, `0o`, `0b` ແລະ ການແຍກດ້ວຍເສັ້ນລຸ່ມ; ໃຊ້ໄດ້ສະເພາະໃນ `mode = "each"` ເທົ່ານັ້ນ, ຖ້າບັນທຶກ `N` ໃຕ້ `master` ຈະເກີດຂໍ້ຜິດພາດໂດຍກົງ.
- `core_cnt = "all"`：ໃຊ້ຄອບໂລຈິກທັງໝົດທີ່ໂທໂພໂລຊີຂອງແພລດຟອມອະນຸຍາດ. ໃຊ້ໄດ້ສະເພາະໃນ `mode = "each"` ເທົ່ານັ້ນ, ຖ້າໃຊ້ໃນ `master` ຈະເກີດຂໍ້ຜິດພາດໂດຍກົງ.
- `core_cnt = "p_core"`: ໃຫ້ຄວາມໄວ້ວ່າງກັບ performance cores; ເມື່ອບໍ່ມີ performance cores ຈະກັບຄືນໄປໃຊ້ core ທັງໝົດທີ່ອະນຸຍາດ. `master` ໃຊ້ຢ່າງດຽວໃນການກຳນົດ core ທີ່ bind, ຈຳນວນ core ສະເໝີເປັນ 1.
- `mode = "master"`: ແບບເດີມ. Core ຈັດການດຽວ drive future ແປ້ງດຽວ, ປ່ອຍຄ່າກັບຄືນດ້ວຍຮູບແບບເດີມ.
- `mode = "each"`: ແຕ່ລະ core ດຳເນີນ future ຕາມຕົວ, ປ່ອຍຄ່າກັບຄືນຈາກ core ອັນທີ 0. ເມື່ອ return type ເປັນ `Result<...>` ດັ່ງທີ່ຂຽນໄວ້, ແຕ່ໃດກໍຕາມ core ທີ່ກັບຄືນ `Err` ຈະເຮັດໃຫ້ຜົນລັບທັງໝົດກັບຄືນ error ແປ້ນນັ້ນ; ຕຳແໜ່ງ ແປ້ນ ບໍ່ຮ່ວມໃນການນຳ.
- `mock = true` ຫຼື ຂຽນ `mock` ເທົ່ານັ້ນ: ໃຊ້ໄດ້ຢ່າງດຽວກັບ `#[hio::test]`, ປ່ຽນໃຊ້ `hio_mock::MockDriver`, ການທົດສອບ crate ຕ້ອງມີ [hio_mock](https://docs.rs/hio_mock) ເປັນ direct dependency. ບໍ່ສາມາດໃຊ້ຮ່ວມກັບ `mode = "each"` ຫຼື `core_cnt`.
- `mock = false`: ຊີ້ແຈງປິດ mock driver, ໃຊ້ platform runtime.
- `crate = <identifier>`: ເມື່ອ hio facade crate ຖືກ import ໂດຍ alias, ບອກ identifier ທີ່ໃຊ້ຈິງ.

### ຈຸດເຂົ້າ single-core

```rust
use std::io;

// ແບບ master ເດີມ: coordinator core ແປ້ງດຽວ drive future, ຄ່າກັບຄືນຖືກພາອອກດ້ວຍຮູບແບບເດີມ
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### symmetric multi-core

```rust
use std::io;

use hio::CoreCtx;

// 4 cores ທັງໝົດຜ່ານແຕ່ລະ core ຄືນກັນ; ກັບຄືນຄ່າຈາກ core ອັນທີ 0, ຖ້າ core ແຕ່ໃດຜິດ ຜົນທັງໝົດຜິດ
#[hio::main(core_cnt = 4, mode = "each")]
async fn work(ctx: CoreCtx) -> io::Result<usize> {
  Ok(ctx.core_idx)
}
```

### ການທົດສອບດ້ວຍ mock driver

```rust
use std::rc::Rc;

use hio_mock::MockDriver;

// ດຳເນີນໂດຍ deterministic driver, ຂໍ້ຄວາມແມ່ນ Rc<MockDriver>
#[hio::test(mock = true)]
async fn submit_count_is_zero(driver: Rc<MockDriver>) {
  assert_eq!(driver.chaos_stat().submit_cnt, 0);
}
```

### ການທົດສອບແຕ່ລະ core

```rust
use hio::CoreCtx;

// ແຕ່ລະ core ດຳເນີນຕາມຕົວ; CoreCtx ສະໜອງ core_idx, cpu ແລະ driver()
#[hio::test(core_cnt = 2, mode = "each")]
async fn every_core(ctx: CoreCtx) {
  assert!(ctx.core_idx < 2);
}
```
