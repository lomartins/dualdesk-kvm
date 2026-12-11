//! CLI do DualDesk em Rust: `apply` bloqueado, `plan`, `simulate`, `status`,
//! `doctor`, coordenador `rpc` e `edge-replay` (troca por borda offline).
#![forbid(unsafe_code)]

pub mod cli;
pub mod handoff;
pub mod hidplan;
pub mod probe;
pub mod wayle;
