package demo;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

/** Setiap method `public static long` tanpa parameter dibandingkan dengan JVM. */
public class Handles {
    private int count;
    private long total;
    private byte small;
    private float ratio;
    private double mean;
    private boolean flag;
    private String text;
    private final int fixed = 7;
    static int shared;
    static long sharedTotal;

    static final VarHandle COUNT, TOTAL, SMALL, RATIO, MEAN, FLAG, TEXT, FIXED, SHARED, SHARED_TOTAL;
    static final VarHandle INTS = MethodHandles.arrayElementVarHandle(int[].class);
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    static final VarHandle BYTES = MethodHandles.arrayElementVarHandle(byte[].class);
    static final VarHandle STRINGS = MethodHandles.arrayElementVarHandle(String[].class);

    static {
        try {
            MethodHandles.Lookup lookup = MethodHandles.lookup();
            COUNT = lookup.findVarHandle(Handles.class, "count", int.class);
            TOTAL = lookup.findVarHandle(Handles.class, "total", long.class);
            SMALL = lookup.findVarHandle(Handles.class, "small", byte.class);
            RATIO = lookup.findVarHandle(Handles.class, "ratio", float.class);
            MEAN = lookup.findVarHandle(Handles.class, "mean", double.class);
            FLAG = lookup.findVarHandle(Handles.class, "flag", boolean.class);
            TEXT = lookup.findVarHandle(Handles.class, "text", String.class);
            FIXED = lookup.findVarHandle(Handles.class, "fixed", int.class);
            SHARED = lookup.findStaticVarHandle(Handles.class, "shared", int.class);
            SHARED_TOTAL = lookup.findStaticVarHandle(Handles.class, "sharedTotal", long.class);
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    static long mix(long hash, long value) {
        return hash * 1000003L + value;
    }

    static long bit(boolean value) {
        return value ? 1 : 0;
    }

    public static long intField() {
        Handles h = new Handles();
        long r = 0;
        COUNT.set(h, Integer.MAX_VALUE);
        r = mix(r, (int) COUNT.get(h));
        r = mix(r, (int) COUNT.getAndAdd(h, 1));
        r = mix(r, (int) COUNT.getVolatile(h));
        COUNT.setVolatile(h, 10);
        r = mix(r, bit(COUNT.compareAndSet(h, 10, 11)));
        r = mix(r, bit(COUNT.compareAndSet(h, 10, 12)));
        r = mix(r, bit(COUNT.weakCompareAndSetPlain(h, 11, 13)));
        r = mix(r, (int) COUNT.compareAndExchange(h, 13, 14));
        r = mix(r, (int) COUNT.compareAndExchange(h, 13, 15));
        r = mix(r, (int) COUNT.getAndSet(h, 0x0f0f));
        r = mix(r, (int) COUNT.getAndBitwiseOr(h, 0x1000));
        r = mix(r, (int) COUNT.getAndBitwiseAnd(h, 0x100f));
        r = mix(r, (int) COUNT.getAndBitwiseXor(h, -1));
        COUNT.setRelease(h, (int) COUNT.getAcquire(h) + 1);
        COUNT.setOpaque(h, (int) COUNT.getOpaque(h) * 3);
        // Hasil yang dibuang tetap menjalankan operasinya.
        COUNT.getAndAdd(h, 5);
        // `long` dari field `int` diperlebar.
        long widened = (long) COUNT.get(h);
        return mix(r, widened + h.count);
    }

    public static long otherFields() {
        Handles h = new Handles();
        long r = 0;
        TOTAL.set(h, -5);
        r = mix(r, (long) TOTAL.getAndAdd(h, Long.MIN_VALUE));
        r = mix(r, bit(TOTAL.compareAndSet(h, Long.MIN_VALUE - 5, 40L)));
        r = mix(r, (long) TOTAL.getAndBitwiseXor(h, -1L));
        r = mix(r, (long) TOTAL.get(h));
        SMALL.set(h, (byte) 127);
        r = mix(r, (byte) SMALL.getAndAdd(h, (byte) 1));
        r = mix(r, (byte) SMALL.get(h));
        r = mix(r, bit(SMALL.compareAndSet(h, (byte) -128, (byte) -1)));
        r = mix(r, h.small);
        RATIO.set(h, 1.5f);
        r = mix(r, (long) ((float) RATIO.getAndAdd(h, 2.25f) * 1000));
        r = mix(r, bit(RATIO.compareAndSet(h, 3.75f, Float.NaN)));
        // CAS membandingkan bit, jadi NaN sama dengan dirinya sendiri.
        r = mix(r, bit(RATIO.compareAndSet(h, Float.NaN, -0.0f)));
        r = mix(r, bit(RATIO.compareAndSet(h, 0.0f, 1f)));
        MEAN.set(h, 2.5f);
        r = mix(r, (long) ((double) MEAN.getAndAdd(h, 10) * 10));
        r = mix(r, (long) ((double) MEAN.get(h) * 10));
        FLAG.set(h, true);
        r = mix(r, bit((boolean) FLAG.getAndBitwiseXor(h, true)));
        r = mix(r, bit((boolean) FLAG.get(h)));
        r = mix(r, bit(FLAG.compareAndSet(h, false, true)));
        return mix(r, bit(h.flag));
    }

    public static long references() {
        Handles h = new Handles();
        String a = "a";
        String b = "bb";
        long r = 0;
        r = mix(r, bit((String) TEXT.get(h) == null));
        r = mix(r, bit(TEXT.compareAndSet(h, null, a)));
        r = mix(r, bit(TEXT.compareAndSet(h, null, b)));
        r = mix(r, bit((String) TEXT.getAndSet(h, b) == a));
        r = mix(r, bit((String) TEXT.compareAndExchange(h, b, a) == b));
        Object seen = TEXT.get(h);
        r = mix(r, bit(seen == a));
        TEXT.setVolatile(h, null);
        return mix(r, bit(h.text == null));
    }

    public static long statics() {
        long r = 0;
        SHARED.set(100);
        r = mix(r, (int) SHARED.getAndAdd(-1));
        r = mix(r, bit(SHARED.compareAndSet(99, 5)));
        r = mix(r, (int) SHARED.get());
        SHARED_TOTAL.setVolatile(1L << 40);
        r = mix(r, (long) SHARED_TOTAL.getAndAdd(3));
        return mix(r, shared + sharedTotal);
    }

    public static long arrays() {
        int[] ints = new int[4];
        byte[] bytes = new byte[2];
        String[] strings = new String[2];
        long r = 0;
        INTS.set(ints, 1, 7);
        r = mix(r, (int) INTS.getAndAdd(ints, 1, 3));
        r = mix(r, bit(INTS.compareAndSet(ints, 1, 10, 20)));
        r = mix(r, (int) INTS.get(ints, 1) + ints[1] + ints[0]);
        byte index = 1;
        BYTES.set(bytes, index, (byte) -1);
        r = mix(r, (byte) BYTES.getAndAdd(bytes, 1, (byte) 3));
        r = mix(r, bytes[1]);
        // Lebih dari lima register: d8 menulis `invoke-polymorphic/range`.
        long[] longs = {5L};
        r = mix(r, bit(LONGS.compareAndSet(longs, 0, 5L, 6L)));
        r = mix(r, (long) LONGS.compareAndExchange(longs, 0, 6L, 1L << 50));
        r = mix(r, longs[0]);
        STRINGS.set(strings, 0, "xyz");
        return mix(r, bit((String) STRINGS.get(strings, 0) == strings[0]) * 10 + bit(strings[1] == null));
    }

    /** Setiap kegagalan menambah satu digit sesuai jenis exception-nya. */
    public static long failures() {
        long r = 0;
        Handles h = new Handles();
        int[] ints = new int[1];
        try {
            FIXED.set(h, 1);
        } catch (UnsupportedOperationException e) {
            r = mix(r, 1);
        }
        try {
            r = mix(r, (int) FIXED.get(h));
            TEXT.getAndAdd(h, "x");
        } catch (UnsupportedOperationException e) {
            r = mix(r, 2);
        }
        try {
            FLAG.getAndAdd(h, true);
        } catch (UnsupportedOperationException e) {
            r = mix(r, 3);
        }
        try {
            RATIO.getAndBitwiseOr(h, 1f);
        } catch (UnsupportedOperationException e) {
            r = mix(r, 4);
        }
        try {
            COUNT.set((Handles) null, 1);
        } catch (NullPointerException e) {
            r = mix(r, 5);
        }
        try {
            INTS.set(ints, 1, 1);
        } catch (ArrayIndexOutOfBoundsException e) {
            r = mix(r, 6);
        }
        try {
            Object other = "no";
            COUNT.set(other, 1);
        } catch (ClassCastException e) {
            r = mix(r, 7);
        }
        try {
            Object number = new Object();
            TEXT.set(h, number);
        } catch (ClassCastException e) {
            r = mix(r, 8);
        }
        try {
            COUNT.set(h, 1L);
        } catch (java.lang.invoke.WrongMethodTypeException e) {
            r = mix(r, 9);
        }
        try {
            MethodHandles.lookup().findVarHandle(Handles.class, "missing", int.class);
        } catch (NoSuchFieldException e) {
            r = mix(r, 10);
        } catch (IllegalAccessException e) {
            r = mix(r, 11);
        }
        try {
            MethodHandles.lookup().findStaticVarHandle(Handles.class, "count", int.class);
        } catch (NoSuchFieldException e) {
            r = mix(r, 12);
        } catch (IllegalAccessException e) {
            r = mix(r, 13);
        }
        try {
            Object[] values = new String[1];
            MethodHandles.arrayElementVarHandle(Object[].class).set(values, 0, new Object());
        } catch (ArrayStoreException e) {
            r = mix(r, 14);
        }
        return r;
    }

    static final class Worker extends Thread {
        private final Handles target;

        Worker(Handles target) {
            this.target = target;
        }

        @Override
        public void run() {
            for (int i = 0; i < 2000; i++) {
                int old;
                do {
                    old = (int) COUNT.getVolatile(target);
                } while (!COUNT.compareAndSet(target, old, old + 1));
                TOTAL.getAndAdd(target, 2L);
            }
        }
    }

    public static long threads() throws InterruptedException {
        Handles h = new Handles();
        Worker a = new Worker(h);
        Worker b = new Worker(h);
        a.start();
        b.start();
        a.join();
        b.join();
        return h.count * 100000L + h.total;
    }
}
