package orata;

import android.content.ClipData;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.ColorSpace;
import android.os.Binder;
import android.os.IBinder;
import android.os.IInterface;
import android.view.Display;
import android.view.inputmethod.EditorInfo;
import android.view.InputDevice;
import android.view.KeyCharacterMap;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;

/**
 * Service sistem di dalam proses aplikasi (P2-07). Tiap interface AIDL diwakili satu
 * {@link Proxy}, yang ditemukan framework lewat {@code queryLocalInterface}, jadi tidak ada
 * transaksi Binder.
 *
 * <p>Method yang belum ada dicatat dengan nama lengkapnya dan melempar exception. Nilai
 * palsu tidak dikembalikan.
 */
public final class Services {
    /** Nama di {@code ServiceManager}, lalu interface AIDL-nya. */
    private static final String[][] SERVICES = {
        {"activity", "android.app.IActivityManager"},
        {"activity_task", "android.app.IActivityTaskManager"},
        {"package", "android.content.pm.IPackageManager"},
        {"window", "android.view.IWindowManager"},
        {"display", "android.hardware.display.IDisplayManager"},
        {"user", "android.os.IUserManager"},
        {"input", "android.hardware.input.IInputManager"},
        {"input_method", "com.android.internal.view.IInputMethodManager"},
        {"audio", "android.media.IAudioService"},
        {"content", "android.content.IContentService"},
        {"clipboard", "android.content.IClipboard"},
        {"notification", "android.app.INotificationManager"},
    };

    private static final Set<String> missing = new HashSet<>();

    /** shortcut: clipboard hanya di dalam aplikasi; belum tersambung ke clipboard Windows. */
    private static ClipData clip;

    private Services() {}

    /** Mengisi cache {@code ServiceManager}. Hanya boleh sekali per proses. */
    public static void install() throws ReflectiveOperationException {
        Map<String, IBinder> cache = new HashMap<>();
        for (String[] service : SERVICES) {
            cache.put(service[0], stub(Class.forName(service[1])));
        }
        Class<?> manager = Class.forName("android.os.ServiceManager");
        manager.getMethod("initServiceCache", Map.class).invoke(null, cache);
        // Nama di luar cache ditanyakan ke `IServiceManager`, yang juga proxy.
        Class<?> type = Class.forName("android.os.IServiceManager");
        Field field = manager.getDeclaredField("sServiceManager");
        field.setAccessible(true);
        field.set(null, stub(type).queryLocalInterface(type.getName()));
    }

