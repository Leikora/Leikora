use core::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering::SeqCst};

unsafe extern "system" {
    fn CreateCoreWebView2EnvironmentWithOptions(a: *const u16, b: *const u16, c: *mut c_void, d: *mut c_void) -> i32;
    fn GetAvailableCoreWebView2BrowserVersionString(a: *const u16, b: *mut *mut u16) -> i32;
    fn CompareBrowserVersions(a: *const u16, b: *const u16, c: *mut i32) -> i32;
}
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

#[used]
static A: unsafe extern "system" fn(*const u16, *const u16, *mut c_void, *mut c_void) -> i32 = CreateCoreWebView2EnvironmentWithOptions;
#[used]
static B: unsafe extern "system" fn(*const u16, *mut *mut u16) -> i32 = GetAvailableCoreWebView2BrowserVersionString;
#[used]
static C: unsafe extern "system" fn(*const u16, *const u16, *mut i32) -> i32 = CompareBrowserVersions;

#[unsafe(export_name = "__security_cookie")]
static mut COOKIE: u64 = 0x2B99_2DDF_A232;

pub fn init() {
    use std::hash::{BuildHasher, Hasher};
    let r = std::collections::hash_map::RandomState::new().build_hasher().finish() & 0xffff_ffff_ffff;
    unsafe { COOKIE = r | 1 }
}

core::arch::global_asm!(
    ".globl __security_check_cookie",
    "__security_check_cookie:",
    "cmp rcx, qword ptr [rip + __security_cookie]",
    "jne 2f",
    "ret",
    "2:",
    "mov ecx, 2",
    "int 0x29",
    ".section .tls$AAB,\"dw\"",
    ".globl _Init_thread_epoch",
    ".balign 4",
    "_Init_thread_epoch:",
    ".long 0x80000000",
    ".text",
);

#[unsafe(export_name = "_Init_thread_header")]
unsafe extern "C" fn header(g: *mut i32) {
    let g = unsafe { AtomicI32::from_ptr(g) };
    while g.compare_exchange(0, -1, SeqCst, SeqCst).is_err() {
        if g.load(SeqCst) > 0 {
            return;
        }
        std::thread::yield_now();
    }
}
#[unsafe(export_name = "_Init_thread_footer")]
unsafe extern "C" fn footer(g: *mut i32) {
    unsafe { AtomicI32::from_ptr(g) }.store(1, SeqCst)
}

#[unsafe(export_name = "??2@YAPEAX_KAEBUnothrow_t@std@@@Z")]
unsafe extern "C" fn new(n: usize, _: *const c_void) -> *mut c_void {
    unsafe { malloc(n.max(1)) }
}
#[unsafe(export_name = "??3@YAXPEAX_K@Z")]
unsafe extern "C" fn delete(p: *mut c_void, _: usize) {
    unsafe { free(p) }
}
#[unsafe(export_name = "?nothrow@std@@3Unothrow_t@1@B")]
static NOTHROW: u8 = 0;
