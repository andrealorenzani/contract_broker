// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! The access list of a private file on Windows, through the Windows security API (REQ-150). On
//! other systems [`restrict`] does nothing: there the file mode is the rule.
//!
//! `unsafe` is used here and nowhere else: these are calls into the operating system, which has
//! no safe interface in the standard library. Every pointer passed in points into a buffer owned
//! by the calling function, and every handle and system allocation is released by a guard.

#[cfg(windows)]
pub(crate) use imp::{readable_by_others, restrict};

/// Nothing to do: the file was created with the mode `0600`.
#[cfg(not(windows))]
pub(crate) fn restrict(_path: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(windows)]
mod imp {
    use std::{ffi::c_void, io, os::windows::ffi::OsStrExt, path::Path, ptr};

    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, LocalFree},
        Security::{
            ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_REVISION, ACL_SIZE_INFORMATION,
            AclSizeInformation, AddAccessAllowedAce,
            Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW},
            DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetAclInformation, GetLengthSid,
            GetTokenInformation, InitializeAcl, IsWellKnownSid,
            PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, TOKEN_QUERY,
            TOKEN_USER, TokenUser, WinBuiltinAdministratorsSid, WinLocalSystemSid,
        },
        Storage::FileSystem::{FILE_ALL_ACCESS, FILE_READ_DATA},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };

    const GENERIC_ALL: u32 = 0x1000_0000;
    const GENERIC_READ: u32 = 0x8000_0000;
    /// ACE types of the Windows headers.
    const ALLOWED: u8 = 0;
    const DENIED: u8 = 1;
    /// An entry that applies to children only, not to the object that holds it.
    const INHERIT_ONLY: u8 = 0x08;

    fn checked(succeeded: i32) -> io::Result<()> {
        if succeeded == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn status(code: u32) -> io::Result<()> {
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code.cast_signed()))
        }
    }

    fn wide(path: &Path) -> io::Result<Vec<u16>> {
        let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
        if units.contains(&0) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL in a path"));
        }
        units.push(0);
        Ok(units)
    }

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle was opened by this module and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    struct Descriptor(PSECURITY_DESCRIPTOR);

    impl Drop for Descriptor {
        fn drop(&mut self) {
            // SAFETY: allocated by GetNamedSecurityInfoW, released once.
            unsafe { LocalFree(self.0) };
        }
    }

    /// The user of this process: a `TOKEN_USER` with the identifier it points to behind it.
    struct User(Vec<u64>);

    impl User {
        fn current() -> io::Result<Self> {
            let mut token: HANDLE = ptr::null_mut();
            // SAFETY: the pseudo handle of this process and a place for the token.
            checked(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
            let token = Handle(token);
            let mut needed = 0_u32;
            // SAFETY: asks for the size only; the call fails and sets it.
            unsafe { GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &mut needed) };
            // u64 elements: the structure holds a pointer and must be aligned.
            let mut buffer = vec![0_u64; (needed as usize).div_ceil(8).max(1)];
            // SAFETY: the buffer holds at least `needed` bytes.
            checked(unsafe {
                GetTokenInformation(
                    token.0,
                    TokenUser,
                    buffer.as_mut_ptr().cast::<c_void>(),
                    needed,
                    &mut needed,
                )
            })?;
            Ok(Self(buffer))
        }

        fn sid(&self) -> PSID {
            // SAFETY: the buffer was filled with a TOKEN_USER and is aligned for it.
            unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
        }
    }

    /// Replaces the access list with one entry for the current user and stops inheritance.
    pub(crate) fn restrict(path: &Path) -> io::Result<()> {
        let path = wide(path)?;
        let user = User::current()?;
        // SAFETY: the identifier lives in `user`.
        let sid_length = unsafe { GetLengthSid(user.sid()) } as usize;
        // The entry holds the first 4 bytes of the identifier itself.
        let size = size_of::<ACL>() + size_of::<ACCESS_ALLOWED_ACE>() - 4 + sid_length;
        let size = size.next_multiple_of(4);
        let mut buffer = vec![0_u32; size / 4];
        let list = buffer.as_mut_ptr().cast::<ACL>();
        let size = u32::try_from(size).map_err(io::Error::other)?;
        // SAFETY: `list` points to `size` bytes, aligned for an ACL.
        checked(unsafe { InitializeAcl(list, size, ACL_REVISION) })?;
        // All access: the owner must still be able to replace and remove the file.
        // SAFETY: the list was sized for this one entry.
        checked(unsafe { AddAccessAllowedAce(list, ACL_REVISION, FILE_ALL_ACCESS, user.sid()) })?;
        // SAFETY: the path is NUL terminated and the list is complete.
        status(unsafe {
            SetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                list,
                ptr::null(),
            )
        })
    }

    /// Whether an account other than the current user, SYSTEM and the Administrators group may
    /// read the file. An entry of a kind that is not understood counts as such an account.
    pub(crate) fn readable_by_others(path: &Path) -> io::Result<bool> {
        let path = wide(path)?;
        let user = User::current()?;
        let mut list: *mut ACL = ptr::null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = ptr::null_mut();
        // SAFETY: the path is NUL terminated; the results are read below.
        status(unsafe {
            GetNamedSecurityInfoW(
                path.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut list,
                ptr::null_mut(),
                &mut descriptor,
            )
        })?;
        let _descriptor = Descriptor(descriptor);
        // No access list at all gives everyone every right.
        if list.is_null() {
            return Ok(true);
        }
        let mut information = ACL_SIZE_INFORMATION {
            AceCount: 0,
            AclBytesInUse: 0,
            AclBytesFree: 0,
        };
        // SAFETY: the structure has the size that is passed.
        checked(unsafe {
            GetAclInformation(
                list,
                (&raw mut information).cast::<c_void>(),
                u32::try_from(size_of::<ACL_SIZE_INFORMATION>()).map_err(io::Error::other)?,
                AclSizeInformation,
            )
        })?;
        for index in 0..information.AceCount {
            let mut entry: *mut c_void = ptr::null_mut();
            // SAFETY: the index is below the count of the list.
            checked(unsafe { GetAce(list, index, &mut entry) })?;
            // SAFETY: every entry starts with a header.
            let header = unsafe { *entry.cast::<ACE_HEADER>() };
            if header.AceFlags & INHERIT_ONLY != 0 || header.AceType == DENIED {
                continue;
            }
            if header.AceType != ALLOWED {
                return Ok(true);
            }
            let allowed = entry.cast::<ACCESS_ALLOWED_ACE>();
            // SAFETY: an allowing entry is an ACCESS_ALLOWED_ACE.
            let mask = unsafe { (*allowed).Mask };
            if mask & (FILE_READ_DATA | GENERIC_READ | GENERIC_ALL) == 0 {
                continue;
            }
            // SAFETY: the identifier starts at SidStart and is inside the entry.
            let sid: PSID = unsafe { (&raw mut (*allowed).SidStart).cast::<c_void>() };
            // SAFETY: both identifiers are valid for the duration of the calls.
            let trusted = unsafe {
                EqualSid(sid, user.sid()) != 0
                    || IsWellKnownSid(sid, WinLocalSystemSid) != 0
                    || IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0
            };
            if !trusted {
                return Ok(true);
            }
        }
        Ok(false)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::transport::{TransportError, prepare};

        // covers: REQ-150
        #[test]
        fn a_new_key_is_for_the_operator_only_and_a_shared_key_is_refused() {
            let folder = std::env::temp_dir().join(format!("cb-acl-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let files = crate::transport::issue::SetFiles::in_folder(&folder);
            let now = time::OffsetDateTime::now_utc();
            crate::transport::issue::write_set(&files, &[], 30, now, false).unwrap();
            for key in [&files.key, &files.ca_key] {
                assert!(!readable_by_others(key).unwrap(), "{}", key.display());
            }
            prepare(Some(&files.certificate), Some(&files.key)).unwrap();
            // Everyone (S-1-1-0) is given the right to read the key.
            let status = std::process::Command::new("icacls")
                .arg(&files.key)
                .args(["/grant", "*S-1-1-0:(R)"])
                .status()
                .unwrap();
            assert!(status.success());
            assert!(readable_by_others(&files.key).unwrap());
            let refused = prepare(Some(&files.certificate), Some(&files.key));
            assert!(matches!(refused, Err(TransportError::ExposedKey(_))));
            // The command replaces it with a private one again.
            crate::transport::issue::write_set(&files, &[], 30, now, true).unwrap();
            assert!(!readable_by_others(&files.key).unwrap());
            std::fs::remove_dir_all(folder).unwrap();
        }
    }
}
