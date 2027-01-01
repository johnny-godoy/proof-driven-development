//! pdd, the driver: a small interpreter that runs the method's deterministic steps and asks the verified core
//! (`pdd_core`) for every decision (proposal 0009).

pub mod agent_files;
pub mod answer;
pub mod cancel_and_reopen;
pub mod changes;
pub mod ci;
pub mod cloud;
pub mod commit_size;
pub mod config;
pub mod gates;
pub(crate) mod git;
pub mod init;
pub mod interview;
pub mod operation;
pub mod own_writes;
pub mod plan_picture;
mod planner;
pub mod postponed;
mod protected_files;
pub mod pull_request;
pub mod questions;
pub mod receipts;
pub mod records_branch;
pub mod repair;
pub mod review;
pub mod run;
pub mod start;
pub mod template;
pub mod unit_branch;
pub mod unit_decision;
pub mod unit_state;
pub mod update;
pub mod waits;
pub mod worker;
