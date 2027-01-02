package orata;

import android.content.pm.ApplicationInfo;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.XmlResourceParser;
import android.os.Bundle;
import android.os.LocaleList;
import android.util.DisplayMetrics;
import java.io.FileDescriptor;
import java.lang.reflect.Method;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import org.xmlpull.v1.XmlPullParser;

/** Bagian {@code IActivityManager} yang menjalankan aplikasi (P2-07). */
final class ActivityManager {
    /** APK aplikasi, seperti yang dilihat proses aplikasi. */
    private static final String APK = "/data/app/base.apk";

    /** Dipanggil sesudah {@code Application.onCreate}. Dipakai program uji. */
    static Runnable bound;

    /** Aplikasi proses ini, sesudah manifestnya dibaca. */
    static ApplicationInfo application;

    private ActivityManager() {}

    /** {@code attachApplication}: balas dengan {@code IApplicationThread.bindApplication}. */
    static void attachApplication(Object thread) throws Exception {
        ApplicationInfo info = applicationInfo();
        for (Method method : Class.forName("android.app.IApplicationThread").getMethods()) {
            if (!method.getName().equals("bindApplication")) {
                continue;
            }
            Class<?>[] types = method.getParameterTypes();
            Object[] arguments = new Object[types.length];
            for (int i = 0; i < types.length; i++) {
                arguments[i] = argument(types[i], info);
            }
            arguments[0] = info.processName;
            method.invoke(thread, arguments);
            return;
        }
        throw new NoSuchMethodException("IApplicationThread.bindApplication");
    }

    /** Argumen {@code bindApplication} untuk aplikasi biasa: yang tidak diisi dibiarkan kosong. */
    private static Object argument(Class<?> type, ApplicationInfo info) throws Exception {
        if (type == boolean.class) {
            return false;
        }
        if (type == int.class) {
            return 0;
        }
        if (type == long.class) {
            return 0L;
        }
        if (type == long[].class) {
            return new long[0];
        }
        if (type == ApplicationInfo.class) {
            return info;
        }
        if (type == Configuration.class) {
            Configuration configuration = new Configuration();
            configuration.setToDefaults();
            configuration.setLocales(new LocaleList(Locale.getDefault()));
            // shortcut: skala 100%. Ukuran dan kepadatan layar datang dari window (P2-09).
            configuration.densityDpi = DisplayMetrics.DENSITY_DEFAULT;
            return configuration;
        }
        if (type == FileDescriptor.class) {
            // Isi `ApplicationSharedMemory` dijawab native VM, jadi tidak ada berkasnya.
            return new FileDescriptor();
        }
        if (type == Bundle.class) {
            return new Bundle();
        }
        if (type.getName().equals("android.content.res.CompatibilityInfo")) {
            return type.getField("DEFAULT_COMPATIBILITY_INFO").get(null);
        }
        if (type.getSimpleName().equals("ProviderInfoList")) {
            return type.getMethod("fromList", List.class).invoke(null, Collections.emptyList());
        }
        return null;
    }

    /**
     * Nama paket dan kelas {@code Application} dari manifest.
     *
     * <p>shortcut: dibaca di proses aplikasi. Setelah ada package manager di broker (P3-02),
     * datanya datang dari sana.
     */
    private static ApplicationInfo applicationInfo() throws Exception {
        AssetManager assets = AssetManager.class.getConstructor().newInstance();
        int cookie = (Integer) AssetManager.class
                .getMethod("addAssetPath", String.class)
                .invoke(assets, APK);
        XmlResourceParser parser = assets.openXmlResourceParser(cookie, "AndroidManifest.xml");
        ApplicationInfo info = new ApplicationInfo();
        for (int event = parser.next();
                event != XmlPullParser.END_DOCUMENT;
                event = parser.next()) {
            if (event != XmlPullParser.START_TAG) {
                continue;
            }
            if (parser.getName().equals("manifest")) {
                info.packageName = parser.getAttributeValue(null, "package");
            } else if (parser.getName().equals("application")) {
                String name = parser.getAttributeValue(
                        "http://schemas.android.com/apk/res/android", "name");
                if (name != null && name.startsWith(".")) {
                    name = info.packageName + name;
                }
                info.className = name;
            }
        }
        parser.close();
        info.processName = info.packageName;
        info.sourceDir = APK;
        info.publicSourceDir = APK;
        // shortcut: VM hanya memetakan satu folder data, bukan `/data/data/<paket>`.
        info.dataDir = "/data/data/app";
        // Satu proses satu pengguna, jadi penyimpanan terlindungnya folder yang sama.
        info.deviceProtectedDataDir = info.dataDir;
        ApplicationInfo.class.getField("credentialProtectedDataDir").set(info, info.dataDir);
        info.uid = android.os.Process.myUid();
        info.targetSdkVersion = 35;
        application = info;
        return info;
    }
}
