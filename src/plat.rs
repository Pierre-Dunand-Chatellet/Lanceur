use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const OS: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Linux"
};

pub const REGLAGE_ANIMATIONS: &str = if cfg!(windows) {
    "Paramètres > Accessibilité > Effets visuels > Effets d'animation"
} else if cfg!(target_os = "macos") {
    "Réglages Système > Accessibilité > Affichage > Réduire les animations"
} else {
    "le réglage « Animations » de GNOME"
};

pub const PROGRAMME: &str = if cfg!(windows) {
    "Un .exe ou un raccourci"
} else if cfg!(target_os = "macos") {
    "Une application (.app) ou un programme"
} else {
    "Un programme ou un raccourci .desktop"
};
pub const TROUVES_SEULS: &str = if cfg!(windows) {
    "Roblox et Minecraft sont trouvés tout seuls."
} else if cfg!(target_os = "macos") {
    "Roblox et Minecraft sont trouvés tout seuls s'ils sont dans Applications."
} else {
    ""
};

pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        const NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(NO_WINDOW);
    }
    cmd
}

pub fn curl() -> &'static str {
    if cfg!(windows) {
        "curl.exe"
    } else {
        "curl"
    }
}

fn var_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

pub fn home() -> PathBuf {
    var_dir(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()
}

pub fn config_dir() -> PathBuf {
    if cfg!(windows) {
        var_dir("APPDATA").unwrap_or_default().join("Vrac")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Vrac")
    } else {
        var_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("Vrac")
    }
}

pub fn cache_dir() -> PathBuf {
    if cfg!(windows) {
        var_dir("LOCALAPPDATA").unwrap_or_default().join("Vrac")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Caches/Vrac")
    } else {
        var_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache")).join("Vrac")
    }
}

/// L'appli s'appelait « Lanceur » jusqu'à la v0.10 : on reprend ses réglages et ses pochettes.
pub fn reprend_lanceur() {
    reprend(&config_dir().with_file_name("Lanceur"), &config_dir());
    reprend(&cache_dir().with_file_name("Lanceur"), &cache_dir());
}

fn reprend(ancien: &Path, nouveau: &Path) {
    if nouveau.exists() || !ancien.is_dir() || std::fs::rename(ancien, nouveau).is_ok() {
        return;
    }
    // Dossier occupé (l'ancienne appli tourne encore) : copier au moins les réglages.
    let _ = std::fs::create_dir_all(nouveau);
    let _ = std::fs::copy(ancien.join("state.json"), nouveau.join("state.json"));
}

pub fn native_path(p: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(p.to_string_lossy().replace('/', "\\"))
    } else {
        p.to_path_buf()
    }
}

pub fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.trim_end_matches(['\\', '/']).to_lowercase()
    } else {
        s.trim_end_matches('/').to_string()
    }
}

pub fn steam_default() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Valve\\Steam")
            .ok()
            .and_then(|k| k.get_value::<String, _>("SteamPath").ok())
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(r"C:\Program Files (x86)\Steam")))
            .filter(|p| p.exists())
    }
    #[cfg(not(windows))]
    {
        let h = home();
        let candidats: Vec<PathBuf> = if cfg!(target_os = "macos") {
            vec![h.join("Library/Application Support/Steam")]
        } else {
            vec![
                h.join(".steam/steam"),
                h.join(".local/share/Steam"),
                h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
                h.join("snap/steam/common/.local/share/Steam"),
            ]
        };
        candidats.into_iter().find(|c| c.join("steamapps").is_dir() || c.join("config").is_dir())
    }
}

pub fn epic_candidates() -> Vec<PathBuf> {
    if cfg!(windows) {
        let pd = var_dir("ProgramData").unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        vec![pd.join(r"Epic\EpicGamesLauncher\Data")]
    } else if cfg!(target_os = "macos") {
        let a = home().join("Library/Application Support/Epic");
        vec![a.join("EpicGamesLauncher/Data"), a.join("Epic Games Launcher/Data"), PathBuf::from("/Users/Shared/Epic Games/Launcher/Data")]
    } else {
        vec![]
    }
}

