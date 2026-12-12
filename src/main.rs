#![cfg_attr(windows, windows_subsystem = "windows")]
mod plat;
use eframe::egui::{self, Align, Color32, ColorImage, FontId, Layout, RichText, Sense, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering::Relaxed},
        mpsc, Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

static LIBRARY_UNREADABLE: AtomicBool = AtomicBool::new(false);

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
/// Les deux premières gardent leur place : ce sont les anciens réglages « violet » et « rose ».
const ACCENTS: [(Color32, &str); 12] = [
    (rgb(0x8b5cf6), "violet"),
    (rgb(0xf43f5e), "rose"),
    (rgb(0xef4444), "rouge"),
    (rgb(0xf97316), "orange"),
    (rgb(0xf59e0b), "ambre"),
    (rgb(0x84cc16), "citron vert"),
    (rgb(0x22c55e), "vert"),
    (rgb(0x14b8a6), "turquoise"),
    (rgb(0x0ea5e9), "bleu ciel"),
    (rgb(0x3b82f6), "bleu"),
    (rgb(0x6366f1), "indigo"),
    (rgb(0xd946ef), "fuchsia"),
];
const ROUGE: Color32 = ACCENTS[1].0;
const FOND: Color32 = Color32::from_rgb(0x0f, 0x10, 0x12);
const SURFACE: Color32 = Color32::from_rgb(0x19, 0x1b, 0x1f);
const DOUX: Color32 = Color32::from_rgb(0xb4, 0xb7, 0xbe);
const BARRE: Color32 = Color32::from_rgb(0x0a, 0x0b, 0x0d);
const GRIS_SUR_BLANC: Color32 = Color32::from_rgb(0x5b, 0x5f, 0x68);
const EN_LIGNE: Color32 = Color32::from_rgb(0x57, 0xcb, 0xde);
const EN_JEU: Color32 = Color32::from_rgb(0x90, 0xd4, 0x4f);
const TEX_W: u32 = 200;
const TEX_H: u32 = 300;

#[derive(Clone, Copy, PartialEq, Default)]
enum Store {
    #[default]
    Steam,
    Epic,
    Other,
}

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum Filter {
    All,
    Installed,
    Fav,
    Hidden,
}

