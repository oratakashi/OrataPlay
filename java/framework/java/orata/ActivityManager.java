package orata;

import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.ApplicationInfo;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.XmlResourceParser;
import android.graphics.Rect;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.LocaleList;
import android.util.DisplayMetrics;
import android.util.Xml;
import java.io.File;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import org.xmlpull.v1.XmlPullParser;

/** Bagian {@code IActivityManager} yang menjalankan aplikasi (P2-07). */
final class ActivityManager {
    /** APK aplikasi, seperti yang dilihat proses aplikasi. */
    private static final String APK = "/data/app/base.apk";

    private static final String ITEMS = "android.app.servertransaction.";

    /** Aplikasi proses ini, sesudah manifestnya dibaca. */
    static ApplicationInfo application;

    /** Activity yang dijalankan sesudah bind, atau null. */
    private static ActivityInfo launcher;

    /** {@code IApplicationThread} proses ini. */
    private static Object applicationThread;

    /** Token activity yang berjalan, dan konfigurasi yang terakhir diterimanya. */
    private static IBinder activity;

    private static Configuration current;

    private ActivityManager() {}

    /** Meneruskan state activity ke broker. Urutannya sama dengan {@code ActivityState}. */
    private static native void report(String component, int state);

    /** Laporan dari {@code IActivityClientController}. */
    static void activityState(String method) {
        String[] methods = {
            "activityResumed", "activityPaused", "activityStopped", "activityDestroyed"
        };
        int state = Arrays.asList(methods).indexOf(method);
        if (state >= 0 && launcher != null) {
            String name = launcher.name.startsWith(launcher.packageName + ".")
                    ? launcher.name.substring(launcher.packageName.length())
                    : launcher.name;
            report(launcher.packageName + "/" + name, state);
        }
    }

    /** {@code attachApplication}: balas dengan {@code IApplicationThread.bindApplication}. */
    static void attachApplication(Object thread) throws Exception {
        ApplicationInfo info = applicationInfo();
        applicationThread = thread;
        for (Method method : Class.forName("android.app.IApplicationThread").getMethods()) {
            if (!method.getName().equals("bindApplication")) {
                continue;
            }
            Class<?>[] types = method.getParameterTypes();
            Object[] arguments = new Object[types.length];
            boolean disabledSet = false;
            for (int i = 0; i < types.length; i++) {
                // `long[]` pertama adalah compat change yang dimatikan.
                if (types[i] == long[].class && !disabledSet) {
                    arguments[i] = disabledChanges(info.targetSdkVersion);
                    disabledSet = true;
                } else {
                    arguments[i] = argument(types[i], info);
                }
            }
            arguments[0] = info.processName;
            method.invoke(thread, arguments);
            return;
        }
        throw new NoSuchMethodException("IApplicationThread.bindApplication");
    }

    /**
     * {@code finishAttachApplication}: {@code Application} sudah jadi, jadi activity dijalankan
     * dan dibawa sampai resume, lewat transaksi yang dipakai system server.
     */
    static void finishAttachApplication() throws Exception {
        if (launcher == null) {
            return;
        }
        IBinder token = new Binder();
        activity = token;
        current = configuration();
        schedule(
                launchItem(Class.forName(ITEMS + "LaunchActivityItem"), token),
                resumeItem(token));
    }

