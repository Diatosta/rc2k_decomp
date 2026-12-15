//! The outside libraries' `unsafe`, behind thin safe wrappers: one module per library. Outside
//! these and the memory primitives no file allows `unsafe`.

#![deny(clippy::undocumented_unsafe_blocks)]

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
pub mod android_java;
pub mod arch;
#[cfg(target_os = "ios")]
pub mod dns_sd;
pub mod gl;
#[cfg(not(any(handheld, web, apple)))]
pub mod gpu_list;
#[cfg(debug_ui)]
pub mod imgui;
#[cfg(handheld)]
pub mod linux_handheld;
#[cfg(not(any(target_os = "ios", web)))]
pub mod mdns;
#[cfg(rc2k_pgo)]
pub mod pgo;
#[cfg(phone)]
mod phone_vibrator;
pub mod photo_library;
pub mod process;
pub mod sdl;
pub mod sdl_camera;
pub mod sdl_clipboard;
pub mod sdl_dialog;
#[cfg(not(handheld))]
pub mod sdl_gpu;
pub mod sdl_input;
#[cfg(steam_support)]
pub mod steam;
#[cfg(unix)]
pub mod unix;
#[cfg(phone)]
mod vibrate;
#[cfg(web)]
pub mod web;
#[cfg(windows)]
pub mod win32;
#[cfg(windows)]
pub mod xinput;
