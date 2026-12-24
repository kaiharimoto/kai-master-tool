//! `core/perf`, the parts that decide: what the app does when its memory grows past what it needs ([`memory_guard`]), and what
//! the Kotlin app told its Java runtime of its class archive ([`class_archive`]) and at rest ([`rest_give_back_plan`]).

pub mod class_archive;
pub mod memory_guard;
pub mod rest_give_back_plan;
