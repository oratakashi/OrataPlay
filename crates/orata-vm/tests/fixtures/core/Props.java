import java.lang.reflect.Method;

/** Perilaku yang tidak bisa dijawab JVM, jadi `Props.txt` ditulis tangan. */
public class Props {
    static Class<?> properties;

    static Object call(String name, Class<?> type, Object... arguments) throws Exception {
        Class<?> second = type == int.class || type == long.class || type == boolean.class ? type : String.class;
        Method method = arguments.length == 1
                ? properties.getMethod(name, String.class)
                : properties.getMethod(name, String.class, second);
        return method.invoke(null, arguments);
    }

    public static void main(String[] args) throws Exception {
        properties = Class.forName("android.os.SystemProperties");
        System.out.println(call("get", String.class, "ro.product.brand"));
        System.out.println(call("get", String.class, "tidak.ada", "bawaan"));
        System.out.println(call("getInt", int.class, "ro.build.version.sdk", -1));
        System.out.println(call("getInt", int.class, "ro.product.brand", -7));
        System.out.println(call("getLong", long.class, "tidak.ada", 1234567890123L));
        System.out.println(call("getBoolean", boolean.class, "tidak.ada", true));
        call("set", String.class, "orata.uji", "on");
        System.out.println(call("getBoolean", boolean.class, "orata.uji", false));
        unsafeBounds();
        errno();
    }

    /** Pesan errno seperti di Android, dan path di luar folder data ditolak. */
    static void errno() {
        for (String path : new String[] {"tidak-ada", "/etc/hosts", "../luar", "."}) {
            try {
                new java.io.FileInputStream(path).close();
            } catch (java.io.IOException error) {
                System.out.println(error.getMessage());
            }
        }
    }

    /** ART tidak memeriksa batas; VM ini melempar exception. */
    static void unsafeBounds() throws Exception {
        Class<?> type = Class.forName("sun.misc.Unsafe");
        java.lang.reflect.Field field = type.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Object unsafe = field.get(null);
        Method get = type.getMethod("getInt", Object.class, long.class);
        int[] numbers = {5};
        long base = (Integer) type.getMethod("arrayBaseOffset", Class.class).invoke(unsafe, int[].class);
        System.out.println(get.invoke(unsafe, numbers, base));
        for (long offset : new long[] {base + 4, 0, -4, 1L << 32}) {
            try {
                get.invoke(unsafe, numbers, offset);
            } catch (java.lang.reflect.InvocationTargetException error) {
                System.out.println(error.getCause().getClass().getSimpleName());
            }
        }
    }
}
