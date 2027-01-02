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
    VsyncInit,
    VsyncSchedule,
    VsyncData,
    EmptyString,
    NewSurface,
    NewBufferQueue,
    Layers,
    RandomBytes,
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
    ActivityState,
    Cursor,
    TextInput,
    SoftKeyboard,
    ClipboardRead,
    ClipboardWrite,
    NoConfigurations,
    LinearPath,
    FloatOne,
    FindLoaded,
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
    // Diganti linker: seret-pindah teks dimatikan.
    ("Landroid/widget/Editor", "startDragAndDrop:()V", Nothing),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeIsSameSurfaceControl:(JJ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeSetHasMipMap:(JZ)V",
        Nothing
    ),
    ("Landroid/graphics/Bitmap", "nativeHasMipMap:(J)Z", Nothing),
    (
        "Landroid/app/ActivityThread",
        "nPurgePendingResources:()V",
        Nothing
    ),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeDestroy:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/NinePatch",
        "nativeFinalize:(J)V",
        Nothing
    ),
    // shortcut: tanpa daerah transparan, jadi latarnya selalu digambar ulang.
    (
        "Landroid/graphics/NinePatch",
        "nativeGetTransparentRegion:(JJLandroid/graphics/Rect;)J",
        Nothing
    ),
    (
        "Ljdk/internal/misc/Unsafe",
        "unpark:(Ljava/lang/Object;)V",
        Nothing
    ),
    ("Landroid/graphics/Path", "nSetFillType:(JI)V", Nothing),
    ("Landroid/graphics/Path", "nGetFillType:(J)I", Nothing),
    // shortcut: kotaknya dibiarkan kosong; ukur sungguhan kalau ada yang memakainya.
    (
        "Landroid/graphics/Paint",
        "nGetCharArrayBounds:(J[CIIILandroid/graphics/Rect;)V",
        Nothing
    ),
    ("Landroid/util/StatsLog", "writeImpl:([BII)V", Nothing),
    (
        "Landroid/graphics/RuntimeShader",
        "nativeUpdateShader:(JLjava/lang/String;J)V",
        Nothing
    ),
    (
        "Landroid/graphics/RuntimeShader",
        "nativeUpdateUniforms:(JLjava/lang/String;FFFFI)V",
        Nothing
    ),
    (
        "Landroid/graphics/RuntimeShader",
        "nativeUpdateUniforms:(JLjava/lang/String;[FZ)V",
        Nothing
    ),
    (
        "Landroid/graphics/RuntimeShader",
        "nativeGetFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/graphics/RuntimeShader",
        "nativeCreateBuilder:(Ljava/lang/String;)J",
        One
    ),
    (
        "Landroid/graphics/Shader",
        "nativeGetFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/graphics/BitmapShader",
        "nativeCreate:(JJIIIZZJ)J",
        One
    ),
    ("Landroid/graphics/Canvas", "nIsOpaque:(J)Z", Nothing),
    // Posisi window diurus broker, jadi info window untuk input dispatcher dibuang.
    (
        "Landroid/view/InputWindowHandle",
        "nativeDispose:()V",
        Nothing
    ),
    (
        "Landroid/view/InputApplicationHandle",
        "nativeDispose:()V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetInputWindowInfo:(JJLandroid/view/InputWindowHandle;)V",
        Nothing
    ),
    ("Landroid/view/Surface", "nativeIsValid:(J)Z", One),
    ("Landroid/view/Surface", "nativeRelease:(J)V", Nothing),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetFrameRateCategory:(JJIZ)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetFrameRate:(JJFII)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeClearTransaction:(J)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeMergeTransaction:(JJ)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSanitize:(JII)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeAddTransactionCompletedListener:(JLjava/util/function/Consumer;)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetFrameRateSelectionStrategy:(JJI)V",
        Nothing
    ),
    (
        "Landroid/graphics/Region",
        "nativeSetRect:(JIIII)Z",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetFlags:(JJII)V",
        Nothing
    ),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeGetSurface:(JZ)Landroid/view/Surface;",
        NewSurface
    ),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeSetTransactionHangCallback:(JLandroid/graphics/BLASTBufferQueue$TransactionHangCallback;)V",
        Nothing
    ),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeSetApplyToken:(JLandroid/os/IBinder;)V",
        Nothing
    ),
    (
        "Landroid/graphics/BLASTBufferQueue",
        "nativeCreate:(Ljava/lang/String;Z)J",
        NewBufferQueue
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeApplyTransaction:(JZZ)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetWindowCrop:(JJIIII)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nIsDrawingEnabledForProcess:()Z",
        One
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeSetTransformHint:(JI)V",
        Nothing
    ),
    (
        "Llibcore/util/NativeAllocationRegistry",
        "applyFreeFunction:(JJ)V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeCopyFromSurfaceControl:(J)J",
        One
    ),
    ("Landroid/view/SurfaceControl", "nativeGetLayerId:(J)I", One),
    (
        "Landroid/view/SurfaceControl",
        "nativeGetName:(J)Ljava/lang/String;",
        EmptyString
    ),
    ("Landroid/view/SurfaceControl", "nativeGetHandle:(J)J", One),
    (
        "Landroid/view/SurfaceControl",
        "nativeCreate:(Landroid/view/SurfaceSession;Ljava/lang/String;IIIIJLandroid/os/Parcel;)J",
        One
    ),
    (
        "Landroid/animation/PropertyValuesHolder",
        "nCallFloatMethod:(Ljava/lang/Object;JF)V",
        Nothing
    ),
    (
        "Landroid/animation/PropertyValuesHolder",
        "nGetFloatMethod:(Ljava/lang/Class;Ljava/lang/String;)J",
        One
    ),
    (
        "Landroid/graphics/RenderNode",
        "nGetTransformMatrix:(JJ)V",
        Nothing
    ),
    (
        "Landroid/view/DisplayEventReceiver",
        "nativeGetLatestVsyncEventData:(J)Landroid/view/DisplayEventReceiver$VsyncEventData;",
        VsyncData
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "preInitBufferAllocator:()V",
        Nothing
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeCreateTransaction:()J",
        One
    ),
    (
        "Landroid/view/SurfaceControl",
        "nativeGetNativeTransactionFinalizer:()J",
        Nothing
    ),
    ("Landroid/graphics/Region", "nativeConstructor:()J", One),
    (
        "Landroid/view/SurfaceControl",
        "nativeGetNativeSurfaceControlFinalizer:()J",
        Nothing
    ),
    ("Landroid/graphics/text/LineBreaker", "nInit:(IIZ[IZ)J", One),
    (
        "Landroid/graphics/text/LineBreaker",
        "nGetReleaseFunc:()J",
        Nothing
    ),
    (
        "Landroid/graphics/text/LineBreaker",
        "nGetReleaseResultFunc:()J",
        Nothing
    ),
    (
        "Landroid/graphics/text/LineBreaker",
        "nGetLineFlag:(JI)I",
        Nothing
    ),
    (
        "Landroid/graphics/text/MeasuredText",
        "nGetReleaseFunc:()J",
        Nothing
    ),
    (
        "Landroid/graphics/text/MeasuredText$Builder",
        "nFreeBuilder:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/text/MeasuredText",
        "nGetMemoryUsage:(J)I",
        Nothing
    ),
    (
        "Landroid/graphics/ImageDecoder",
        "nGetColorSpace:(J)Landroid/graphics/ColorSpace;",
        Nothing
    ),
    ("Landroid/graphics/Bitmap", "nativeHasAlpha:(J)Z", One),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetRtAnimationsEnabled:(Z)V",
        Nothing
    ),
    // shortcut: belum ada sumber vsync, jadi animasi tidak pernah maju; window (P2-09) mengirimnya.
    (
        "Landroid/view/DisplayEventReceiver",
        "nativeGetDisplayEventReceiverFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/view/DisplayEventReceiver",
        "nativeInit:(Ljava/lang/ref/WeakReference;Ljava/lang/ref/WeakReference;Landroid/os/MessageQueue;IJ)J",
        VsyncInit
    ),
    (
        "Landroid/view/DisplayEventReceiver",
        "nativeScheduleVsync:(J)V",
        VsyncSchedule
    ),
    (
        "Landroid/graphics/ColorFilter",
        "nativeGetFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/graphics/Canvas",
        "nIsHighContrastText:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nGetStartHyphenEdit:(J)I",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nGetEndHyphenEdit:(J)I", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetStartHyphenEdit:(JI)V",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetEndHyphenEdit:(JI)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nGetWordSpacing:(J)F", Nothing),
    ("Landroid/graphics/Paint", "nGetLetterSpacing:(J)F", Nothing),
    ("Landroid/graphics/Paint", "nHasShadowLayer:(J)Z", Nothing),
    (
        "Landroid/graphics/Bitmap",
        "nativeSetGainmap:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeIsPremultiplied:(J)Z",
        One
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeIsImmutable:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeSetHasAlpha:(JZZ)V",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeGetAllocationByteCount:(J)I",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeGetNativeNoop:()J",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeGetSourceId:(J)J",
        Nothing
    ),
    (
        "Landroid/graphics/Bitmap",
        "nativeGetNativeFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/graphics/Canvas",
        "nGetNativeFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/content/res/AssetManager",
        "nativeGetResourceConfigurations:(J)[Landroid/content/res/Configuration;",
        NoConfigurations
    ),
    (
        "Landroid/graphics/Matrix$ExtraNatives",
        "nGetNativeFinalizer:()J",
        Nothing
    ),
    ("Landroid/util/PathParser", "nFinalize:(J)V", Nothing),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nGetFullPathProperties:(J[BI)Z",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nGetGroupProperties:(J[FI)Z",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nGetRootAlpha:(J)F",
        FloatOne
    ),
    (
        "Ldalvik/system/VMRuntime",
        "registerNativeFree:(J)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "registerNativeAllocation:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetName:(JLjava/lang/String;)V",
        Nothing
    ),
    (
        "Lcom/android/internal/util/VirtualRefBasePtr",
        "nIncStrong:(J)V",
        Nothing
    ),
    (
        "Lcom/android/internal/util/VirtualRefBasePtr",
        "nDecStrong:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nAddChild:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nUpdateFullPathFillGradient:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nUpdateFullPathStrokeGradient:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nUpdateFullPathProperties:(JFIFIFFFFFIII)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nUpdateGroupProperties:(JFFFFFFF)V",
        Nothing
    ),
    ("Landroid/graphics/Path", "nGetFinalizer:()J", Nothing),
    ("Landroid/graphics/Path", "nApproximate:(JF)[F", LinearPath),
    (
        "Landroid/graphics/Paint",
        "nGetNativeFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/util/EventLog",
        "writeEvent:(I[Ljava/lang/Object;)I",
        Nothing
    ),
    ("Landroid/util/EventLog", "writeEvent:(II)I", Nothing),
    ("Landroid/util/EventLog", "writeEvent:(IJ)I", Nothing),
    ("Landroid/util/EventLog", "writeEvent:(IF)I", Nothing),
    (
        "Landroid/util/EventLog",
        "writeEvent:(ILjava/lang/String;)I",
        Nothing
    ),
    (
        "Landroid/os/GraphicsEnvironment",
        "hintActivityLaunch:()V",
        Nothing
    ),
    (
        "Lcom/android/internal/os/ApplicationSharedMemory",
        "nativeGetCurrentAnimatorScale:(J)F",
        FloatOne
    ),
    (
        "Landroid/tracing/perfetto/DataSource",
        "nativeRegisterDataSource:(JIZZZ)V",
        Nothing
    ),
    (
        "Landroid/tracing/perfetto/DataSource",
        "nativeCreate:(Landroid/tracing/perfetto/DataSource;Ljava/lang/String;)J",
        One
    ),
    (
        "Landroid/tracing/perfetto/DataSource",
        "nativeGetFinalizer:()J",
        Nothing
    ),
    (
        "Landroid/tracing/perfetto/DataSource",
        "nativePerfettoDsTraceIterateBegin:(J)Z",
        Nothing
    ),
    (
        "Landroid/tracing/perfetto/Producer",
        "nativePerfettoProducerInit:(II)V",
        Nothing
    ),
    (
        "Landroid/graphics/HardwareRenderer",
        "nSetDisplayDensityDpi:(I)V",
        Nothing
    ),
    (
        "Ldalvik/system/VMRuntime",
        "updateProcessState:(I)V",
        Nothing
    ),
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
    // Properti yang ditulis view. shortcut: yang di luar `nodes.rs` tidak disimpan (P2-08).
    (
        "Landroid/graphics/RenderNode",
        "nAddAnimator:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nClearStretch:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nDiscardDisplayList:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nEndAllAnimators:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nForceEndAnimators:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nOffsetLeftAndRight:(JI)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nOffsetTopAndBottom:(JI)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nRequestPositionUpdates:(JLjava/lang/ref/WeakReference;)V",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nResetPivot:(J)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nSetAllowForceDark:(JZ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetAmbientShadowColor:(JI)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetAnimationMatrix:(JJ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetBackdropRenderEffect:(JJ)Z",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nSetBottom:(JI)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nSetCameraDistance:(JF)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetClipBounds:(JIIII)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetClipBoundsEmpty:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetHasOverlappingRendering:(JZ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetIsTextureView:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetLayerPaint:(JJ)Z",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nSetLeft:(JI)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nSetLeftTopRightBottom:(JIIII)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetOutlineEmpty:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetOutlineNone:(J)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetOutlinePath:(JJF)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetOutlineRoundRect:(JIIIIFF)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetProjectBackwards:(JZ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetProjectionReceiver:(JZ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetRenderEffect:(JJ)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetRevealClip:(JZFFF)Z",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nSetRight:(JI)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nSetSpotShadowColor:(JI)Z",
        Nothing
    ),
    (
        "Landroid/graphics/RenderNode",
        "nSetStaticMatrix:(JJ)Z",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nSetTop:(JI)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nSetUsageHint:(JI)V",
        Nothing
    ),
    ("Landroid/graphics/RenderNode", "nStretch:(JFFFF)Z", Nothing),
    (
        "Landroid/graphics/RenderNode",
        "nGetNativeFinalizer:()J",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetColor:(JJJ)V", Nothing),
    ("Landroid/graphics/Paint", "nSetDither:(JZ)V", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetElegantTextHeight:(JI)V",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetEndHyphenEdit:(JI)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetFakeBoldText:(JZ)V", Nothing),
    ("Landroid/graphics/Paint", "nSetFilterBitmap:(JZ)V", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetFontFeatureSettings:(JLjava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetFontVariationOverride:(JJ)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetHinting:(JI)V", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetLetterSpacing:(JF)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetLinearText:(JZ)V", Nothing),
    ("Landroid/graphics/Paint", "nSetMaskFilter:(JJ)J", Nothing),
    ("Landroid/graphics/Paint", "nSetPathEffect:(JJ)J", Nothing),
    ("Landroid/graphics/Paint", "nSetShader:(JJ)J", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetShadowLayer:(JFFFJJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetStartHyphenEdit:(JI)V",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetStrikeThruText:(JZ)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetStrokeCap:(JI)V", Nothing),
    ("Landroid/graphics/Paint", "nSetStrokeJoin:(JI)V", Nothing),
    ("Landroid/graphics/Paint", "nSetStrokeMiter:(JF)V", Nothing),
    ("Landroid/graphics/Paint", "nSetStrokeWidth:(JF)V", Nothing),
    ("Landroid/graphics/Paint", "nSetStyle:(JI)V", Nothing),
    ("Landroid/graphics/Paint", "nSetSubpixelText:(JZ)V", Nothing),
    ("Landroid/graphics/Paint", "nSetTextAlign:(JI)V", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetTextLocales:(JLjava/lang/String;)I",
        Nothing
    ),
    (
        "Landroid/graphics/Paint",
        "nSetTextLocalesByMinikinLocaleListId:(JI)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetTextScaleX:(JF)V", Nothing),
    ("Landroid/graphics/Paint", "nSetTextSkewX:(JF)V", Nothing),
    ("Landroid/graphics/Paint", "nSetTypeface:(JJ)V", Nothing),
    (
        "Landroid/graphics/Paint",
        "nSetUnderlineText:(JZ)V",
        Nothing
    ),
    ("Landroid/graphics/Paint", "nSetWordSpacing:(JF)V", Nothing),
    ("Landroid/graphics/Paint", "nSetXfermode:(JI)V", Nothing),
    ("Landroid/graphics/Paint", "nSetXfermode:(JJ)V", Nothing),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetAllowCaching:(JZ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetAntiAlias:(JZ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetFillAlpha:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetFillColor:(JI)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetName:(JLjava/lang/String;)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetPathData:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetPathString:(JLjava/lang/String;I)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetPivotX:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetPivotY:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetRendererViewportSize:(JFF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetRootAlpha:(JF)Z",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetRotation:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetScaleX:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetScaleY:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetStrokeAlpha:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetStrokeColor:(JI)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetStrokeWidth:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetTranslateX:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetTranslateY:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetTrimPathEnd:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetTrimPathOffset:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nSetTrimPathStart:(JF)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateClipPath:()J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateClipPath:(J)J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateFullPath:()J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateFullPath:(J)J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateGroup:()J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateGroup:(J)J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateTree:(J)J",
        One
    ),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nCreateTreeFromCopy:(JJ)J",
        One
    ),
    ("Landroid/util/PathParser", "nSetPathData:(JJ)V", Nothing),
    ("Landroid/util/PathParser", "nCreateEmptyPathData:()J", One),
    ("Landroid/util/PathParser", "nCreatePathData:(J)J", One),
    (
        "Landroid/util/PathParser",
        "nCreatePathDataFromString:(Ljava/lang/String;I)J",
        One
    ),
    ("Lorata/Input", "cursor:(I)V", Cursor),
    ("Lorata/Input", "layers:([II)V", Layers),
    // shortcut: ikon animasi tidak bergerak; sama seperti `VectorDrawable`, belum digambar.
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreateAnimatorSet:()J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nSetVectorDrawableTarget:(JJ)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nAddAnimator:(JJJJJII)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nSetPropertyHolderData:(J[FI)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nSetPropertyHolderData:(J[II)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nStart:(JLandroid/graphics/drawable/AnimatedVectorDrawable$VectorDrawableAnimatorRT;I)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nReverse:(JLandroid/graphics/drawable/AnimatedVectorDrawable$VectorDrawableAnimatorRT;I)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreateGroupPropertyHolder:(JIFF)J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreatePathDataPropertyHolder:(JJJ)J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreatePathColorPropertyHolder:(JIII)J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreatePathPropertyHolder:(JIFF)J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nCreateRootAlphaPropertyHolder:(JFF)J",
        One
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nEnd:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/drawable/AnimatedVectorDrawable",
        "nReset:(J)V",
        Nothing
    ),
    // shortcut: skala huruf belum dipakai menggambar, jadi selalu satu.
    ("Landroid/graphics/Paint", "nGetTextScaleX:(J)F", FloatOne),
    (
        "Landroid/util/PathParser",
        "nCreatePathFromPathData:(JJ)V",
        Nothing
    ),
    (
        "Landroid/util/PathParser",
        "nInterpolatePathData:(JJJF)Z",
        One
    ),
    ("Landroid/util/PathParser", "nCanMorph:(JJ)Z", One),
    (
        "Landroid/graphics/Interpolator",
        "nativeConstructor:(II)J",
        One
    ),
    (
        "Landroid/graphics/Interpolator",
        "nativeDestructor:(J)V",
        Nothing
    ),
    (
        "Landroid/graphics/Interpolator",
        "nativeReset:(JII)V",
        Nothing
    ),
    (
        "Landroid/graphics/Interpolator",
        "nativeSetKeyFrame:(JII[F[F)V",
        Nothing
    ),
    (
        "Landroid/graphics/Interpolator",
        "nativeSetRepeatMirror:(JFZ)V",
        Nothing
    ),
    (
        "Landroid/graphics/Interpolator",
        "nativeTimeToValues:(JI[F)I",
        Nothing
    ),
    ("Landroid/graphics/Region", "nativeSetRegion:(JJ)V", Nothing),
    ("Landroid/graphics/Region", "nativeDestructor:(J)V", Nothing),
    ("Landroid/graphics/Region", "nativeOp:(JIIIII)Z", One),
    (
        "Landroid/graphics/Region",
        "nativeOp:(JLandroid/graphics/Rect;JI)Z",
        One
    ),
    ("Landroid/graphics/Region", "nativeOp:(JJJI)Z", One),
    ("Landroid/graphics/Region", "nativeSetPath:(JJJ)Z", One),
    (
        "Landroid/graphics/Region",
        "nativeGetBounds:(JLandroid/graphics/Rect;)Z",
        Nothing
    ),
    ("Landroid/graphics/Region", "nativeEquals:(JJ)Z", Nothing),
    (
        "Landroid/graphics/drawable/VectorDrawable",
        "nDraw:(JJJLandroid/graphics/Rect;ZZ)I",
        Nothing
    ),
    ("Landroid/graphics/Region", "isEmpty:()Z", One),
    ("Landroid/graphics/Region", "isRect:()Z", Nothing),
    ("Landroid/graphics/Region", "isComplex:()Z", Nothing),
    ("Landroid/graphics/Region", "contains:(II)Z", Nothing),
    // Cukup untuk `SecureRandom` milik Conscrypt; TLS belum ada.
    (
        "Lcom/android/org/conscrypt/NativeCrypto",
        "get_cipher_names:(Ljava/lang/String;)[Ljava/lang/String;",
        EmptyStrings
    ),
    (
        "Lcom/android/org/conscrypt/NativeCrypto",
        "RAND_bytes:([B)V",
        RandomBytes
    ),
    (
        "Lcom/android/org/conscrypt/NativeCrypto",
        "EVP_has_aes_hardware:()I",
        Nothing
    ),
    ("Lorata/Input", "textInput:(ZIII)V", TextInput),
    ("Lorata/Input", "softKeyboard:(Z)V", SoftKeyboard),
    (
        "Lorata/ActivityManager",
        "report:(Ljava/lang/String;I)V",
        ActivityState
    ),
    (
        "Lorata/Services",
        "readClipboard:()Ljava/lang/String;",
        ClipboardRead
    ),
    (
        "Lorata/Services",
        "writeClipboard:(Ljava/lang/String;)J",
        ClipboardWrite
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
        FindLoaded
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
pub(super) fn uptime() -> Duration {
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
            // `Path.approximate`: tripel (pecahan, x, y). shortcut: geometri `Path` belum
            // disimpan, jadi selalu garis lurus (0,0)-(1,1); kurva animasi menyusul (P2-08).
            Framework::LinearPath => {
                let class = self.boot_class("[F")?;
                let array = self.new_array(class, 6)?;
                for (index, value) in (0..).zip([0.0_f32, 0.0, 0.0, 1.0, 1.0, 1.0]) {
                    let slot = self.vm().element(array, index);
                    let (offset, ty) = self.check(slot)?;
                    self.vm()
                        .write_raw(array, offset, ty, value.to_bits().into());
                }
                Ok((array.0.into(), array))
            }
            Framework::ActivityState => {
                use orata_ipc::ActivityState as State;
                let component = String::from_utf16_lossy(&self.units(object(0))?);
                let state = match arguments[1].0 {
                    0 => State::Resumed,
                    1 => State::Paused,
                    2 => State::Stopped,
                    _ => State::Destroyed,
                };
                if let Some(listener) = &self.vm().machine.activity {
                    listener(&component, state);
                }
                Ok((0, ObjRef::NULL))
            }
            Framework::Cursor | Framework::TextInput | Framework::SoftKeyboard => {
                use orata_ipc::AppRequest;
                let int = |at: usize| word(at) as i32;
                let request = match native {
                    Framework::Cursor => AppRequest::Cursor { kind: word(0) },
                    Framework::SoftKeyboard => AppRequest::SoftKeyboard { show: word(0) != 0 },
                    _ => AppRequest::TextInput {
                        ime: word(0) != 0,
                        x: int(1),
                        y: int(2),
                        height: int(3),
                    },
                };
                if let Some(host) = &self.vm().machine.host {
                    host(request);
                }
                number(0)
            }
            // `<nomor urut>` atau `<nomor urut>:<teks>`, null kalau ditolak.
            Framework::ClipboardRead => {
                let found = match &self.vm().machine.clipboard {
                    Some(host) => host(crate::ClipboardCall::Read).ok(),
                    None => Some((0, None)),
                };
                let Some((sequence, text)) = found else {
                    return Ok((0, ObjRef::NULL));
                };
                let joined = match text {
                    Some(text) => format!("{sequence}:{text}"),
                    None => sequence.to_string(),
                };
                self.string_result(&joined.encode_utf16().collect::<Vec<_>>())
            }
            // Nomor urut sesudah ditulis, atau -1 kalau ditolak.
            Framework::ClipboardWrite => {
                let text = match object(0) {
                    text if text.is_null() => None,
                    text => Some(String::from_utf16_lossy(&self.units(text)?)),
                };
                let written = match &self.vm().machine.clipboard {
                    Some(host) => host(crate::ClipboardCall::Write(text))
                        .map_or(-1, |(sequence, _)| i64::from(sequence)),
                    None => 0,
                };
                number(written as u64)
            }
            // Daftar ukuran layar yang punya resource sendiri, hanya untuk dilaporkan ke
            // system server. shortcut: kosong, sampai ukuran window bisa berubah (P2-09).
            Framework::NoConfigurations => {
                let class = self.boot_class("[Landroid/content/res/Configuration;")?;
                let array = self.new_array(class, 0)?;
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
            // Kelas aplikasi tidak lewat `DexFile`: loader `ClassLoader` mana pun menemukannya
            // di sini. Boot loader tidak, supaya ia bertanya lewat jalurnya sendiri.
            Framework::FindLoaded => {
                let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
                if object(0).is_null() {
                    return number(0);
                }
                let units = self.units(object(1))?;
                let name = String::from_utf16_lossy(&units).replace('.', "/");
                let loader = self.vm().linker.newest_loader();
                match self.vm().linker.load_class(loader, &format!("L{name};")) {
                    Ok(class) => {
                        let prepared = self.vm().prepare(class);
                        let found = self.check(prepared)?;
                        Ok((found.0.into(), found))
                    }
                    Err(_) => number(0),
                }
            }
            Framework::FloatOne => number(1.0_f32.to_bits().into()),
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
            Framework::VsyncInit => number(self.vsync_init(object(0), object(2))?),
            // Linimasa frame dibiarkan nol: tidak ada tenggat dari compositor.
            Framework::VsyncData => {
                let class =
                    self.boot_class("Landroid/view/DisplayEventReceiver$VsyncEventData;")?;
                let object = self.construct_class(class, "()V", &[])?;
                Ok((object.0.into(), object))
            }
            // Surface yang sah, tanpa buffer native.
            Framework::NewSurface => {
                let class = self.boot_class("Landroid/view/Surface;")?;
                let object = self.construct_class(class, "()V", &[])?;
                let field = self.boot_field("Landroid/view/Surface;", "mNativeObject", "J")?;
                // `nativeGetSurface(antrean)`: `Surface` membawa nomor antreannya.
                self.vm().write_raw(object, field, b'J', u64::from(word(0)));
                Ok((object.0.into(), object))
            }
            Framework::EmptyString => self.string_result(&[]),
            #[cfg(windows)]
            Framework::NewBufferQueue => {
                let graphics = &mut self.vm().machine.graphics;
                graphics.queues += 1;
                number(graphics.queues.into())
            }
            Framework::RandomBytes => {
                let length = self.vm().array_length_of(object(0));
                let mut bytes = vec![0; length as usize];
                if !random(&mut bytes) {
                    return self.verify_error("sumber acak OS gagal");
                }
                for (index, byte) in (0..).zip(bytes) {
                    let slot = self.vm().element(object(0), index);
                    let (at, ty) = self.check(slot)?;
                    self.vm().write_raw(object(0), at, ty, u64::from(byte));
                }
                number(0)
            }
            #[cfg(windows)]
            Framework::Layers => {
                self.present_layers(object(0), word(1) as usize)?;
                number(0)
            }
            // Grafis hanya ada di Windows; tempat lain cuma membangun untuk fuzzing.
            #[cfg(not(windows))]
            Framework::NewBufferQueue | Framework::Layers => number(0),
            Framework::VsyncSchedule => {
                self.vsync_schedule(u64::from(word(0)) | u64::from(word(1)) << 32);
                number(0)
            }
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
            // Sebelum `timeout`: `nativePollOnce(0)` juga mengambil event pipa.
            if self.pipe_deliver(handle)? {
                if let Some(queue) = self.queue(handle) {
                    queue.polling = false;
                }
                return Ok(());
            }
            let Some(queue) = self.queue(handle) else {
                return Ok(());
            };
            let expired = deadline.is_some_and(|deadline| Instant::now() >= deadline);
            if std::mem::take(&mut queue.woken) || expired {
                queue.polling = false;
                return Ok(());
            }
            queue.polling = true;
            let until = match self.vsync_due(handle) {
                Some((at, due)) if due <= Instant::now() => {
                    if let Some(queue) = self.queue(handle) {
                        queue.polling = false;
                    }
                    return self.vsync_deliver(at);
                }
                Some((_, due)) => Some(deadline.map_or(due, |deadline| deadline.min(due))),
                None => deadline,
            };
            // shortcut: antrean utama diperiksa 60 kali per detik selama ada window, karena
            // pengirim mouse tidak bisa membangunkan VM.
            let until = if self.takes_input(handle) {
                if self.input_deliver()? {
                    if let Some(queue) = self.queue(handle) {
                        queue.polling = false;
                    }
                    return Ok(());
                }
                let next = Instant::now() + Duration::from_millis(16);
                Some(until.map_or(next, |until| until.min(next)))
            } else {
                until
            };
            self.block(until)?;
        }
    }
}

/// Byte acak kriptografis dari OS.
#[cfg(windows)]
fn random(bytes: &mut [u8]) -> bool {
    orata_sandbox::random(bytes).is_ok()
}

#[cfg(not(windows))]
fn random(bytes: &mut [u8]) -> bool {
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| std::io::Read::read_exact(&mut file, bytes))
        .is_ok()
}