pub fn local_offset() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Tzi {
            bias: i32,
            _std_name: [u16; 32],
            _std_date: [u16; 8],
            std_bias: i32,
            _dl_name: [u16; 32],
            _dl_date: [u16; 8],
            dl_bias: i32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTimeZoneInformation(tzi: *mut Tzi) -> u32;
        }
        let mut t = std::mem::MaybeUninit::<Tzi>::zeroed();
        let (r, t) = unsafe { (GetTimeZoneInformation(t.as_mut_ptr()), t.assume_init()) };
        let saison = match r {
            1 => t.std_bias,
            2 => t.dl_bias,
            _ => 0,
        };
        -60 * (t.bias + saison) as i64
    }
    #[cfg(not(windows))]
    {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&now, &mut tm).is_null() {
                return 0;
            }
            tm.tm_gmtoff as i64
        }
    }
}

pub fn open(target: &str) {
    #[cfg(windows)]
    {
        let _ = quiet(Command::new("explorer.exe").arg(target)).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(target).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let p = Path::new(target);
        if !target.contains("://") && p.is_file() && target.ends_with(".desktop") {
            if Command::new("gio").args(["launch", target]).spawn().is_ok() {
                return;
            }
        } else if !target.contains("://") && p.is_file() && is_executable(p) {
            let mut c = Command::new(p);
            if let Some(d) = p.parent() {
                c.current_dir(d);
            }
            let _ = c.spawn();
            return;
        }
        let _ = Command::new("xdg-open").arg(target).spawn();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}

pub fn choose_file(images: bool) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        let filtre = if images { "Images|*.jpg;*.jpeg;*.png" } else { "Jeux et raccourcis|*.exe;*.lnk;*.url" };
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding=[Text.Encoding]::UTF8; \
             $f=New-Object Windows.Forms.Form -Property @{{TopMost=$true}}; $d=New-Object Windows.Forms.OpenFileDialog; \
             $d.Filter='{filtre}'; $d.DereferenceLinks=$false; if($d.ShowDialog($f) -eq 'OK'){{$d.FileName}}"
        );
        let out = quiet(Command::new("powershell.exe").args(["-NoProfile", "-STA", "-Command", &script])).output().map_err(|e| e.to_string())?;
        Ok(texte(&out.stdout))
    }
    #[cfg(target_os = "macos")]
    {
        let script = if images {
            "POSIX path of (choose file of type {\"public.image\"} with prompt \"Choisis une image\")"
        } else {
            "POSIX path of (choose file with prompt \"Choisis une application ou un programme\")"
        };
        let out = Command::new("osascript").args(["-e", script]).output().map_err(|e| e.to_string())?;
        Ok(texte(&out.stdout))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let essais: [(&str, Vec<&str>); 2] = [
            ("zenity", if images { vec!["--file-selection", "--title=Choisis une image", "--file-filter=Images | *.jpg *.jpeg *.png"] } else { vec!["--file-selection", "--title=Choisis un programme"] }),
            ("kdialog", if images { vec!["--getopenfilename", ".", "*.jpg *.jpeg *.png|Images"] } else { vec!["--getopenfilename", "."] }),
        ];
        for (prog, args) in essais {
            if let Ok(out) = Command::new(prog).args(args).output() {
                return Ok(texte(&out.stdout));
            }
        }
        Err("Pour choisir un fichier, installe zenity ou kdialog.".to_string())
    }
}

