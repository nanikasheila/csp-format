//! Read files that were broken on purpose (N1): no input may end the
//! process, whatever it holds.
//!
//! ```sh
//! cargo run --profile checked -p csp-lab --example broken_files -- --seconds 20 FILE...
//! cargo run --profile checked -p csp-lab --example broken_files -- --from 123 --cases 1 FILE
//! ```
//!
//! Each FILE (synthetic ones: `python/tests/data`, `asset_fixtures`) is
//! changed by a numbered, repeatable case: bytes of the file, of an
//! external chunk, or values in the database (types and sizes that real
//! files do not have). Every reader, the renderer and the self-check then
//! run on it. An `Err` is a pass. A failure is a panic (arithmetic
//! overflow included, with `--profile checked`), a single request for more
//! than 3 GiB of memory, or a case that takes over 20 seconds.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::panic;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

use csp_format::render::{RenderOptions, render};
use csp_format::verify::{check_clip, check_cmc};
use csp_format::{ClipFile, CmcFile};
use rusqlite::types::Value;

const LARGEST_REQUEST: usize = 3 << 30;
const SLOWEST_CASE: Duration = Duration::from_secs(20);

/// Refuses requests a small file has no business making. Code that asks
/// politely (`try_reserve`) gets an error; a plain `vec!` ends the process.
struct Limited;

