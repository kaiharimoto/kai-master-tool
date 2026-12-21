//! `core/present/ai/PresentWriter.kt`, borrowed: the ops `present_edit` offers after its own three.

/// `PresentWriter.ACTIONS`.
pub(crate) const ACTIONS: &[&str] = &[
    "set_props",
    "steps_from_groups",
    "set_steps",
    "add_slide",
    "edit_slide",
    "add_element",
    "update_element",
    "remove",
    "reorder",
    "duplicate_slide",
    "set_notes",
    "set_animation",
    "apply_theme",
];
