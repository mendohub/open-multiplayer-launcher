#![doc = include_str!("../readme.md")]
#![no_std]

/// Defines an external function to import.
#[cfg(all(windows, target_arch = "x86"))]
#[macro_export]
macro_rules! link {
    // samp-launcher patch: Windows 7 does not have combase.dll. Every Windows
    // has these functions in ole32.dll too.
    ("combase.dll" $abi:literal fn CoCreateFreeThreadedMarshaler $($function:tt)*) => (
        $crate::link!("ole32.dll" $abi fn CoCreateFreeThreadedMarshaler $($function)*);
    );
    ("combase.dll" $abi:literal fn CoTaskMemAlloc $($function:tt)*) => (
        $crate::link!("ole32.dll" $abi fn CoTaskMemAlloc $($function)*);
    );
    ("combase.dll" $abi:literal fn CoTaskMemFree $($function:tt)*) => (
        $crate::link!("ole32.dll" $abi fn CoTaskMemFree $($function)*);
    );
    // samp-launcher patch: Windows 7 does not have it either. It only adds
    // details to an error for debuggers, so it does nothing.
    ("api-ms-win-core-winrt-error-l1-1-0.dll" $abi:literal fn RoOriginateErrorW($($name:ident : $type:ty),*) -> $result:ty) => (
        #[allow(non_snake_case, clippy::missing_safety_doc)]
        pub unsafe extern $abi fn RoOriginateErrorW($(_: $type),*) -> $result {
            // SAFETY: the result is a BOOL, and zero is one of its values.
            unsafe { core::mem::zeroed() }
        }
    );
    ($library:literal $abi:literal $($link_name:literal)? fn $($function:tt)*) => (
        #[link(name = $library, kind = "raw-dylib", modifiers = "+verbatim", import_name_type = "undecorated")]
        extern $abi {
            $(#[link_name=$link_name])?
            pub fn $($function)*;
        }
    )
}

/// Defines an external function to import.
#[cfg(all(windows, not(target_arch = "x86")))]
#[macro_export]
macro_rules! link {
    ($library:literal $abi:literal $($link_name:literal)? fn $($function:tt)*) => (
        #[link(name = $library, kind = "raw-dylib", modifiers = "+verbatim")]
        extern $abi {
            $(#[link_name=$link_name])?
            pub fn $($function)*;
        }
    )
}

/// Defines an external function to import.
#[cfg(not(windows))]
#[macro_export]
macro_rules! link {
    ($library:literal $abi:literal $($link_name:literal)? fn $($function:tt)*) => (
        extern $abi {
            pub fn $($function)*;
        }
    )
}
