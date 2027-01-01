package demo;

/**
 * Setiap method `public static long` tanpa parameter dijalankan di JVM dan di OrataPlay,
 * lalu hasilnya dibandingkan. Hindari library di luar java/bootstrap.
 */
public class Interp {
    static long mix(long hash, long value) {
        return hash * 1000003L + value;
    }

    public static long intArithmetic() {
        int[] values = {0, 1, -1, 2, 7, -13, 31, 32, 33, 1000003, Integer.MAX_VALUE, Integer.MIN_VALUE};
        long h = 0;
        for (int a : values) {
            for (int b : values) {
                h = mix(h, a + b);
                h = mix(h, a - b);
                h = mix(h, a * b);
                if (b != 0) {
                    h = mix(h, a / b);
                    h = mix(h, a % b);
                }
                h = mix(h, (a & b) ^ (a | b));
                h = mix(h, a << b);
                h = mix(h, a >> b);
                h = mix(h, a >>> b);
            }
            h = mix(h, -a + ~a + (byte) a + (char) a + (short) a);
            h = mix(h, (a + 1000) * 7 - (a / 3) + (100 - a) % 11);
        }
        return h;
    }

    public static long longArithmetic() {
        long[] values = {0, 1, -1, 63, 64, 123456789012345L, Long.MAX_VALUE, Long.MIN_VALUE};
        long h = 0;
        for (long a : values) {
            for (long b : values) {
                h = mix(h, a + b);
                h = mix(h, a - b);
                h = mix(h, a * b);
                if (b != 0) {
                    h = mix(h, a / b);
                    h = mix(h, a % b);
                }
                h = mix(h, (a & b) ^ (a | b));
                h = mix(h, a << (int) b);
                h = mix(h, a >> (int) b);
                h = mix(h, a >>> (int) b);
                h = mix(h, a < b ? -1 : a == b ? 0 : 1);
            }
            h = mix(h, -a + ~a + (int) a);
        }
        return h;
    }

    public static long floatingPoint() {
        double[] values = {0.0, -0.0, 1.5, -2.25, 1e10, -1e30, 1e300, Double.NaN,
            Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY};
        long h = 0;
        for (double a : values) {
            for (double b : values) {
                float x = (float) a;
                float y = (float) b;
                h = mix(h, (long) ((a + b) * 3));
                h = mix(h, (long) (a - b));
                h = mix(h, (long) (a * b));
                h = mix(h, (long) (a / b));
                h = mix(h, (long) (a % b));
                h = mix(h, (int) (x + y));
                h = mix(h, (int) (x - y));
                h = mix(h, (int) (x * y));
                h = mix(h, (int) (x / y));
                h = mix(h, (int) (x % y));
                h = mix(h, (a < b ? 1 : 0) + (a > b ? 2 : 0) + (a == b ? 4 : 0)
                    + (a <= b ? 8 : 0) + (a >= b ? 16 : 0));
                h = mix(h, (x < y ? 1 : 0) + (x > y ? 2 : 0));
            }
            float x = (float) a;
            h = mix(h, (int) a);
            h = mix(h, (long) a);
            h = mix(h, (int) x);
            h = mix(h, (long) x);
            h = mix(h, (int) -a);
            h = mix(h, (int) -x);
            h = mix(h, (long) (double) x);
            h = mix(h, (long) (float) (long) a);
            h = mix(h, (long) (double) (long) a);
            h = mix(h, (long) (float) (int) a);
            h = mix(h, (long) (double) (int) a);
        }
        return h;
    }

    static boolean flag;
    static byte small;
    static char letter;
    static short medium;
    static int number;
    static long wide;
    static float single;
    static double precise;
    static Object reference;
    static final String CONSTANT = "konstan";

    boolean z;
    byte b;
    char c;
    short s;
    int i;
    long j;
    float f;
    double d;
    Interp next;

