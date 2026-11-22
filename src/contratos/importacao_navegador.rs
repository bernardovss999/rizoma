//! Importação de cookies de outro navegador.
//! Espelha `packages/contracts/src/browserImport.ts`.
//! Cada motivo de falha tem uma frase estável. Motivo desconhecido não ganha texto.

pub const BROWSER_IMPORT_SOURCES: &[&str] = &[
    "chrome", "edge", "brave", "vivaldi", "opera", "arc", "helium", "firefox", "zen", "safari",
];

pub fn browser_import_failure_copy(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "notInstalled" => "Not installed on this machine.",
        "needsKeychainApproval" => "Needs Keychain access to read its cookies.",
        "keychainItemMissing" => "No encryption key in your Keychain. Sign in to that browser once, then retry.",
        "needsFullDiskAccess" => "Give T3 Code Full Disk Access in System Settings → Privacy & Security, then retry.",
        "browserRunning" => "Quit the browser first so its cookie database can be read.",
        "unsupportedPlatform" => "Importing from this browser isn't possible on this platform.",
        "keychainUnavailable" => "The system keyring could not be accessed. Make sure your desktop keyring is running and unlocked, then retry.",
        "unknownSource" => "That browser is no longer available to import from.",
        "unknownSourceProfile" => "That browser profile no longer exists.",
        "sessionUnavailable" => "The target profile could not be opened.",
        "profileNotSaved" => "The cookies were imported, but the new profile couldn't be saved. Try again.",
        "profileLimitReached" => "You've reached the profile limit. Delete a profile or import into an existing one.",
        "readFailed" => "The browser's cookie database could not be read.",
        _ => return None,
    })
}
