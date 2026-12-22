//! Rights of the named pipe (ADR 0207, F-J17): the only module of the package with
//! `unsafe`, compiled only on Windows.
//!
//! It has exactly two tasks and offers only safe functions for them:
//!
//! 1. [`create_pipe_instance`] creates every instance of the pipe with a protected
//!    security descriptor whose DACL grants access only to the current user (the SID
//!    of the token of this process) and to System (`S-1-5-18`), without inherited
//!    entries, together with "first instance" for the first one and the rejection of
//!    remote clients.
//! 2. [`check_server_owner`] checks for a connected client end that the process of
//!    the pipe server belongs to an expected SID, before the first byte is sent.
//!
//! [`current_user_sid`] reads the SID both tasks compare against. Every handle and
//! every buffer of the Windows API is released by a guard with `Drop`, also on the
//! error paths; errors come as [`std::io::Error`] with their cause, never as a panic.
#![allow(unsafe_code)]
#![deny(clippy::undocumented_unsafe_blocks)]

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;

use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// SID of the local System account.
pub const SYSTEM_SID: &str = "S-1-5-18";

/// A kernel handle that is closed when the guard is dropped.
struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        // SAFETY: the guard is only built from a handle that a successful
        // `OpenProcess` or `OpenProcessToken` returned and that nothing else closes;
        // it is closed exactly once here. A failed close leaks nothing more and is
        // ignored.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Memory of `LocalAlloc` (returned by the conversion functions) that is freed when
/// the guard is dropped.
struct LocalGuard(*mut c_void);

impl Drop for LocalGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the pointer was returned by `ConvertSidToStringSidW` or
            // `ConvertStringSecurityDescriptorToSecurityDescriptorW`, which allocate
            // with `LocalAlloc`; it is freed exactly once here and not used after.
            unsafe {
                LocalFree(self.0);
            }
        }
    }
}

/// The text form (`S-1-5-…`) of a SID.
fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text: *mut u16 = null_mut();
    // SAFETY: `sid` points to a valid SID inside a buffer that the caller keeps alive
    // during this call; `text` is a valid pointer to a local out variable. On failure
    // `text` stays null and nothing must be freed.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let guard = LocalGuard(text.cast());
    // SAFETY: on success `text` points to a NUL-terminated UTF-16 string in memory of
    // `LocalAlloc`, owned by `guard` until the end of this function. Counting stops at
    // the NUL, so every read lies inside the allocation, and the slice is dropped
    // before the guard frees the memory.
    let units = unsafe {
        let mut len = 0usize;
        while *text.add(len) != 0 {
            len += 1;
        }
        std::slice::from_raw_parts(text, len)
    };
    let sid = String::from_utf16(units)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "SID text is no UTF-16"));
    drop(guard);
    sid
}

/// The user SID of the token of `process` as text.
fn process_user_sid(process: HANDLE) -> io::Result<String> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `process` is a valid process handle for the duration of the call (the
    // pseudo handle of this process or a handle the caller owns); `token` is a valid
    // pointer to a local out variable that is only used if the call succeeds.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = HandleGuard(token);
    let mut needed: u32 = 0;
    // SAFETY: size query: a null buffer with length 0 is allowed and makes the call
    // fail with ERROR_INSUFFICIENT_BUFFER after storing the needed size in `needed`, a
    // valid pointer to a local. Nothing is written to the null buffer.
    unsafe {
        GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed);
    }
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    // u64 elements align the buffer to 8 bytes, enough for TOKEN_USER (pointer and
    // u32); the length in bytes is at least `needed`.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    let length = u32::try_from(buffer.len() * 8).unwrap_or(needed);
    // SAFETY: `buffer` is writable for `length` bytes (at least `needed`), aligned for
    // TOKEN_USER and lives until the end of this function; `needed` is a valid pointer
    // to a local.
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            length,
            &mut needed,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: after a successful call the buffer starts with an initialised TOKEN_USER
    // (aligned, see above) whose `Sid` points into the same buffer, which stays alive
    // while `sid_text` reads it.
    let sid = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let text = sid_text(sid);
    drop(buffer);
    drop(token);
    text
}

/// The SID of the user this process runs as, as text.
pub fn current_user_sid() -> io::Result<String> {
    // SAFETY: `GetCurrentProcess` has no preconditions and returns a pseudo handle that
    // is always valid for this process and must not be closed (it is not put into a
    // guard).
    let process = unsafe { GetCurrentProcess() };
    process_user_sid(process)
}

/// Creates one instance of the pipe `name` (full name `\\.\pipe\…`) that only the
/// current user and System may open, rejects remote clients and, with `first`, fails
/// if a pipe of this name exists already (task 1).
pub fn create_pipe_instance(name: &str, first: bool) -> io::Result<NamedPipeServer> {
    let user = current_user_sid()?;
    // Protected DACL (no inherited entries) with full access for the user and System.
    let sddl = format!("D:P(A;;GA;;;{user})(A;;GA;;;SY)");
    let wide: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: `wide` is a NUL-terminated UTF-16 string that lives during the call;
    // `descriptor` is a valid pointer to a local out variable; the size pointer may be
    // null. On failure `descriptor` stays null and nothing must be freed.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let descriptor = LocalGuard(descriptor);
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(24),
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let mut options = ServerOptions::new();
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true);
    // SAFETY: `attributes` is a valid, initialised SECURITY_ATTRIBUTES that lives on
    // this stack frame during the call, and its descriptor is kept alive by the guard
    // until after the call. `CreateNamedPipeW` copies the descriptor into the new
    // kernel object, so freeing it afterwards (guard drop) is allowed. The handle of
    // the pipe is owned by the returned `NamedPipeServer`.
    let server = unsafe {
        options.create_with_security_attributes_raw(
            name,
            (&mut attributes as *mut SECURITY_ATTRIBUTES).cast::<c_void>(),
        )
    };
    drop(descriptor);
    server
}

/// Checks that the process of the server end of the connected `pipe` belongs to the
/// user `expected_sid` (task 2). Sends nothing over the pipe.
pub fn check_server_owner(pipe: &NamedPipeClient, expected_sid: &str) -> io::Result<()> {
    let mut process_id: u32 = 0;
    // SAFETY: the raw handle belongs to `pipe`, which is borrowed for the whole call and
    // so stays open; `process_id` is a valid pointer to a local.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut process_id) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: no pointer arguments; the result is checked for null (failure) before use
    // and otherwise owned by the guard, which closes it.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    let process = HandleGuard(process);
    let owner = process_user_sid(process.0)?;
    drop(process);
    if owner.eq_ignore_ascii_case(expected_sid) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the process behind the pipe belongs to another user",
        ))
    }
}