    /**
     * Seperti system server sesudah layar berubah: konfigurasi proses, lalu activity
     * dihancurkan dan dibuat ulang dengan state tersimpan, kecuali manifestnya menangani
     * perubahan itu sendiri.
     */
    static void configurationChanged() throws ReflectiveOperationException {
        if (activity == null) {
            return;
        }
        Configuration next = configuration();
        int changes = current.diff(next);
        if (changes == 0) {
            return;
        }
        current = next;
        Object process = Class.forName(ITEMS + "ConfigurationChangeItem")
                .getConstructor(Configuration.class, int.class)
                .newInstance(next, 0);
        Class<?> windowType = Class.forName("android.window.ActivityWindowInfo");
        Object window = windowType.getConstructor().newInstance();
        Object change;
        boolean relaunch = (changes & ~launcher.configChanges) != 0;
        if (!relaunch) {
            change = Class.forName(ITEMS + "ActivityConfigurationChangeItem")
                    .getConstructor(IBinder.class, Configuration.class, windowType, int.class)
                    .newInstance(activity, next, window, 0);
        } else {
            Class<?> mergedType = Class.forName("android.util.MergedConfiguration");
            Object merged = mergedType
                    .getConstructor(Configuration.class, Configuration.class)
                    .newInstance(next, new Configuration());
            change = Class.forName(ITEMS + "ActivityRelaunchItem")
                    .getConstructor(IBinder.class, List.class, List.class, int.class, mergedType,
                            boolean.class, windowType, int.class)
                    .newInstance(activity, null, null, changes, merged, false, window, 0);
        }
        if (relaunch) {
            schedule(process, change, resumeItem(activity));
        } else {
            schedule(process, change);
        }
    }

    private static Object resumeItem(IBinder token) throws ReflectiveOperationException {
        return Class.forName(ITEMS + "ResumeActivityItem")
                .getConstructor(IBinder.class, boolean.class, boolean.class)
                .newInstance(token, false, false);
    }

    private static void schedule(Object... steps) throws ReflectiveOperationException {
        Class<?> threadType = Class.forName("android.app.IApplicationThread");
        Class<?> transactionType = Class.forName(ITEMS + "ClientTransaction");
        Object transaction =
                transactionType.getConstructor(threadType).newInstance(applicationThread);
        Method add = transactionType.getMethod(
                "addTransactionItem", Class.forName(ITEMS + "ClientTransactionItem"));
        for (Object step : steps) {
            add.invoke(transaction, step);
        }
        threadType.getMethod("scheduleTransaction", transactionType)
                .invoke(applicationThread, transaction);
    }

    /** {@code LaunchActivityItem} lewat konstruktor terlengkapnya, diisi menurut tipe. */
    private static Object launchItem(Class<?> type, IBinder token) throws Exception {
        Constructor<?> widest = null;
        for (Constructor<?> candidate : type.getConstructors()) {
            if (widest == null
                    || candidate.getParameterTypes().length > widest.getParameterTypes().length) {
                widest = candidate;
            }
        }
        Class<?>[] types = widest.getParameterTypes();
        Object[] arguments = new Object[types.length];
        for (int i = 0; i < types.length; i++) {
            if (types[i] == IBinder.class) {
                arguments[i] = new Binder();
            } else if (types[i] == Intent.class) {
                arguments[i] = new Intent(Intent.ACTION_MAIN)
                        .addCategory(Intent.CATEGORY_LAUNCHER)
                        .setClassName(launcher.packageName, launcher.name);
            } else if (types[i] == ActivityInfo.class) {
                arguments[i] = launcher;
            } else if (types[i].getSimpleName().equals("ActivityWindowInfo")) {
                arguments[i] = types[i].getConstructor().newInstance();
            } else {
                arguments[i] = argument(types[i], application);
            }
        }
        arguments[0] = token;
        return widest.newInstance(arguments);
    }