    public static long fields() {
        flag = true;
        small = -3;
        letter = 40000;
        medium = -30000;
        number = 123456;
        wide = -5_000_000_000L;
        single = 2.5f;
        precise = -0.125;
        reference = CONSTANT;
        long h = flag ? 1 : 0;
        h = mix(h, small);
        h = mix(h, letter);
        h = mix(h, medium);
        h = mix(h, number);
        h = mix(h, wide);
        h = mix(h, (long) (single * 8));
        h = mix(h, (long) (precise * 8));
        h = mix(h, reference == CONSTANT ? 7 : 8);
        Interp o = new Interp();
        o.z = true;
        o.b = -3;
        o.c = 40000;
        o.s = -30000;
        o.i = -7;
        o.j = 1L << 40;
        o.f = 2.5f;
        o.d = 1.25;
        o.next = o;
        h = mix(h, (o.z ? 1 : 0) + o.b + o.c + o.s + o.i);
        h = mix(h, o.j);
        h = mix(h, (long) (o.f * 4 + o.d * 4));
        return mix(h, o.next.next.i);
    }

    public static long arrays() {
        boolean[] z = {true, false, true};
        byte[] b = {1, -2, 3, -4, 5};
        char[] c = {'a', 65535};
        short[] s = {-1, 30000};
        int[] i = {1, 2, 3, 4, 5, 6, 7, 8};
        long[] j = {1L << 50, -1};
        float[] f = {1.5f, -2.5f};
        double[] d = {1e100, -0.5};
        // `new int[5][7]` butuh java.lang.reflect.Array, baru ada di P0-08.
        int[][] grid = new int[5][];
        for (int row = 0; row < grid.length; row++) grid[row] = new int[7];
        String[] names = {"satu", "dua"};
        long h = 0;
        for (boolean v : z) h = mix(h, v ? 1 : 0);
        for (byte v : b) h = mix(h, v);
        for (char v : c) h = mix(h, v);
        for (short v : s) h = mix(h, v);
        for (int v : i) h = mix(h, v);
        for (long v : j) h = mix(h, v);
        for (float v : f) h = mix(h, (long) v);
        for (double v : d) h = mix(h, (long) v);
        grid[4][6] = 9;
        h = mix(h, grid[4][6] + grid.length * grid[0].length);
        h = mix(h, names[0] == "satu" && names[1] == "dua" ? 1 : 0);
        Object[] any = names;
        h = mix(h, any instanceof String[] ? 1 : 0);
        h = mix(h, any instanceof Object[] ? 1 : 0);
        h = mix(h, ((Object) grid) instanceof Object[] ? 1 : 0);
        h = mix(h, ((Object) i) instanceof Object[] ? 1 : 0);
        h = mix(h, ((Object) i) instanceof java.io.Serializable ? 1 : 0);
        return h;
    }

    interface Shape {
        int area();

        default int twice() {
            return area() * 2;
        }
    }

    static abstract class Base implements Shape {
        int side = 3;

        int kind() {
            return 1;
        }

        private int hidden() {
            return 100;
        }

        int viaPrivate() {
            return hidden() + side;
        }
    }

    static class Square extends Base {
        public int area() {
            return side * side;
        }

        int kind() {
            return 10 + super.kind();
        }

        public int twice() {
            return Base.class == null ? 0 : super.twice() + 1;
        }
    }

    static int many(int a, long b, int c, long d, int e, double f, int g) {
        return (int) (a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f + 7 * g);
    }

    int manyInstance(int a, int b, int c, int d, int e, int f) {
        return a - b + c - d + e - f;
    }

    static int depth(int n) {
        return n == 0 ? 0 : 1 + depth(n - 1);
    }

    static long fibonacci(int n) {
        return n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
    }

    public static long invokes() {
        Shape shape = new Square();
        Base base = (Base) shape;
        long h = shape.area();
        h = mix(h, shape.twice());
        h = mix(h, base.kind());
        h = mix(h, base.viaPrivate());
        h = mix(h, many(1, 2, 3, 4, 5, 6.5, 7));
        h = mix(h, new Interp().manyInstance(60, 5, 4, 3, 2, 1));
        h = mix(h, depth(3000));
        h = mix(h, fibonacci(18));
        h = mix(h, shape instanceof Square ? 1 : 0);
        return h;
    }