fn texte(octets: &[u8]) -> Option<String> {
    Some(String::from_utf8_lossy(octets).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn autres_jeux() -> Vec<(&'static str, &'static str, String)> {
    #[cfg(windows)]
    {
        const MINECRAFT: &str = "Microsoft.4297127D64EC6_8wekyb3d8bbwe";
        let local = var_dir("LOCALAPPDATA").unwrap_or_default();
        let mut v = vec![];
        let roblox = std::fs::read_dir(local.join("Roblox/Versions")).into_iter().flatten().flatten().map(|e| e.path().join("RobloxPlayerBeta.exe")).filter(|p| p.exists());
        if let Some(exe) = roblox.max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).map(|p| native_path(&p)) {
            v.push(("other:roblox", "Roblox", exe.to_string_lossy().into_owned()));
        }
        if local.join("Packages").join(MINECRAFT).exists() {
            v.push(("other:minecraft", "Minecraft", format!("shell:AppsFolder\\{MINECRAFT}!Minecraft")));
        }
        v
    }
    #[cfg(target_os = "macos")]
    {
        let mut v = vec![];
        for (id, nom, app) in [("other:roblox", "Roblox", "Roblox.app"), ("other:minecraft", "Minecraft", "Minecraft.app")] {
            for dossier in [PathBuf::from("/Applications"), home().join("Applications")] {
                let p = dossier.join(app);
                if p.exists() {
                    v.push((id, nom, p.to_string_lossy().into_owned()));
                    break;
                }
            }
        }
        v
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![]
    }
}

pub const TROUSSEAU: &str = if cfg!(windows) {
    "le Gestionnaire d'identification de Windows"
} else if cfg!(target_os = "macos") {
    "le trousseau de macOS"
} else {
    "le trousseau du bureau (secret-tool)"
};

const CLE: &str = "steam-api-key";

pub fn key_load() -> Option<String> {
    cred_load(CLE).map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

pub fn key_save(key: &str) -> bool {
    cred::save("Vrac", CLE, key)
}

/// La clé enregistrée sous l'ancien nom de l'appli passe sous le nouveau.
fn cred_load(name: &str) -> Option<String> {
    cred::load("Vrac", name).or_else(|| {
        let k = cred::load("Lanceur", name)?;
        if cred::save("Vrac", name, &k) {
            cred::save("Lanceur", name, "");
        }
        Some(k)
    })
}

#[cfg(windows)]
mod cred {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[repr(C)]
    struct Credential {
        flags: u32,
        kind: u32,
        target: *mut u16,
        comment: *mut u16,
        written: [u32; 2],
        blob_size: u32,
        blob: *mut u8,
        persist: u32,
        attr_count: u32,
        attrs: *mut c_void,
        alias: *mut u16,
        user: *mut u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredWriteW(c: *const Credential, flags: u32) -> i32;
        fn CredReadW(target: *const u16, kind: u32, flags: u32, out: *mut *mut Credential) -> i32;
        fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
        fn CredFree(p: *mut c_void);
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }

    const GENERIQUE: u32 = 1;
    const PAR_UTILISATEUR: u32 = 2;
    const INTROUVABLE: u32 = 1168;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn cible(app: &str, name: &str) -> Vec<u16> {
        wide(&format!("{app}/{name}"))
    }

    pub fn load(app: &str, name: &str) -> Option<String> {
        let t = cible(app, name);
        let mut p: *mut Credential = null_mut();
        unsafe {
            if CredReadW(t.as_ptr(), GENERIQUE, 0, &mut p) == 0 || p.is_null() {
                return None;
            }
            let c = &*p;
            let bytes = if c.blob.is_null() { vec![] } else { std::slice::from_raw_parts(c.blob, c.blob_size as usize).to_vec() };
            CredFree(p as *mut c_void);
            String::from_utf8(bytes).ok()
        }
    }

    pub fn save(app: &str, name: &str, key: &str) -> bool {
        let mut t = cible(app, name);
        if key.is_empty() {
            return unsafe { CredDeleteW(t.as_ptr(), GENERIQUE, 0) != 0 || GetLastError() == INTROUVABLE };
        }
        let mut user = wide(app);
        let mut blob = key.as_bytes().to_vec();
        let c = Credential {
            flags: 0,
            kind: GENERIQUE,
            target: t.as_mut_ptr(),
            comment: null_mut(),
            written: [0, 0],
            blob_size: blob.len() as u32,
            blob: blob.as_mut_ptr(),
            persist: PAR_UTILISATEUR,
            attr_count: 0,
            attrs: null_mut(),
            alias: null_mut(),
            user: user.as_mut_ptr(),
        };
        unsafe { CredWriteW(&c, 0) != 0 }
    }
}

#[cfg(target_os = "macos")]
mod cred {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn SecKeychainFindGenericPassword(kc: *const c_void, sl: u32, s: *const u8, al: u32, a: *const u8, pl: *mut u32, pd: *mut *mut c_void, item: *mut *mut c_void) -> i32;
        fn SecKeychainAddGenericPassword(kc: *mut c_void, sl: u32, s: *const u8, al: u32, a: *const u8, pl: u32, pd: *const c_void, item: *mut *mut c_void) -> i32;
        fn SecKeychainItemModifyAttributesAndData(item: *mut c_void, attrs: *const c_void, len: u32, data: *const c_void) -> i32;
        fn SecKeychainItemDelete(item: *mut c_void) -> i32;
        fn SecKeychainItemFreeContent(attrs: *mut c_void, data: *mut c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    const INTROUVABLE: i32 = -25300;

    pub fn load(app: &str, name: &str) -> Option<String> {
        let (mut len, mut data) = (0u32, null_mut::<c_void>());
        unsafe {
            let st = SecKeychainFindGenericPassword(null(), app.len() as u32, app.as_ptr(), name.len() as u32, name.as_ptr(), &mut len, &mut data, null_mut());
            if st != 0 || data.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(data as *const u8, len as usize).to_vec();
            SecKeychainItemFreeContent(null_mut(), data);
            String::from_utf8(v).ok()
        }
    }

    pub fn save(app: &str, name: &str, key: &str) -> bool {
        let mut item = null_mut::<c_void>();
        unsafe {
            let st = SecKeychainFindGenericPassword(null(), app.len() as u32, app.as_ptr(), name.len() as u32, name.as_ptr(), null_mut(), null_mut(), &mut item);
            if st == 0 && !item.is_null() {
                let r = if key.is_empty() { SecKeychainItemDelete(item) } else { SecKeychainItemModifyAttributesAndData(item, null(), key.len() as u32, key.as_ptr() as *const c_void) };
                CFRelease(item);
                return r == 0;
            }
            if key.is_empty() {
                return st == INTROUVABLE;
            }
            SecKeychainAddGenericPassword(null_mut(), app.len() as u32, app.as_ptr(), name.len() as u32, name.as_ptr(), key.len() as u32, key.as_ptr() as *const c_void, null_mut()) == 0
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod cred {
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub fn load(app: &str, name: &str) -> Option<String> {
        let out = Command::new("secret-tool").arg("lookup").args(["application", &app.to_lowercase(), "key", name]).stderr(Stdio::null()).output().ok()?;
        if !out.status.success() {
            return None;
        }
        super::texte(&out.stdout)
    }

    pub fn save(app: &str, name: &str, key: &str) -> bool {
        if key.is_empty() {
            return Command::new("secret-tool").arg("clear").args(["application", &app.to_lowercase(), "key", name]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        }
        let Ok(mut child) = Command::new("secret-tool").args(["store", "--label=Vrac - Steam API key"]).args(["application", &app.to_lowercase(), "key", name]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
            return false;
        };
        let ok = child.stdin.take().is_some_and(|mut i| i.write_all(key.as_bytes()).is_ok());
        child.wait().is_ok_and(|s| s.success()) && ok
    }
}

pub fn system_motion() -> u8 {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, out: *mut std::ffi::c_void, ini: u32) -> i32;
        }
        const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
        let mut on: i32 = 1;
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut std::ffi::c_void, 0) };
        if ok != 0 && on == 0 {
            2
        } else {
            0
        }
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("defaults").args(["read", "com.apple.universalaccess", "reduceMotion"]).output();
        if out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "1") {
            1
        } else {
            0
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).stderr(std::process::Stdio::null()).output();
        if out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "false") {
            2
        } else {
            0
        }
    }
}