    /**
     * Compat change yang tidak berlaku untuk {@code targetSdk}, dari {@code compatconfig} di
     * image. Tanpa ini semuanya dianggap aktif, termasuk yang dimatikan.
     *
     * <p>shortcut: override per aplikasi belum ada.
     */
    private static long[] disabledChanges(int targetSdk) throws Exception {
        List<File> folders = new ArrayList<>();
        folders.add(new File("/system/etc/compatconfig"));
        folders.add(new File("/system_ext/etc/compatconfig"));
        File[] modules = new File("/apex").listFiles();
        for (File module : modules == null ? new File[0] : modules) {
            folders.add(new File(module, "etc/compatconfig"));
        }
        List<Long> found = new ArrayList<>();
        XmlPullParser parser = Xml.newPullParser();
        for (File folder : folders) {
            File[] files = folder.listFiles();
            for (File file : files == null ? new File[0] : files) {
                try (InputStream input = new FileInputStream(file)) {
                    parser.setInput(input, null);
                    for (int event = parser.next();
                            event != XmlPullParser.END_DOCUMENT;
                            event = parser.next()) {
                        if (event == XmlPullParser.START_TAG
                                && parser.getName().equals("compat-change")
                                && !enabled(parser, targetSdk)) {
                            found.add(Long.parseLong(parser.getAttributeValue(null, "id")));
                        }
                    }
                }
            }
        }
        long[] ids = new long[found.size()];
        for (int i = 0; i < ids.length; i++) {
            ids[i] = found.get(i);
        }
        // `CompatChanges` mencarinya dengan binary search.
        Arrays.sort(ids);
        return ids;
    }

    private static boolean enabled(XmlPullParser parser, int targetSdk) {
        String since = parser.getAttributeValue(null, "enableSinceTargetSdk");
        String after = parser.getAttributeValue(null, "enableAfterTargetSdk");
        return !"true".equals(parser.getAttributeValue(null, "disabled"))
                && (since == null || targetSdk >= Integer.parseInt(since))
                && (after == null || targetSdk > Integer.parseInt(after));
    }

    /** Konfigurasi perangkat: satu layar seukuran window. */
    static Configuration configuration() throws ReflectiveOperationException {
        Configuration configuration = new Configuration();
        configuration.setToDefaults();
        configuration.setLocales(new LocaleList(Locale.getDefault()));
        // shortcut: skala 100%. Ukuran dan kepadatan layar datang dari window (P2-09).
        configuration.densityDpi = DisplayMetrics.DENSITY_DEFAULT;
        int width = DisplayManager.width;
        int height = DisplayManager.height;
        configuration.screenWidthDp = width;
        configuration.screenHeightDp = height;
        configuration.smallestScreenWidthDp = Math.min(width, height);
        configuration.orientation = width > height
                ? Configuration.ORIENTATION_LANDSCAPE
                : Configuration.ORIENTATION_PORTRAIT;
        // `ViewRootImpl` mengukur window dari batas ini.
        Object window = Configuration.class.getField("windowConfiguration").get(configuration);
        Rect bounds = new Rect(0, 0, width, height);
        for (String name : new String[] {"setBounds", "setAppBounds", "setMaxBounds"}) {
            window.getClass().getMethod(name, Rect.class).invoke(window, bounds);
        }
        return configuration;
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
            return configuration();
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
                info.className = className(parser, info.packageName);
                info.theme = theme(parser);
            } else if (parser.getName().equals("activity") && launcher == null) {
                // shortcut: activity pertama dianggap yang dibuka; intent filter dibaca
                // package manager (P3-02).
                launcher = new ActivityInfo();
                launcher.name = className(parser, info.packageName);
                launcher.theme = theme(parser);
                launcher.configChanges = parser.getAttributeIntValue(
                        "http://schemas.android.com/apk/res/android", "configChanges", 0);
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
        if (launcher != null) {
            launcher.packageName = info.packageName;
            launcher.processName = info.processName;
            launcher.applicationInfo = info;
        }
        return info;
    }

    /** {@code android:theme}, atau 0. */
    private static int theme(XmlResourceParser parser) {
        return parser.getAttributeResourceValue(
                "http://schemas.android.com/apk/res/android", "theme", 0);
    }

    /** {@code android:name}; titik di depan berarti di dalam paket aplikasi. */
    private static String className(XmlResourceParser parser, String packageName) {
        String name = parser.getAttributeValue(
                "http://schemas.android.com/apk/res/android", "name");
        return name != null && name.startsWith(".") ? packageName + name : name;
    }
}
