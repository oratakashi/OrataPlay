//! Proses aplikasi: AppContainer, job object, dan handle yang diwariskan.

use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    DuplicateHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::SECURITY_CAPABILITIES;
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_UILIMIT_READCLIPBOARD,
    JOB_OBJECT_UILIMIT_WRITECLIPBOARD, JOBOBJECT_BASIC_UI_RESTRICTIONS,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicUIRestrictions,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Memory::{SECTION_MAP_READ, SECTION_MAP_WRITE};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DETACHED_PROCESS, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, STARTUPINFOEXW,
    UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows_sys::Win32::System::WindowsProgramming::PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;

use crate::file::Access;
use crate::profile::Profile;
use crate::{check, invalid, wide};

/// Bit `PROCESS_CREATION_MITIGATION_POLICY_*_ALWAYS_ON` dari `WinBase.h`. Yang
/// melarang kode dinamis sengaja tidak ada, karena JIT membutuhkannya.
const MITIGATIONS: u64 = 1 << 8 // relokasi paksa
    | 1 << 12 // heap rusak mengakhiri proses
    | 1 << 16 // ASLR bottom-up
    | 1 << 20 // ASLR high entropy
    | 1 << 24 // handle tidak sah memicu exception
    | 1 << 32 // tanpa extension point
    | 1 << 52 // tanpa DLL dari jaringan
    | 1 << 56 // tanpa DLL berlabel integritas rendah
    | 1 << 60; // System32 didahulukan

/// Proses aplikasi beserta job-nya. Membuang nilai ini mematikan prosesnya, dan
/// matinya broker berdampak sama.
pub struct Child {
    process: OwnedHandle,
    job: OwnedHandle,
    id: u32,
}

impl Child {
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Kode keluar, atau `None` kalau proses masih jalan setelah `timeout`.
    pub fn wait(&self, timeout: Duration) -> io::Result<Option<u32>> {
        let millis = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: handle proses milik `self`.
        match unsafe { WaitForSingleObject(self.process.as_raw_handle(), millis) } {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => return Ok(None),
            _ => return Err(io::Error::last_os_error()),
        }
        let mut code = 0;
        // SAFETY: handle proses milik `self`, dan `code` tempat hasil yang sah.
        check(unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) })?;
        Ok(Some(code))
    }

    /// Menduplikasi `file` ke proses ini dengan hak `access` saja. Hasilnya nilai
    /// handle di proses itu, yang dibuka di sana dengan [`from_value`].
    pub fn give(&self, file: &File, access: Access) -> io::Result<u64> {
        self.duplicate(file.as_raw_handle(), access.mask())
    }

    fn duplicate(&self, handle: HANDLE, access: u32) -> io::Result<u64> {
        let mut theirs = null_mut();
        // SAFETY: tidak ada argumen.
        let ours = unsafe { GetCurrentProcess() };
        // SAFETY: semua handle sah selama panggilan, dan `theirs` tempat hasil.
        check(unsafe {
            DuplicateHandle(
                ours,
                handle,
                self.process.as_raw_handle(),
                &mut theirs,
                access,
                0,
                0,
            )
        })?;
        Ok(theirs as usize as u64)
    }

    /// Menduplikasi `section` ke proses ini dengan hak memetakan baca dan tulis saja.
    pub fn give_section(&self, section: BorrowedHandle<'_>) -> io::Result<u64> {
        self.duplicate(
            section.as_raw_handle(),
            SECTION_MAP_READ | SECTION_MAP_WRITE,
        )
    }

    pub fn kill(&self) -> io::Result<()> {
        // SAFETY: handle job milik `self`.
        check(unsafe { TerminateJobObject(self.job.as_raw_handle(), 1) })
    }
}

/// Menjalankan `exe` di AppContainer milik `profile`, tanpa kapabilitas.
///
/// Anak hanya mewarisi `handles`, dengan nilai yang sama seperti di sini, jadi
/// nilainya bisa dikirim lewat `args`. Semuanya ditutup di sisi ini. Argumen
/// tidak boleh kosong atau memuat spasi dan tanda kutip.
pub fn spawn(
    profile: &Profile,
    exe: &Path,
    args: &[&str],
    handles: Vec<OwnedHandle>,
) -> io::Result<Child> {
    let exe_name = wide(exe)?;
    let folder = wide(exe.parent().ok_or_else(|| invalid("exe tanpa folder"))?)?;
    let mut command = format!("\"{}\"", exe.display());
    for arg in args {
        if arg.is_empty() || arg.contains(|c: char| c.is_whitespace() || c == '"') {
            return Err(invalid("argumen kosong, berspasi, atau berkutip"));
        }
        command.push(' ');
        command.push_str(arg);
    }
    let mut command = wide(command)?;
    let environment = environment()?;

    let job = new_job()?;
    let jobs: [HANDLE; 1] = [job.as_raw_handle()];
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: profile.sid(),
        Capabilities: null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    let child_policy = PROCESS_CREATION_CHILD_PROCESS_RESTRICTED;
    let list: Vec<HANDLE> = handles
        .iter()
        .map(|handle| handle.as_raw_handle())
        .collect();

    let mut attributes = Attributes::new(5)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, &MITIGATIONS)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &child_policy)?;
    if !list.is_empty() {
        attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, list.as_slice())?;
    }

    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.lpAttributeList = attributes.list();
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    // shortcut: selama `CreateProcessW`, handle ini juga bisa terwarisi proses yang
    // dibuat thread lain tanpa daftar handle. Broker harus membuat proses lewat sini.
    for &handle in &list {
        // SAFETY: handle milik `handles`.
        check(unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) })?;
    }
    // SAFETY: semua teks diakhiri nol, `command` boleh diubah Windows, dan
    // attribute list beserta nilainya hidup sampai setelah panggilan.
    check(unsafe {
        CreateProcessW(
            exe_name.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            i32::from(!list.is_empty()),
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | DETACHED_PROCESS,
            environment.as_ptr().cast(),
            folder.as_ptr(),
            &startup.StartupInfo,
            &mut process,
        )
    })?;
    drop(handles);
    // SAFETY: handle thread baru milik kita dan tidak dipakai.
    drop(unsafe { OwnedHandle::from_raw_handle(process.hThread) });
    Ok(Child {
        // SAFETY: handle proses baru milik kita.
        process: unsafe { OwnedHandle::from_raw_handle(process.hProcess) },
        job,
        id: process.dwProcessId,
    })
}

