import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Arrays;

/** Reflection, Runtime, dan System di atas core library asli. */
public class Platform {
    interface Named {
        String name();
    }

    static class Point implements Named {
        static int count = 3;
        public int x;
        private long y;
        double z;
        String label = "p";

        Point() {}

        public Point(int x, long y) {
            if (x < 0) {
                throw new IllegalArgumentException("negatif");
            }
            this.x = x;
            this.y = y;
        }

        public String name() {
            return label + x + "," + y;
        }
    }

    static abstract class Shape {}

    public static void main(String[] args) throws Exception {
        constructors();
        fields();
        methods();
        runtime();
    }

    static void constructors() throws Exception {
        Constructor<Point> two = Point.class.getConstructor(int.class, long.class);
        System.out.println(two.newInstance(2, 5L).name());
        System.out.println(two.newInstance('a', 5).name());
        try {
            two.newInstance(-1, 0L);
        } catch (InvocationTargetException error) {
            System.out.println("dibungkus " + error.getCause().getMessage());
        }
        try {
            two.newInstance("x", 0L);
        } catch (IllegalArgumentException error) {
            System.out.println("tipe salah");
        }
        System.out.println(Point.class.getDeclaredConstructors().length);
        System.out.println(two.getParameterCount() + " " + Modifier.isPublic(two.getModifiers()));
        Point blank = Point.class.getDeclaredConstructor().newInstance();
        System.out.println(blank.name());
        try {
            Shape.class.getDeclaredConstructor().newInstance();
        } catch (InstantiationException error) {
            System.out.println("abstrak");
        }
    }

    static void fields() throws Exception {
        Point point = new Point(4, 9L);
        Field x = Point.class.getField("x");
        System.out.println(x.get(point) + " " + x.getInt(point) + " " + x.getLong(point));
        x.setInt(point, 7);
        System.out.println(point.x + " " + x.getType() + " " + x.getName());
        Field y = Point.class.getDeclaredField("y");
        y.setAccessible(true);
        y.set(point, 11);
        System.out.println(y.get(point) + " " + Modifier.isPrivate(y.getModifiers()));
        Field z = Point.class.getDeclaredField("z");
        z.setDouble(point, 1.5);
        System.out.println(z.get(point));
        Field count = Point.class.getDeclaredField("count");
        System.out.println(count.get(null));
        count.setInt(null, 8);
        System.out.println(Point.count);
        Field label = Point.class.getDeclaredField("label");
        label.set(point, "q");
        System.out.println(point.name());
        try {
            label.set(point, 1);
        } catch (IllegalArgumentException error) {
            System.out.println("tipe salah");
        }
        try {
            x.getBoolean(point);
        } catch (IllegalArgumentException error) {
            System.out.println("bukan boolean");
        }
        try {
            x.get("bukan Point");
        } catch (IllegalArgumentException error) {
            System.out.println("objek salah");
        }
        System.out.println(Point.class.getDeclaredFields().length);
    }

    static void methods() throws Exception {
        Method name = Point.class.getMethod("name");
        System.out.println(name.getName() + " " + name.getReturnType().getSimpleName());
        System.out.println(name.invoke(new Point(1, 2L)));
        System.out.println(Arrays.toString(Point.class.getInterfaces().length == 1
                ? new String[] {Point.class.getInterfaces()[0].getSimpleName()} : null));
        int[] numbers = (int[]) Array.newInstance(int.class, 3);
        System.out.println(numbers.length);
    }

    static void runtime() {
        Runtime runtime = Runtime.getRuntime();
        System.out.println(runtime.maxMemory() >= runtime.totalMemory());
        System.out.println(runtime.totalMemory() >= runtime.freeMemory());
        System.out.println(runtime.freeMemory() > 0);
        System.gc();
        Object lock = new Object();
        synchronized (lock) {
            System.out.println(Thread.holdsLock(lock));
        }
        System.out.println(Thread.holdsLock(lock));
        System.out.println(System.mapLibraryName("orata").contains("orata"));
    }
}
