//! Native framework Android: `MessageQueue`, `SystemClock`, `Log`, dan `Trace` (P2-05).

use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum Framework {
    QueueInit,
    QueueDestroy,
    QueuePoll,
    QueueWake,
    QueueIsPolling,
    UptimeMillis,
    UptimeNanos,
    CurrentTimeMicro,
    Loggable,
    LogPayload,
    Log,
    ThreadId,
    ProcessId,
    Uid,
    Nothing,
    One,
    UnpaddedArray,
    AddressOf,
    EmptyStrings,
    NoClasses,
    SdkFeatures,
    NewInstance,
}

macro_rules! natives {
    ($(($class:literal, $name:literal, $native:ident)),* $(,)?) => {
        &[$((concat!($class, ";.", $name), Framework::$native)),*]
    };
}

pub(super) const NATIVES: &[(&str, Framework)] = natives![
    (
        "Llibcore/io/Linux",
        "setxattr:(Ljava/lang/String;Ljava/lang/String;[BI)V",
        Nothing
    ),
    ("Ldalvik/system/VMRuntime", "clampGrowthLimit:()V", Nothing),
    ("Ldalvik/system/VMRuntime", "clearGrowthLimit:()V", Nothing),
    // Null berarti berhasil. shortcut: library tidak benar-benar dimuat; native yang belum
    // ada tetap gagal saat dipanggil, dengan namanya (Fase 5).
    (
        "Ljava/lang/Runtime",
        "nativeLoad:(Ljava/lang/String;Ljava/lang/ClassLoader;Ljava/lang/Class;)Ljava/lang/String;",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "isDebuggable:()Z",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "setLayerPaths:(Ljava/lang/ClassLoader;Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "setDebugLayers:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "setDebugLayersGLES:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "setDriverPathAndSphalLibraries:(Ljava/lang/String;Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "nativeSetAngleInfo:(Ljava/lang/String;ZLjava/lang/String;[Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "nativeGetPersistGraphicsEgl:()Ljava/lang/String;",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "setGpuStats:(Ljava/lang/String;Ljava/lang/String;JJLjava/lang/String;I)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "setupPersistentGraphicsCache:(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Llibcore/io/Linux",
        "chown:(Ljava/lang/String;II)V",
        Nothing
    ),
    (
        "Llibcore/io/Linux",
        "lchown:(Ljava/lang/String;II)V",
        Nothing
    ),
    ("Llibcore/io/Linux", "chmod:(Ljava/lang/String;I)V", Nothing),
    (
        "Llibcore/io/Linux",
        "setenv:(Ljava/lang/String;Ljava/lang/String;Z)V",
        Nothing
    ),
    ("Landroid/os/Binder", "getCallingPid:()I", ProcessId),
    ("Landroid/os/Binder", "getCallingUid:()I", Uid),
    (
        "Lcom/android/internal/os/ClassLoaderFactory",
        "createClassloaderNamespace:(Ljava/lang/ClassLoader;ILjava/lang/String;Ljava/lang/String;ZLjava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        Nothing
    ),
    (
        "Landroid/content/res/AssetManager",
        "nativeSetOverlayConstraints:(JII)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetDebuggingEnabled:(Z)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetPackageName:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetContextForInit:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetIsSystemOrPersistent:()V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetHighContrastText:(Z)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetIsHighEndGfx:(Z)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "setDedupeHiddenApiWarnings:(Z)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "setNonSdkApiUsageConsumer:(Ljava/util/function/Consumer;)V",
        Nothing
    ),
    (
        "Landroid/os/Binder",
        "setThreadStrictModePolicy:(I)V",
        Nothing
    ),
    (
        "Landroid/os/Binder",
        "getThreadStrictModePolicy:()I",
        Nothing
    ),
    (
        "Landroid/app/PropertyInvalidatedCache",
        "nativeGetByteBlockHash:(J)I",
        Nothing
    ),
    (
        "Landroid/app/PropertyInvalidatedCache",
        "nativeGetByteBlock:(JI[B)I",
        Nothing
    ),
    (
        "Landroid/app/PropertyInvalidatedCache",
        "nativeGetNonce:(JI)J",
        Nothing
    ),
    (
        "Landroid/app/PropertyInvalidatedCache",
        "nativeGetMaxByte:(J)I",
        Nothing
    ),
    (
        "Landroid/app/PropertyInvalidatedCache",
        "nativeGetMaxNonce:(J)I",
        Nothing
    ),
    (
        "Landroid/graphics/ColorSpace$Rgb$Native",
        "nativeCreate:(FFFFFFF[F)J",
        One
    ),
    (
        "Landroid/graphics/ColorSpace$Rgb$Native",
        "nativeGetNativeFinalizer:()J",
        One
    ),
    ("Lsun/nio/ch/NativeThread", "current:()J", Nothing),
    ("Lsun/nio/ch/NativeThread", "init:()V", Nothing),
    (
        "Landroid/graphics/Typeface",
        "nativeWarmUpCache:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/Typeface",
        "nativeRegisterLocaleList:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Lcom/android/icu/util/LocaleNative",
        "setDefaultNative:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/Canvas",
        "nSetCompatibilityVersion:(I)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMDebug",
        "setCurrentProcessName:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "registerSensitiveThread:()V",
        Nothing
    ),
    ("Ldalvik/system/VMDebug", "setUserId:(I)V", Nothing),
    (
        "Ldalvik/system/VMDebug",
        "addApplication:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/os/Process",
        "setArgV0Native:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "setProcessPackageName:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "setProcessDataDirectory:(Ljava/lang/String;)V",
        Nothing
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeReadSystemFeaturesCache:(J)[I",
        SdkFeatures
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeMap:(IZ)J",
        One
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeUnmap:(J)V",
        Nothing
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeGetSystemNonceBlock:(J)J",
        Nothing
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeGetIsDeviceUpgrading:(J)I",
        Nothing
    ),
    (
        "Lcom/android/internal/os/DebugStore",
        "recordEventNative:(Ljava/lang/String;Ljava/util/List;)V",
        Nothing
    ),
    (
        "Lcom/android/internal/os/DebugStore",
        "beginEventNative:(Ljava/lang/String;Ljava/util/List;)J",
        Nothing
    ),
    (
        "Lcom/android/internal/os/DebugStore",
        "endEventNative:(JLjava/util/List;)V",
        Nothing
    ),
    (
        "Lorg/apache/harmony/dalvik/ddmc/DdmServer",
        "nativeSendChunk:(I[BII)V",
        Nothing
    ),
    ("Llibcore/io/Linux", "nativeGettid:()I", ThreadId),
    ("Llibcore/io/Linux", "nativeGetpid:()I", ProcessId),
    ("Landroid/os/Binder", "clearCallingIdentity:()J", Nothing),
    ("Landroid/os/Binder", "restoreCallingIdentity:(J)V", Nothing),
    ("Ldalvik/system/VMRuntime", "is64Bit:()Z", One),
    (
        "Ldalvik/system/VMRuntime",
        "newUnpaddedArray:(Ljava/lang/Class;I)Ljava/lang/Object;",
        UnpaddedArray
    ),
    (
        "Ldalvik/system/VMRuntime",
        "newNonMovableArray:(Ljava/lang/Class;I)Ljava/lang/Object;",
        UnpaddedArray
    ),
    (
        "Ldalvik/system/VMRuntime",
        "addressOf:(Ljava/lang/Object;)J",
        AddressOf
    ),
    (
        "Landroid/os/Process",
        "setThreadPriorityNative:(II)V",
        Nothing
    ),
    ("Landroid/os/Binder", "flushPendingCommands:()V", Nothing),
    (
        "Landroid/os/Binder",
        "isDirectlyHandlingTransactionNative:()Z",
        Nothing
    ),
    ("Landroid/os/Binder", "getNativeBBinderHolder:()J", One),
    ("Landroid/os/Binder", "getNativeFinalizer:()J", Nothing),
    (
        "Landroid/content/res/AssetManager",
        "nativeGetThemeFreeFunction:()J",
        One
    ),
    (
        "Ljava/lang/VMClassLoader",
        "getBootClassPathEntries:()[Ljava/lang/String;",
        EmptyStrings
    ),
    (
        "Ljava/lang/VMClassLoader",
        "findLoadedClass:(Ljava/lang/ClassLoader;Ljava/lang/String;)Ljava/lang/Class;",
        Nothing
    ),
    (
        "Ljava/lang/Class",
        "getDeclaredClasses:()[Ljava/lang/Class;",
        NoClasses
    ),
    (
        "Ljava/lang/Class",
        "newInstance:()Ljava/lang/Object;",
        NewInstance
    ),
    ("Landroid/os/MessageQueue", "nativeInit:()J", QueueInit),
    (
        "Landroid/os/MessageQueue",
        "nativeDestroy:(J)V",
        QueueDestroy
    ),
    (
        "Landroid/os/MessageQueue",
        "nativePollOnce:(JI)V",
        QueuePoll
    ),
    ("Landroid/os/MessageQueue", "nativeWake:(J)V", QueueWake),
    (
        "Landroid/os/MessageQueue",
        "nativeIsPolling:(J)Z",
        QueueIsPolling
    ),
    // `timeout` 0 memang tidak menunggu.
    (
        "Landroid/os/MessageQueue",
        "nativeSetSkipEpollWaitForZeroTimeout:(J)V",
        Nothing
    ),
    // shortcut: tidur yang berhenti saat perangkat tidur (`uptime`) dan yang tidak
    // (`elapsedRealtime`) memakai jam yang sama.
    ("Landroid/os/SystemClock", "uptimeMillis:()J", UptimeMillis),
    (
        "Landroid/os/SystemClock",
        "elapsedRealtime:()J",
        UptimeMillis
    ),
    ("Landroid/os/SystemClock", "uptimeNanos:()J", UptimeNanos),
    (
        "Landroid/os/SystemClock",
        "elapsedRealtimeNanos:()J",
        UptimeNanos
    ),
    (
        "Landroid/os/SystemClock",
        "currentTimeMicro:()J",
        CurrentTimeMicro
    ),
    (
        "Landroid/util/Log",
        "isLoggable:(Ljava/lang/String;I)Z",
        Loggable
    ),
    (
        "Landroid/util/Log",
        "logger_entry_max_payload_native:()I",
        LogPayload
    ),
    (
        "Landroid/util/Log",
        "println_native:(IILjava/lang/String;Ljava/lang/String;)I",
        Log
    ),
    // Tracing selalu mati.
    ("Landroid/os/Trace", "nativeIsTagEnabled:(J)Z", Nothing),
    (
        "Landroid/os/Trace",
        "nativeSetAppTracingAllowed:(Z)V",
        Nothing
    ),
    ("Landroid/os/Trace", "nativeSetTracingEnabled:(Z)V", Nothing),
    (
        "Landroid/os/Trace",
        "nativeTraceBegin:(JLjava/lang/String;)V",
        Nothing
    ),
    ("Landroid/os/Trace", "nativeTraceEnd:(J)V", Nothing),
    (
        "Landroid/os/Trace",
        "nativeTraceCounter:(JLjava/lang/String;J)V",
        Nothing
    ),
    (
        "Landroid/os/Trace",
        "nativeInstant:(JLjava/lang/String;)V",
        Nothing
    ),
];

/// `PackageManager.SDK_FEATURE_COUNT` di image. Framework menolak ukuran lain dengan
/// menyebut angka yang benar.
const SDK_FEATURE_COUNT: i32 = 191;

/// Antrean pesan native: hanya penanda bangun. Pesannya sendiri ada di Java.
#[derive(Default)]
pub(crate) struct Queue {
    woken: bool,
    polling: bool,
}

/// Jam monoton, mulai dari 1 detik supaya 0 tetap berarti "belum diisi".
fn uptime() -> Duration {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed() + Duration::from_secs(1)
}

impl Cx<'_, '_, '_, '_> {
    pub(super) fn framework_native(
        &mut self,
        native: Framework,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        // Handle `long` antrean, dihitung dari akhir karena sebagian native bukan static.
        let queue = |after: usize| {
            let at = arguments.len().saturating_sub(after + 2);
            (u64::from(word(at)) | u64::from(word(at + 1)) << 32) as usize
        };
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            Framework::Nothing => number(0),
            Framework::One => number(1),
            // Tidak ada resource di dalam jar boot classpath.
            Framework::EmptyStrings => self.string_array(&[]),
            // Semua fitur sistem "tidak ada": belum ada perangkat keras yang diumumkan.
            Framework::SdkFeatures => {
                let class = self.boot_class("[I")?;
                let array = self.new_array(class, SDK_FEATURE_COUNT)?;
                for index in 0..SDK_FEATURE_COUNT {
                    let slot = self.vm().element(array, index);
                    let (offset, ty) = self.check(slot)?;
                    self.vm()
                        .write_raw(array, offset, ty, u64::from(i32::MIN as u32));
                }
                Ok((array.0.into(), array))
            }
            // shortcut: kelas anggota butuh anotasi DEX, yang belum dibaca.
            Framework::NoClasses => {
                let class = self.boot_class("[Ljava/lang/Class;")?;
                let array = self.new_array(class, 0)?;
                Ok((array.0.into(), array))
            }
            // shortcut: akses constructor dan kelas abstrak tidak diperiksa.
            Framework::NewInstance => {
                let class = self.represented(object(0))?;
                let created = self.construct_class(class, "()V", &[])?;
                Ok((created.0.into(), created))
            }
            // `this`, kelas komponen, lalu panjang; panjangnya tidak dibulatkan.
            Framework::UnpaddedArray => {
                self.lang_native(super::lang::Lang::NewArray, &arguments[1..])
            }
            // Heap tidak memindahkan objek, jadi referensinya sekaligus alamatnya.
            Framework::AddressOf => number(arguments.get(1).map_or(0, |a| a.1.0.into())),
            Framework::ThreadId => number(self.tid.into()),
            // UID aplikasi, sama dengan `getuid`.
            Framework::Uid => number(10_000),
            Framework::ProcessId => number(std::process::id().into()),
            Framework::QueueInit => {
                let queues = &mut self.vm().machine.queues;
                queues.push(Queue::default());
                number(queues.len() as u64)
            }
            // shortcut: slot antrean yang dihancurkan tidak dipakai ulang.
            Framework::QueueDestroy => number(0),
            Framework::QueueWake => {
                if let Some(queue) = self.queue(queue(0)) {
                    queue.woken = true;
                    self.wake();
                }
                number(0)
            }
            Framework::QueueIsPolling => {
                let polling = self.queue(queue(0)).is_some_and(|queue| queue.polling);
                number(polling.into())
            }
            Framework::QueuePoll => {
                let handle = queue(1);
                let timeout = word(arguments.len().saturating_sub(1)) as i32;
                self.poll(handle, timeout)?;
                number(0)
            }
            Framework::UptimeMillis => number(uptime().as_millis() as u64),
            Framework::UptimeNanos => number(uptime().as_nanos() as u64),
            Framework::CurrentTimeMicro => {
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                number(now.map_or(0, |now| now.as_micros() as u64))
            }
            // Bawaan Android: `INFO` (4) ke atas.
            Framework::Loggable => number((word(1) as i32 >= 4).into()),
            Framework::LogPayload => number(4068),
            // Argumen: buffer, prioritas, tag, pesan.
            Framework::Log => {
                let mut text = |at: usize| match object(at) {
                    value if value.is_null() => Ok(String::new()),
                    value => self.units(value).map(|u| String::from_utf16_lossy(&u)),
                };
                let (tag, message) = (text(2)?, text(3)?);
                let level = b"??VDIWEF".get(word(1) as usize).copied().unwrap_or(b'?');
                eprintln!("{}/{tag}: {message}", char::from(level));
                number(message.len() as u64)
            }
        }
    }

    fn queue(&mut self, handle: usize) -> Option<&mut Queue> {
        let at = handle.checked_sub(1)?;
        self.vm().machine.queues.get_mut(at)
    }

    /// Menunggu `wake` atau `timeout` milidetik; negatif berarti tanpa batas. Lock VM dilepas
    /// selama menunggu, jadi antrean yang diam tidak memakai CPU.
    fn poll(&mut self, handle: usize, timeout: i32) -> Exec {
        let deadline = u64::try_from(timeout)
            .ok()
            .map(|millis| Instant::now() + Duration::from_millis(millis));
        loop {
            let Some(queue) = self.queue(handle) else {
                return Ok(());
            };
            let expired = deadline.is_some_and(|deadline| Instant::now() >= deadline);
            if std::mem::take(&mut queue.woken) || expired {
                queue.polling = false;
                return Ok(());
            }
            queue.polling = true;
            self.block(deadline)?;
        }
    }
}