/// La fenêtre native, pour `backdrop` (HWND sous Windows, 0 ailleurs).
pub fn native_window(cc: &eframe::CreationContext<'_>) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = cc.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                return w.hwnd.get();
            }
        }
    }
    let _ = cc;
    0
}

/// Windows 11 : flou « Acrylique » derrière la fenêtre (et barre de titre sombre).
/// Renvoie vrai si le flou est actif. Ailleurs : rien, la fenêtre est juste transparente.
pub fn backdrop(window: isize, on: bool) -> bool {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(h: isize, attr: u32, val: *const c_void, size: u32) -> i32;
        }

        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMSBT_NONE: i32 = 1;
        const DWMSBT_TRANSIENTWINDOW: i32 = 3;
        if window == 0 {
            return false;
        }
        let sombre: i32 = 1;
        let kind = if on { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
        unsafe {
            DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, &sombre as *const i32 as *const c_void, 4);
            // Pas de DwmExtendFrameIntoClientArea : sans barre de titre, le cadre étendu ferait
            // apparaître en transparence les boutons ─ ☐ ✕ de Windows ; le flou marche sans.
            // Échoue avant Windows 11 22H2 : la fenêtre reste transparente, sans flou.
            DwmSetWindowAttribute(window, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const i32 as *const c_void, 4) >= 0 && on
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, on);
        false
    }
}

