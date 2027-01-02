//! Menjalankan `main` di atas boot classpath yang diberikan. Dipakai `orata-vm run` dan
//! `orata-runtime`.

use std::io::Write;
use std::path::{Path, PathBuf};

use orata_apk::zip::Archive;
use orata_dex::DexContainer;
use orata_ipc::ActivityState;

use crate::region::Mapped;
use crate::{HeapConfig, Linker, RunError, Value, Vm, VmError};

/// Dipanggil dengan nama component dan state barunya.
pub type ActivityListener = Box<dyn Fn(&str, ActivityState) + Send>;

/// Meneruskan permintaan yang menyangkut window (kursor, IME, keyboard layar) ke broker.
pub type HostRequests = Box<dyn Fn(orata_ipc::AppRequest) + Send>;

/// Menampilkan satu frame RGBA: lebar, tinggi, dan pikselnya.
pub type Presenter = Box<dyn FnMut(u32, u32, &[u8]) -> Result<(), String> + Send>;

/// Satu permintaan ke clipboard host.
pub enum ClipboardCall {
    Read,
    /// `None` berarti mengosongkan.
    Write(Option<String>),
}

/// Dijawab dengan nomor urut clipboard dan, untuk `Read`, teksnya. `Err` berarti ditolak.
pub type Clipboard = Box<dyn Fn(ClipboardCall) -> Result<(u32, Option<String>), String> + Send>;

pub struct Options {
    pub heap: usize,
    pub trace: bool,
    pub gc_stress: bool,
    /// DEX boot classpath, berurutan. Folder berarti semua `.dex` di dalamnya, urut nama.
    pub boot: Vec<PathBuf>,
    /// Folder data aplikasi.
    pub data: Option<PathBuf>,
    pub system: Option<PathBuf>,
    pub apk: Option<PathBuf>,
    pub activity: Option<ActivityListener>,
    pub host: Option<HostRequests>,
    /// Clipboard host; tanpa ini clipboard hanya di dalam aplikasi.
    pub clipboard: Option<Clipboard>,
    /// Tujuan gambar window; tanpa ini tidak ada yang digambar.
    pub present: Option<Presenter>,
    /// Input di window; diteruskan sesudah frame pertama.
    pub input: Option<std::sync::mpsc::Receiver<orata_ipc::Input>>,
}

/// Kelas pengganti framework, dari `java/framework`.
const FRAMEWORK: &[u8] = include_bytes!("../../../java/framework/framework.dex");

/// `Ok` berisi exit code program. `path` `None` berarti `class` ada di boot classpath.
pub fn run(path: Option<&Path>, class: &str, options: Options) -> Result<i32, String> {
    let data = path
        .map(std::fs::read)
        .transpose()
        .map_err(|error| error.to_string())?;
    let parse = |data| DexContainer::parse(data).map_err(|error| error.to_string());
    let boot_data = boot_files(&options.boot)?
        .iter()
        .map(|path| Mapped::open(path).map_err(|error| format!("{}: {error}", path.display())))
        .collect::<Result<Vec<_>, _>>()?;
    let mut boot = boot_data
        .iter()
        .map(|data| parse(&data[..]))
        .collect::<Result<Vec<_>, _>>()?;
    // Dipakai bersama resource sistem. Di depan, karena definisi pertama yang berlaku.
    if options.system.is_some() {
        boot.insert(0, parse(FRAMEWORK)?);
    }
    let code = match &options.apk {
        Some(file) => apk_dex(file)?,
        None => Vec::new(),
    };
    let mut app = Vec::new();
    for data in data.iter().chain(&code) {
        app.push(parse(data)?);
    }
    let mut linker = Linker::new(&boot).map_err(|error| error.to_string())?;
    let loader = linker
        .add_loader(Linker::BOOT, &app)
        .map_err(|error| error.to_string())?;
    let config = HeapConfig {
        limit: options.heap,
        stress: options.gc_stress,
    };
    let mut vm = Vm::new(linker, config).map_err(|error| error.to_string())?;
    vm.set_trace(options.trace);
    if let Some(folder) = &options.data {
        vm.set_data_dir(folder.clone());
    }
    if let Some(file) = &options.apk {
        vm.set_apk(file.clone());
    }
    if let Some(folder) = &options.system {
        vm.set_system_dir(folder.clone());
    }
    if let Some(listener) = options.activity {
        vm.set_activity_listener(listener);
    }
    if let Some(host) = options.host {
        vm.set_host_requests(host);
    }
    if let Some(clipboard) = options.clipboard {
        vm.set_clipboard(clipboard);
    }
    if let Some(presenter) = options.present {
        vm.set_presenter(presenter);
    }
    if let Some(input) = options.input {
        vm.set_input(input);
    }

    let descriptor = format!("L{};", class.replace('.', "/"));
    let main = vm
        .linker_mut()
        .load_class(loader, &descriptor)
        .map_err(|error| error.to_string())?;
    let outcome = vm.scope(|vm| {
        let strings = vm
            .linker_mut()
            .load_class(Linker::BOOT, "[Ljava/lang/String;")?;
        let arguments = vm.new_array(strings, 0)?;
        let arguments = [Value::Reference(arguments)];
        Ok::<_, VmError>(vm.run(main, "main", "([Ljava/lang/String;)V", &arguments))
    });
    let _ = std::io::stdout().flush();
    match outcome.map_err(|error| error.to_string())? {
        Ok(_) => Ok(0),
        Err(RunError::Exit(status)) => Ok(status),
        Err(error @ RunError::Uncaught(_)) => {
            eprintln!("{error}");
            Ok(1)
        }
        Err(error) => Err(error.to_string()),
    }
}

/// `classes.dex`, `classes2.dex`, dan seterusnya dari APK aplikasi.
fn apk_dex(file: &Path) -> Result<Vec<Vec<u8>>, String> {
    // Lebih besar dari DEX mana pun yang wajar (SEC-08).
    const LIMIT: usize = 256 << 20;
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", file.display());
    let opened = std::fs::File::open(file).map_err(|error| failed(&error))?;
    let mut archive = Archive::new(opened).map_err(|error| failed(&error))?;
    let mut found = Vec::new();
    for index in 1.. {
        let name = match index {
            1 => "classes.dex".to_owned(),
            index => format!("classes{index}.dex"),
        };
        if !archive.names().any(|known| known == name) {
            break;
        }
        found.push(archive.read(&name, LIMIT).map_err(|error| failed(&error))?);
    }
    Ok(found)
}

fn boot_files(given: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in given {
        if !path.is_dir() {
            files.push(path.clone());
            continue;
        }
        let failed = |error| format!("{}: {error}", path.display());
        let mut inside = Vec::new();
        for entry in std::fs::read_dir(path).map_err(failed)? {
            let file = entry.map_err(failed)?.path();
            if file.extension().is_some_and(|extension| extension == "dex") {
                inside.push(file);
            }
        }
        inside.sort();
        files.extend(inside);
    }
    if files.is_empty() {
        return Err("butuh core library: --boot <dex|folder> atau ORATA_BOOT".to_owned());
    }
    Ok(files)
}
