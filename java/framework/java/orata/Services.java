package orata;

import android.os.Binder;
import android.os.IBinder;
import android.os.IInterface;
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
        {"input", "android.hardware.input.IInputManager"},
    };

    private static final Set<String> missing = new HashSet<>();

    private Services() {}

    /** Mengisi cache {@code ServiceManager}. Hanya boleh sekali per proses. */
    public static void install() throws ReflectiveOperationException {
        Map<String, IBinder> cache = new HashMap<>();
        for (String[] service : SERVICES) {
            cache.put(service[0], stub(Class.forName(service[1])));
        }
        Class.forName("android.os.ServiceManager")
                .getMethod("initServiceCache", Map.class)
                .invoke(null, cache);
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
    private static Object call(Class<?> type, Method method, Object[] arguments)
            throws Exception {
        switch (type.getSimpleName() + "." + method.getName()) {
            case "IActivityManager.attachApplication":
                ActivityManager.attachApplication(arguments[0]);
                return null;
            case "IActivityManager.finishAttachApplication":
                if (ActivityManager.bound != null) {
                    ActivityManager.bound.run();
                }
                return null;
            default:
                throw missing(type, method);
        }
    }

    private static UnsupportedOperationException missing(Class<?> type, Method method) {
        String name = type.getName() + "." + method.getName();
        synchronized (missing) {
            if (missing.add(name)) {
                System.err.println("orata-vm: method service belum ada: " + name);
            }
        }
        return new UnsupportedOperationException("method service belum ada: " + name);
    }
}