    private static IBinder stub(Class<?> type) {
        final Binder binder = new Binder();
        InvocationHandler handler = new InvocationHandler() {
            @Override
            public Object invoke(Object proxy, Method method, Object[] arguments)
                    throws Exception {
                switch (method.getName()) {
                    case "asBinder":
                        return binder;
                    case "equals":
                        return proxy == arguments[0];
                    case "hashCode":
                        return System.identityHashCode(proxy);
                    case "toString":
                        return "orata:" + type.getName();
            default:
                        return call(type, method, arguments);
                }
            }
        };
        Object proxy = Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[] {type}, handler);
        // Descriptor AIDL sama dengan nama interface.
        binder.attachInterface((IInterface) proxy, type.getName());
        return binder;
    }

    /** Method yang sudah ada. Yang lain dicatat lalu melempar exception. */
    /**
     * Keyboard virtual untuk {@code KeyEvent}. Peta karakternya ada di VM ({@code
     * keyboard.rs}), jadi handle-nya tidak dipakai.
     */
    private static InputDevice keyboard() throws ReflectiveOperationException {
        Constructor<KeyCharacterMap> map =
                KeyCharacterMap.class.getDeclaredConstructor(long.class);
        map.setAccessible(true);
        // `InputDevice.Builder` tersembunyi dari stub kompilasi.
        Class<?> type = Class.forName("android.view.InputDevice$Builder");
        Object builder = type.getConstructor().newInstance();
        type.getMethod("setId", int.class).invoke(builder, KeyCharacterMap.VIRTUAL_KEYBOARD);
        type.getMethod("setName", String.class).invoke(builder, "Virtual");
        type.getMethod("setSources", int.class).invoke(builder, InputDevice.SOURCE_KEYBOARD);
        type.getMethod("setKeyCharacterMap", KeyCharacterMap.class)
                .invoke(builder, map.newInstance(0L));
        return (InputDevice) type.getMethod("build").invoke(builder);
    }

    private static Object call(Class<?> type, Method method, Object[] arguments)
            throws Exception {
        switch (type.getSimpleName() + "." + method.getName()) {
            case "IActivityManager.attachApplication":
                ActivityManager.attachApplication(arguments[0]);
                return null;
            case "IActivityManager.finishAttachApplication":
                ActivityManager.finishAttachApplication();
                return null;
            case "IDisplayManager.getPreferredWideGamutColorSpaceId":
                // Layar biasa: ruang warnanya sRGB.
                return ColorSpace.Named.SRGB.ordinal();
            case "IDisplayManager.getOverlaySupport":
                // Tidak ada overlay perangkat keras.
                return null;
            case "IDisplayManager.getDisplayInfo":
                return DisplayManager.info((Integer) arguments[0]);
            case "IDisplayManager.getDisplayIds":
                return new int[] {Display.DEFAULT_DISPLAY};
            case "IDisplayManager.registerCallback":
            case "IDisplayManager.registerCallbackWithEventMask":
                // Layar tidak pernah berubah, jadi pendengarnya tidak perlu disimpan.
                return null;
            case "IServiceManager.getService2":
            case "IServiceManager.checkService2":
                return absent((String) arguments[0]);
            case "IActivityManager.checkPermission":
            case "IActivityManager.checkPermissionForDevice":
                // Belum ada izin yang diberikan (P4-07).
                return PackageManager.PERMISSION_DENIED;
            case "IActivityManager.handleApplicationWtf":
                // Sudah tercatat di log; `false` berarti proses diteruskan.
                return false;
            case "IPackageManager.getPackagesForUid":
                return new String[] {ActivityManager.application.packageName};
            case "IPackageManager.getApplicationInfo":
                // Paket lain tidak terlihat: null menjadi `NameNotFoundException`.
                return ActivityManager.application.packageName.equals(arguments[0])
                        ? ActivityManager.application
                        : null;
            case "IPackageManager.hasSystemFeature":
                return false;
            case "IPackageManager.getPackageInfo":
                if (!ActivityManager.application.packageName.equals(arguments[0])) {
                    return null;
                }
                PackageInfo info = new PackageInfo();
                info.packageName = ActivityManager.application.packageName;
                info.applicationInfo = ActivityManager.application;
                return info;
            case "IPackageManager.getPropertyAsUser":
                return null;
            case "IPackageManager.getSdkSandboxPackageName":
                return null;
            case "IActivityManager.getContentProvider":
                return null;
            case "IUserManager.isUserUnlocked":
            case "IUserManager.isUserUnlockingOrUnlocked":
            case "IUserManager.isUserRunning":
                // Satu pengguna, yang selalu sudah membuka kunci.
                return true;
            case "IActivityTaskManager.getActivityClientController":
                Class<?> controller = Class.forName("android.app.IActivityClientController");
                return stub(controller).queryLocalInterface(controller.getName());
            case "IInputMethodManager.addClient":
                // Belum ada keyboard layar; keyboard fisik tidak butuh method ini.
                return null;
            case "IAudioService.areNavigationRepeatSoundEffectsEnabled":
            case "IAudioService.isHomeSoundEffectEnabled":
                return false;
            case "IAudioService.playSoundEffect":
            case "IAudioService.playSoundEffectVolume":
                // Belum ada audio (P4).
                return null;
            // Keyboard fisik saja: tidak ada keyboard layar yang bisa ditampilkan atau dilacak.
            // Tombol keyboard mengakhiri mode sentuh; keadaannya disimpan `ViewRootImpl` sendiri.
            case "IWindowManager.setInTouchMode":
                return null;
            case "IClipboard.setPrimaryClip":
                clip = (ClipData) arguments[0];
                return null;
            case "IClipboard.getPrimaryClip":
                return clip;
            case "IClipboard.getPrimaryClipDescription":
                return clip == null ? null : clip.getDescription();
            case "IClipboard.hasPrimaryClip":
                return clip != null;
            case "IClipboard.hasClipboardText":
                return clip != null && clip.getItemAt(0).getText() != null;
            case "IClipboard.addPrimaryClipChangedListener":
            case "IClipboard.removePrimaryClipChangedListener":
                return null;
            // Toast belum digambar.
            case "INotificationManager.enqueueTextToast":
            case "INotificationManager.enqueueToast":
                return false;
            case "INotificationManager.cancelToast":
                return null;
            case "IInputMethodManager.getImeTrackerService":
                return null;
            case "IInputMethodManager.showSoftInput":
            case "IInputMethodManager.hideSoftInput":
                Input.softKeyboard(method.getName().equals("showSoftInput"));
                return true;
            case "IInputMethodManager.startInputOrWindowGainedFocus":
                for (Object argument : arguments) {
                    if (argument instanceof EditorInfo) {
                        Input.editor((EditorInfo) argument);
                        return 0;
                    }
                }
                Input.editor(null);
                return 0;
            case "IInputManager.getVelocityTrackerStrategy":
                return null;
            case "IInputManager.registerInputDevicesChangedListener":
                return null;
            case "IInputManager.getInputDeviceIds":
                return new int[] {KeyCharacterMap.VIRTUAL_KEYBOARD};
            case "IInputManager.getInputDevice":
                return keyboard();
            case "IContentService.registerContentObserver":
                // Pengaturan belum pernah berubah.
                return null;
            case "IInputManager.setPointerIcon":
                Input.cursor((Integer) arguments[0].getClass().getMethod("getType")
                        .invoke(arguments[0]));
                return true;
            case "IWindowManager.openSession":
                Class<?> session = Class.forName("android.view.IWindowSession");
                return stub(session).queryLocalInterface(session.getName());
            case "IWindowManager.hasNavigationBar":
                return false;
            default:
                if (type.getSimpleName().equals("IWindowSession")) {
                    Object result = WindowSession.call(method, arguments);
                    // Method `void` yang lain diabaikan: tidak ada window manager di luar proses.
                    if (result != null || method.getReturnType() == void.class) {
                        return result;
                    }
                }
                // Laporan dari activity. State diteruskan ke broker; yang lain (judul
                // task, dan sebagainya) belum dipakai.
                if (type.getSimpleName().equals("IActivityClientController")) {
                    if (method.getName().equals("finishActivity")) {
                        return true;
                    }
                    if (method.getReturnType() == void.class) {
                        ActivityManager.activityState(method.getName());
                        return null;
                    }
                }
                throw missing(type, method);
        }
    }

    /** {@code Service} yang isinya null: service itu memang tidak ada. */
    private static Object absent(String name) throws ReflectiveOperationException {
        note("service belum ada: " + name);
        Class<?> found = Class.forName("android.os.ServiceWithMetadata");
        return Class.forName("android.os.Service")
                .getMethod("serviceWithMetadata", found)
                .invoke(null, found.getConstructor().newInstance());
    }

    /** Mencatat sekali saja. */
    private static void note(String text) {
        synchronized (missing) {
            if (missing.add(text)) {
                System.err.println("orata-vm: " + text);
            }
        }
    }

    private static UnsupportedOperationException missing(Class<?> type, Method method) {
        String name = type.getName() + "." + method.getName();
        note("method service belum ada: " + name);
        return new UnsupportedOperationException("method service belum ada: " + name);
    }
}
