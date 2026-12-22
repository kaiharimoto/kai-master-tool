//! `core/ai/lab/LabPickPage.kt`: the page that shows a pair's two books side by side for kai's pick.
//!
//! Parity lane: `harness-lab`.

const BEFORE: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Which book is better? Pair "#;
const AFTER: &str = r#"</title>
<style>
  html, body { margin: 0; height: 100%; background: #fff; color: #111; font-family: Inter, system-ui, sans-serif; }
  .two { display: flex; height: 100%; }
  .side { flex: 1; display: flex; flex-direction: column; min-width: 0; border-right: 1px solid #111; }
  .side:last-child { border-right: none; }
  .label { padding: 8px 12px; font-size: 13px; letter-spacing: 0.08em; text-transform: uppercase; border-bottom: 1px solid #111; }
  iframe { flex: 1; border: 0; width: 100%; }
</style></head>
<body><div class="two">
  <div class="side"><div class="label">Left</div><iframe src="left.html" title="Left"></iframe></div>
  <div class="side"><div class="label">Right</div><iframe src="right.html" title="Right"></iframe></div>
</div></body></html>
"#;

/// `LabPickPage.html(pair)`: two frames, Left and Right, and nothing else.
#[must_use]
pub fn html(pair: i32) -> String {
    format!("{BEFORE}{}{AFTER}", pair.wrapping_add(1))
}