/// Prévient quand le réglage d'animations du système change pendant que l'appli
/// est ouverte. Linux : `gsettings monitor` (rien ne tourne tant que rien ne
/// change). Windows et macOS : relecture toutes les 2 s dans un fil à part
/// (un appel système sous Windows, un petit `defaults read` sous macOS).
pub fn watch_motion(mut last: u8, on_change: impl Fn(u8) + Send + 'static) {
    std::thread::spawn(move || {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use std::io::BufRead;
            let mut cmd = Command::new("gsettings");
            cmd.args(["monitor", "org.gnome.desktop.interface", "enable-animations"])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            // Le noyau arrête `gsettings monitor` quand l'appli se ferme (ou plante).
            #[cfg(target_os = "linux")]
            unsafe {
                use std::os::unix::process::CommandExt;
                cmd.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                    Ok(())
                });
            }
            let Ok(mut child) = cmd.spawn() else {
                return;
            };
            let Some(out) = child.stdout.take() else { return };
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                let now = if line.trim_end().ends_with("false") { 2 } else { 0 };
                if now != last {
                    last = now;
                    on_change(now);
                }
            }
            let _ = child.wait();
        }
        #[cfg(any(windows, target_os = "macos"))]
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let now = system_motion();
            if now != last {
                last = now;
                on_change(now);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(windows)]
    fn windows_credentials() {
        let name = "essai-vrac";
        assert!(super::cred::save("Vrac", name, "0123456789abcdef0123456789ABCDEF"));
        assert_eq!(super::cred::load("Vrac", name).as_deref(), Some("0123456789abcdef0123456789ABCDEF"));
        assert!(super::cred::save("Vrac", name, "fedcba9876543210fedcba9876543210"));
        assert_eq!(super::cred::load("Vrac", name).as_deref(), Some("fedcba9876543210fedcba9876543210"));
        assert!(super::cred::save("Vrac", name, ""));
        assert_eq!(super::cred::load("Vrac", name), None);
        assert!(super::cred::save("Vrac", name, ""));

        assert!(super::cred::save("Lanceur", name, "ancienne"));
        assert_eq!(super::cred_load(name).as_deref(), Some("ancienne"), "clé de l'ancien nom perdue");
        assert_eq!(super::cred::load("Lanceur", name), None);
        assert_eq!(super::cred::load("Vrac", name).as_deref(), Some("ancienne"));
        assert!(super::cred::save("Vrac", name, ""));
    }

    #[test]
    fn reprend_les_reglages_de_lanceur() {
        let d = std::env::temp_dir().join(format!("vrac-reprise-{}", std::process::id()));
        let (ancien, nouveau) = (d.join("Lanceur"), d.join("Vrac"));
        std::fs::create_dir_all(&ancien).unwrap();
        std::fs::write(ancien.join("state.json"), "1").unwrap();
        super::reprend(&ancien, &nouveau);
        assert_eq!(std::fs::read_to_string(nouveau.join("state.json")).unwrap(), "1");
        // Vrac a déjà ses réglages : un ancien dossier qui réapparaît ne les écrase pas.
        std::fs::create_dir_all(&ancien).unwrap();
        std::fs::write(ancien.join("state.json"), "2").unwrap();
        super::reprend(&ancien, &nouveau);
        assert_eq!(std::fs::read_to_string(nouveau.join("state.json")).unwrap(), "1");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