    public static long switches() {
        long h = 0;
        for (int i = -5; i < 1200; i++) {
            switch (i) {
                case 0: h += 1; break;
                case 1: h += 2; break;
                case 2: h += 3; break;
                case 3: h += 5; break;
                case 5: h += 7; break;
                default: break;
            }
            switch (i) {
                case -3: h += 11; break;
                case 10: h += 13; break;
                case 100: h += 17; break;
                case 1000: h += 19; break;
                default: h += 0; break;
            }
        }
        outer:
        for (int i = 0; i < 20; i++) {
            for (int j = 0; j < 20; j++) {
                if (j > i) continue outer;
                if (i == 15) break outer;
                h = mix(h, i * j);
            }
        }
        return h;
    }

    static class Failure extends RuntimeException {
        final int code;

        Failure(int code) {
            this.code = code;
        }
    }

    static int thrower(int depth) {
        if (depth == 0) {
            throw new Failure(42);
        }
        return thrower(depth - 1);
    }

    static int forever(int n) {
        return forever(n + 1) + 1;
    }

    static class Broken {
        static int value = 1 / zero();

        static int zero() {
            return 0;
        }
    }

    static class Lazy {
        static int runs;
        static final int VALUE;

        static {
            runs++;
            Order.seen = Order.seen * 10 + 2;
            VALUE = 5;
        }
    }

    static class Order {
        static int seen;
    }

    public static long exceptions() {
        long h = 0;
        int[] array = new int[3];
        Object text = "teks";
        Object[] strings = new String[1];
        Interp nothing = null;
        int zero = 0;
        try {
            h += array[3];
        } catch (ArrayIndexOutOfBoundsException e) {
            h = mix(h, 1);
        }
        try {
            array[-1] = 1;
        } catch (IndexOutOfBoundsException e) {
            h = mix(h, 2);
        }
        try {
            h += nothing.i;
        } catch (NullPointerException e) {
            h = mix(h, 3);
        }
        try {
            h += 1 / zero;
        } catch (ArithmeticException e) {
            h = mix(h, 4);
        }
        try {
            h += 1L / zero;
        } catch (ArithmeticException e) {
            h = mix(h, 5);
        }
        try {
            h += ((Interp[]) text).length;
        } catch (ClassCastException e) {
            h = mix(h, 6);
        }
        try {
            strings[0] = new Interp();
        } catch (ArrayStoreException e) {
            h = mix(h, 7);
        }
        try {
            h += new int[zero - 1].length;
        } catch (NegativeArraySizeException e) {
            h = mix(h, 8);
        }
        try {
            thrower(20);
        } catch (Failure e) {
            h = mix(h, e.code);
        }
        try {
            try {
                thrower(1);
            } finally {
                h = mix(h, 9);
            }
        } catch (ArithmeticException e) {
            h = mix(h, -1);
        } catch (RuntimeException e) {
            h = mix(h, 10);
        }
        try {
            try {
                thrower(0);
            } catch (Failure e) {
                throw new RuntimeException("bungkus", e);
            }
        } catch (RuntimeException e) {
            h = mix(h, e.getMessage() == "bungkus" && e.getCause() instanceof Failure ? 11 : -1);
        }
        try {
            forever(0);
        } catch (StackOverflowError e) {
            h = mix(h, 12);
        }
        try {
            h += Broken.value;
        } catch (ExceptionInInitializerError e) {
            h = mix(h, e.getCause() instanceof ArithmeticException ? 13 : -1);
        }
        try {
            h += Broken.value;
        } catch (NoClassDefFoundError e) {
            h = mix(h, 14);
        }
        Order.seen = 1;
        h = mix(h, Lazy.VALUE);
        h = mix(h, Lazy.runs);
        h = mix(h, Order.seen);
        try {
            text.wait();
        } catch (IllegalMonitorStateException e) {
            h = mix(h, 15);
        } catch (InterruptedException e) {
            h = mix(h, -1);
        }
        return h;
    }

