//! `core/ai/swarm/measure`: what measures the study from outside it: the gate ledger ([`gate_ledger`]), the weekly sealed exam
//! ([`sealed_exam`]) and three writers on one piece of work ([`three_way`]). Nothing that chooses work reads the exam.

pub mod gate_ledger;
pub mod sealed_exam;
pub mod three_way;
