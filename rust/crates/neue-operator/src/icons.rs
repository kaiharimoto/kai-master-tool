//! `OperatorIcons`: Ai's mark in four sizes, inside the server's own answer, so nothing is fetched for them.

use neue_core::ai::mcp::mcp_server_core::McpIcon;
use neue_core::ydk::deck_exports::base64;

/// `SIZES`, each with its picture: the shipping app's own.
pub const ICONS: [(u32, &[u8]); 4] = [
    (48, include_bytes!("../../../../app/neue/src/jvmMain/resources/operator/icon-48.png")),
    (96, include_bytes!("../../../../app/neue/src/jvmMain/resources/operator/icon-96.png")),
    (192, include_bytes!("../../../../app/neue/src/jvmMain/resources/operator/icon-192.png")),
    (512, include_bytes!("../../../../app/neue/src/jvmMain/resources/operator/icon-512.png")),
];

/// `all`.
#[must_use]
pub fn all() -> Vec<McpIcon> {
    ICONS
        .iter()
        .map(|(side, png)| McpIcon {
            src: format!("data:image/png;base64,{}", base64(png)),
            mime_type: "image/png".to_string(),
            sizes: vec![format!("{side}x{side}")],
            theme: None,
        })
        .collect()
}
