# Numbers and names that can never change

What to do to ship is in [the first page](../../CLAUDE.md#how-a-change-is-made), and how the workflow does it in
`docs/release/rust-release.md`. This is what neither may change.

Installed apps find their next version, their data and their shortcuts by these. `cargo test -p xtask` holds the ones in the packaging to
`packaging.rs`.

| | |
| --- | --- |
| Versions | Only rise, on both tracks together. A published number is spent for good |
| Tags | `neue-v*` for a desk, always a pre-release. `v*` for the APK: `/releases/latest` must be the APK's. `3ds-v*` was another app: never use it, never take it for a version |
| Windows | Upgrade code `4E7A1C52-9B3D-4F0E-8A6B-2D51C0E3F7A9`; `%LOCALAPPDATA%\NeueMasterTool\NeueMasterTool.exe` |
| Mac | `com.kaiharimoto.neue`, in `NeueMasterTool.app` |
| Linux | Package `neue-master-tool`, in `/opt/neue-master-tool` |
| What a device needs | macOS 11, 64-bit, Android 8, and never more: the last Kotlin app holds back from less, and from nothing else |
| Android | `com.kaiharimoto.mastertool`, launcher `com.kaiharimoto.mastertool.MainActivity`; version code `100000 + major × 10000 + minor × 100 + patch`; signed with the one certificate the workflow checks |
| Data | The folder `NeueMasterTool`, `kai_master_tool.db`, its schema's number (4, and only up) |
| At start-up | The names in `neue_core::edition::NEUE` |