// SAFETY: every call goes to the system allocator unchanged, or returns
// null, which the trait allows for a request that cannot be met.
unsafe impl GlobalAlloc for Limited {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() > LARGEST_REQUEST {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.size() > LARGEST_REQUEST {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if size > LARGEST_REQUEST {
            return std::ptr::null_mut();
        }
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Limited = Limited;

static STAGE: Mutex<&str> = Mutex::new("");
static PANIC: Mutex<String> = Mutex::new(String::new());
/// Milliseconds since the start when the running case began; 0 between cases.
static CASE_STARTED: AtomicU64 = AtomicU64::new(0);

fn stage(name: &'static str) {
    *STAGE.lock().unwrap() = name;
}

/// xorshift64*: repeatable, and no dependency.
struct Random(u64);

impl Random {
    fn new(case: u64) -> Self {
        Random(case.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

fn break_bytes(data: &mut Vec<u8>, random: &mut Random) {
    for _ in 0..1 + random.below(5) {
        if data.is_empty() {
            return;
        }
        // Headers are where counts and sizes are.
        let near = if random.below(2) == 0 { data.len().min(300) } else { data.len() };
        let at = random.below(near);
        let byte = random.next() as u8;
        data[at] = random.pick(&[0xff, 0, 1, 0x7f, 0x80, byte]);
    }
    if random.below(10) == 0 {
        data.truncate(random.below(data.len()));
    }
}

fn break_values(connection: &rusqlite::Connection, random: &mut Random) -> Option<()> {
    let mut tables = connection.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").ok()?;
    let tables: Vec<String> = tables.query_map([], |row| row.get(0)).ok()?.collect::<Result<_, _>>().ok()?;
    for _ in 0..1 + random.below(3) {
        // Half of the time the tables every reader goes through.
        let table = if random.below(2) == 0 {
            random.pick(&["Layer", "Canvas", "Offscreen", "MipmapInfo", "CanvasNode"]).to_owned()
        } else {
            tables[random.below(tables.len())].clone()
        };
        let Ok(rows) = csp_format::database::select_all(connection, &table) else { continue };
        if rows.is_empty() {
            continue;
        }
        let row = &rows[random.below(rows.len())];
        let columns: Vec<(&str, &Value)> =
            row.iter().filter(|(_, value)| **value != Value::Null || random.below(8) == 0).collect();
        if columns.is_empty() {
            continue;
        }
        let (column, value) = columns[random.below(columns.len())];
        let any = random.next() as i32 as i64;
        let integers = [-1, 0, 1, 2, 256, 65_536, 1 << 20, 100_000, i64::from(i32::MAX), i64::MAX, i64::MIN, any];
        let integer = Value::Integer(random.pick(&integers));
        let changed = match value {
            Value::Integer(_) | Value::Null => integer,
            Value::Real(_) => Value::Real(random.pick(&[f64::INFINITY, -1.0, 0.0, 1e300, 1e9, 1e5, -1e9])),
            Value::Text(_) if random.below(2) == 0 => integer,
            Value::Text(text) => Value::Text(format!("{text}:..:x")),
            Value::Blob(bytes) => {
                let mut bytes = bytes.clone();
                break_bytes(&mut bytes, random);
                Value::Blob(bytes)
            }
        };
        let table = csp_format::database::quote(&table);
        let column = csp_format::database::quote(column);
        let _ = connection.execute(
            &format!("UPDATE {table} SET {column} = ?1 WHERE rowid = (SELECT rowid FROM {table} LIMIT 1 OFFSET ?2)"),
            (changed, random.below(rows.len()) as i64),
        );
    }
    Some(())
}

/// The file as case `case` changes it; None when that leaves it as it was.
fn broken(original: &[u8], case: u64) -> Option<Vec<u8>> {
    let mut random = Random::new(case);
    let is_clip = original.starts_with(b"CSFCHUNK");
    let is_sqlite = original.starts_with(b"SQLite format 3\0");
    match random.below(4) {
        0 if is_clip => {
            let mut file = ClipFile::from_bytes(original.to_vec()).ok()?;
            let ids: Vec<String> = file.external_ids().map(str::to_owned).collect();
            let id = ids.get(random.below(ids.len()))?;
            let mut payload = file.external(id)?.to_vec();
            break_bytes(&mut payload, &mut random);
            file.set_external(id, payload);
            file.to_bytes().ok()
        }
        1 | 2 if is_clip => {
            let file = ClipFile::from_bytes(original.to_vec()).ok()?;
            break_values(file.database(), &mut random)?;
            file.to_bytes().ok()
        }
        1 | 2 if is_sqlite => {
            let connection = csp_format::database::open_bytes(original).ok()?;
            break_values(&connection, &mut random)?;
            csp_format::database::serialize(&connection).ok()
        }
        _ => {
            let mut data = original.to_vec();
            break_bytes(&mut data, &mut random);
            Some(data)
        }
    }
}

fn read_clip(data: Vec<u8>) {
    stage("open");
    if let Ok(file) = ClipFile::from_bytes(data.clone()) {
        for (layer, _) in file.layers.flatten() {
            stage("layer pixels");
            let _ = file.layer_pixels(layer);
            let _ = file.layer_pixels_in_box(layer, (-10, -10, 300, 300));
            let _ = file.stored_pixel_boxes(layer);
            let _ = file.layer_mask(layer);
            let _ = file.layer_thumbnail(layer);
            stage("text");
            for block in csp_format::text::read_blocks(&layer.row).unwrap_or_default() {
                let _ = (block.attributes.font(), block.attributes.bbox(), block.attributes.quad());
            }
        }
        stage("vector");
        for id in file.external_ids() {
            let Some(payload) = file.external(id) else { continue };
            for object in csp_format::vector::VectorData::parse(payload).map(|d| d.objects).unwrap_or_default() {
                let _ = (object.coordinates(), object.brush_size(), object.brush_styles(), object.bbox());
            }
        }
        stage("animation");
        if let Ok(Some(animation)) = file.animation() {
            for index in 0..animation.timelines.len() {
                let _ = animation.frame_state(&file, index, 1.0);
            }
        }
        stage("preview and version");
        let _ = (file.preview(), file.version_info(), file.schema(), file.external_references());
        stage("render");
        let _ = render(&file, RenderOptions { scale: 0.25, size: None });
        if u64::from(file.canvas.width_px) * u64::from(file.canvas.height_px) < 4_000_000 {
            let _ = render(&file, RenderOptions::default());
        }
        stage("save");
        let _ = file.to_bytes();
    }
    stage("check");
    let _ = check_clip(data, Default::default());
}

fn read_cmc(data: Vec<u8>) {
    stage("open .cmc");
    if let Ok(mut work) = CmcFile::from_bytes(data.clone()) {
        let folder = Path::new("work");
        for path in work.page_paths(folder).unwrap_or_default() {
            let inside = path
                .strip_prefix(folder)
                .is_ok_and(|rest| rest.components().all(|part| matches!(part, std::path::Component::Normal(_))));
            assert!(inside, "{} is outside the work folder", path.display());
        }
        let _ = (work.positions(), work.findings(Some(folder)), work.version_info());
        let _ = work.add_page(None, false);
        let _ = work.to_bytes();
    }
    stage("check .cmc");
    let _ = check_cmc(data, None);
}

fn read_asset(data: &[u8]) {
    use csp_assets::{action, c2f, colorset, gradient, kind, material, serial, shortcut, subtool, tar};
    stage("asset");
    let _ = kind::detect("file", data);
    let _ = action::ActionSet::parse(data);
    let _ = serial::Document::parse(data).map(|document| document.to_json());
    let _ = colorset::ColorSet::parse(data).map(|set| set.to_bytes());
    let _ = gradient::GradientSet::parse(data);
    let _ = gradient::GradientData::parse(data);
    let _ = (c2f::parse(data), tar::read(data), tar::mtime(data));
    let _ = (material::Catalog::parse(data), material::InfoList::parse(data), material::InstallMap::parse(data));
    let _ = (subtool::blob::Records::parse(data), subtool::blob::Effector::parse(data));
    let _ = (subtool::blob::MaterialList::parse(data), shortcut::parse_setting_data(data));
    if data.starts_with(b"SQLite") {
        stage("tool database");
        let _ = (shortcut::Shortcuts::from_bytes(data), shortcut::modifier_keys(data));
        if let Ok(db) = subtool::SubToolDb::from_bytes(data) {
            for entry in db.sub_tools() {
                let _ = format!("{:?}", db.sut_parts(entry.node));
            }
        }
    }
}

fn read(data: Vec<u8>, name: &str) {
    if name.ends_with(".clip") {
        read_clip(data);
    } else if name.ends_with(".cmc") {
        read_cmc(data);
    } else {
        read_asset(&data);
    }
}

fn main() {
    let (mut from, mut cases, mut seconds, mut files) = (0u64, u64::MAX, 20u64, Vec::new());
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut number = || arguments.next().and_then(|n| n.parse().ok()).expect("a number after the option");
        match argument.as_str() {
            "--from" => from = number(),
            "--cases" => cases = number(),
            "--seconds" => seconds = number(),
            _ => files.push(argument),
        }
    }
    assert!(!files.is_empty(), "usage: broken_files [--seconds N] [--from N] [--cases N] FILE...");
    // With RUST_BACKTRACE=1 the trace of each panic is printed as well.
    panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::capture();
        if trace.status() == std::backtrace::BacktraceStatus::Captured {
            eprintln!("\n{trace}");
        }
        *PANIC.lock().unwrap() = info.to_string().replace('\n', " ");
    }));
    let start = Instant::now();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let began = CASE_STARTED.load(SeqCst);
            if began > 0 && start.elapsed().as_millis() as u64 > began + SLOWEST_CASE.as_millis() as u64 {
                println!("\nFAIL slow: over {SLOWEST_CASE:?} in {}", STAGE.lock().unwrap());
                std::process::exit(1);
            }
        }
    });
    let mut failures = 0;
    for name in &files {
        let original = std::fs::read(name).expect("reading the file");
        let began = Instant::now();
        let mut case = from;
        while case < from.saturating_add(cases) && began.elapsed().as_secs() < seconds {
            // Left on the line when the process is ended (memory, time).
            eprint!("\r{name} case {case} ");
            CASE_STARTED.store(start.elapsed().as_millis() as u64 + 1, SeqCst);
            let result = panic::catch_unwind(|| {
                stage("breaking the file");
                if let Some(data) = broken(&original, case) {
                    read(data, name);
                }
            });
            CASE_STARTED.store(0, SeqCst);
            if result.is_err() {
                failures += 1;
                println!("\nFAIL {name} case {case} in {}: {}", STAGE.lock().unwrap(), PANIC.lock().unwrap());
            }
            case += 1;
        }
        eprintln!();
        println!("{name}: {} cases", case - from);
        let _ = std::io::stdout().flush();
    }
    println!("{failures} failures");
    std::process::exit(i32::from(failures > 0));
}
