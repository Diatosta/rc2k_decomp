#![allow(unsafe_code)]
//! The graphics cards the system's Vulkan driver loader lists (name, kind, PCI numbers, memory),
//! read through SDL's own loader (`SDL_Vulkan_LoadLibrary`) with a bare instance that is destroyed
//! again. The layouts below are Vulkan's `VkInstanceCreateInfo`, `VkPhysicalDeviceProperties` (its
//! first fields, with room after them for the rest) and `VkPhysicalDeviceMemoryProperties`.

use rc2k_core::gfx::gpu_choice::{GpuInfo, GpuKind};
use sdl3_sys::everything::*;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};

const VK_SUCCESS: i32 = 0;
const STRUCTURE_INSTANCE_CREATE_INFO: u32 = 1;
const NAME_LEN: usize = 256;
const MEMORY_TYPES: usize = 32;
const MEMORY_HEAPS: usize = 16;
const HEAP_DEVICE_LOCAL: u32 = 1;
/// More than the rest of `VkPhysicalDeviceProperties` after the name (the pipeline cache's id,
/// the limits and the sparse properties) takes.
const PROPERTIES_ROOM: usize = 1024;
/// More cards than a system has.
const MOST_CARDS: usize = 32;

#[repr(C)]
struct InstanceCreateInfo {
    structure: u32,
    next: *const c_void,
    flags: u32,
    application: *const c_void,
    layers: u32,
    layer_names: *const *const c_char,
    extensions: u32,
    extension_names: *const *const c_char,
}

#[repr(C)]
struct Properties {
    api_version: u32,
    driver_version: u32,
    vendor: u32,
    device: u32,
    kind: u32,
    name: [c_char; NAME_LEN],
    rest: [u8; PROPERTIES_ROOM],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MemoryType {
    flags: u32,
    heap: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MemoryHeap {
    size: u64,
    flags: u32,
}

#[repr(C)]
struct MemoryProperties {
    type_count: u32,
    types: [MemoryType; MEMORY_TYPES],
    heap_count: u32,
    heaps: [MemoryHeap; MEMORY_HEAPS],
}

/// A function the loader hands out by name (Vulkan's `PFN_vkVoidFunction`).
type Symbol = Option<unsafe extern "system" fn()>;
type Instance = *mut c_void;
type Card = *mut c_void;
type CreateInstance =
    unsafe extern "system" fn(*const InstanceCreateInfo, *const c_void, *mut Instance) -> i32;
type DestroyInstance = unsafe extern "system" fn(Instance, *const c_void);
type EnumerateCards = unsafe extern "system" fn(Instance, *mut u32, *mut Card) -> i32;
type GetProperties = unsafe extern "system" fn(Card, *mut Properties);
type GetMemory = unsafe extern "system" fn(Card, *mut MemoryProperties);

/// The cards the loader lists, in its order; none when the system has no Vulkan loader or no card
/// (the reason is not told: the caller falls back to the one device SDL makes).
pub fn list() -> Vec<GpuInfo> {
    // SAFETY: SDL's loader is loaded and unloaded once each, here; the functions it hands out
    // are called only while it is loaded, with the layouts above, on the instance made here.
    unsafe {
        if !SDL_Vulkan_LoadLibrary(null()) {
            return Vec::new();
        }
        let cards = list_loaded().unwrap_or_default();
        SDL_Vulkan_UnloadLibrary();
        cards
    }
}

/// `list` with the loader loaded.
///
/// # Safety
/// SDL's Vulkan loader is loaded.
unsafe fn list_loaded() -> Option<Vec<GpuInfo>> {
    // SAFETY: the loader is loaded (the caller's promise); each symbol is asked of it by its
    // Vulkan name and turned into the function type Vulkan gives that name.
    unsafe {
        let get = SDL_Vulkan_GetVkGetInstanceProcAddr()?;
        let symbol = |instance: Instance, name: &CStr| get(instance.cast(), name.as_ptr());
        let create: CreateInstance = std::mem::transmute(symbol(null_mut(), c"vkCreateInstance")?);
        let info = InstanceCreateInfo {
            structure: STRUCTURE_INSTANCE_CREATE_INFO,
            next: null(),
            flags: 0,
            application: null(),
            layers: 0,
            layer_names: null(),
            extensions: 0,
            extension_names: null(),
        };
        let mut instance: Instance = null_mut();
        if create(&raw const info, null(), &raw mut instance) != VK_SUCCESS || instance.is_null() {
            return None;
        }
        let cards = cards_of(instance, &symbol);
        if let Some(destroy) = symbol(instance, c"vkDestroyInstance") {
            let destroy: DestroyInstance = std::mem::transmute(destroy);
            destroy(instance, null());
        }
        cards
    }
}

/// The cards of `instance`, `symbol` finding Vulkan's functions by name.
///
/// # Safety
/// `instance` is a live Vulkan instance of the loader `symbol` asks.
unsafe fn cards_of(
    instance: Instance,
    symbol: &dyn Fn(Instance, &CStr) -> Symbol,
) -> Option<Vec<GpuInfo>> {
    // SAFETY: the symbols are Vulkan's own, of the types given; the buffers are as large as
    // the counts say, and the structures are filled by the driver within their layouts.
    unsafe {
        let enumerate: EnumerateCards =
            std::mem::transmute(symbol(instance, c"vkEnumeratePhysicalDevices")?);
        let properties: GetProperties =
            std::mem::transmute(symbol(instance, c"vkGetPhysicalDeviceProperties")?);
        let memory: GetMemory =
            std::mem::transmute(symbol(instance, c"vkGetPhysicalDeviceMemoryProperties")?);
        let mut count = 0u32;
        if enumerate(instance, &raw mut count, null_mut()) != VK_SUCCESS || count == 0 {
            return None;
        }
        let mut handles: Vec<Card> = vec![null_mut(); (count as usize).min(MOST_CARDS)];
        count = handles.len() as u32;
        // `VK_INCOMPLETE` (a card the loader dropped) still leaves the others listed.
        if enumerate(instance, &raw mut count, handles.as_mut_ptr()) < VK_SUCCESS {
            return None;
        }
        handles.truncate(count as usize);
        let mut cards = Vec::new();
        for handle in handles {
            let mut props: Properties = std::mem::zeroed();
            properties(handle, &raw mut props);
            let mut mem: MemoryProperties = std::mem::zeroed();
            memory(handle, &raw mut mem);
            let local: u64 = mem
                .heaps
                .iter()
                .take((mem.heap_count as usize).min(MEMORY_HEAPS))
                .filter(|heap| heap.flags & HEAP_DEVICE_LOCAL != 0)
                .map(|heap| heap.size)
                .sum();
            props.name[NAME_LEN - 1] = 0;
            cards.push(GpuInfo {
                name: CStr::from_ptr(props.name.as_ptr())
                    .to_string_lossy()
                    .into_owned(),
                kind: GpuKind::of_vulkan(props.kind),
                vendor: props.vendor,
                device: props.device,
                memory_mb: local / (1024 * 1024),
            });
        }
        Some(cards)
    }
}
