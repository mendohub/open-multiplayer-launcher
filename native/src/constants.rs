/// Folder of the previous launcher in %LOCALAPPDATA%.
pub const DATA_DIR_NAME: &str = "mp.open.launcher";

pub const GTA_SA_EXECUTABLE: &str = "gta_sa.exe";
pub const SAMP_DLL: &str = "samp.dll";
pub const OMP_CLIENT_DLL: &str = "omp-client.dll";

/// In the documents of the user.
pub const USER_FILES_DIR: &str = "GTA San Andreas User Files";

pub const SAMP_REGISTRY_KEY: &str = r"Software\SAMP";

pub const INJECTION_MAX_RETRIES: u32 = 5;
pub const INJECTION_RETRY_DELAY_MS: u64 = 500;
pub const PROCESS_MODULE_BUFFER_SIZE: usize = 1024;

// Windows error codes.
pub const ERROR_ACCESS_DENIED: i32 = 5;
pub const ERROR_ELEVATION_REQUIRED: i32 = 740;