#[derive(Clone, Copy)]
enum Act {
    Play,
    Fav,
    Hide,
    Folder,
    StorePage,
    Uninstall,
    Cover,
    CoverReset,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
fn fmt_time(min: u32) -> String {
    match min {
        0..=59 => format!("{min} min"),
        60..=599 => format!("{},{} h", min / 60, min % 60 / 6),
        _ => format!("{} h", (min + 30) / 60),
    }
}
fn days_between(now: u64, t: u64, offset: i64) -> u64 {
    let day = |x: u64| (x as i64 + offset).div_euclid(86_400);
    (day(now) - day(t)).max(0) as u64
}
fn fmt_ago(t: u64) -> String {
    match days_between(now(), t, plat::local_offset()) {
        0 => "aujourd'hui".into(),
        1 => "hier".into(),
        d @ 2..=59 => format!("il y a {d} jours"),
        d @ 60..=729 => format!("il y a {} mois", d / 30),
        d => format!("il y a {} ans", d / 365),
    }
}

#[derive(Clone)]
enum Src {
    File(PathBuf),
    Dir(PathBuf),
    Cache(PathBuf, String, &'static str),
    Url(String, String),
}

#[derive(Clone, Default)]
struct Game {
    id: String,
    name: String,
    store: Store,
    installed: bool,
    update: bool,
    launch_url: String,
    install_url: String,
    covers: Vec<Src>,
    hero: Vec<Src>,
    logo: Vec<Src>,
    last_played: u64,
    playtime: u32,
    dir: Option<PathBuf>,
    size: u64,
}

impl Game {
    fn group(&self) -> usize {
        match self.store {
            Store::Steam => 0,
            Store::Epic => 1,
            Store::Other => 2,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct State {
    favs: HashSet<String>,
    last: HashMap<String, u64>,
    accent: usize,
    /// Couleur choisie dans la roue (« Autre »), prioritaire sur `accent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    couleur: Option<[u8; 3]>,
    card_w: f32,
    page: usize,
    tab: usize,
    sort: usize,
    hidden: HashSet<String>,
    on_launch: usize,
    win: Option<[f32; 2]>,
    maximized: bool,
    custom: Vec<(String, String)>,
    #[serde(skip_serializing_if = "String::is_empty")]
    api_key: String,
    /// `None` : comme le système. Nouvelle clé (avant : « motion », qui valait « comme le
    /// système » par défaut) pour que tout le monde reparte sur Douces.
    #[serde(rename = "animations")]
    motion: Option<usize>,
    effects: bool,
    /// 0 : presque opaque, 1 : très transparent.
    transparence: f32,
}
impl Default for State {
    fn default() -> Self {
        State { favs: HashSet::new(), last: HashMap::new(), accent: 0, couleur: None, card_w: 170.0, page: 0, tab: 0, sort: 2, hidden: HashSet::new(), on_launch: 0, win: None, maximized: false, custom: vec![], api_key: String::new(), motion: Some(0), effects: true, transparence: 0.5 }
    }
}
fn state_path() -> PathBuf {
    plat::config_dir().join("state.json")
}
fn load_state() -> State {
    fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_state(s: &State) {
    let p = state_path();
    let _ = fs::create_dir_all(p.parent().unwrap());
    let tmp = p.with_extension("json.tmp");
    if fs::write(&tmp, serde_json::to_string(s).unwrap_or_default()).is_ok() {
        let _ = fs::rename(&tmp, &p);
    }
}

enum V {
    S(String),
    N(i64),
    M(Vec<(String, V)>),
}
impl V {
    fn get(&self, k: &str) -> Option<&V> {
        match self {
            V::M(m) => m.iter().find(|(a, _)| a == k).map(|(_, v)| v),
            _ => None,
        }
    }
    fn s(&self) -> Option<&str> {
        if let V::S(s) = self { Some(s) } else { None }
    }
    fn n(&self) -> Option<i64> {
        if let V::N(n) = self { Some(*n) } else { None }
    }
}
fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn cstr(b: &[u8], o: &mut usize) -> Option<String> {
    let e = b.get(*o..)?.iter().position(|&c| c == 0)?;
    let s = String::from_utf8_lossy(&b[*o..*o + e]).into_owned();
    *o += e + 1;
    Some(s)
}
fn kv(b: &[u8], o: &mut usize, st: Option<&[String]>) -> Option<V> {
    let mut m = vec![];
    loop {
        let t = *b.get(*o)?;
        *o += 1;
        if t == 8 {
            return Some(V::M(m));
        }
        let key = match st {
            Some(st) => {
                let i = u32le(b, *o)? as usize;
                *o += 4;
                st.get(i)?.clone()
            }
            None => cstr(b, o)?,
        };
        let v = match t {
            0 => kv(b, o, st)?,
            1 => V::S(cstr(b, o)?),
            2 | 3 | 4 | 6 => {
                let v = u32le(b, *o)? as i32;
                *o += 4;
                V::N(v as i64)
            }
            5 => {
                while !(*b.get(*o)? == 0 && *b.get(*o + 1)? == 0) {
                    *o += 2;
                }
                *o += 2;
                V::N(0)
            }
            7 | 10 => {
                let v = u64::from_le_bytes(b.get(*o..*o + 8)?.try_into().ok()?);
                *o += 8;
                V::N(v as i64)
            }
            _ => return None,
        };
        m.push((key, v));
    }
}

fn steam_owned(root: &Path) -> Vec<(u32, String)> {
    let (Ok(a), Ok(q)) = (fs::read(root.join("appcache/appinfo.vdf")), fs::read(root.join("appcache/packageinfo.vdf"))) else {
        LIBRARY_UNREADABLE.store(true, Relaxed);
        return vec![];
    };
    let r = owned_inner(&a, &q);
    LIBRARY_UNREADABLE.store(r.is_none(), Relaxed);
    r.unwrap_or_default()
}
fn owned_inner(a: &[u8], q: &[u8]) -> Option<Vec<(u32, String)>> {
    if u32le(a, 0)? != 0x0756_4429 {
        return None;
    }
    let st_off = u64::from_le_bytes(a.get(8..16)?.try_into().ok()?) as usize;
    let n = u32le(a, st_off)? as usize;
    let mut o = st_off + 4;
    let mut st = Vec::with_capacity(n);
    for _ in 0..n {
        st.push(cstr(a, &mut o)?);
    }
    let mut games: HashMap<u32, String> = HashMap::new();
    let mut o = 16;
    loop {
        let aid = u32le(a, o)?;
        if aid == 0 {
            break;
        }
        let size = u32le(a, o + 4)? as usize;
        let body = a.get(o + 8..o + 8 + size)?;
        let mut p = 60;
        if let Some(r) = kv(body, &mut p, Some(&st)) {
            let c = r.get("appinfo").unwrap_or(&r).get("common");
            let ty = c.and_then(|c| c.get("type")).and_then(V::s).unwrap_or("").to_lowercase();
            if let (true, Some(name)) = (ty == "game", c.and_then(|c| c.get("name")).and_then(V::s)) {
                games.insert(aid, name.to_string());
            }
        }
        o += 8 + size;
    }
    let mut owned = HashSet::new();
    let mut o = 8;
    loop {
        let pid = u32le(q, o)?;
        if pid == u32::MAX {
            break;
        }
        o += 4 + 20 + 4 + 8;
        let d = kv(q, &mut o, None)?;
        if let Some(V::M(ids)) = d.get(&pid.to_string()).unwrap_or(&d).get("appids") {
            owned.extend(ids.iter().filter_map(|(_, v)| v.n()).map(|n| n as u32));
        }
    }
    let mut out: Vec<_> = games.into_iter().filter(|(id, _)| owned.contains(id)).collect();
    out.sort();
    Some(out)
}

fn quoted(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut inside, mut esc) = (vec![], String::new(), false, false);
    for c in line.chars() {
        if !inside {
            inside = c == '"';
        } else if esc {
            cur.push(match c {
                'n' => '\n',
                't' => '\t',
                c => c,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            inside = false;
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out
}

fn backslashes(p: &Path) -> PathBuf {
    plat::native_path(p)
}

fn steam_root() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VRAC_STEAM").or_else(|| std::env::var_os("LANCEUR_STEAM")) {
        return Some(PathBuf::from(p)).filter(|p| p.exists());
    }
    plat::steam_default()
}

fn cache_file(root: &Path, id: &str, name: &str) -> Option<PathBuf> {
    let cache = root.join("appcache").join("librarycache");
    let flat = cache.join(format!("{id}_{name}"));
    if flat.exists() {
        return Some(flat);
    }
    for e in fs::read_dir(cache.join(id)).into_iter().flatten().flatten() {
        let p = e.path();
        let f = if p.is_dir() { p.join(name) } else { p };
        if f.file_name().is_some_and(|n| n == name) && f.exists() {
            return Some(f);
        }
    }
    None
}

fn folder_image(dir: &Path) -> Option<PathBuf> {
    let hints = ["cover", "poster", "key_art", "keyart", "splash", "banner", "box", "logo", "icon"];
    let mut best: Option<(u64, PathBuf)> = None;
    let mut stack = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if depth < 2 {
                    stack.push((e.path(), depth + 1));
                }
                continue;
            }
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !(n.ends_with(".jpg") || n.ends_with(".jpeg") || n.ends_with(".png")) || !hints.iter().any(|h| n.contains(h)) {
                continue;
            }
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            if (8_000..8_000_000).contains(&len) && best.as_ref().is_none_or(|b| len > b.0) {
                best = Some((len, e.path()));
            }
        }
    }
    best.map(|b| b.1)
}

fn steam_covers(root: &Path, id: &str, dir: Option<&Path>) -> Vec<Src> {
    let cdn = |f: &str| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/{f}");
    let cache = |n: &'static str| Src::Cache(root.to_path_buf(), id.to_string(), n);
    let mut v = vec![cache("library_600x900.jpg")];
    v.push(Src::Url(cdn("library_600x900.jpg"), format!("steam_{id}_p.jpg")));
    v.extend(dir.map(|d| Src::Dir(d.to_path_buf())));
    v.extend([cache("header.jpg"), cache("library_header.jpg")]);
    v.push(Src::Url(cdn("header.jpg"), format!("steam_{id}_h.jpg")));
    v.extend(steam_hero(root, id));
    v
}

fn steam_hero(root: &Path, id: &str) -> Vec<Src> {
    let url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_hero.jpg");
    vec![Src::Cache(root.to_path_buf(), id.to_string(), "library_hero.jpg"), Src::Url(url, format!("steam_{id}_hero.jpg"))]
}

fn steam_logo(root: &Path, id: &str) -> Vec<Src> {
    let url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/logo.png");
    vec![Src::Cache(root.to_path_buf(), id.to_string(), "logo.png"), Src::Url(url, format!("steam_{id}_logo.png"))]
}

fn steam_user(root: &Path) -> Option<(String, String)> {
    parse_users(&String::from_utf8_lossy(&fs::read(root.join("config/loginusers.vdf")).ok()?))
}
fn parse_users(t: &str) -> Option<(String, String)> {
    let mut users: Vec<(String, String, bool)> = vec![];
    for q in t.lines().map(quoted) {
        if q.len() == 1 && q[0].len() == 17 && q[0].chars().all(|c| c.is_ascii_digit()) {
            users.push((q[0].clone(), String::new(), false));
        } else if let (Some(u), 2) = (users.last_mut(), q.len()) {
            match q[0].as_str() {
                "PersonaName" => u.1 = q[1].clone(),
                "MostRecent" => u.2 = q[1] == "1",
                _ => {}
            }
        }
    }
    let i = users.iter().position(|u| u.2).unwrap_or(0);
    users.into_iter().nth(i).map(|u| (u.0, u.1))
}
fn steam_id(root: &Path) -> Option<String> {
    steam_user(root).map(|u| u.0)
}

fn user_dirs(root: &Path) -> Vec<PathBuf> {
    let base = root.join("userdata");
    let mine = steam_id(root).and_then(|s| s.parse::<u64>().ok()).map(|n| base.join(n.saturating_sub(76_561_197_960_265_728).to_string())).filter(|p| p.exists());
    mine.map(|p| vec![p]).unwrap_or_else(|| fs::read_dir(&base).into_iter().flatten().flatten().map(|e| e.path()).collect())
}

fn steam_profile() -> (String, Option<PathBuf>) {
    let Some(root) = steam_root() else { return (String::new(), None) };
    let (id, name) = steam_user(&root).unwrap_or_default();
    let avatar = Some(root.join("config/avatarcache").join(format!("{id}.png"))).filter(|p| !id.is_empty() && p.exists());
    (name, avatar)
}

fn steam_playtime(root: &Path) -> HashMap<String, (u32, u64)> {
    let mut out = HashMap::new();
    for u in user_dirs(root) {
        if let Ok(b) = fs::read(u.join("config/localconfig.vdf")) {
            parse_playtime(&String::from_utf8_lossy(&b), &mut out);
        }
    }
    out
}
fn parse_playtime(t: &str, out: &mut HashMap<String, (u32, u64)>) {
    let (mut stack, mut last): (Vec<String>, String) = (vec![], String::new());
    for l in t.lines() {
        let s = l.trim();
        if s == "{" {
            stack.push(std::mem::take(&mut last));
        } else if s == "}" {
            stack.pop();
        } else {
            let q = quoted(s);
            let n = stack.len();
            if q.len() == 1 {
                last = q[0].clone();
            } else if q.len() == 2 && n >= 2 && stack[n - 2].eq_ignore_ascii_case("apps") && (q[0] == "Playtime" || q[0] == "LastPlayed") {
                let e = out.entry(stack[n - 1].clone()).or_insert((0, 0));
                if q[0] == "Playtime" {
                    e.0 = e.0.max(q[1].parse().unwrap_or(0));
                } else {
                    e.1 = e.1.max(q[1].parse().unwrap_or(0));
                }
            }
        }
    }
}

const STEAM64: u64 = 76_561_197_960_265_728;

#[derive(Clone, Default, PartialEq, Debug)]
struct Friend {
    id: u64,
    name: String,
    avatar: String,
    state: Option<u8>,
    game: String,
}

impl Friend {
    fn status(&self) -> Option<String> {
        let st = self.state?;
        Some(match st {
            0 => "Hors ligne".into(),
            _ if !self.game.is_empty() => format!("Joue à {}", self.game),
            2 => "Occupé".into(),
            3 | 4 => "Absent".into(),
            _ => "En ligne".into(),
        })
    }
    fn rank(&self) -> u8 {
        match self.state {
            None | Some(0) => 3,
            Some(_) if !self.game.is_empty() => 0,
            Some(3 | 4) => 2,
            Some(_) => 1,
        }
    }
    fn online(&self) -> bool {
        self.rank() < 3
    }
    fn avatar_hash(&self) -> Option<&str> {
        Some(self.avatar.as_str()).filter(|h| h.len() >= 20 && h.chars().all(|c| c.is_ascii_hexdigit()) && !h.trim_matches('0').is_empty())
    }
}

fn friend_id(key: &str) -> Option<u64> {
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match key.len() {
        17 if key.starts_with("7656119") => key.parse().ok(),
        1..=10 => key.parse::<u32>().ok().filter(|&n| n > 0).map(|n| n as u64 + STEAM64),
        _ => None,
    }
}

fn parse_friends(t: &str, me: u64) -> Vec<Friend> {
    let mut out: Vec<Friend> = vec![];
    let (mut stack, mut last): (Vec<String>, String) = (vec![], String::new());
    for l in t.lines() {
        let s = l.trim();
        if s == "{" {
            stack.push(std::mem::take(&mut last));
        } else if s == "}" {
            stack.pop();
        } else {
            let q = quoted(s);
            if q.len() == 1 {
                last = q[0].clone();
            } else if q.len() == 2 && stack.len() == 3 && stack[1].eq_ignore_ascii_case("friends") && (q[0] == "name" || q[0] == "avatar") {
                let Some(id) = friend_id(&stack[2]).filter(|&id| id != me) else { continue };
                let i = match out.iter().position(|f| f.id == id) {
                    Some(i) => i,
                    None => {
                        out.push(Friend { id, ..Default::default() });
                        out.len() - 1
                    }
                };
                if q[0] == "name" {
                    out[i].name = q[1].clone();
                } else {
                    out[i].avatar = q[1].clone();
                }
            }
        }
    }
    out.retain(|f| !f.name.trim().is_empty());
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn my_id64(root: &Path) -> Option<u64> {
    steam_id(root)?.parse().ok()
}

fn local_friends() -> Vec<Friend> {
    let Some(root) = steam_root() else { return vec![] };
    let me = my_id64(&root).unwrap_or(0);
    let mut out: Vec<Friend> = vec![];
    for u in user_dirs(&root) {
        if let Ok(b) = fs::read(u.join("config/localconfig.vdf")) {
            for f in parse_friends(&String::from_utf8_lossy(&b), me) {
                if !out.iter().any(|o| o.id == f.id) {
                    out.push(f);
                }
            }
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

const CLE_REFUSEE: &str = "Steam a refusé la clé";

fn valid_key(k: &str) -> bool {
    k.len() == 32 && k.chars().all(|c| c.is_ascii_hexdigit())
}

fn curl_get(url: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut c = plat::quiet(Command::new(plat::curl()).args(["-s", "-m", "15", "-w", "\n%{http_code}", "--config", "-"]))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "curl introuvable".to_string())?;
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(format!("url = \"{url}\"\n").as_bytes());
    }
    let out = c.wait_with_output().map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = t.rsplit_once('\n').unwrap_or(("", t.as_str()));
    match code.trim() {
        "200" => Ok(body.to_string()),
        "401" | "403" => Err(format!("{CLE_REFUSEE} : vérifie-la dans les réglages.")),
        "429" => Err("Steam limite les demandes : nouvel essai dans une minute.".into()),
        "000" | "" => Err("Steam injoignable (pas de connexion ?)".into()),
        c => Err(format!("Steam a répondu avec l'erreur {c}.")),
    }
}

fn parse_friend_list(t: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    v["friendslist"]["friends"].as_array().into_iter().flatten().filter_map(|f| f["steamid"].as_str().map(str::to_string)).filter(|s| friend_id(s).is_some()).collect()
}

fn parse_summaries(t: &str) -> Vec<Friend> {
    let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    v["response"]["players"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            Some(Friend {
                id: p["steamid"].as_str()?.parse().ok()?,
                name: p["personaname"].as_str().unwrap_or("").to_string(),
                avatar: p["avatarhash"].as_str().unwrap_or("").to_string(),
                state: Some(p["personastate"].as_u64().unwrap_or(0).min(9) as u8),
                game: p["gameextrainfo"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

fn api_friends(key: &str, me: u64) -> Result<Vec<Friend>, String> {
    let base = std::env::var("VRAC_API").unwrap_or_else(|_| "https://api.steampowered.com".into()) + "/ISteamUser";
    let ids = parse_friend_list(&curl_get(&format!("{base}/GetFriendList/v1/?key={key}&steamid={me}&relationship=friend"))?);
    let mut out = vec![];
    for chunk in ids.chunks(100) {
        out.extend(parse_summaries(&curl_get(&format!("{base}/GetPlayerSummaries/v2/?key={key}&steamids={}", chunk.join(",")))?));
    }
    out.retain(|f| f.id != me);
    out.sort_by_key(|f| (f.rank(), f.name.to_lowercase()));
    Ok(out)
}

enum FriendsMsg {
    List(Vec<Friend>, bool),
    Error(String),
}

fn spawn_friends(ctx: egui::Context, key: String, generation: Arc<AtomicUsize>) -> mpsc::Receiver<FriendsMsg> {
    let (tx, rx) = mpsc::channel();
    let mine = generation.load(Relaxed);
    std::thread::spawn(move || {
        let send = |m: FriendsMsg| {
            let ok = tx.send(m).is_ok();
            ctx.request_repaint();
            ok
        };
        if !send(FriendsMsg::List(local_friends(), false)) || key.is_empty() {
            return;
        }
        if !valid_key(&key) {
            send(FriendsMsg::Error("Une clé d'API Steam fait 32 caractères (chiffres et lettres de A à F).".into()));
            return;
        }
        let Some(me) = steam_root().and_then(|r| my_id64(&r)) else {
            send(FriendsMsg::Error("Aucun compte Steam connecté : statut des amis indisponible.".into()));
            return;
        };
        while generation.load(Relaxed) == mine {
            let (m, stop) = match api_friends(&key, me) {
                Ok(v) => (FriendsMsg::List(v, true), false),
                Err(e) => {
                    let refused = e.starts_with(CLE_REFUSEE);
                    (FriendsMsg::Error(e), refused)
                }
            };
            if !send(m) || stop {
                return;
            }
            for _ in 0..60 {
                if generation.load(Relaxed) != mine {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    });
    rx
}

fn scan_steam() -> Vec<Game> {
    let Some(root) = steam_root() else { return vec![] };
    let played = steam_playtime(&root);
    let mut libs = vec![];
    if let Ok(t) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        for l in t.lines() {
            let q = quoted(l);
            if q.len() == 2 && q[0] == "path" {
                libs.push(backslashes(Path::new(&q[1])));
            }
        }
    }
    libs.push(backslashes(&root));
    let mut seen = HashSet::new();
    libs.retain(|l| seen.insert(plat::path_key(l)));
    let mut out: HashMap<String, Game> = HashMap::new();
    for lib in libs {
        let Ok(rd) = fs::read_dir(lib.join("steamapps")) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = fs::read_to_string(e.path()) else { continue };
            let (mut id, mut name, mut last, mut dir) = (String::new(), String::new(), 0u64, String::new());
            let mut flags = 4u32;
            let mut size = 0u64;
            for l in t.lines() {
                let q = quoted(l);
                if q.len() == 2 {
                    match q[0].as_str() {
                        "StateFlags" => flags = q[1].parse().unwrap_or(4),
                        "SizeOnDisk" => size = q[1].parse().unwrap_or(0),
                        "appid" => id = q[1].clone(),
                        "name" => name = q[1].clone(),
                        "installdir" => dir = q[1].clone(),
                        "LastPlayed" => last = q[1].parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            let skip = ["Steamworks Common", "Proton", "Steam Linux Runtime", "Redistributable"];
            if id.is_empty() || name.is_empty() || skip.iter().any(|s| name.contains(s)) {
                continue;
            }
            let folder = lib.join("steamapps").join("common").join(&dir);
            let (pt, lp) = played.get(&id).copied().unwrap_or((0, 0));
            out.insert(
                format!("steam:{id}"),
                Game {
                    id: format!("steam:{id}"),
                    covers: steam_covers(&root, &id, Some(&folder)),
                    hero: steam_hero(&root, &id),
                    logo: steam_logo(&root, &id),
                    launch_url: format!("steam://rungameid/{id}"),
                    install_url: format!("steam://install/{id}"),
                    name,
                    store: Store::Steam,
                    installed: true,
                    update: flags != 4,
                    last_played: last.max(lp),
                    playtime: pt,
                    dir: Some(folder),
                    size,
                },
            );
        }
    }
    let skip = ["Test Server", "Dedicated Server", "Playtest", "SDK"];
    for (aid, name) in steam_owned(&root) {
        let key = format!("steam:{aid}");
        if aid == 480 || out.contains_key(&key) || skip.iter().any(|s| name.contains(s)) {
            continue;
        }
        let id = aid.to_string();
        let (pt, lp) = played.get(&id).copied().unwrap_or((0, 0));
        out.insert(
            key.clone(),
            Game {
                id: key,
                covers: steam_covers(&root, &id, None),
                hero: steam_hero(&root, &id),
                logo: steam_logo(&root, &id),
                launch_url: format!("steam://rungameid/{id}"),
                install_url: format!("steam://install/{id}"),
                name,
                last_played: lp,
                playtime: pt,
                ..Default::default()
            },
        );
    }
    out.into_values().collect()
}

struct CatItem {
    title: String,
    ns: String,
    app: String,
    image: Option<String>,
    wide: Option<String>,
    logo: Option<String>,
}

fn epic_data() -> PathBuf {
    let c = plat::epic_candidates();
    c.iter().find(|p| p.join("Manifests").is_dir() || p.join("Catalog").is_dir()).or(c.first()).cloned().unwrap_or_default()
}

fn epic_catalog() -> HashMap<String, CatItem> {
    use base64::Engine;
    let Ok(raw) = fs::read(epic_data().join(r"Catalog\catcache.bin")) else { return HashMap::new() };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(raw.iter().copied().filter(|c| !c.is_ascii_whitespace()).collect::<Vec<_>>()) else { return HashMap::new() };
    parse_catalog(&bytes)
}

fn parse_catalog(bytes: &[u8]) -> HashMap<String, CatItem> {
    let mut out = HashMap::new();
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else { return out };
    for e in v.as_array().into_iter().flatten() {
        let is_game = e["categories"].as_array().is_some_and(|a| a.iter().any(|c| c["path"] == "games"));
        let s = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
        let imgs = e["keyImages"].as_array();
        let img = |t: &str| imgs.and_then(|a| a.iter().find(|k| k["type"] == t)).map(|k| s(&k["url"]));
        let item = CatItem {
            title: epic_title(&s(&e["title"])),
            ns: s(&e["namespace"]),
            app: s(&e["releaseInfo"][0]["appId"]),
            image: img("DieselGameBoxTall").or_else(|| img("DieselGameBox")),
            wide: img("DieselStoreFrontWide").or_else(|| img("OfferImageWide")).or_else(|| img("DieselGameBox")),
            logo: img("DieselGameBoxLogo"),
        };
        if is_game && !item.app.is_empty() && !item.title.contains("Public Testing") {
            out.insert(s(&e["id"]), item);
        }
    }
    out
}

fn epic_art(c: &CatItem, app: &str) -> (Vec<Src>, Vec<Src>) {
    let hero = c.wide.clone().map(|u| Src::Url(u, format!("epic_{app}_hero.jpg"))).into_iter().collect();
    let logo = c.logo.clone().map(|u| Src::Url(u, format!("epic_{app}_logo.png"))).into_iter().collect();
    (hero, logo)
}

fn epic_title(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut out = String::new();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '?' && i > 0 && c[i - 1].is_alphanumeric() {
            match c.get(i + 1) {
                None | Some(' ' | ':' | ',') => continue,
                Some(n) if n.is_uppercase() => {
                    out.push(' ');
                    continue;
                }
                _ => {}
            }
        }
        out.push(ch);
    }
    out
}

fn epic_url(ns: &str, item: &str, app: &str, action: &str) -> String {
    format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action={action}&silent=true")
}

fn scan_epic() -> Vec<Game> {
    let cat = epic_catalog();
    let mut out = vec![];
    let mut seen = HashSet::new();
    for e in fs::read_dir(epic_data().join("Manifests")).into_iter().flatten().flatten() {
        if e.path().extension().is_none_or(|x| x != "item") {
            continue;
        }
        let Some(v) = fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let is_game = v["AppCategories"].as_array().is_none_or(|a| a.iter().any(|c| c == "games"));
        let (name, app, ns, item) = (s("DisplayName"), s("AppName"), s("CatalogNamespace"), s("CatalogItemId"));
        if !is_game || name.is_empty() || app.is_empty() {
            continue;
        }
        let dir = Some(backslashes(Path::new(&s("InstallLocation")))).filter(|d| !d.as_os_str().is_empty());
        let mut covers: Vec<Src> = cat.get(&item).and_then(|c| c.image.clone()).map(|u| Src::Url(u, format!("epic_{app}.jpg"))).into_iter().collect();
        covers.extend(dir.clone().map(Src::Dir));
        let (hero, logo) = cat.get(&item).map(|c| epic_art(c, &app)).unwrap_or_default();
        seen.insert(app.clone());
        out.push(Game {
            id: format!("epic:{app}"),
            launch_url: epic_url(&ns, &item, &app, "launch"),
            install_url: epic_url(&ns, &item, &app, "install"),
            name,
            store: Store::Epic,
            installed: true,
            covers,
            dir,
            size: v["InstallSize"].as_u64().unwrap_or(0),
            hero,
            logo,
            ..Default::default()
        });
    }
    for (item, c) in &cat {
        if seen.contains(&c.app) {
            continue;
        }
        seen.insert(c.app.clone());
        out.push(Game {
            id: format!("epic:{}", c.app),
            launch_url: epic_url(&c.ns, item, &c.app, "launch"),
            install_url: epic_url(&c.ns, item, &c.app, "install"),
            name: c.title.clone(),
            store: Store::Epic,
            covers: c.image.clone().map(|u| Src::Url(u, format!("epic_{}.jpg", c.app))).into_iter().collect(),
            hero: epic_art(c, &c.app).0,
            logo: epic_art(c, &c.app).1,
            ..Default::default()
        });
    }
    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let mut titles = HashSet::new();
    out.retain(|g| titles.insert(norm(&g.name)));
    out
}

fn setup_lines() -> Vec<(bool, String)> {
    let mut v = vec![];
    match steam_root() {
        Some(r) => {
            let (id, name) = steam_user(&r).unwrap_or_default();
            v.push((true, format!("Steam trouvé : {}", backslashes(&r).display())));
            v.push((!id.is_empty(), if id.is_empty() { "Aucun compte Steam connecté (ouvre Steam et connecte-toi)".to_string() } else { format!("Compte Steam : {}", if name.is_empty() { &id } else { &name }) }));
            if LIBRARY_UNREADABLE.load(Relaxed) {
                v.push((false, "Bibliothèque Steam illisible : seuls les jeux installés sont listés".to_string()));
            }
        }
        None => v.push((false, "Steam introuvable".to_string())),
    }
    if !cfg!(all(unix, not(target_os = "macos"))) {
        let epic = epic_data().join("Manifests").exists();
        v.push((epic, if epic { "Epic Games Launcher trouvé" } else { "Epic Games Launcher introuvable" }.to_string()));
    }
    v
}

fn scan_other(custom: &[(String, String)]) -> Vec<Game> {
    let other = |id: String, name: &str, target: String, dir: Option<PathBuf>| Game {
        id,
        name: name.to_string(),
        store: Store::Other,
        installed: true,
        launch_url: target,
        dir,
        ..Default::default()
    };
    let mut out = vec![];
    for (id, name, target) in plat::autres_jeux() {
        let dir = Path::new(&target).parent().filter(|_| !target.starts_with("shell:")).map(Path::to_path_buf);
        out.push(other(id.into(), name, target, dir));
    }
    for (name, path) in custom {
        out.push(other(format!("other:{path}"), name, path.clone(), Path::new(path).parent().map(Path::to_path_buf)));
    }
    out
}

fn scan_all(custom: &[(String, String)]) -> Vec<Game> {
    let mut g = scan_steam();
    g.extend(scan_epic());
    g.extend(scan_other(custom));
    g
}

fn open_url(url: &str) {
    plat::open(url);
}

fn pick_file(what: Pick, tx: mpsc::Sender<(Pick, String)>, ctx: egui::Context) {
    std::thread::spawn(move || {
        match plat::choose_file(matches!(what, Pick::Cover(_))) {
            Ok(Some(path)) => drop(tx.send((what, path))),
            Ok(None) => return,
            Err(message) => drop(tx.send((Pick::Message, message))),
        }
        ctx.request_repaint();
    });
}
enum Pick {
    Cover(String),
    AddGame,
    Message,
}
fn custom_cover(id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    plat::cache_dir().join("covers").join(format!("custom_{safe}"))
}

fn fetch(url: &str, to: &Path) -> bool {
    let ok = plat::quiet(Command::new(plat::curl()).args(["-s", "-f", "-L", "-m", "15", "-o"]).arg(to).arg(url)).status().is_ok_and(|s| s.success());
    if !ok || fs::metadata(to).map(|m| m.len()).unwrap_or(0) < 1000 {
        let _ = fs::remove_file(to);
        return false;
    }
    true
}

fn open_image(p: &Path) -> Option<image::DynamicImage> {
    image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()
}

fn resolve(src: &Src, cache: &Path) -> Option<image::DynamicImage> {
    match src {
        Src::File(p) => open_image(p),
        Src::Dir(d) => open_image(&folder_image(d)?),
        Src::Cache(root, id, name) => open_image(&cache_file(root, id, name)?),
        Src::Url(u, name) => {
            let f = cache.join(name);
            if !f.exists() && !fetch(u, &f) {
                return None;
            }
            let img = open_image(&f);
            if img.is_none() {
                let _ = fs::remove_file(&f);
            }
            img
        }
    }
}

fn fit(img: image::DynamicImage, crop: bool) -> image::RgbaImage {
    let f = image::imageops::FilterType::Triangle;
    let r = img.width() as f32 / img.height().max(1) as f32;
    if crop || (0.55..=0.8).contains(&r) {
        return img.resize_to_fill(TEX_W, TEX_H, f).to_rgba8();
    }
    let h = img.resize(TEX_W, TEX_H, f).to_rgba8();
    // image trop large ou trop haute : les bandes vides sont remplies par la même image, floutée et assombrie
    let fond = image::imageops::blur(&img.resize_to_fill(TEX_W / 8, TEX_H / 8, f).to_rgba8(), 1.5);
    let mut c = image::imageops::resize(&fond, TEX_W, TEX_H, f);
    for p in c.pixels_mut() {
        for k in 0..3 {
            p[k] = (p[k] as u16 * 45 / 100) as u8;
        }
        p[3] = 255;
    }
    image::imageops::overlay(&mut c, &h, ((TEX_W - h.width()) / 2) as i64, ((TEX_H - h.height()) / 2) as i64);
    c
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Cover,
    Hero,
    Logo,
    Avatar,
}

struct Job {
    key: String,
    srcs: Vec<Src>,
    fallback: Vec<Src>,
    kind: Kind,
}

fn is_hero(s: &Src) -> bool {
    matches!(s, Src::Url(_, n) if n.contains("hero")) || matches!(s, Src::Cache(_, _, n) if n.contains("hero"))
}

fn color_image(img: image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

fn blurred(img: image::DynamicImage) -> image::RgbaImage {
    let f = image::imageops::FilterType::Triangle;
    let small = image::imageops::blur(&img.resize_to_fill(64, 32, f).to_rgba8(), 1.6);
    image::imageops::resize(&small, 1024, 512, f)
}

fn process(job: &Job, cache: &Path) -> Option<ColorImage> {
    let f = image::imageops::FilterType::Triangle;
    if let Some((img, src)) = job.srcs.iter().find_map(|s| resolve(s, cache).map(|i| (i, s))) {
        let shrink = |img: image::DynamicImage, w: u32, h: u32| if img.width() > w || img.height() > h { img.resize(w, h, f) } else { img };
        return Some(match job.kind {
            Kind::Cover => color_image(fit(img, is_hero(src))),
            Kind::Hero => color_image(shrink(img, 1920, 1920).to_rgba8()),
            Kind::Logo => color_image(shrink(img, 960, 480).to_rgba8()),
            Kind::Avatar => color_image(img.resize_to_fill(64, 64, f).to_rgba8()),
        });
    }
    let img = job.fallback.iter().find_map(|s| resolve(s, cache))?;
    Some(color_image(blurred(img)))
}

fn spawn_loader(ctx: egui::Context) -> (mpsc::Sender<Job>, mpsc::Receiver<(String, Option<ColorImage>)>) {
    let cache = plat::cache_dir().join("covers");
    let _ = fs::create_dir_all(&cache);
    let (job_tx, job_rx) = mpsc::channel::<Job>();
    let job_rx = Arc::new(Mutex::new(job_rx));
    let (tx, rx) = mpsc::channel();
    for _ in 0..4 {
        let (tx, ctx, cache, job_rx) = (tx.clone(), ctx.clone(), cache.clone(), job_rx.clone());
        std::thread::spawn(move || loop {
            let job = job_rx.lock().unwrap().recv();
            let Ok(job) = job else { return };
            let ci = process(&job, &cache);
            if tx.send((job.key, ci)).is_err() {
                return;
            }
            ctx.request_repaint();
        });
    }
    (job_tx, rx)
}

const PAGE_JEUX: usize = 0;
const PAGE_PROFIL: usize = 1;
const PAGE_REGLAGES: usize = 2;
const TOUT: usize = 3;
const BARRE_H: f32 = 76.0;
const MARGE: f32 = 32.0;

struct App {
    games: Vec<Game>,
    tex: HashMap<String, TextureHandle>,
    requested: HashMap<String, f64>,
    missing: HashSet<String>,
    jobs: mpsc::Sender<Job>,
    rx: mpsc::Receiver<(String, Option<ColorImage>)>,
    popup_at_press: bool,
    last_play: Option<(String, f64)>,
    scan_rx: Option<mpsc::Receiver<Vec<Game>>>,
    last_scan: f64,
    was_focused: bool,
    pick_tx: mpsc::Sender<(Pick, String)>,
    pick_rx: mpsc::Receiver<(Pick, String)>,
    query: String,
    focus_search: bool,
    sel: Option<usize>,
    sel_moved: bool,
    filter: Filter,
    st: State,
    toast: Option<(String, f64)>,
    persona: String,
    avatar: Option<TextureHandle>,
    diag: Vec<(bool, String)>,
    friends: Vec<Friend>,
    friends_live: bool,
    friends_err: Option<String>,
    friends_rx: mpsc::Receiver<FriendsMsg>,
    friends_gen: Arc<AtomicUsize>,
    friends_open: bool,
    key_edit: String,
    api_key: String,
    key_stored: bool,
    key_rx: Option<mpsc::Receiver<(String, bool)>>,
    view: Option<(usize, usize, String, u8, usize)>,
    shown: HashMap<String, f64>,
    kbd_at: f64,
    fade_t0: f64,
    hero_t0: f64,
    hero_id: Option<String>,
    fade_all: bool,
    scan_t0: f64,
    spin_stop: Option<(f32, f64)>,
    spin_from: f32,
    bandeau: Option<String>,
    tried: HashSet<String>,
    sys_motion: u8,
    motion_rx: mpsc::Receiver<u8>,
    /// Fenêtre native (HWND sous Windows), pour le flou Acrylique.
    fenetre: isize,
    flou: bool,
}

fn gras() -> egui::FontFamily {
    egui::FontFamily::Name("gras".into())
}
fn titre() -> egui::FontFamily {
    egui::FontFamily::Name("titre".into())
}

fn accent_of(st: &State) -> Color32 {
    st.couleur.map_or(ACCENTS[st.accent.min(ACCENTS.len() - 1)].0, |[r, g, b]| Color32::from_rgb(r, g, b))
}

fn apply_theme(ctx: &egui::Context, accent: Color32) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = FOND;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SURFACE;
    v.selection.bg_fill = accent.gamma_multiply(0.45);
    v.widgets.hovered.bg_stroke.color = accent;
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| s.animation_time = 0.0);
}

static MOUVEMENT: AtomicU8 = AtomicU8::new(0);
/// Opacité du fond de la fenêtre (255 = opaque, moins quand le fond est transparent).
static FOND_A: AtomicU8 = AtomicU8::new(255);
static BARRE_A: AtomicU8 = AtomicU8::new(255);

fn fond() -> Color32 {
    FOND.gamma_multiply(FOND_A.load(Relaxed) as f32 / 255.0)
}

fn barre() -> Color32 {
    BARRE.gamma_multiply(BARRE_A.load(Relaxed) as f32 / 255.0)
}

fn transparent() -> bool {
    FOND_A.load(Relaxed) < 255
}

/// 0 douces, 1 réduites, 2 aucune : ce que l'appli fait vraiment.
fn niveau(st: &State, sys: u8) -> u8 {
    if !st.effects {
        2
    } else {
        st.motion.map_or(sys, |m| m as u8)
    }
}
static CLAVIER: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Tween {
    key: usize,
    from: f32,
    to: f32,
    t0: f64,
    secs: f32,
}

impl Tween {
    fn at(&self, now: f64) -> f32 {
        let t = ((now - self.t0) as f32 / self.secs.max(0.001)).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * egui::emath::easing::cubic_out(t)
    }
}

fn tween(ctx: &egui::Context, id: egui::Id, key: usize, target: f32, secs: f32, moves: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let level = MOUVEMENT.load(Relaxed);
    let instant = level == 2 || (moves && level == 1) || CLAVIER.load(Relaxed);
    let prev = ctx.data(|d| d.get_temp::<Tween>(id));
    let t = match prev {
        Some(p) if p.key != key && !instant => Tween { key, from: p.at(now), to: target, t0: now, secs },
        Some(p) if p.key == key && p.at(now) != p.to => Tween { to: target, from: p.from + target - p.to, ..p },
        _ => Tween { key, from: target, to: target, t0: now, secs },
    };
    ctx.data_mut(|d| d.insert_temp(id, t));
    let v = t.at(now);
    if v != target {
        ctx.request_repaint();
    }
    v
}

fn fade(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
    tween(ctx, id, on as usize, if on { 1.0 } else { 0.0 }, secs, false)
}

fn since(ctx: &egui::Context, t0: f64, secs: f32) -> f32 {
    if MOUVEMENT.load(Relaxed) == 2 {
        return 1.0;
    }
    let t = ((ctx.input(|i| i.time) - t0) as f32 / secs).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(t)
}

fn press(ctx: &egui::Context, r: &egui::Response) -> f32 {
    let down = r.is_pointer_button_down_on();
    tween(ctx, r.id.with("appui"), down as usize, if down { 0.96 } else { 1.0 }, 0.1, true)
}

fn moves() -> bool {
    MOUVEMENT.load(Relaxed) == 0
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

fn overlap(a: egui::Rect, b: egui::Rect) -> f32 {
    let i = a.intersect(b);
    if i.is_positive() {
        (i.width() * i.height()) / (b.width() * b.height()).max(1.0)
    } else {
        0.0
    }
}

fn indicator(ctx: &egui::Context, id: egui::Id, key: usize, target: egui::Rect, secs: f32) -> egui::Rect {
    let x0 = tween(ctx, id.with(0), key, target.min.x, secs, true);
    let y0 = tween(ctx, id.with(1), key, target.min.y, secs, true);
    let x1 = tween(ctx, id.with(2), key, target.max.x, secs, true);
    let y1 = tween(ctx, id.with(3), key, target.max.y, secs, true);
    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
}

fn gradient(p: &egui::Painter, r: egui::Rect, a: Color32, b: Color32, horizontal: bool) {
    let mut m = egui::Mesh::default();
    let (tr, bl) = if horizontal { (b, a) } else { (a, b) };
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), tr);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), bl);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

/// Un rectangle aux couleurs de coins `[haut gauche, haut droit, bas droit, bas gauche]`,
/// texturé ou non. Avec `cut`, tout ce qui est sous `cut` s'efface jusqu'au bas,
/// pour que le bandeau se fonde dans un fond transparent.
fn quad(p: &egui::Painter, r: egui::Rect, c: [Color32; 4], tex: Option<(egui::TextureId, egui::Rect)>, cut: Option<f32>) {
    let (id, uv) = tex.unwrap_or((egui::TextureId::default(), egui::Rect::from_min_max(egui::epaint::WHITE_UV, egui::epaint::WHITE_UV)));
    let mut m = egui::Mesh::with_texture(id);
    let mut band = |y0: f32, y1: f32, top: [Color32; 2], bottom: [Color32; 2]| {
        let n = m.vertices.len() as u32;
        let v = |y: f32| egui::lerp(uv.min.y..=uv.max.y, (y - r.min.y) / r.height().max(1.0));
        for (pos, uvp, col) in [
            (egui::pos2(r.min.x, y0), egui::pos2(uv.min.x, v(y0)), top[0]),
            (egui::pos2(r.max.x, y0), egui::pos2(uv.max.x, v(y0)), top[1]),
            (egui::pos2(r.max.x, y1), egui::pos2(uv.max.x, v(y1)), bottom[1]),
            (egui::pos2(r.min.x, y1), egui::pos2(uv.min.x, v(y1)), bottom[0]),
        ] {
            m.vertices.push(egui::epaint::Vertex { pos, uv: uvp, color: col });
        }
        m.add_triangle(n, n + 1, n + 2);
        m.add_triangle(n, n + 2, n + 3);
    };
    match cut {
        Some(y) if y > r.min.y && y < r.max.y => {
            let f = (y - r.min.y) / r.height();
            let mid = [mix(c[0], c[3], f), mix(c[1], c[2], f)];
            band(r.min.y, y, [c[0], c[1]], mid);
            band(y, r.max.y, mid, [Color32::TRANSPARENT; 2]);
        }
        _ => band(r.min.y, r.max.y, [c[0], c[1]], [c[3], c[2]]),
    }
    p.add(m);
}

fn cover_uv(tex: Vec2, r: egui::Rect) -> egui::Rect {
    let (ta, ra) = (tex.x / tex.y.max(1.0), r.width() / r.height().max(1.0));
    if ta > ra {
        let w = ra / ta;
        egui::Rect::from_min_max(egui::pos2((1.0 - w) / 2.0, 0.0), egui::pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = ta / ra;
        egui::Rect::from_min_max(egui::pos2(0.0, (1.0 - h) * 0.3), egui::pos2(1.0, (1.0 - h) * 0.3 + h))
    }
}

type Dessin = fn(&egui::Painter, egui::Pos2, Color32);

fn draw_star(p: &egui::Painter, c: egui::Pos2, r: f32, filled: bool, col: Color32) {
    use std::f32::consts::PI;
    let pts: Vec<egui::Pos2> = (0..10)
        .map(|i| {
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            c + Vec2::new(a.cos(), a.sin()) * if i % 2 == 0 { r } else { r * 0.45 }
        })
        .collect();
    if filled {
        for i in 0..10 {
            p.add(egui::Shape::convex_polygon(vec![c, pts[i], pts[(i + 1) % 10]], col, egui::Stroke::NONE));
        }
    }
    p.add(egui::Shape::closed_line(pts, egui::Stroke::new(1.6, col)));
}

fn draw_refresh(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    draw_refresh_turned(p, c, col, 0.0);
}

const TAU: f32 = std::f32::consts::TAU;
/// Secondes par tour de la flèche « Rescanner ».
const TOUR: f32 = 0.7;
/// Angle après `t` secondes de recherche : départ en douceur, puis vitesse constante.
fn fleche_tourne(t: f32) -> f32 {
    TAU / TOUR * if t < 0.15 { t * t / 0.3 } else { t - 0.075 }
}
/// Recherche finie à l'angle `a` : la flèche ralentit jusqu'à un tour complet (un au moins, même si
/// la recherche n'a pris qu'un instant) et s'arrête droite. Rien une fois arrêtée.
fn fleche_finit(a: f32, t: f32) -> Option<f32> {
    let but = ((a / TAU + 0.2).ceil()).max(1.0) * TAU;
    let duree = 2.0 * (but - a) * TOUR / TAU;
    (t < duree).then(|| but - (but - a) * (1.0 - t / duree).powi(2))
}
fn draw_refresh_turned(p: &egui::Painter, c: egui::Pos2, col: Color32, rot: f32) {
    use std::f32::consts::PI;
    let rad = 8.0;
    let at = |a: f32| c + Vec2::new(a.cos(), a.sin()) * rad;
    let pts: Vec<egui::Pos2> = (0..=24).map(|i| at(rot - PI / 3.0 + i as f32 * (1.5 * PI) / 24.0)).collect();
    let end = *pts.last().unwrap();
    p.add(egui::Shape::line(pts, egui::Stroke::new(2.0, col)));
    let a = rot - PI / 3.0 + 1.5 * PI;
    let tan = Vec2::new(-a.sin(), a.cos());
    let n = Vec2::new(a.cos(), a.sin());
    p.add(egui::Shape::convex_polygon(vec![end + tan * 5.5, end + n * 4.0, end - n * 4.0], col, egui::Stroke::NONE));
}

fn draw_grid(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let r = egui::Rect::from_center_size(c + Vec2::new(dx * 5.0, dy * 5.0), Vec2::splat(7.5));
        p.rect_filled(r, 2.0, col);
    }
}

fn draw_person(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    use std::f32::consts::PI;
    let s = egui::Stroke::new(2.0, col);
    p.circle_stroke(c + Vec2::new(0.0, -4.5), 4.2, s);
    let base = c + Vec2::new(0.0, 10.0);
    let pts: Vec<egui::Pos2> = (0..=16).map(|i| base + Vec2::angled(PI + i as f32 * PI / 16.0) * Vec2::new(8.0, 7.0)).collect();
    p.add(egui::Shape::line(pts, s));
}

fn draw_gear(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    use std::f32::consts::PI;
    for k in 0..8 {
        let d = Vec2::angled(k as f32 * PI / 4.0);
        p.line_segment([c + d * 6.5, c + d * 9.5], egui::Stroke::new(3.2, col));
    }
    p.circle_stroke(c, 6.8, egui::Stroke::new(2.0, col));
    p.circle_stroke(c, 2.6, egui::Stroke::new(1.8, col));
}

fn draw_search(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    let s = egui::Stroke::new(1.8, col);
    p.circle_stroke(c + Vec2::new(-1.5, -1.5), 5.0, s);
    p.line_segment([c + Vec2::new(2.2, 2.2), c + Vec2::new(6.0, 6.0)], s);
}

fn draw_play(p: &egui::Painter, c: egui::Pos2, col: Color32) {
    p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-4.0, -6.5), c + Vec2::new(6.5, 0.0), c + Vec2::new(-4.0, 6.5)], col, egui::Stroke::NONE));
}

/// Blanc et noir comme le bouton Jouer : lisible sur toute pochette, quelle que soit la couleur choisie.
fn draw_download(p: &egui::Painter, c: egui::Pos2, a: f32) {
    p.circle_filled(c, 28.0, Color32::from_black_alpha((90.0 * a) as u8));
    p.circle_filled(c, 25.0, Color32::WHITE.gamma_multiply(a));
    let s = egui::Stroke::new(3.0, FOND.gamma_multiply(a));
    p.line_segment([c + Vec2::new(0.0, -10.0), c + Vec2::new(0.0, 7.0)], s);
    p.line_segment([c + Vec2::new(-8.0, 0.0), c + Vec2::new(0.0, 8.0)], s);
    p.line_segment([c + Vec2::new(8.0, 0.0), c + Vec2::new(0.0, 8.0)], s);
    p.line_segment([c + Vec2::new(-9.0, 13.0), c + Vec2::new(9.0, 13.0)], s);
}

fn nav_button(ui: &mut egui::Ui, active: Option<bool>, tip: &str) -> (egui::Response, f32) {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    resp.widget_info(|| match active {
        Some(a) => egui::WidgetInfo::selected(egui::Role::Tab, true, a, tip),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, tip),
    });
    let active = active == Some(true);
    let h = fade(ui.ctx(), resp.id.with("survol"), resp.hovered() && !active, 0.12);
    if h > 0.0 {
        ui.painter().rect_filled(r, 12.0, Color32::from_white_alpha((20.0 * h) as u8));
    }
    (resp.on_hover_text(tip), h)
}

/// Sans barre de titre, Windows ne donne plus de bords pour redimensionner : on les refait
/// (5 px tout autour). L'appui y est retiré des entrées d'egui (voir `raw_input_hook`), sinon
/// la barre de défilement ou la pochette dessous le recevrait aussi.
fn edge_dir(p: egui::Pos2, r: egui::Rect) -> Option<(egui::ResizeDirection, egui::CursorIcon)> {
    use egui::{CursorIcon as C, ResizeDirection as D};
    let m = 5.0;
    let (w, e, n, s) = (p.x < r.min.x + m, p.x > r.max.x - m, p.y < r.min.y + m, p.y > r.max.y - m);
    Some(match (n, s, w, e) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNwSe),
        (true, _, _, true) => (D::NorthEast, C::ResizeNeSw),
        (_, true, true, _) => (D::SouthWest, C::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, C::ResizeNwSe),
        (true, ..) => (D::North, C::ResizeVertical),
        (_, true, ..) => (D::South, C::ResizeVertical),
        (_, _, true, _) => (D::West, C::ResizeHorizontal),
        (_, _, _, true) => (D::East, C::ResizeHorizontal),
        _ => return None,
    })
}

/// Réduire, agrandir et fermer, à droite de la barre du haut (Windows, qui n'a plus de barre de titre).
fn window_buttons(ui: &mut egui::Ui, maximized: bool) {
    let ctx = ui.ctx().clone();
    ui.spacing_mut().item_spacing.x = 0.0;
    for (k, tip) in [(2, "Fermer"), (1, if maximized { "Restaurer" } else { "Agrandir" }), (0, "Réduire")] {
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
        let h = fade(&ctx, resp.id.with("survol"), resp.hovered(), 0.1);
        let bg = if k == 2 { Color32::from_rgb(0xe8, 0x11, 0x23) } else { Color32::from_white_alpha(28) };
        if h > 0.0 {
            ui.painter().circle_filled(r.center(), 17.0, bg.gamma_multiply(h));
        }
        let (c, p, s) = (r.center(), ui.painter(), egui::Stroke::new(1.4, mix(DOUX, Color32::WHITE, h)));
        match k {
            0 => {
                p.line_segment([c + Vec2::new(-6.0, 0.0), c + Vec2::new(6.0, 0.0)], s);
            }
            1 if maximized => {
                p.rect_stroke(egui::Rect::from_center_size(c + Vec2::new(-1.5, 1.5), Vec2::splat(9.0)), 1.5, s, egui::StrokeKind::Inside);
                p.line_segment([c + Vec2::new(-3.0, -4.5), c + Vec2::new(4.5, -4.5)], s);
                p.line_segment([c + Vec2::new(4.5, -4.5), c + Vec2::new(4.5, 3.0)], s);
            }
            1 => {
                p.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(11.0)), 1.5, s, egui::StrokeKind::Inside);
            }
            _ => {
                p.line_segment([c + Vec2::splat(-5.5), c + Vec2::splat(5.5)], s);
                p.line_segment([c + Vec2::new(-5.5, 5.5), c + Vec2::new(5.5, -5.5)], s);
            }
        }
        if resp.on_hover_text(tip).clicked() {
            ctx.send_viewport_cmd(match k {
                0 => egui::ViewportCommand::Minimized(true),
                1 => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Close,
            });
        }
    }
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.x = 10.0;
}

fn pill_row(ui: &mut egui::Ui, id: egui::Id, items: &[(&str, Option<usize>)], active: Option<usize>, idle: Color32, role: egui::Role) -> Option<usize> {
    let font = FontId::new(14.0, gras());
    let mut cells = vec![];
    for (k, (label, count)) in items.iter().enumerate() {
        let lg = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER);
        let cg = count.map(|c| ui.painter().layout_no_wrap(c.to_string(), FontId::proportional(13.0), Color32::PLACEHOLDER));
        let w = 32.0 + lg.size().x + cg.as_ref().map_or(0.0, |g| 7.0 + g.size().x);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
        let on = active == Some(k);
        let name = match count {
            Some(c) => format!("{label}, {c}"),
            None => label.to_string(),
        };
        resp.widget_info(|| egui::WidgetInfo::selected(role, true, on, &name));
        let h = fade(ui.ctx(), id.with(("survol", k)), resp.hovered() && !on, 0.12);
        cells.push((r, resp, lg, cg, h));
    }
    let p = ui.painter();
    for (r, _, _, _, h) in &cells {
        if idle != Color32::TRANSPARENT {
            p.rect_filled(*r, 17.0, idle);
        }
        if *h > 0.0 {
            p.rect_filled(*r, 17.0, Color32::from_white_alpha((30.0 * h) as u8));
        }
    }
    let ind = active.and_then(|a| cells.get(a).map(|c| (a, c.0))).map(|(a, r)| indicator(ui.ctx(), id, a, r, 0.22));
    if let Some(r) = ind {
        p.rect_filled(r, 17.0, Color32::WHITE);
    }
    let mut clicked = None;
    for (k, (r, resp, lg, cg, _)) in cells.into_iter().enumerate() {
        let cov = ind.map_or(0.0, |i| overlap(i, r));
        let x = r.min.x + 16.0;
        let lw = lg.size().x;
        p.galley(egui::pos2(x, r.center().y - lg.size().y / 2.0), lg, mix(Color32::WHITE, FOND, cov));
        if let Some(g) = cg {
            p.galley(egui::pos2(x + lw + 7.0, r.center().y - g.size().y / 2.0), g, mix(DOUX, GRIS_SUR_BLANC, cov));
        }
        if resp.clicked() {
            clicked = Some(k);
        }
    }
    clicked
}

fn one_line(p: &egui::Painter, text: &str, font: FontId, col: Color32, w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, col, w.max(10.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    p.layout_job(job)
}

fn placeholder(name: &str) -> Color32 {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    Color32::from_rgb(40 + (h % 40) as u8, 44 + ((h >> 8) % 40) as u8, 60 + ((h >> 16) % 50) as u8)
}

fn fmt_go(size: u64) -> String {
    format!("{:.1} Go", size as f64 / 1e9).replace('.', ",")
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn section_title(ui: &mut egui::Ui, t: &str, count: Option<usize>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(t).font(FontId::new(20.0, gras())).color(Color32::WHITE));
        if let Some(n) = count {
            ui.label(RichText::new(n.to_string()).size(16.0).color(DOUX));
        }
    });
}

