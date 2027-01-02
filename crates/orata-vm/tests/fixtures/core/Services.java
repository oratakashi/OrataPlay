import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

/** Service sistem di proses aplikasi, lewat jalur yang dipakai framework (P2-07). */
public class Services {
    private static final String[][] SERVICES = {
        {"activity", "android.app.IActivityManager"},
        {"activity_task", "android.app.IActivityTaskManager"},
        {"package", "android.content.pm.IPackageManager"},
        {"window", "android.view.IWindowManager"},
        {"display", "android.hardware.display.IDisplayManager"},
        {"input", "android.hardware.input.IInputManager"},
    };

    public static void main(String[] args) throws Exception {
        Class.forName("orata.Services", true, Services.class.getClassLoader())
                .getMethod("install")
                .invoke(null);

        Method find = Class.forName("android.os.ServiceManager")
                .getMethod("getService", String.class);
        for (String[] service : SERVICES) {
            Object binder = find.invoke(null, service[0]);
            Object proxy = Class.forName(service[1] + "$Stub")
                    .getMethod("asInterface", Class.forName("android.os.IBinder"))
                    .invoke(null, binder);
            System.out.println(proxy);
        }

        // Jalur framework: `ActivityManager.getService()` memakai cache yang sama.
        Method getService = Class.forName("android.app.ActivityManager")
                .getDeclaredMethod("getService");
        getService.setAccessible(true);
        Object activity = getService.invoke(null);
        System.out.println(activity);
        try {
            Class.forName("android.app.IActivityManager")
                    .getMethod("getCurrentUserId")
                    .invoke(activity);
        } catch (InvocationTargetException e) {
            System.out.println(e.getCause().getMessage());
        }
    }
}
