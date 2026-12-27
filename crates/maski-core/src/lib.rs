//! Maski without a user interface: releases, test records, guarded deployments.
pub mod agents;
pub mod api;
pub mod audit;
pub mod bundle;
pub mod deploy;
pub mod diff;
pub mod error;
pub mod evidence;
pub(crate) mod folders;
pub(crate) mod journal;
pub mod library;
pub mod lint;
pub mod lockfile;
pub mod merge;
pub mod model;
pub mod objects;
pub mod process;
pub mod risk;
pub mod scan;
pub mod skillmd;
pub mod source;
pub mod store;
pub mod trial;
pub mod views;

pub use error::{Error, Result};
pub use library::Maski;