fn round_image(ui: &egui::Ui, tex: Option<&TextureHandle>, r: egui::Rect, name: &str, a: f32) {
    match tex {
        Some(t) if a >= 1.0 => egui::Image::new(t).corner_radius(r.width() / 2.0).paint_at(ui, r),
        Some(t) => {
            round_image(ui, None, r, name, 1.0);
            egui::Image::new(t).corner_radius(r.width() / 2.0).tint(Color32::WHITE.gamma_multiply(a)).paint_at(ui, r);
        }
        None => {
            let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            ui.painter().circle_filled(r.center(), r.width() / 2.0, Color32::from_rgb(50 + (h % 50) as u8, 50 + ((h >> 8) % 40) as u8, 70 + ((h >> 16) % 50) as u8));
            let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initial, FontId::new(r.width() * 0.45, gras()), Color32::WHITE);
        }
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        {
            let mut fonts = egui::FontDefinitions::default();
            let mut ajouter = |nom: &str, octets: &'static [u8]| {
                fonts.font_data.insert(nom.into(), std::sync::Arc::new(egui::FontData::from_static(octets)));
            };
            ajouter("schibsted", include_bytes!("../assets/fonts/SchibstedGrotesk-Regular.ttf"));
            ajouter("schibsted-gras", include_bytes!("../assets/fonts/SchibstedGrotesk-Bold.ttf"));
            ajouter("schibsted-titre", include_bytes!("../assets/fonts/SchibstedGrotesk-ExtraBold.ttf"));
            let repli = fonts.families[&egui::FontFamily::Proportional].clone();
            fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "schibsted".into());
            fonts.families.insert(gras(), std::iter::once("schibsted-gras".to_string()).chain(repli.clone()).collect());
            fonts.families.insert(titre(), std::iter::once("schibsted-titre".to_string()).chain(repli).collect());
            cc.egui_ctx.set_fonts(fonts);
        }
        let mut st = load_state();
        st.page = st.page.min(2);
        st.tab = st.tab.min(3);
        st.sort = st.sort.min(2);
        st.on_launch = st.on_launch.min(2);
        st.motion = st.motion.map(|m| m.min(2));
        st.transparence = if st.transparence.is_finite() { st.transparence.clamp(0.0, 1.0) } else { 0.5 };
        let sys_motion = plat::system_motion();
        MOUVEMENT.store(niveau(&st, sys_motion), Relaxed);
        let (motion_tx, motion_rx) = mpsc::channel();
        {
            let ctx = cc.egui_ctx.clone();
            plat::watch_motion(sys_motion, move |m| {
                let _ = motion_tx.send(m);
                ctx.request_repaint();
            });
        }
        let (api_key, key_stored) = (st.api_key.clone(), false);
        let (key_tx, key_rx) = mpsc::channel();
        {
            let (pending, ctx) = (st.api_key.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || {
                let found = if pending.is_empty() {
                    plat::key_load().map(|k| (k, true))
                } else {
                    Some((pending.clone(), plat::key_save(&pending)))
                };
                if let Some(f) = found {
                    let _ = key_tx.send(f);
                }
                drop(key_tx);
                ctx.request_repaint();
            });
        }
        st.accent = st.accent.min(ACCENTS.len() - 1);
        st.card_w = if st.card_w.is_finite() { st.card_w.clamp(120.0, 260.0) } else { 170.0 };
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        apply_theme(&cc.egui_ctx, accent_of(&st));
        let games = scan_all(&st.custom);
        let (jobs, rx) = spawn_loader(cc.egui_ctx.clone());
        let (pick_tx, pick_rx) = mpsc::channel();
        let (persona, avatar) = steam_profile();
        let avatar = avatar.and_then(|p| open_image(&p)).map(|i| {
            let i = i.to_rgba8();
            cc.egui_ctx.load_texture("avatar", color_image(i), egui::TextureOptions::LINEAR)
        });
        let friends_gen = Arc::new(AtomicUsize::new(0));
        let friends_rx = spawn_friends(cc.egui_ctx.clone(), api_key.clone(), friends_gen.clone());
        let key_edit = api_key.clone();
        let mut app = App {
            games,
            tex: HashMap::new(),
            requested: HashMap::new(),
            missing: HashSet::new(),
            jobs,
            rx,
            popup_at_press: false,
            last_play: None,
            scan_rx: None,
            last_scan: 0.0,
            was_focused: true,
            pick_tx,
            pick_rx,
            query: String::new(),
            focus_search: false,
            sel: None,
            sel_moved: false,
            filter: Filter::All,
            st,
            toast: None,
            persona,
            avatar,
            diag: vec![],
            friends: vec![],
            friends_live: false,
            friends_err: None,
            friends_rx,
            friends_gen,
            friends_open: false,
            key_edit,
            api_key,
            key_stored,
            key_rx: Some(key_rx),
            view: None,
            shown: HashMap::new(),
            kbd_at: -1.0,
            fade_t0: -1.0,
            hero_t0: -1.0,
            hero_id: None,
            fade_all: false,
            scan_t0: 0.0,
            spin_stop: None,
            spin_from: 0.0,
            bandeau: None,
            tried: HashSet::new(),
            sys_motion,
            motion_rx,
            fenetre: plat::native_window(cc),
            flou: false,
        };
        app.diag = setup_lines();
        app.apply_effects();
        app
    }

    /// Fond transparent (flouté sous Windows 11) et animations, ou rien du tout.
    fn apply_effects(&mut self) {
        self.flou = plat::backdrop(self.fenetre, self.st.effects);
        self.apply_alpha();
        MOUVEMENT.store(niveau(&self.st, self.sys_motion), Relaxed);
    }

    /// Opacité du fond selon le curseur « Transparence ». Avec le flou de Windows 11 on
    /// peut descendre plus bas : ce qui est derrière reste flou, donc le texte reste lisible.
    fn apply_alpha(&self) {
        let t = self.st.transparence;
        let f = match (self.st.effects, self.flou) {
            (false, _) => 255.0,
            (true, true) => 230.0 - 160.0 * t,
            (true, false) => 250.0 - 90.0 * t,
        };
        FOND_A.store(f.round() as u8, Relaxed);
        BARRE_A.store((f + (255.0 - f) * 0.27).round() as u8, Relaxed);
    }

    fn restart_friends(&mut self, ctx: &egui::Context) {
        self.friends_gen.fetch_add(1, Relaxed);
        self.friends_err = None;
        self.friends_rx = spawn_friends(ctx.clone(), self.api_key.clone(), self.friends_gen.clone());
    }

    fn rescan(&mut self, ctx: &egui::Context) {
        if self.scan_rx.is_some() {
            return;
        }
        self.sys_motion = plat::system_motion();
        MOUVEMENT.store(niveau(&self.st, self.sys_motion), Relaxed);
        let (tx, rx) = mpsc::channel();
        let (custom, ctx2) = (self.st.custom.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(scan_all(&custom));
            ctx2.request_repaint();
        });
        // Relancée en plein tour, la flèche repart d'où elle est.
        let now = ctx.input(|i| i.time);
        self.spin_from = self.spin(ctx, now).unwrap_or(0.0) % TAU;
        self.scan_t0 = now;
        self.scan_rx = Some(rx);
        self.restart_friends(ctx);
    }

    fn toast(&mut self, ctx: &egui::Context, text: String) {
        self.toast = Some((text, ctx.input(|i| i.time) + 3.0));
    }

    fn image(&mut self, now: f64, key: String, kind: Kind, srcs: impl FnOnce() -> (Vec<Src>, Vec<Src>)) -> Option<TextureHandle> {
        if let Some(t) = self.tex.get(&key) {
            return Some(t.clone());
        }
        if !self.requested.contains_key(&key) && !self.missing.contains(&key) {
            let (srcs, fallback) = srcs();
            if srcs.is_empty() && fallback.is_empty() {
                self.missing.insert(key);
            } else {
                self.requested.insert(key.clone(), now);
                let _ = self.jobs.send(Job { key, srcs, fallback, kind });
            }
        }
        None
    }

    fn cover_srcs(g: &Game) -> Vec<Src> {
        let mut srcs = vec![Src::File(custom_cover(&g.id))];
        srcs.extend(g.covers.iter().cloned());
        srcs
    }

    fn cover(&mut self, now: f64, i: usize) -> Option<TextureHandle> {
        let g = &self.games[i];
        let (id, srcs) = (g.id.clone(), Self::cover_srcs(g));
        self.image(now, id, Kind::Cover, || (srcs, vec![]))
    }

    fn alpha(&mut self, ctx: &egui::Context, key: &str) -> f32 {
        let Some(&t0) = self.shown.get(key) else { return 1.0 };
        let a = since(ctx, t0, 0.2);
        if a >= 1.0 {
            self.shown.remove(key);
        }
        a
    }

    /// Angle de la flèche « Rescanner », ou rien si elle est au repos.
    fn spin(&self, ctx: &egui::Context, now: f64) -> Option<f32> {
        if !moves() {
            return None;
        }
        let angle = if self.scan_rx.is_some() {
            Some(self.spin_from + fleche_tourne((now - self.scan_t0) as f32))
        } else {
            self.spin_stop.and_then(|(a, t0)| fleche_finit(a, (now - t0) as f32))
        };
        if angle.is_some() {
            ctx.request_repaint();
        }
        angle
    }

    fn forget(&mut self, key: &str) {
        self.tex.remove(key);
        self.requested.remove(key);
        self.missing.remove(key);
    }

    fn forget_game(&mut self, id: &str) {
        for k in [id.to_string(), format!("hero:{id}")] {
            self.forget(&k);
        }
    }

    fn last(&self, g: &Game) -> u64 {
        g.last_played.max(*self.st.last.get(&g.id).unwrap_or(&0))
    }

    fn act(&mut self, ctx: &egui::Context, i: usize, a: Act) {
        let g = self.games[i].clone();
        let steam_id = g.id.trim_start_matches("steam:");
        match a {
            Act::Play => {
                let t = ctx.input(|i| i.time);
                if self.last_play.as_ref().is_some_and(|(id, at)| *id == g.id && t - at < 3.0) {
                    return;
                }
                self.last_play = Some((g.id.clone(), t));
                self.toast(ctx, format!("{} {}…", if g.installed { "Lancement de" } else { "Installation demandée :" }, g.name));
                open_url(if g.installed { &g.launch_url } else { &g.install_url });
                if g.installed {
                    self.st.last.insert(g.id, now());
                    match self.st.on_launch {
                        1 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        2 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        _ => {}
                    }
                }
            }
            Act::Fav => {
                if !self.st.favs.remove(&g.id) {
                    self.st.favs.insert(g.id);
                }
            }
            Act::Hide => {
                if !self.st.hidden.remove(&g.id) {
                    self.st.hidden.insert(g.id);
                    self.toast(ctx, format!("{} masqué (filtre « Masqués » pour le retrouver)", g.name));
                }
            }
            Act::Folder => match g.dir.as_deref().map(backslashes).filter(|d| d.is_dir()) {
                Some(d) => plat::open(&d.to_string_lossy()),
                None => self.toast(ctx, format!("Dossier de {} introuvable", g.name)),
            },
            Act::StorePage => match g.store {
                Store::Steam => open_url(&format!("steam://store/{steam_id}")),
                _ => {
                    let q: String = g.name.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { "%20".into() }).collect();
                    open_url(&format!("https://store.epicgames.com/fr/browse?q={q}"));
                }
            },
            Act::Uninstall => open_url(&format!("steam://uninstall/{steam_id}")),
            Act::Cover => pick_file(Pick::Cover(g.id), self.pick_tx.clone(), ctx.clone()),
            Act::CoverReset => {
                let _ = fs::remove_file(custom_cover(&g.id));
                self.forget_game(&g.id);
            }
        }
        save_state(&self.st);
    }

    fn game_menu(&self, resp: &egui::Response, i: usize) -> Option<Act> {
        let g = &self.games[i];
        let fav = self.st.favs.contains(&g.id);
        let hidden = self.st.hidden.contains(&g.id);
        let mut act = None;
        resp.context_menu(|ui| {
            let has_custom = custom_cover(&g.id).exists();
            let mut item = |ui: &mut egui::Ui, label: &str, a: Act| {
                if ui.button(label).clicked() {
                    act = Some(a);
                    ui.close();
                }
            };
            item(ui, if g.installed { "Lancer" } else { "Installer" }, Act::Play);
            item(ui, if fav { "Retirer des favoris" } else { "Ajouter aux favoris" }, Act::Fav);
            ui.separator();
            if g.dir.is_some() {
                item(ui, "Ouvrir le dossier du jeu", Act::Folder);
            }
            if g.store != Store::Other {
                item(ui, "Page du magasin", Act::StorePage);
            }
            item(ui, "Changer la pochette…", Act::Cover);
            if has_custom {
                item(ui, "Remettre la pochette d'origine", Act::CoverReset);
            }
            ui.separator();
            item(ui, if hidden { "Réafficher" } else { "Masquer ce jeu" }, Act::Hide);
            if g.installed && g.store == Store::Steam {
                item(ui, "Désinstaller…", Act::Uninstall);
            }
        });
        act
    }

    fn card(&mut self, ui: &mut egui::Ui, i: usize, w: f32, accent: Color32, selected: bool, show_store: bool) -> Option<Act> {
        let now_t = ui.input(|i| i.time);
        let cover_h = (w * 1.5).round();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, cover_h + 48.0), Sense::click());
        if selected && self.sel_moved {
            ui.scroll_to_rect_animation(rect.expand2(Vec2::new(0.0, 16.0)).with_min_y(rect.min.y - BARRE_H - 16.0), None, egui::style::ScrollAnimation::none());
            self.sel_moved = false;
        }
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let tex = self.cover(now_t, i);
        let tex_a = self.alpha(ui.ctx(), &self.games[i].id.clone());
        let g = &self.games[i];
        let base = egui::Rect::from_min_size(rect.min, Vec2::new(w, cover_h));
        let fav = self.st.favs.contains(&g.id);
        let star_rect = egui::Rect::from_center_size(base.right_top() + Vec2::new(-18.0, 18.0), Vec2::splat(26.0));
        let star = ui.interact(star_rect, egui::Id::unique(("star", &g.id)), Sense::click());
        let over = resp.hovered() || star.hovered();
        let hover = fade(ui.ctx(), resp.id.with("survol"), over, 0.15);
        let star_h = fade(ui.ctx(), star.id.with("survol"), star.hovered(), 0.12);
        let lift = if moves() { 4.0 * hover } else { 0.0 };
        let cover = base.translate(Vec2::new(0.0, -lift));
        let star_c = star_rect.center() - Vec2::new(0.0, lift);
        let p = ui.painter();
        let r = 12.0;
        if lift > 0.0 {
            p.add(egui::epaint::Shadow { offset: [0, 10], blur: 22, spread: 0, color: Color32::from_black_alpha((120.0 * hover) as u8) }.as_shape(cover, r));
        }
        if tex.is_none() || tex_a < 1.0 {
            p.rect_filled(cover, r, placeholder(&g.name));
            let initial = g.name.chars().next().unwrap_or('?').to_uppercase().to_string();
            p.text(cover.center(), egui::Align2::CENTER_CENTER, initial, FontId::proportional(w * 0.4), Color32::from_white_alpha(50));
        }
        if let Some(t) = &tex {
            egui::Image::new(t).corner_radius(r).tint(Color32::WHITE.gamma_multiply(tex_a)).paint_at(ui, cover);
        }
        if !g.installed {
            p.rect_filled(cover, r, Color32::from_black_alpha((130.0 - 40.0 * hover) as u8));
            if hover > 0.0 {
                draw_download(p, cover.center(), hover);
            }
        }
        let star_a = if fav { 1.0 } else { hover };
        if star_a > 0.0 {
            p.circle_filled(star_c, 13.0, Color32::from_black_alpha(((160.0 + 60.0 * star_h) * star_a) as u8));
            let col = if fav { accent } else { Color32::from_white_alpha((200.0 + 55.0 * star_h) as u8) };
            draw_star(p, star_c, 8.0, fav, col.gamma_multiply(star_a));
        }
        p.rect_stroke(cover, r, egui::Stroke::new(1.0, Color32::from_white_alpha(14)), egui::StrokeKind::Inside);
        if selected {
            p.rect_stroke(cover, r, egui::Stroke::new(3.0, Color32::WHITE), egui::StrokeKind::Outside);
        } else if hover > 0.0 {
            p.rect_stroke(cover, r, egui::Stroke::new(2.0, accent.gamma_multiply(hover)), egui::StrokeKind::Outside);
        }
        let name = one_line(p, &g.name, FontId::new(14.0, gras()), Color32::WHITE, w - 2.0);
        p.galley(egui::pos2(rect.min.x + 1.0, cover.max.y + 9.0), name, Color32::WHITE);
        let mut parts: Vec<String> = vec![];
        if show_store {
            parts.push(
                match g.store {
                    Store::Steam => "Steam",
                    Store::Epic => "Epic",
                    Store::Other => "Autre",
                }
                .into(),
            );
        }
        if g.update {
            parts.push("Mise à jour".into());
        }
        if g.playtime > 0 {
            parts.push(fmt_time(g.playtime));
        } else if g.installed && g.store == Store::Steam && self.last(g) == 0 {
            parts.push("Jamais lancé".into());
        }
        let sub = one_line(p, &parts.join(" · "), FontId::proportional(12.5), DOUX, w - 2.0);
        let a11y = if g.installed { g.name.clone() } else { format!("{}, à installer", g.name) };
        let a11y = if parts.is_empty() { a11y } else { format!("{a11y}, {}", parts.join(", ")) };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &a11y));
        let star_label = format!("{} : {}", g.name, if fav { "retirer des favoris" } else { "ajouter aux favoris" });
        star.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &star_label));
        p.galley(egui::pos2(rect.min.x + 1.0, cover.max.y + 28.0), sub, DOUX);

        let mut tip = match (g.installed, g.update) {
            (false, _) => "Installer (ouvre Steam / Epic)".to_string(),
            (true, true) => "Lancer (Steam fera d'abord la mise à jour)".to_string(),
            (true, false) => "Lancer".to_string(),
        };
        let last = self.last(g);
        if last > 0 {
            tip += &format!("\nDernier lancement : {}", fmt_ago(last));
        }
        if g.size > 0 {
            tip += &format!("\n{} sur le disque", fmt_go(g.size));
        }
        tip += "\nClic droit : plus d'actions";
        let resp = resp.on_hover_text(tip);
        let mut act = self.game_menu(&resp, i);
        if self.popup_at_press {
        } else if star.clicked() {
            act = Some(Act::Fav);
        } else if resp.clicked() {
            act = Some(Act::Play);
        }
        act
    }

    fn hero(&mut self, ui: &mut egui::Ui, i: usize, h: f32, accent: Color32, now_t: f64) -> Option<Act> {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
        let g = self.games[i].clone();
        let hero = self.image(now_t, format!("hero:{}", g.id), Kind::Hero, || (g.hero.clone(), Self::cover_srcs(&g)));
        let logo = self.image(now_t, format!("logo:{}", g.id), Kind::Logo, || (g.logo.clone(), vec![]));
        let logo_key = format!("logo:{}", g.id);
        let logo_wait = !self.tried.contains(&logo_key) && self.requested.get(&logo_key).is_some_and(|t| now_t - t < 1.5) && !self.missing.contains(&logo_key);
        if logo.is_none() && logo_wait {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1600));
        }
        let ctx = ui.ctx().clone();
        let hero_a = self.alpha(&ctx, &format!("hero:{}", g.id));
        let logo_a = self.alpha(&ctx, &logo_key);
        let p = ui.painter_at(rect);
        // Fond transparent : le bas du bandeau s'efface pour laisser voir derrière la fenêtre.
        let cut = transparent().then_some(rect.max.y - h * 0.55);
        quad(&p, rect, [SURFACE; 4], None, cut);
        if hero.is_none() || hero_a < 1.0 {
            let pl = placeholder(&g.name);
            quad(&p, rect, [SURFACE, pl, pl, SURFACE], None, cut);
        }
        if let Some(t) = &hero {
            quad(&p, rect, [Color32::WHITE.gamma_multiply(hero_a); 4], Some((t.id(), cover_uv(t.size_vec2(), rect))), cut);
        }
        let w = rect.width();
        let text_w = (w * 0.55).clamp(320.0, 600.0);
        let plateau = rect.min.x + MARGE + text_w;
        let ombre = FOND.gamma_multiply(0.86);
        let t = Color32::TRANSPARENT;
        quad(&p, egui::Rect::from_min_max(rect.min, egui::pos2(plateau, rect.max.y)), [ombre; 4], None, cut);
        quad(&p, egui::Rect::from_min_max(egui::pos2(plateau, rect.min.y), egui::pos2(plateau + w * 0.3, rect.max.y)), [ombre, t, t, ombre], None, cut);
        gradient(&p, egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 120.0)), FOND.gamma_multiply(0.7), t, false);
        if cut.is_none() {
            gradient(&p, egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - h * 0.55), rect.max), t, FOND, false);
        }

        let x0 = rect.min.x + MARGE;
        let small = h < 400.0;
        let btn_h = 46.0;
        let btn_y = rect.max.y - (if small { 30.0 } else { 44.0 }) - btn_h;
        let last = self.last(&g);
        let mut info: Vec<String> = vec![];
        if g.playtime > 0 {
            info.push(format!("{} de jeu", fmt_time(g.playtime)));
        }
        if last > 0 {
            info.push(format!("Lancé {}", fmt_ago(last)));
        }
        if g.size > 0 {
            info.push(fmt_go(g.size));
        }
        let info_g = one_line(&p, &info.join("  ·  "), FontId::proportional(16.0), DOUX, text_w);
        let info_y = btn_y - 20.0 - info_g.size().y;
        let title_bottom = info_y - 12.0;
        let max_logo = Vec2::new(text_w.min(440.0), (h * 0.3).clamp(80.0, 150.0));
        let title_top = match (&logo, logo_wait) {
            (Some(t), _) => {
                let s = t.size_vec2();
                let k = (max_logo.x / s.x).min(max_logo.y / s.y);
                let r = egui::Rect::from_min_size(egui::pos2(x0, title_bottom - s.y * k), s * k);
                egui::Image::new(t).tint(Color32::WHITE.gamma_multiply(logo_a)).paint_at(ui, r);
                r.min.y
            }
            (None, true) => title_bottom - max_logo.y,
            (None, false) => {
                let mut job = egui::text::LayoutJob::simple(g.name.clone(), FontId::new(if small { 40.0 } else { 52.0 }, titre()), Color32::WHITE, text_w);
                job.wrap.max_rows = 2;
                let galley = p.layout_job(job);
                let top = title_bottom - galley.size().y;
                p.galley(egui::pos2(x0, top), galley, Color32::WHITE);
                top
            }
        };
        let label = if last > 0 { "Dernier lancé" } else { "Le plus joué" };
        p.text(egui::pos2(x0, title_top - 12.0), egui::Align2::LEFT_BOTTOM, label, FontId::new(15.0, gras()), Color32::WHITE);
        p.galley(egui::pos2(x0, info_y), info_g, DOUX);

        let mut act = self.game_menu(&resp, i);
        let jouer_r = egui::Rect::from_min_size(egui::pos2(x0, btn_y), Vec2::new(150.0, btn_h));
        let jouer = ui.interact(jouer_r, egui::Id::unique("hero-jouer"), Sense::click());
        let verbe = if g.installed { "Jouer" } else { "Installer" };
        jouer.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{verbe} : {}", g.name)));
        let (jh, jp) = (fade(&ctx, jouer.id.with("survol"), jouer.hovered(), 0.12), press(&ctx, &jouer));
        let jouer_r = egui::Rect::from_center_size(jouer_r.center(), jouer_r.size() * jp);
        p.rect_filled(jouer_r, jouer_r.height() / 2.0, mix(Color32::WHITE, Color32::from_gray(225), jh));
        let tg = p.layout_no_wrap(verbe.into(), FontId::new(17.0 * jp, gras()), FOND);
        let tx = jouer_r.center().x - (tg.size().x + 20.0) / 2.0;
        draw_play(&p, egui::pos2(tx + 6.0, jouer_r.center().y), FOND);
        p.galley(egui::pos2(tx + 20.0, jouer_r.center().y - tg.size().y / 2.0), tg, FOND);

        let fav = self.st.favs.contains(&g.id);
        let fav_r = egui::Rect::from_min_size(egui::pos2(jouer_r.max.x + 12.0, btn_y), Vec2::new(136.0, btn_h));
        let favb = ui.interact(fav_r, egui::Id::unique("hero-fav"), Sense::click());
        favb.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, fav, format!("Favori : {}", g.name)));
        let (fh, fp) = (fade(&ctx, favb.id.with("survol"), favb.hovered(), 0.12), press(&ctx, &favb));
        let fav_r = egui::Rect::from_center_size(fav_r.center(), fav_r.size() * fp);
        p.rect_filled(fav_r, fav_r.height() / 2.0, Color32::from_white_alpha((28.0 + 18.0 * fh) as u8));
        p.rect_stroke(fav_r, fav_r.height() / 2.0, egui::Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
        let fg = p.layout_no_wrap("Favori".into(), FontId::new(16.0 * fp, gras()), Color32::WHITE);
        let fx = fav_r.center().x - (fg.size().x + 24.0) / 2.0;
        draw_star(&p, egui::pos2(fx + 8.0, fav_r.center().y), 8.0, fav, if fav { accent } else { Color32::WHITE });
        p.galley(egui::pos2(fx + 24.0, fav_r.center().y - fg.size().y / 2.0), fg, Color32::WHITE);
        let favb = favb.on_hover_text(if fav { "Retirer des favoris" } else { "Ajouter aux favoris" });
        if !self.popup_at_press {
            if jouer.clicked() {
                act = Some(Act::Play);
            } else if favb.clicked() {
                act = Some(Act::Fav);
            }
        }
        act
    }

    fn friend_avatar(&mut self, now_t: f64, f: &Friend) -> Option<TextureHandle> {
        let hash = f.avatar_hash()?.to_string();
        self.image(now_t, format!("ava:{hash}"), Kind::Avatar, || (vec![Src::Url(format!("https://avatars.steamstatic.com/{hash}_medium.jpg"), format!("ava_{hash}.jpg"))], vec![]))
    }

    fn friends_row(&mut self, ui: &mut egui::Ui, now_t: f64, bg: Color32) -> Option<egui::Rect> {
        if self.friends.is_empty() {
            return None;
        }
        let shown: Vec<Friend> = self.friends.iter().take(5).cloned().collect();
        let more = self.friends.len() - shown.len();
        let (size, step) = (32.0, 24.0);
        let more_g = (more > 0).then(|| ui.painter().layout_no_wrap(format!("+{more}"), FontId::new(13.0, gras()), Color32::WHITE));
        let w = size + step * (shown.len() - 1) as f32 + more_g.as_ref().map_or(0.0, |g| g.size().x + 26.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w + 12.0, 42.0), Sense::click());
        let n = self.friends.len();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.friends_open, format!("Amis Steam, {n}")));
        let h = fade(ui.ctx(), resp.id.with("survol"), resp.hovered() || self.friends_open, 0.12);
        ui.painter().rect_filled(r, 21.0, mix(bg, Color32::from_rgb(0x2a, 0x2d, 0x33), h));
        let mut x = r.min.x + 6.0;
        for f in &shown {
            let c = egui::Rect::from_min_size(egui::pos2(x, r.center().y - size / 2.0), Vec2::splat(size));
            let tex = self.friend_avatar(now_t, f);
            let a = self.avatar_alpha(ui.ctx(), f);
            ui.painter().circle_filled(c.center(), size / 2.0 + 2.0, Color32::from_rgb(0x1f, 0x21, 0x26));
            round_image(ui, tex.as_ref(), c, &f.name, a);
            if f.online() {
                let d = c.right_bottom() - Vec2::splat(4.0);
                ui.painter().circle_filled(d, 5.0, FOND);
                ui.painter().circle_filled(d, 3.5, if f.game.is_empty() { EN_LIGNE } else { EN_JEU });
            }
            x += step;
        }
        if let Some(g) = more_g {
            let y = r.center().y - g.size().y / 2.0;
            ui.painter().galley(egui::pos2(x + size - step + 10.0, y), g, Color32::WHITE);
        }
        let tip = if self.friends_live {
            let online = self.friends.iter().filter(|f| f.online()).count();
            format!("{} amis, {online} en ligne", self.friends.len())
        } else {
            format!("{} amis Steam", self.friends.len())
        };
        if resp.on_hover_text(tip).clicked() {
            self.friends_open = !self.friends_open;
        }
        Some(r)
    }

    fn avatar_alpha(&mut self, ctx: &egui::Context, f: &Friend) -> f32 {
        match f.avatar_hash() {
            Some(h) => self.alpha(ctx, &format!("ava:{h}")),
            None => 1.0,
        }
    }

    fn friends_panel(&mut self, ctx: &egui::Context, anchor: egui::Rect, now_t: f64, t: f32) -> Option<egui::Rect> {
        let width = 300.0;
        let drop = if moves() { (1.0 - t) * -8.0 } else { 0.0 };
        let pos = egui::pos2((anchor.max.x - width).max(70.0), anchor.max.y + 8.0 + drop);
        let friends = self.friends.clone();
        let mut go_settings = false;
        let mut chat = None;
        let r = egui::Area::new(egui::Id::unique("panneau-amis")).order(egui::Order::Foreground).fixed_pos(pos).interactable(self.friends_open).show(ctx, |ui| {
            ui.multiply_opacity(t);
            egui::Frame::new().fill(SURFACE).corner_radius(16.0).stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(22))).inner_margin(16.0).show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Amis").font(FontId::new(18.0, gras())).color(Color32::WHITE));
                    ui.label(RichText::new(friends.len().to_string()).size(15.0).color(DOUX));
                    if self.friends_live {
                        let online = friends.iter().filter(|f| f.online()).count();
                        ui.label(RichText::new(format!("· {online} en ligne")).size(13.0).color(DOUX));
                    }
                });
                ui.add_space(6.0);
                let max_h = (ctx.content_rect().height() - pos.y - 150.0).clamp(120.0, 440.0);
                egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    for f in &friends {
                        let (row, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                        let label = format!("Écrire à {} dans Steam", f.name);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &label));
                        let h = fade(ui.ctx(), resp.id.with("survol"), resp.hovered(), 0.1);
                        if h > 0.0 {
                            ui.painter().rect_filled(row, 10.0, Color32::from_white_alpha((14.0 * h) as u8));
                        }
                        if resp.on_hover_text(&label).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            chat = Some(f.id);
                        }
                        let a = egui::Rect::from_min_size(row.min + Vec2::new(4.0, 5.0), Vec2::splat(36.0));
                        let tex = self.friend_avatar(now_t, f);
                        let aa = self.avatar_alpha(ui.ctx(), f);
                        round_image(ui, tex.as_ref(), a, &f.name, aa);
                        let tx = a.max.x + 12.0;
                        let tw = row.max.x - tx - 4.0;
                        let p = ui.painter();
                        match f.status() {
                            Some(s) => {
                                p.galley(egui::pos2(tx, row.min.y + 5.0), one_line(p, &f.name, FontId::new(14.0, gras()), Color32::WHITE, tw), Color32::WHITE);
                                let col = if !f.game.is_empty() {
                                    EN_JEU
                                } else if f.online() {
                                    EN_LIGNE
                                } else {
                                    DOUX
                                };
                                p.galley(egui::pos2(tx, row.min.y + 25.0), one_line(p, &s, FontId::proportional(12.5), col, tw), col);
                            }
                            None => {
                                let g = one_line(p, &f.name, FontId::new(14.0, gras()), Color32::WHITE, tw);
                                p.galley(egui::pos2(tx, row.center().y - g.size().y / 2.0), g, Color32::WHITE);
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                let note = match (&self.friends_err, self.friends_live) {
                    (Some(e), _) => RichText::new(e.as_str()).color(ROUGE),
                    (None, true) => RichText::new("Statut lu avec ta clé d'API Steam, mis à jour chaque minute.").color(DOUX),
                    (None, false) => RichText::new("Sans clé d'API, Steam ne dit pas qui est en ligne. Cette liste vient du cache de Steam sur ce PC : elle peut contenir des gens croisés en jeu.").color(DOUX),
                };
                ui.label(note.size(12.5));
                let lien = if self.api_key.is_empty() { "Ajouter une clé dans les réglages" } else { "Ouvrir les réglages" };
                if !self.friends_live && ui.link(RichText::new(lien).size(12.5)).clicked() {
                    go_settings = true;
                }
            });
        });
        if let Some(id) = chat {
            open_url(&format!("steam://friends/message/{id}"));
            self.friends_open = false;
        }
        if go_settings {
            self.st.page = PAGE_REGLAGES;
            self.friends_open = false;
            save_state(&self.st);
        }
        Some(r.response.rect)
    }

    fn profile(&mut self, ui: &mut egui::Ui, accent: Color32, now_t: f64) {
        let gray = DOUX;
        let total: u32 = self.games.iter().map(|g| g.playtime).sum();
        let installed = self.games.iter().filter(|g| g.installed).count();
        let disk: u64 = self.games.iter().map(|g| g.size).sum();
        let steam_n = self.games.iter().filter(|g| g.store == Store::Steam).count();
        let never = self.games.iter().filter(|g| g.store == Store::Steam && g.playtime == 0 && self.last(g) == 0).count();
        let mut top: Vec<usize> = (0..self.games.len()).filter(|&i| self.games[i].playtime > 0).collect();
        top.sort_by_key(|&i| std::cmp::Reverse(self.games[i].playtime));
        let played = top.len();
        let mut recent: Vec<usize> = (0..self.games.len()).filter(|&i| self.last(&self.games[i]) > 0).collect();
        recent.sort_by_key(|&i| std::cmp::Reverse(self.last(&self.games[i])));
        recent.truncate(6);
        let heavy = self.games.iter().max_by_key(|g| g.size).filter(|g| g.size > 0).map(|g| (g.name.clone(), g.size));
        let tiles = [
            (fmt_time(total), "de jeu sur Steam".to_string()),
            (format!("{:.1}", total as f32 / 1440.0).replace('.', ","), "jours complets, nuits comprises".to_string()),
            (installed.to_string(), format!("jeux installés, {:.0} Go", disk as f64 / 1e9)),
            (never.to_string(), format!("jamais lancés sur {steam_n} jeux Steam")),
        ];

        ui.horizontal(|ui| {
            if let Some(a) = &self.avatar {
                ui.add(egui::Image::new(a).fit_to_exact_size(Vec2::splat(64.0)).corner_radius(32.0));
                ui.add_space(6.0);
            }
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(if self.persona.is_empty() { "Mon profil" } else { &self.persona }).font(FontId::new(28.0, titre())).color(Color32::WHITE));
                ui.label(RichText::new(format!("{} jeux dans Vrac, {played} déjà lancés sur Steam", self.games.len())).color(gray));
            });
        });
        ui.add_space(18.0);
        let gap = 12.0;
        let avail = ui.available_width();
        let per_row = if avail >= 4.0 * 220.0 + 3.0 * gap { 4.0 } else { 2.0 };
        let tile_w = ((avail - (per_row - 1.0) * gap) / per_row).floor();
        for row in tiles.chunks(per_row as usize) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (big, small) in row {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(tile_w, 96.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, 16.0, SURFACE);
                    p.text(r.min + Vec2::new(18.0, 14.0), egui::Align2::LEFT_TOP, big, FontId::new(30.0, titre()), Color32::WHITE);
                    p.galley(r.min + Vec2::new(18.0, 62.0), one_line(p, small, FontId::proportional(13.0), gray, tile_w - 30.0), gray);
                }
            });
            ui.add_space(gap - 4.0);
        }
        ui.add_space(20.0);

        let side = ui.available_width() >= 760.0;
        let left_w = if side { (ui.available_width() * 0.58).floor() } else { ui.available_width() };
        let tubes = |ui: &mut egui::Ui, this: &mut App| {
            ui.set_width(left_w);
            section_title(ui, "Les plus joués", None);
            ui.add_space(10.0);
            let Some(&first) = top.first() else {
                ui.label(RichText::new("Aucun temps de jeu enregistré par Steam sur ce PC.").color(gray));
                return;
            };
            let max = this.games[first].playtime.max(1);
            let n = top.len().min(if left_w > 560.0 { 8 } else { 6 });
            let col_w = (left_w / n as f32).min(92.0);
            let tube_h = 190.0;
            let (area, _) = ui.allocate_exact_size(Vec2::new(left_w, tube_h + 30.0 + 70.0), Sense::hover());
            for (k, &i) in top.iter().take(n).enumerate() {
                let cx = area.min.x + col_w * (k as f32 + 0.5);
                let track = egui::Rect::from_min_size(egui::pos2(cx - 15.0, area.min.y + 26.0), Vec2::new(30.0, tube_h));
                let g = &this.games[i];
                let v = g.playtime;
                let fill_h = (tube_h * v as f32 / max as f32).max(30.0);
                let fill = egui::Rect::from_min_max(egui::pos2(track.min.x, track.max.y - fill_h), track.max);
                let p = ui.painter();
                p.rect_filled(track, 15.0, Color32::from_white_alpha(10));
                p.rect_filled(fill, 15.0, if k == 0 { accent } else { accent.gamma_multiply(0.75) });
                p.text(egui::pos2(cx, fill.min.y - 6.0), egui::Align2::CENTER_BOTTOM, fmt_time(v), FontId::new(13.0, gras()), Color32::WHITE);
                let name = g.name.clone();
                let thumb = egui::Rect::from_center_size(egui::pos2(cx, track.max.y + 14.0 + 30.0), Vec2::new(40.0, 60.0));
                let tex = this.cover(now_t, i);
                match tex {
                    Some(t) => egui::Image::new(&t).corner_radius(6.0).paint_at(ui, thumb),
                    None => {
                        ui.painter().rect_filled(thumb, 6.0, Color32::from_rgb(0x2a, 0x2d, 0x33));
                    }
                }
                let col = egui::Rect::from_min_max(egui::pos2(cx - col_w / 2.0, area.min.y), egui::pos2(cx + col_w / 2.0, thumb.max.y));
                ui.interact(col, egui::Id::unique(("tube", i)), Sense::hover()).on_hover_text(format!("{name} : {}", fmt_time(v)));
            }
            ui.add_space(6.0);
            ui.label(RichText::new(format!("{} pèse {} % de tout ton temps de jeu.", this.games[first].name, this.games[first].playtime as u64 * 100 / total.max(1) as u64)).color(gray));
        };
        let recents = |ui: &mut egui::Ui, this: &mut App| {
            section_title(ui, "Derniers lancés", None);
            ui.add_space(10.0);
            if recent.is_empty() {
                ui.label(RichText::new("Aucun jeu lancé récemment.").color(gray));
            }
            for &i in &recent {
                let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
                let thumb = egui::Rect::from_min_size(row.min + Vec2::new(0.0, 4.0), Vec2::new(34.0, 50.0));
                match this.cover(now_t, i) {
                    Some(t) => egui::Image::new(&t).corner_radius(6.0).paint_at(ui, thumb),
                    None => {
                        ui.painter().rect_filled(thumb, 6.0, Color32::from_rgb(0x2a, 0x2d, 0x33));
                    }
                }
                let g = &this.games[i];
                let p = ui.painter();
                let right = if g.playtime > 0 { fmt_time(g.playtime) } else { String::new() };
                let rg = p.layout_no_wrap(right, FontId::proportional(13.0), gray);
                let tw = row.max.x - thumb.max.x - 24.0 - rg.size().x;
                p.galley(egui::pos2(thumb.max.x + 14.0, row.min.y + 11.0), one_line(p, &g.name, FontId::new(14.5, gras()), Color32::WHITE, tw), Color32::WHITE);
                p.galley(egui::pos2(thumb.max.x + 14.0, row.min.y + 31.0), one_line(p, &cap(&fmt_ago(this.last(g))), FontId::proportional(13.0), gray, tw), gray);
                p.galley(egui::pos2(row.max.x - rg.size().x, row.center().y - rg.size().y / 2.0), rg, gray);
            }
        };
        if side {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| tubes(ui, self));
                ui.add_space(32.0);
                ui.vertical(|ui| recents(ui, self));
            });
        } else {
            tubes(ui, self);
            ui.add_space(24.0);
            recents(ui, self);
        }
        ui.add_space(24.0);
        section_title(ui, "En vrac", None);
        ui.add_space(4.0);
        if let Some((name, size)) = &heavy {
            ui.label(format!("Le plus lourd sur le disque : {name}, {:.0} Go.", *size as f64 / 1e9));
        }
        if never > 0 {
            ui.label(format!("{never} jeux Steam n'ont jamais été lancés sur ce PC."));
        }
        ui.label(RichText::new("Epic ne garde pas le temps de jeu sur le PC : seuls les jeux Steam sont comptés.").color(gray));
        ui.add_space(24.0);
    }

    fn settings(&mut self, ui: &mut egui::Ui, accent: Color32, rescan: &mut bool, dirty: &mut bool) {
        let gray = DOUX;
        ui.set_max_width(ui.available_width().min(760.0));
        let title = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(20.0);
            section_title(ui, t, None);
            ui.add_space(6.0);
        };
        section_title(ui, "Au lancement d'un jeu", None);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (i, l) in ["Rester ouvert", "Se réduire", "Se fermer"].into_iter().enumerate() {
                *dirty |= ui.radio_value(&mut self.st.on_launch, i, l).changed();
            }
        });

        title(ui, "Apparence");
        ui.horizontal(|ui| {
            ui.label("Couleur :");
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, (c, nom)) in ACCENTS.into_iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, self.st.couleur.is_none() && i == self.st.accent, nom));
                ui.painter().circle_filled(r.center(), 10.0, c);
                if self.st.couleur.is_none() && i == self.st.accent {
                    ui.painter().circle_stroke(r.center(), 13.0, egui::Stroke::new(2.0, Color32::WHITE));
                }
                if resp.on_hover_text(nom).clicked() {
                    self.st.accent = i;
                    self.st.couleur = None;
                    apply_theme(ui.ctx(), c);
                    *dirty = true;
                }
            }
            ui.add_space(8.0);
            let c = accent_of(&self.st).to_array();
            let mut c3 = [c[0], c[1], c[2]];
            let resp = egui::color_picker::color_edit_button_srgb(ui, &mut c3);
            if self.st.couleur.is_some() {
                ui.painter().rect_stroke(resp.rect.expand(3.0), 4.0, egui::Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside);
            }
            if resp.on_hover_text("Autre couleur, au choix").changed() {
                self.st.couleur = Some(c3);
                apply_theme(ui.ctx(), accent_of(&self.st));
                *dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Taille des pochettes :");
            *dirty |= ui.add(egui::Slider::new(&mut self.st.card_w, 120.0..=260.0).show_value(false)).changed();
        });
        ui.horizontal(|ui| {
            ui.label("Effets visuels :");
            let mut on = self.st.effects;
            ui.radio_value(&mut on, true, "Activés");
            ui.radio_value(&mut on, false, "Désactivés");
            if on != self.st.effects {
                self.st.effects = on;
                self.apply_effects();
                *dirty = true;
            }
        });
        let noms = ["douces", "réduites", "aucune"];
        ui.add_enabled_ui(self.st.effects, |ui| {
            ui.horizontal(|ui| {
                ui.label("Transparence :");
                ui.label(RichText::new("opaque").size(12.5).color(gray));
                if ui.add(egui::Slider::new(&mut self.st.transparence, 0.0..=1.0).show_value(false)).changed() {
                    self.apply_alpha();
                    *dirty = true;
                }
                ui.label(RichText::new("transparent").size(12.5).color(gray));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Animations :");
                let comme = format!("Comme {} ({})", plat::OS, noms[self.sys_motion as usize]);
                let mut choix = [(None, comme.as_str()), (Some(0), "Douces"), (Some(1), "Réduites"), (Some(2), "Aucune")];
                for (v, l) in choix.iter_mut() {
                    if ui.radio_value(&mut self.st.motion, *v, *l).changed() {
                        *dirty = true;
                    }
                }
            });
        });
        MOUVEMENT.store(niveau(&self.st, self.sys_motion), Relaxed);
        let fond_txt = if !self.st.effects {
            "Désactivés : fond opaque et rien n'est animé.".to_string()
        } else if self.flou {
            "Le fond de la fenêtre est transparent et flouté (Acrylique).".to_string()
        } else {
            format!("Le fond de la fenêtre est transparent{} : le curseur règle à quel point.", if cfg!(windows) { " (le flou demande Windows 11)" } else { "" })
        };
        ui.label(RichText::new(format!("{fond_txt} Douces : glissements et fondus de 0,1 à 0,26 s. Réduites : fondus seulement, rien ne bouge. Aucune : tout change d'un coup. Au clavier, seule la flèche de F5 est animée. « Comme {} » suit {}.", plat::OS, plat::REGLAGE_ANIMATIONS)).size(12.5).color(gray));

        title(ui, "Jeux");
        ui.horizontal(|ui| {
            ui.label(format!("Jeux masqués : {}", self.st.hidden.len()));
            if !self.st.hidden.is_empty() && ui.button("Tout réafficher").clicked() {
                self.st.hidden.clear();
                *dirty = true;
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Ajouter un jeu…").on_hover_text(format!("{} : pour les jeux hors Steam et Epic", plat::PROGRAMME)).clicked() {
                pick_file(Pick::AddGame, self.pick_tx.clone(), ui.ctx().clone());
            }
            ui.label(RichText::new(plat::TROUVES_SEULS).color(gray));
        });
        let mut remove = None;
        for (i, (name, path)) in self.st.custom.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("Retirer").clicked() {
                    remove = Some(i);
                }
                ui.label(name).on_hover_text(path);
            });
        }
        if let Some(i) = remove {
            self.st.custom.remove(i);
            *dirty = true;
            *rescan = true;
        }

        title(ui, "Amis Steam");
        ui.label(RichText::new("Les amis et leurs avatars viennent des fichiers de Steam sur ce PC, sans clé. Pour voir qui est en ligne et à quoi il joue, il faut une clé d'API Web Steam (facultative).").color(gray));
        ui.add_space(4.0);
        let mut apply = false;
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.key_edit).password(true).hint_text("Clé d'API Steam (32 caractères)").desired_width(300.0));
            apply |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Enregistrer").clicked() {
                apply = true;
            }
            if !self.api_key.is_empty() && ui.button("Effacer la clé").clicked() {
                self.key_edit.clear();
                apply = true;
            }
        });
        if apply && self.key_edit.trim() != self.api_key {
            let k = self.key_edit.trim().to_string();
            self.key_rx = None;
            self.key_stored = plat::key_save(&k);
            self.st.api_key = if self.key_stored { String::new() } else { k.clone() };
            self.api_key = k;
            self.key_edit = self.api_key.clone();
            *dirty = true;
            let ctx = ui.ctx().clone();
            self.restart_friends(&ctx);
        }
        if ui.link(RichText::new("Créer une clé sur steamcommunity.com/dev/apikey").size(13.0)).clicked() {
            open_url("https://steamcommunity.com/dev/apikey");
        }
        let ou = if self.key_rx.is_some() {
            format!("Recherche d'une clé dans {}…", plat::TROUSSEAU)
        } else if self.api_key.is_empty() {
            format!("Une clé enregistrée ici est gardée dans {}, pas dans un fichier.", plat::TROUSSEAU)
        } else if self.key_stored {
            format!("La clé est gardée dans {}, pas dans un fichier.", plat::TROUSSEAU)
        } else {
            format!("{} n'est pas disponible : la clé est gardée en clair dans state.json, sur ce PC seulement.", cap(plat::TROUSSEAU))
        };
        ui.label(RichText::new(format!("{ou} Elle n'est envoyée qu'à api.steampowered.com, une fois par minute.")).size(12.5).color(gray));
        let status = match (&self.friends_err, self.friends_live, self.api_key.is_empty()) {
            (Some(e), _, _) => (false, e.clone()),
            (None, true, _) => (true, format!("{} amis, statut à jour", self.friends.len())),
            (None, false, true) => (true, format!("{} amis lus dans Steam, sans statut", self.friends.len())),
            (None, false, false) => (true, "Vérification de la clé…".to_string()),
        };
        ui.label(RichText::new(format!("{}  {}", if status.0 { "OK " } else { "Non" }, status.1)).color(if status.0 { Color32::from_rgb(0x4a, 0xde, 0x80) } else { accent }));

        title(ui, "Diagnostic");
        for (ok, t) in &self.diag {
            ui.label(RichText::new(format!("{}  {t}", if *ok { "OK " } else { "Non" })).color(if *ok { Color32::from_rgb(0x4a, 0xde, 0x80) } else { accent }));
        }
        ui.label(RichText::new("Epic : la liste « à installer » vient du cache du lanceur Epic, pas de ta vraie bibliothèque : elle peut contenir des jeux que tu n'as pas.").color(gray));
        ui.add_space(10.0);
        ui.label(RichText::new("Clavier : flèches pour choisir, Entrée pour lancer, tape du texte pour chercher, Échap pour effacer, F5 pour rescanner.").color(gray));
        ui.label(RichText::new(format!("Vrac v{} ({})", env!("CARGO_PKG_VERSION"), plat::OS)).color(gray));
        ui.add_space(24.0);
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let maxi = raw.viewports.get(&raw.viewport_id).and_then(|v| v.maximized).unwrap_or(false);
        let Some(r) = raw.screen_rect.filter(|_| cfg!(windows) && !maxi) else { return };
        let mut start = None;
        raw.events.retain(|e| match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => match edge_dir(*pos, r) {
                Some((d, _)) => {
                    start = Some(d);
                    false
                }
                None => true,
            },
            _ => true,
        });
        if let Some(d) = start {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        if transparent() {
            [0.0; 4]
        } else {
            FOND.to_normalized_gamma_f32()
        }
    }

    fn ui(&mut self, root: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        let (time, focused) = ctx.input(|i| (i.time, i.focused));
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }))) {
            self.kbd_at = time;
        }
        CLAVIER.store(time - self.kbd_at < 0.15, Relaxed);
        while let Ok((key, ci)) = self.rx.try_recv() {
            self.requested.remove(&key);
            self.tried.insert(key.clone());
            match ci {
                Some(ci) => {
                    self.shown.insert(key.clone(), time);
                    self.tex.insert(key.clone(), ctx.load_texture(key, ci, egui::TextureOptions::LINEAR));
                }
                None => drop(self.missing.insert(key)),
            }
        }
        if let Some(m) = self.motion_rx.try_iter().last() {
            self.sys_motion = m;
            MOUVEMENT.store(niveau(&self.st, m), Relaxed);
        }
        let key_msg = self.key_rx.as_ref().map(|r| r.try_recv());
        if let Some(Err(mpsc::TryRecvError::Disconnected)) = key_msg {
            self.key_rx = None;
        }
        if let Some(Ok((k, stored))) = key_msg {
            self.key_rx = None;
            if stored && !self.st.api_key.is_empty() {
                self.st.api_key.clear();
                save_state(&self.st);
            }
            self.key_stored = stored;
            if k != self.api_key {
                if self.key_edit == self.api_key {
                    self.key_edit = k.clone();
                }
                self.api_key = k;
                self.restart_friends(ctx);
            }
        }
        while let Ok(m) = self.friends_rx.try_recv() {
            match m {
                FriendsMsg::List(v, live) => {
                    if live || !self.friends_live {
                        self.friends = v;
                    }
                    self.friends_live = live;
                    if live {
                        self.friends_err = None;
                    }
                }
                FriendsMsg::Error(e) => self.friends_err = Some(e),
            }
        }
        let popup = egui::Popup::is_any_open(ctx);
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.popup_at_press = popup;
        }
        if let Some(games) = self.scan_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.games = games;
            self.diag = setup_lines();
            self.spin_stop = self.spin(ctx, time).map(|a| (a, time));
            self.scan_rx = None;
            let ids: HashSet<String> = self.games.iter().map(|g| g.id.clone()).collect();
            let keep = |k: &String| k.starts_with("ava:") || ids.contains(k.split_once(':').filter(|(p, _)| *p == "hero" || *p == "logo").map_or(k.as_str(), |(_, r)| r));
            self.tex.retain(|k, _| keep(k));
        }
        let accent = accent_of(&self.st);
        let mut rescan = ctx.input(|i| i.key_pressed(egui::Key::F5));
        let mut manual = rescan;
        rescan |= focused && !self.was_focused && time - self.last_scan > 10.0;
        self.was_focused = focused;
        let mut dirty = false;
        while let Ok((what, path)) = self.pick_rx.try_recv() {
            match what {
                Pick::Cover(id) => {
                    let dst = custom_cover(&id);
                    let _ = fs::create_dir_all(dst.parent().unwrap());
                    if fs::copy(&path, &dst).is_ok() {
                        self.forget_game(&id);
                    } else {
                        self.toast(ctx, "Impossible de copier cette image".to_string());
                    }
                }
                Pick::Message => self.toast(ctx, path),
                Pick::AddGame => {
                    if !self.st.custom.iter().any(|c| c.1 == path) {
                        let name = Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        self.st.custom.push((name, path));
                        dirty = true;
                        rescan = true;
                    }
                }
            }
        }
        let (inner, maxi, mini, closing) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().maximized.unwrap_or(false), i.viewport().minimized.unwrap_or(false), i.viewport().close_requested()));
        if !mini {
            self.st.maximized = maxi;
            if let Some(r) = inner.filter(|r| !maxi && r.width() > 300.0) {
                self.st.win = Some([r.width(), r.height()]);
            }
        }
        dirty |= closing;

        egui::Panel::left("nav")
            .exact_size(64.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(barre()).inner_margin(egui::Margin::symmetric(10, 14)))
            .show(root, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 8.0);
                let ind_shape = ui.painter().add(egui::Shape::Noop);
                let mut icons: Vec<(egui::Rect, Dessin, f32)> = vec![];
                let mut refresh = None;
                let mut pages: Vec<(usize, egui::Rect)> = vec![];
                ui.vertical_centered(|ui| {
                    for (page, tip, draw) in [(PAGE_JEUX, "Jeux", draw_grid as Dessin), (PAGE_PROFIL, "Profil", draw_person)] {
                        let (resp, h) = nav_button(ui, Some(self.st.page == page), tip);
                        icons.push((resp.rect, draw, h));
                        pages.push((page, resp.rect));
                        if resp.clicked() {
                            self.st.page = page;
                            self.sel = None;
                            dirty = true;
                        }
                    }
                    let scanning = self.scan_rx.is_some();
                    let (resp, h) = nav_button(ui, None, if scanning { "Recherche des jeux…" } else { "Rescanner les bibliothèques (F5)" });
                    refresh = Some((resp.rect, h));
                    if resp.clicked() {
                        rescan = true;
                        manual = true;
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    let (resp, h) = nav_button(ui, Some(self.st.page == PAGE_REGLAGES), "Réglages");
                    icons.push((resp.rect, draw_gear, h));
                    pages.push((PAGE_REGLAGES, resp.rect));
                    if resp.clicked() {
                        self.st.page = PAGE_REGLAGES;
                        self.sel = None;
                        dirty = true;
                    }
                });
                let page = self.st.page;
                let ind = pages.iter().find(|p| p.0 == page).map(|p| indicator(ui.ctx(), egui::Id::unique("nav"), page, p.1, 0.22));
                if let Some(r) = ind {
                    ui.painter().set(ind_shape, egui::Shape::rect_filled(r, 12.0, Color32::WHITE));
                }
                for (r, draw, h) in icons {
                    let cov = ind.map_or(0.0, |i| overlap(i, r));
                    draw(ui.painter(), r.center(), mix(mix(DOUX, Color32::WHITE, h), FOND, cov));
                }
                if let Some((r, h)) = refresh {
                    let col = mix(DOUX, Color32::WHITE, h);
                    match self.spin(ui.ctx(), time) {
                        Some(angle) => draw_refresh_turned(&ui.painter().clone().with_clip_rect(r), r.center(), col, angle),
                        None => draw_refresh(ui.painter(), r.center(), col),
                    }
                }
            });

        let typed: String = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect());
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let search_had_focus = ctx.memory(|m| m.focused() == Some(egui::Id::unique("recherche")));
        if popup {
        } else if escape {
            if self.friends_open {
                self.friends_open = false;
            } else {
                self.query.clear();
                self.sel = None;
            }
        } else if !search_had_focus && ctx.memory(|m| m.focused().is_none()) && !typed.trim().is_empty() {
            self.query += &typed;
            self.focus_search = true;
            self.sel = None;
            if self.st.page != PAGE_JEUX {
                self.st.page = PAGE_JEUX;
                self.st.tab = TOUT;
            }
            ctx.request_repaint();
        }

        let mut counts = [0usize; 4];
        for g in self.games.iter().filter(|g| !self.st.hidden.contains(&g.id)) {
            counts[g.group()] += 1;
            counts[TOUT] += 1;
        }
        if self.st.tab < TOUT && counts[self.st.tab] == 0 {
            self.st.tab = TOUT;
        }
        let view = (self.st.page, self.st.tab, self.query.clone(), self.filter as u8, self.st.sort);
        let to_top = self.view.as_ref().is_some_and(|v| *v != view);
        if let Some(v) = self.view.as_ref().filter(|v| **v != view && v.2 == view.2 && !CLAVIER.load(Relaxed)) {
            self.fade_t0 = time;
            self.fade_all = v.0 != view.0;
        }
        self.view = Some(view);
        let page = self.st.page;
        let tab = self.st.tab;
        let q = self.query.to_lowercase();
        let show_hidden = self.filter == Filter::Hidden;
        let mut idx: Vec<usize> = (0..self.games.len())
            .filter(|&i| {
                let g = &self.games[i];
                self.st.hidden.contains(&g.id) == show_hidden
                    && (tab == TOUT || g.group() == tab)
                    && g.name.to_lowercase().contains(&q)
                    && match self.filter {
                        Filter::All | Filter::Hidden => true,
                        Filter::Installed => g.installed,
                        Filter::Fav => self.st.favs.contains(&g.id),
                    }
            })
            .collect();
        idx.sort_by_key(|&i| {
            let g = &self.games[i];
            let first = match self.st.sort {
                1 => self.last(g),
                2 => g.playtime as u64,
                _ => 0,
            };
            (std::cmp::Reverse(first), g.name.to_lowercase())
        });
        let mut blocks: Vec<(String, Vec<usize>)> = vec![];
        for (grp, who) in [(0, "Steam"), (1, "Epic"), (2, "Autres")] {
            for (inst, what) in [(true, "Installés"), (false, "À installer")] {
                let list: Vec<usize> = idx.iter().copied().filter(|&i| self.games[i].group() == grp && self.games[i].installed == inst).collect();
                if !list.is_empty() {
                    blocks.push((if tab == TOUT { format!("{who} · {}", what.to_lowercase()) } else { what.to_string() }, list));
                }
            }
        }
        let order: Vec<usize> = blocks.iter().flat_map(|b| b.1.iter().copied()).collect();
        let n = order.len();
        self.sel = self.sel.filter(|&s| s < n);
        let vedette = if page == PAGE_JEUX && q.is_empty() && self.filter == Filter::All {
            idx.iter().copied().filter(|&i| self.games[i].installed && (self.last(&self.games[i]) > 0 || self.games[i].playtime > 0)).max_by_key(|&i| (self.last(&self.games[i]), self.games[i].playtime))
        } else {
            None
        };
        let hero_id = vedette.map(|i| self.games[i].id.clone());
        if hero_id != self.hero_id {
            if hero_id.is_some() && !CLAVIER.load(Relaxed) {
                self.hero_t0 = time;
            }
            self.hero_id = hero_id;
        }
        let content_a = since(ctx, self.fade_t0, 0.18);
        let hero_a = since(ctx, self.hero_t0, 0.2);
        let head_a = if self.fade_all { content_a } else { 1.0 };

        egui::CentralPanel::default().frame(egui::Frame::new().fill(fond())).show(root, |ui| {
            let full = ui.max_rect();
            let hero_h = (full.height() * 0.65).clamp(320.0, 470.0);
            let search_focused = ctx.memory(|m| m.focused() == Some(egui::Id::unique("recherche")));
            let mut launch = None;
            let mut act: Option<(usize, Act)> = None;
            let mut area = egui::ScrollArea::vertical().id_salt(("defile", page)).auto_shrink([false, false]);
            if to_top {
                area = area.vertical_scroll_offset(0.0);
            }
            let scroll = area.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
                let min_h = BARRE_H + 4.0;
                let bid = egui::Id::unique("bandeau");
                if page == PAGE_JEUX {
                    let target = if vedette.is_some() { hero_h } else { min_h };
                    let h = tween(ctx, bid, vedette.is_some() as usize, target, 0.26, true);
                    if let Some(i) = vedette {
                        self.bandeau = Some(self.games[i].id.clone());
                    }
                    let shown = vedette.or_else(|| self.bandeau.as_ref().and_then(|id| self.games.iter().position(|g| &g.id == id)));
                    let frac = ((h - min_h) / (hero_h - min_h).max(1.0)).clamp(0.0, 1.0);
                    match shown {
                        Some(i) if h > min_h + 0.5 => {
                            let w = ui.available_width();
                            let gap = ui.spacing().item_spacing.y;
                            let (space, _) = ui.allocate_exact_size(Vec2::new(w, h - gap * (1.0 - frac)), Sense::hover());
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(space.min, Vec2::new(w, hero_h))));
                            child.set_clip_rect(space.intersect(ui.clip_rect()));
                            child.multiply_opacity(hero_a * if vedette.is_some() { 1.0 } else { frac });
                            let r = self.hero(&mut child, i, hero_h, accent, time);
                            if let (Some(a), true) = (r, vedette.is_some()) {
                                act = Some((i, a));
                            }
                        }
                        _ => ui.add_space(min_h),
                    }
                } else {
                    ctx.data_mut(|d| d.remove::<Tween>(bid));
                    ui.add_space(min_h);
                }
                egui::Frame::new().inner_margin(egui::Margin { left: MARGE as i8, right: MARGE as i8, top: 4, bottom: 24 }).show(ui, |ui| {
                    // la barre du haut est translucide : rien ne doit défiler dessous, sauf le bandeau
                    ui.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_min_max(egui::pos2(full.min.x, full.min.y + BARRE_H), full.max)));
                    ui.multiply_opacity(head_a);
                    if page == PAGE_PROFIL {
                        self.profile(ui, accent, time);
                        return;
                    }
                    if page == PAGE_REGLAGES {
                        self.settings(ui, accent, &mut rescan, &mut dirty);
                        return;
                    }
                    if self.games.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(40.0);
                            ui.label(RichText::new("Aucun jeu trouvé sur ce PC").font(FontId::new(24.0, gras())));
                            ui.add_space(12.0);
                            for (ok, t) in &self.diag {
                                ui.label(RichText::new(format!("{}  {t}", if *ok { "OK" } else { "Non" })).size(15.0).color(if *ok { Color32::from_rgb(0x4a, 0xde, 0x80) } else { accent }));
                            }
                            ui.add_space(12.0);
                            ui.label(RichText::new("Installe Steam ou Epic Games, lance-les une fois, puis appuie sur F5.\nOu ajoute un jeu à la main dans les réglages.").color(DOUX));
                            ui.add_space(10.0);
                            if ui.button("Ouvrir les réglages").clicked() {
                                self.st.page = PAGE_REGLAGES;
                                dirty = true;
                            }
                        });
                        return;
                    }
                    if LIBRARY_UNREADABLE.load(Relaxed) && self.games.iter().any(|g| g.store == Store::Steam) {
                        egui::Frame::new().fill(accent.gamma_multiply(0.22)).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
                            ui.label("Attention : la bibliothèque complète de Steam n'a pas pu être lue (Steam a changé le format de son cache, ou n'a pas fini de démarrer). Seuls les jeux installés sont affichés. Lance Steam, attends qu'il soit prêt, puis F5.");
                        });
                    }
                    let gap = 16.0;
                    let cols = ((ui.available_width() + gap) / (self.st.card_w + gap)).floor().max(1.0);
                    let w = ((ui.available_width() - (cols - 1.0) * gap) / cols).floor();
                    let c = cols as usize;
                    let key = |k| ctx.input(|i| i.key_pressed(k));
                    if popup || n == 0 {
                    } else if search_focused {
                        if key(egui::Key::Enter) {
                            if !q.is_empty() {
                                launch = Some(order[self.sel.unwrap_or(0)]);
                            }
                        } else if key(egui::Key::ArrowDown) {
                            ctx.memory_mut(|m| m.focused().map(|id| m.surrender_focus(id)));
                            (self.sel, self.sel_moved) = (Some(0), true);
                        }
                    } else if ctx.memory(|m| m.focused().is_none()) {
                        if key(egui::Key::Enter) {
                            launch = self.sel.map(|s| order[s]);
                        } else {
                            let s = self.sel;
                            let new = if key(egui::Key::ArrowRight) {
                                Some(s.map_or(0, |s| (s + 1).min(n - 1)))
                            } else if key(egui::Key::ArrowLeft) {
                                Some(s.map_or(0, |s| s.saturating_sub(1)))
                            } else if key(egui::Key::ArrowDown) {
                                Some(s.map_or(0, |s| (s + c).min(n - 1)))
                            } else if key(egui::Key::ArrowUp) {
                                Some(s.map_or(0, |s| s.saturating_sub(c)))
                            } else {
                                None
                            };
                            if new.is_some() {
                                (self.sel, self.sel_moved) = (new, true);
                            }
                        }
                    }

                    let mut k = 0;
                    if blocks.is_empty() {
                        blocks.push(("Aucun jeu à afficher".into(), vec![]));
                    }
                    for (bi, (title, list)) in blocks.iter().enumerate() {
                        if bi == 0 {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                ui.label(RichText::new(title.as_str()).font(FontId::new(20.0, gras())).color(Color32::WHITE));
                                if !list.is_empty() {
                                    ui.label(RichText::new(list.len().to_string()).size(16.0).color(DOUX));
                                }
                                ui.add_space(14.0);
                                let sorts = [(2usize, "Temps de jeu"), (1, "Récents"), (0, "A–Z")];
                                let items: Vec<(&str, Option<usize>)> = sorts.iter().map(|s| (s.1, None)).collect();
                                let on = sorts.iter().position(|s| s.0 == self.st.sort);
                                if let Some(k) = pill_row(ui, egui::Id::unique("tri"), &items, on, SURFACE, egui::Role::RadioButton) {
                                    self.st.sort = sorts[k].0;
                                    self.sel = None;
                                    dirty = true;
                                }
                                let (d, _) = ui.allocate_exact_size(Vec2::new(18.0, 34.0), Sense::hover());
                                ui.painter().vline(d.center().x, d.center().y - 10.0..=d.center().y + 10.0, egui::Stroke::new(1.0, Color32::from_white_alpha(40)));
                                let mut filters = vec![("Tous", Filter::All), ("Installés", Filter::Installed), ("Favoris", Filter::Fav)];
                                if self.st.hidden.is_empty() && self.filter == Filter::Hidden {
                                    self.filter = Filter::All;
                                } else if !self.st.hidden.is_empty() {
                                    filters.push(("Masqués", Filter::Hidden));
                                }
                                let items: Vec<(&str, Option<usize>)> = filters.iter().map(|f| (f.0, None)).collect();
                                let on = filters.iter().position(|f| f.1 == self.filter);
                                if let Some(k) = pill_row(ui, egui::Id::unique("filtre"), &items, on, Color32::TRANSPARENT, egui::Role::RadioButton) {
                                    self.filter = filters[k].1;
                                    self.sel = None;
                                }
                            });
                            ui.add_space(4.0);
                        } else {
                            ui.add_space(12.0);
                            ui.scope(|ui| {
                                ui.multiply_opacity((content_a / head_a.max(0.01)).min(1.0));
                                section_title(ui, title, Some(list.len()));
                            });
                        }
                        for row in list.chunks(c) {
                            ui.horizontal(|ui| {
                                ui.multiply_opacity((content_a / head_a.max(0.01)).min(1.0));
                                ui.spacing_mut().item_spacing.x = gap;
                                for &i in row {
                                    let selected = self.sel == Some(k);
                                    if let Some(a) = self.card(ui, i, w, accent, selected, tab == TOUT) {
                                        act = Some((i, a));
                                    }
                                    k += 1;
                                }
                            });
                        }
                    }
                });
            });

            let off = scroll.state.clamped_offset().y;
            let bar = egui::Rect::from_min_size(full.min, Vec2::new(full.width(), BARRE_H));
            let voile = if vedette.is_some() { (off / 120.0).clamp(0.0, 1.0) } else { 1.0 };
            ui.painter().rect_filled(bar, 0.0, fond().gamma_multiply(voile));
            let barre = ui.interact(bar, egui::Id::unique("barre"), Sense::click_and_drag());
            if cfg!(windows) {
                if barre.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if barre.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxi));
                }
            }
            let inner = bar.shrink2(Vec2::new(MARGE - 8.0, 17.0));
            let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
            bar_ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
            let dark = SURFACE.gamma_multiply(0.92);
            if page == PAGE_JEUX {
                let tabs: Vec<(usize, &str)> = [(0, "Steam"), (1, "Epic"), (2, "Autres"), (TOUT, "Tout")].into_iter().filter(|(i, _)| *i == TOUT || counts[*i] > 0).collect();
                let start = bar_ui.cursor().min;
                let shape = bar_ui.painter().add(egui::Shape::Noop);
                bar_ui.add_space(4.0);
                bar_ui.spacing_mut().item_spacing.x = 2.0;
                let items: Vec<(&str, Option<usize>)> = tabs.iter().map(|t| (t.1, Some(counts[t.0]))).collect();
                let on = tabs.iter().position(|t| t.0 == tab);
                if let Some(k) = pill_row(&mut bar_ui, egui::Id::unique("onglets"), &items, on, Color32::TRANSPARENT, egui::Role::Tab) {
                    self.st.tab = tabs[k].0;
                    self.sel = None;
                    dirty = true;
                }
                bar_ui.add_space(4.0);
                let end = bar_ui.cursor().min.x;
                let r = egui::Rect::from_min_max(egui::pos2(start.x, inner.center().y - 21.0), egui::pos2(end, inner.center().y + 21.0));
                bar_ui.painter().set(shape, egui::Shape::rect_filled(r, 21.0, dark));
                bar_ui.spacing_mut().item_spacing.x = 10.0;
            } else {
                let t = if page == PAGE_PROFIL { "Profil" } else { "Réglages" };
                bar_ui.label(RichText::new(t).font(FontId::new(26.0, titre())).color(Color32::WHITE));
            }
            let mut row_rect = None;
            bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if cfg!(windows) {
                    window_buttons(ui, maxi);
                }
                row_rect = self.friends_row(ui, time, dark);
                let sw = (ui.available_width() - 8.0).clamp(140.0, 260.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(sw, 42.0), Sense::hover());
                let focus = ui.memory(|m| m.focused() == Some(egui::Id::unique("recherche")));
                ui.painter().rect_filled(r, 21.0, dark);
                if focus {
                    ui.painter().rect_stroke(r, 21.0, egui::Stroke::new(1.5, accent), egui::StrokeKind::Inside);
                }
                draw_search(ui.painter(), egui::pos2(r.min.x + 22.0, r.center().y), DOUX);
                let te = egui::TextEdit::singleline(&mut self.query).id(egui::Id::unique("recherche")).frame(egui::Frame::NONE).hint_text("Rechercher").desired_width(sw - 60.0).font(FontId::proportional(15.0)).align(egui::Align2::LEFT_CENTER).margin(egui::Margin::ZERO);
                let field = egui::Rect::from_min_max(egui::pos2(r.min.x + 38.0, r.min.y + 4.0), egui::pos2(r.max.x - 16.0, r.max.y - 4.0));
                let resp = ui.put(field, te).on_hover_text("Tu peux aussi taper directement, sans cliquer ici");
                if std::mem::take(&mut self.focus_search) {
                    resp.request_focus();
                }
                if resp.changed() {
                    self.sel = None;
                    if self.st.page != PAGE_JEUX {
                        self.st.page = PAGE_JEUX;
                        self.st.tab = TOUT;
                        dirty = true;
                    }
                }
            });

            if row_rect.is_none() {
                self.friends_open = false;
            }
            let open_t = fade(ctx, egui::Id::unique("amis-ouvert"), self.friends_open, 0.16);
            if let (Some(anchor), true) = (row_rect, open_t > 0.0) {
                let was_open = self.friends_open;
                let panel = self.friends_panel(ctx, anchor, time, open_t);
                let click = ctx.input(|i| if i.pointer.any_click() { i.pointer.interact_pos() } else { None });
                if let (Some(pos), Some(panel), true) = (click, panel, was_open) {
                    if !panel.contains(pos) && !anchor.contains(pos) {
                        self.friends_open = false;
                    }
                }
            }

            if let Some((text, until)) = &self.toast {
                if time < *until {
                    let t_in = since(ctx, until - 3.0, 0.18);
                    let left = (until - time) as f32;
                    let t_out = if MOUVEMENT.load(Relaxed) == 2 { 1.0 } else { egui::emath::easing::cubic_out((left / 0.2).clamp(0.0, 1.0)) };
                    let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("toast")));
                    p.multiply_opacity(t_in.min(t_out));
                    let rise = if moves() { (1.0 - t_in) * 14.0 } else { 0.0 };
                    let galley = p.layout_no_wrap(text.clone(), FontId::proportional(14.0), Color32::WHITE);
                    let r = egui::Rect::from_center_size(egui::pos2(full.center().x, full.max.y - 36.0 + rise), galley.size() + Vec2::new(32.0, 18.0));
                    p.rect_filled(r, r.height() / 2.0, SURFACE);
                    p.rect_stroke(r, r.height() / 2.0, egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
                    p.galley(r.min + Vec2::new(16.0, 9.0), galley, Color32::WHITE);
                    if left < 0.2 {
                        ctx.request_repaint();
                    } else {
                        ctx.request_repaint_after(std::time::Duration::from_secs_f32(left - 0.2));
                    }
                } else {
                    self.toast = None;
                }
            }
            if let Some(i) = launch {
                act = Some((i, Act::Play));
            }
            if let Some((i, a)) = act {
                self.act(ctx, i, a);
            }
        });
        if cfg!(windows) && !maxi {
            if let Some((_, icon)) = ctx.input(|i| i.pointer.hover_pos().and_then(|p| edge_dir(p, i.viewport_rect()))) {
                ctx.set_cursor_icon(icon);
            }
        }

        if dirty {
            save_state(&self.st);
        }
        if rescan {
            if manual {
                self.missing.clear();
            }
            self.last_scan = time;
            self.rescan(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    #[test]
    fn reglages_effets() {
        // Ancien fichier : « motion » à null voulait dire « comme le système » ; on repart sur Douces.
        let st: State = serde_json::from_str(r#"{"motion":null}"#).unwrap();
        assert_eq!((st.motion, st.effects, st.transparence), (Some(0), true, 0.5));
        let st: State = serde_json::from_str(r#"{"animations":null,"effects":false,"transparence":1.0}"#).unwrap();
        assert_eq!((st.motion, st.effects, st.transparence), (None, false, 1.0));
        assert_eq!(niveau(&st, 0), 2, "effets désactivés : aucune animation");
        let json = serde_json::to_string(&State::default()).unwrap();
        assert!(json.contains(r#""animations":0"#) && !json.contains("motion"), "{json}");
    }

    #[test]
    #[ignore = "dépend de l'installation Steam/Epic de ce PC"]
    fn scan_timing() {
        let t = Instant::now();
        let root = steam_root().unwrap();
        let o = steam_owned(&root);
        println!("owned {} en {:?}", o.len(), t.elapsed());
        let t = Instant::now();
        let s = scan_steam();
        println!("steam {} ({} installés) en {:?}", s.len(), s.iter().filter(|g| g.installed).count(), t.elapsed());
        let t = Instant::now();
        let e = scan_epic();
        println!("epic {} en {:?}", e.len(), t.elapsed());
        let titles: HashSet<_> = e.iter().map(|g| g.name.to_lowercase()).collect();
        assert_eq!(titles.len(), e.len(), "doublons Epic");
        println!("à mettre à jour: {:?}", s.iter().filter(|g| g.update).map(|g| &g.name).collect::<Vec<_>>());
        assert!(s.iter().all(|g| g.installed || !g.update), "mise à jour sur un jeu non installé");
        assert!(o.len() > 100 && !e.is_empty());
        println!("avec temps de jeu: {} ; total {}", s.iter().filter(|g| g.playtime > 0).count(), fmt_time(s.iter().map(|g| g.playtime).sum()));
        let heroes = s.iter().filter(|g| g.installed && cache_file(&root, g.id.trim_start_matches("steam:"), "library_hero.jpg").is_some()).count();
        let logos = s.iter().filter(|g| g.installed && cache_file(&root, g.id.trim_start_matches("steam:"), "logo.png").is_some()).count();
        println!("images en cache pour les installés : {heroes} library_hero.jpg, {logos} logo.png");
        println!("autres: {:?}", scan_other(&[]).iter().map(|g| (&g.name, &g.launch_url)).collect::<Vec<_>>());
        println!("profil: {:?}", steam_profile());
        println!("compte: {:?}", steam_user(&root));
        let me = my_id64(&root).expect("compte connecté");
        let amis = local_friends();
        println!("amis lus en local : {} ; sans avatar : {}", amis.len(), amis.iter().filter(|f| f.avatar_hash().is_none()).count());
        assert!(amis.iter().all(|f| f.id != me), "mon propre compte est dans les amis");
        assert!(steam_user(&root).is_some_and(|u| u.0.len() == 17), "compte connecté introuvable");
        println!("lignes: {:?} ; illisible: {}", setup_lines(), LIBRARY_UNREADABLE.load(Relaxed));
        assert!(!LIBRARY_UNREADABLE.load(Relaxed));
    }

    #[test]
    fn two_accounts_take_most_recent() {
        let t = "\"users\"\n{\n\t\"76561190000000001\"\n\t{\n\t\t\"AccountName\"\t\t\"ami\"\n\t\t\"PersonaName\"\t\t\"Ami\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n\t\"76561190000000002\"\n\t{\n\t\t\"PersonaName\"\t\t\"Moi\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n";
        assert_eq!(parse_users(t), Some(("76561190000000002".into(), "Moi".into())));
        assert_eq!(parse_users(&t.replace("\"MostRecent\"\t\t\"1\"", "\"MostRecent\"\t\t\"0\"")), Some(("76561190000000001".into(), "Ami".into())));
        assert_eq!(parse_users("rien"), None);
    }

    #[test]
    fn friends_from_localconfig() {
        let me = 76561197960265728u64 + 1000;
        let vdf = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"1000\"\n\t\t{\n\t\t\t\"name\"\t\t\"Moi\"\n\t\t\t\"avatar\"\t\t\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n\t\t}\n\t\t\"2000\"\n\t\t{\n\t\t\t\"name\"\t\t\"Zoé\"\n\t\t\t\"avatar\"\t\t\"fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb\"\n\t\t\t\"NameHistory\"\n\t\t\t{\n\t\t\t\t\"0\"\t\t\"Ancien nom\"\n\t\t\t}\n\t\t}\n\t\t\"76561197960268728\"\n\t\t{\n\t\t\t\"name\"\t\t\"Alex\"\n\t\t\t\"avatar\"\t\t\"0000000000000000000000000000000000000000\"\n\t\t}\n\t\t\"103582791429521412\"\n\t\t{\n\t\t\t\"name\"\t\t\"Un groupe\"\n\t\t}\n\t\t\"3000\"\n\t\t{\n\t\t\t\"tag\"\t\t\"\"\n\t\t}\n\t\t\"PersonaName\"\t\t\"Moi\"\n\t}\n\t\"apps\"\n\t{\n\t\t\"4000\"\n\t\t{\n\t\t\t\"name\"\t\t\"Pas un ami\"\n\t\t}\n\t}\n}\n";
        let f = parse_friends(vdf, me);
        assert_eq!(f.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["Alex", "Zoé"], "ni moi, ni un groupe, ni une entrée sans nom, ni hors du bloc friends");
        assert_eq!(f[1].id, 76561197960265728 + 2000, "numéro de compte converti en SteamID 64 bits");
        assert_eq!(f[1].avatar_hash(), Some("fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb"));
        assert_eq!(f[0].avatar_hash(), None, "avatar vide de Steam");
        assert_eq!(f[0].status(), None, "sans clé : pas de statut inventé");
    }

    #[test]
    fn friends_from_api() {
        let list = r#"{"friendslist":{"friends":[{"steamid":"76561197960265729","relationship":"friend"},{"steamid":"x"}]}}"#;
        assert_eq!(parse_friend_list(list), vec!["76561197960265729".to_string()]);
        let sum = r#"{"response":{"players":[{"steamid":"76561197960265729","personaname":"Léa","avatarhash":"ab","personastate":1,"gameextrainfo":"Apex Legends"},{"steamid":"76561197960265730","personaname":"Tom","personastate":0}]}}"#;
        let p = parse_summaries(sum);
        assert_eq!(p[0].status().as_deref(), Some("Joue à Apex Legends"));
        assert_eq!(p[1].status().as_deref(), Some("Hors ligne"));
        assert!(p[0].rank() < p[1].rank());
        assert!(valid_key("0123456789ABCDEF0123456789abcdef"));
        assert!(!valid_key("0123456789ABCDEF0123456789abcde\""), "pas de guillemet dans la config de curl");
        assert!(!valid_key(""));
    }

    #[test]
    fn wide_cover_fills_bands() {
        let wide = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(460, 215, image::Rgba([200, 100, 0, 255])));
        let c = fit(wide, false);
        assert_eq!(c.dimensions(), (TEX_W, TEX_H));
        assert_eq!(c.get_pixel(TEX_W / 2, TEX_H / 2).0, [200, 100, 0, 255], "l'image entière au milieu");
        assert_eq!(c.get_pixel(5, 5).0, [90, 45, 0, 255], "la bande du haut : la même couleur, assombrie");
    }

    #[test]
    fn hero_crop() {
        let r = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 470.0));
        let uv = cover_uv(Vec2::new(1920.0, 620.0), r);
        assert!((uv.width() * 1920.0 / (uv.height() * 620.0) - 1000.0 / 470.0).abs() < 0.01, "même proportion que la zone");
        assert!(uv.min.x > 0.0 && uv.max.x < 1.0 && uv.height() == 1.0);
        assert_eq!(cap("il y a 3 jours"), "Il y a 3 jours");
        assert_eq!(fmt_go(76_400_000_000), "76,4 Go");
    }

    #[test]
    fn vdf_quotes_and_paths() {
        assert_eq!(quoted("\t\"path\"\t\t\"E:\\\\04_Apps\\\\Steam\""), vec!["path", "E:\\04_Apps\\Steam"]);
        assert_eq!(quoted("\t\"PersonaName\"\t\t\"Le \\\"Boss\\\"\""), vec!["PersonaName", "Le \"Boss\""]);
        assert_eq!(quoted("\t\"730\""), vec!["730"]);
        assert_eq!(quoted("{"), Vec::<String>::new());
        #[cfg(windows)]
        assert_eq!(backslashes(Path::new("c:/program files (x86)/steam")), PathBuf::from("c:\\program files (x86)\\steam"));
        #[cfg(not(windows))]
        assert_eq!(backslashes(Path::new("/home/moi/.steam")), PathBuf::from("/home/moi/.steam"));
        assert_eq!(plat::path_key(Path::new("/a/b/")), plat::path_key(Path::new("/a/b")), "un même dossier écrit avec ou sans « / » final");
    }

    #[test]
    fn epic_images() {
        let j = br#"[{"id":"abc","title":"Jeu","namespace":"ns","categories":[{"path":"games"}],"releaseInfo":[{"appId":"App1"}],
            "keyImages":[{"type":"DieselGameBoxTall","url":"https://e/tall.jpg"},{"type":"DieselGameBox","url":"https://e/box.jpg"},{"type":"DieselGameBoxLogo","url":"https://e/logo.png"}]}]"#;
        let cat = parse_catalog(j);
        let c = &cat["abc"];
        assert_eq!(c.image.as_deref(), Some("https://e/tall.jpg"));
        assert_eq!(c.wide.as_deref(), Some("https://e/box.jpg"));
        let (hero, logo) = epic_art(c, "App1");
        assert!(matches!(&hero[..], [Src::Url(u, f)] if u == "https://e/box.jpg" && f == "epic_App1_hero.jpg"));
        assert!(matches!(&logo[..], [Src::Url(u, f)] if u == "https://e/logo.png" && f == "epic_App1_logo.png"));
    }

    #[test]
    fn epic_titles() {
        assert_eq!(epic_title("Apex?Legends?"), "Apex Legends");
        assert_eq!(epic_title("Rocket League?"), "Rocket League");
        assert_eq!(epic_title("Dragon?Age?: Inquisition"), "Dragon Age: Inquisition");
        assert_eq!(epic_title("Fall Guys"), "Fall Guys");
        assert_eq!(epic_title("l'ann?e"), "l'ann?e", "un accent perdu ne se devine pas");
    }

    #[test]
    fn calendar_days() {
        let minuit = 1_700_006_400;
        assert_eq!(days_between(minuit + 9 * 3600, minuit - 3600, 0), 1, "hier à 23 h, vu à 9 h : hier");
        assert_eq!(days_between(minuit + 9 * 3600, minuit + 3600, 0), 0);
        assert_eq!(days_between(minuit + 1800, minuit - 1800, 3600), 0, "à UTC+1, 23 h 30 et 0 h 30 UTC sont le même jour");
        assert_eq!(days_between(minuit, minuit + 5, 0), 0, "horloge en retard : jamais négatif");
        assert!((-14 * 3600..=14 * 3600).contains(&plat::local_offset()));
    }

    #[test]
    fn fleche_rescanner() {
        for scan in [0.0, 0.05, 0.4, 0.62, 3.0] {
            let a = fleche_tourne(scan);
            let (mut avant, mut t) = (a, 0.0);
            while let Some(x) = fleche_finit(a, t) {
                assert!(x >= avant - 1e-3, "la flèche recule");
                (avant, t) = (x, t + 0.005);
            }
            let tours = avant / TAU;
            assert!(tours > 0.99 && (tours - tours.round()).abs() < 0.01, "arrêt de travers après {scan} s : {tours} tour(s)");
            assert!(t < 1.8, "trop long à s'arrêter : {t} s");
        }
    }

    #[test]
    fn playtime_and_format() {
        let vdf = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1700000000\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"1537\"\n\t\t\t\t\t}\n\t\t\t\t\t\"10\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"cloud\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\"Playtime\"\t\t\"9\"\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"99\"\n\t\t{\n\t\t\t\"Playtime\"\t\t\"5\"\n\t\t}\n\t}\n}\n";
        let mut m = HashMap::new();
        parse_playtime(vdf, &mut m);
        assert_eq!(m.get("730"), Some(&(1537, 1700000000)));
        assert!(!m.contains_key("10"), "Playtime d'un sous-bloc pris pour celui du jeu");
        assert_eq!(fmt_time(45), "45 min");
        assert_eq!(fmt_time(90), "1,5 h");
        assert_eq!(fmt_time(1537), "26 h");
    }
}

fn main() -> eframe::Result {
    plat::reprend_lanceur();
    let st = load_state();
    let [w, h] = st.win.unwrap_or([1100.0, 720.0]);
    // Windows : 140 px de plus pour les boutons ─ ☐ ✕ de la barre du haut, sinon la recherche recouvre les onglets.
    let min_w = if cfg!(windows) { 1000.0 } else { 860.0 };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([w.clamp(min_w, 6000.0), h.clamp(420.0, 4000.0)])
        .with_min_inner_size([min_w, 420.0])
        .with_maximized(st.maximized)
        .with_title("Vrac")
        // Windows : pas de barre de titre du système, les boutons sont dans la barre du haut de l'appli.
        .with_decorations(!cfg!(windows))
        // Toujours transparente : le réglage « Effets visuels » s'applique sans redémarrer.
        .with_transparent(true);
    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/icon256.png")) {
        let rgba = img.to_rgba8();
        viewport = viewport.with_icon(egui::IconData { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() });
    }
    #[cfg(target_os = "macos")]
    let opts = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    #[cfg(not(target_os = "macos"))]
    let opts = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Vrac", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