    public static long objects() {
        Interp head = null;
        for (int i = 0; i < 2000; i++) {
            Interp node = new Interp();
            node.i = i;
            node.next = head;
            head = node;
        }
        long h = 0;
        for (Interp node = head; node != null; node = node.next) {
            h += node.i;
        }
        // Hash lalu lock, dan lock lalu hash: nilainya tidak boleh berubah.
        Object a = new Object();
        int hash = a.hashCode();
        synchronized (a) {
            synchronized (a) {
                h = mix(h, a.hashCode() == hash ? 1 : 0);
            }
        }
        h = mix(h, a.hashCode() == hash ? 1 : 0);
        Object locked = new Object();
        synchronized (locked) {
            hash = locked.hashCode();
        }
        h = mix(h, locked.hashCode() == hash ? 1 : 0);
        h = mix(h, a.getClass() == Object.class ? 1 : 0);
        h = mix(h, a.equals(a) && !a.equals(head) ? 1 : 0);
        return h;
    }

    static int counter;
    static volatile boolean ready;

    static synchronized void bump() {
        counter++;
    }

    static class Worker extends Thread {
        final Object lock;
        int local;

        Worker(Object lock) {
            this.lock = lock;
        }

        @Override
        public void run() {
            for (int i = 0; i < 20000; i++) {
                bump();
                synchronized (lock) {
                    local++;
                }
            }
        }
    }

    public static long threads() throws InterruptedException {
        counter = 0;
        Object lock = new Object();
        Worker first = new Worker(lock);
        Worker second = new Worker(lock);
        first.start();
        second.start();
        first.join();
        second.join();
        long h = counter;
        h = mix(h, first.local + second.local);
        h = mix(h, first.isAlive() ? 1 : 0);
        try {
            first.start();
        } catch (IllegalThreadStateException e) {
            h = mix(h, 2);
        }
        return mix(h, Thread.currentThread() != null ? 1 : 0);
    }

    static class Box {
        int value;
        boolean full;

        synchronized void put(int next) throws InterruptedException {
            while (full) wait();
            value = next;
            full = true;
            notifyAll();
        }

        synchronized int take() throws InterruptedException {
            while (!full) wait();
            full = false;
            notify();
            return value;
        }
    }

    public static long waitNotify() throws InterruptedException {
        final Box box = new Box();
        Thread producer = new Thread(new Runnable() {
            public void run() {
                try {
                    for (int i = 1; i <= 200; i++) box.put(i);
                } catch (InterruptedException e) {
                    throw new RuntimeException();
                }
            }
        });
        producer.start();
        long h = 0;
        for (int i = 0; i < 200; i++) h = mix(h, box.take());
        producer.join();
        return h;
    }

    /** Interupsi berikutnya baru dikirim sesudah yang sebelumnya diambil, supaya tidak menyatu. */
    static volatile int stage;

    public static long interrupts() throws InterruptedException {
        stage = 0;
        final Object lock = new Object();
        final int[] seen = new int[1];
        Thread sleeper = new Thread(new Runnable() {
            public void run() {
                try {
                    Thread.sleep(60000);
                } catch (InterruptedException e) {
                    seen[0] += 1;
                }
                stage = 1;
                synchronized (lock) {
                    try {
                        lock.wait();
                    } catch (InterruptedException e) {
                        seen[0] += 10;
                    }
                }
                stage = 2;
                while (!Thread.currentThread().isInterrupted()) {
                    Thread.yield();
                }
                seen[0] += Thread.interrupted() ? 100 : 0;
                seen[0] += Thread.interrupted() ? 1000 : 0;
            }
        });
        sleeper.start();
        Thread.sleep(5);
        sleeper.interrupt();
        while (stage < 1) Thread.yield();
        sleeper.interrupt();
        while (stage < 2) Thread.yield();
        sleeper.interrupt();
        sleeper.join();
        // Menunggu dengan batas waktu kembali sendiri.
        synchronized (lock) {
            lock.wait(5);
        }
        return seen[0];
    }

    /** Thread yang sibuk harus menyerahkan lock VM. */
    public static long spinning() throws InterruptedException {
        ready = false;
        Thread setter = new Thread(new Runnable() {
            public void run() {
                ready = true;
            }
        });
        setter.start();
        while (!ready) {
        }
        setter.join();
        Thread daemon = new Thread(new Runnable() {
            public void run() {
                while (true) {
                }
            }
        });
        daemon.setDaemon(true);
        daemon.start();
        return daemon.isDaemon() ? 1 : 0;
    }
}
