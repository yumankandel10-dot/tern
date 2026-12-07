//! Tern — A safety-first, interactive Linux command companion.
//!
//! Tern pairs natural-language request interpretation and structured command
//! generation with a strict safety architecture (`SAFE`, `CAUTION`, `DANGEROUS`,
//! `BLOCKED`), executable allowlisting, explicit confirmation gates, and
//! direct `std::process::Command` execution without invoking a shell.

pub mod assistant;
pub mod command_engine;
pub mod config;
pub mod errors;
pub mod executor;
pub mod interface;
pub mod safety;
