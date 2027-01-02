package orata;

import android.os.Looper;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;

/** Titik masuk proses aplikasi: pasang service, lalu jalankan {@code ActivityThread}. */
public final class AppMain {
    private AppMain() {}

    /**
     * Langkah yang sama dengan {@code ActivityThread.main}, tanpa bagian yang hanya berlaku
     * di perangkat: {@code TrustedCertificateStore} memuat library TLS native, yang baru ada
     * di Fase 3.
     */
    public static void main(String[] args) throws Exception {
        Services.install();
        Class<?> type = Class.forName("android.app.ActivityThread");
        call(Class.forName("android.os.Environment"), "initForCurrentUser");
        call(type, "initializeMainlineModules");
        Looper.prepareMainLooper();
        Constructor<?> constructor = type.getDeclaredConstructor();
        constructor.setAccessible(true);
        Method attach = type.getDeclaredMethod("attach", boolean.class, long.class);
        attach.setAccessible(true);
        attach.invoke(constructor.newInstance(), false, 0L);
        try {
            Looper.loop();
        } catch (Throwable error) {
            // Seperti `RuntimeInit`: exception tak tertangkap mengakhiri proses, bukan hanya
            // thread utamanya.
            error.printStackTrace();
            System.exit(1);
        }
    }

    private static void call(Class<?> type, String name) throws Exception {
        Method method = type.getDeclaredMethod(name);
        method.setAccessible(true);
        method.invoke(null);
    }
}
