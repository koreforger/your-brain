//! No Tauri or WebView dependency. Hosts supply network state, lifecycle and secure storage.
#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android",test))]
mod mobile;
pub mod cloud;
pub mod domain;
pub mod editor_service;
pub mod conversion_service;
pub mod layout_service;
pub mod repository;
pub mod workspace_service;
