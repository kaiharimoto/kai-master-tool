# B1236 with a third device

`three-devices.patch` goes over `f252ed4727` and adds four probes to `rust/crates/neue-core/tests/sync_apart.rs`. They print what each device holds, and
assert nothing. `cargo test -p neue-core --test sync_apart -- --nocapture zz_`.

- `zz_later`: the desk settles the clash and deletes its copy, and only then does the tablet settle. A phone looks on.
- `zz_restored_on_a_new_phone`: a backup put on a new phone, whose folder has not caught up.
- `zz_three`: all three, in 27 orders. `zz_restored_with_the_folder`: the folder there from the first.