/// Membuka handle yang diwariskan [`spawn`], dari argumen berisi nilai desimalnya.
///
/// # Safety
///
/// `arg` harus nilai handle yang diwariskan ke proses ini dan belum dipakai nilai
/// lain, karena hasilnya menutup handle itu saat dibuang.
pub unsafe fn from_arg(arg: &str) -> io::Result<OwnedHandle> {
    let value = arg
        .parse()
        .map_err(|_| invalid("nilai handle bukan angka"))?;
    // SAFETY: syaratnya diteruskan ke pemanggil.
    unsafe { from_value(value) }
}

/// Seperti [`from_arg`], untuk nilai yang diterima lewat IPC.
///
/// # Safety
///
/// Sama seperti [`from_arg`].
pub unsafe fn from_value(value: u64) -> io::Result<OwnedHandle> {
    let value = usize::try_from(value).unwrap_or(usize::MAX);
    if value == 0 || value == usize::MAX {
        return Err(invalid("nilai handle tidak sah"));
    }
    // SAFETY: pemanggil menjamin handle ini sah dan menjadi miliknya.
    Ok(unsafe { OwnedHandle::from_raw_handle(value as RawHandle) })
}

/// Lingkungan induk tidak diteruskan, karena bisa memuat rahasia pengguna.
fn environment() -> io::Result<Vec<u16>> {
    let mut block = Vec::new();
    // Harus urut menurut nama. Windows mengganti `LOCALAPPDATA`, `TEMP`, dan `TMP`
    // dengan folder milik profil. Tanpa `LOCALAPPDATA`, proses gagal dibuat.
    for name in ["LOCALAPPDATA", "SystemRoot", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(name) {
            let mut entry = std::ffi::OsString::from(name);
            entry.push("=");
            entry.push(value);
            block.extend(wide(entry)?);
        }
    }
    block.push(0);
    Ok(block)
}

fn new_job() -> io::Result<OwnedHandle> {
    // SAFETY: tanpa nama dan atribut keamanan, jadi tidak bisa diwarisi.
    let job = unsafe { CreateJobObjectW(null(), null()) };
    if job.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: handle baru milik kita.
    let job = unsafe { OwnedHandle::from_raw_handle(job) };
    // SAFETY: struktur C yang sah kalau semua byte-nya nol.
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    // SAFETY: jenis informasi cocok dengan struktur dan ukurannya.
    check(unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )
    })?;
    // AppContainer saja tidak menutup clipboard: tanpa ini aplikasi membacanya sendiri,
    // melewati pemeriksaan fokus di broker.
    let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: JOB_OBJECT_UILIMIT_READCLIPBOARD | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
    };
    // SAFETY: jenis informasi cocok dengan struktur dan ukurannya.
    check(unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectBasicUIRestrictions,
            (&raw const ui).cast(),
            size_of_val(&ui) as u32,
        )
    })?;
    Ok(job)
}

/// `PROC_THREAD_ATTRIBUTE_LIST` beserta memorinya.
struct Attributes<'a> {
    buffer: Vec<u64>,
    /// Windows menyimpan pointer ke nilai, jadi nilainya harus hidup selama list.
    values: std::marker::PhantomData<&'a ()>,
}

impl<'a> Attributes<'a> {
    fn new(count: u32) -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: list null hanya meminta ukuran; kegagalannya memang diharapkan.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        let mut buffer = vec![0u64; size.div_ceil(8)];
        // SAFETY: `buffer` selaras dan paling sedikit sebesar `size`.
        check(unsafe {
            InitializeProcThreadAttributeList(buffer.as_mut_ptr().cast(), count, 0, &mut size)
        })?;
        Ok(Self {
            buffer,
            values: std::marker::PhantomData,
        })
    }

    fn list(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.buffer.as_mut_ptr().cast()
    }

    fn set<T: ?Sized>(&mut self, attribute: u32, value: &'a T) -> io::Result<()> {
        // SAFETY: list sudah diinisialisasi, dan `value` hidup selama `'a`.
        check(unsafe {
            UpdateProcThreadAttribute(
                self.list(),
                0,
                attribute as usize,
                std::ptr::from_ref(value).cast::<c_void>(),
                size_of_val(value),
                null_mut(),
                null(),
            )
        })
    }
}

impl Drop for Attributes<'_> {
    fn drop(&mut self) {
        // SAFETY: list sudah diinisialisasi di `new`.
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}
