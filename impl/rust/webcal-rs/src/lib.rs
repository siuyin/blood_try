mod assets;
mod booklet;
mod calendar;
mod datecalc_core;
pub mod server;
mod web;

pub use assets::{EmbeddedAsset, ASSETS};
pub use server::{run, serve};
