//! Where what is half written to Ai is kept (`ai/unsent.rs`), and a lesson still open: never lent out of the data folder, and never read at the desk.

use neue_core::ai::unsent;
use neue_core::files::data_tree;
use neue_core::operator::operator_files;

#[test]
fn what_is_half_written_is_this_device_s_alone() {
    for path in [unsent::UNSENT_PATH, unsent::LESSON_PATH] {
        let place = format!("ai/{path}");
        assert!(!data_tree::visible(&place));
        assert!(operator_files::refusal(&place).is_some());
    }
}
