import java.lang.reflect.Field;

/** Proses aplikasi dari `ActivityThread` sampai `Application.onCreate` (P2-07). */
public class Launch implements Runnable {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = Launch.class.getClassLoader();
        Field bound = Class.forName("orata.ActivityManager", true, loader)
                .getDeclaredField("bound");
        bound.setAccessible(true);
        bound.set(null, new Launch());
        Class.forName("orata.AppMain", true, loader)
                .getMethod("main", String[].class)
                .invoke(null, (Object) new String[0]);
    }

    @Override
    public void run() {
        try {
            Object application = Class.forName("android.app.ActivityThread")
                    .getMethod("currentApplication")
                    .invoke(null);
            System.out.println(application.getClass().getName());
            System.out.println(application.getClass()
                    .getMethod("getPackageName")
                    .invoke(application));
            System.exit(0);
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }
}
