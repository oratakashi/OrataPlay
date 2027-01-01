package java.util;

public class Arrays {
    private Arrays() {}

    public static <T> List<T> asList(T... values) {
        return new ArrayView<T>(values);
    }

    private static final class ArrayView<E> extends AbstractList<E> implements RandomAccess {
        private final E[] values;

        ArrayView(E[] values) {
            this.values = Objects.requireNonNull(values);
        }

        public int size() {
            return values.length;
        }

        public E get(int index) {
            return values[index];
        }

        public E set(int index, E value) {
            E old = values[index];
            values[index] = value;
            return old;
        }

        public Object[] toArray() {
            return Arrays.copyOf(values, values.length, Object[].class);
        }
    }

    private static void checkRange(int length, int from, int to) {
        if (from > to) {
            throw new IllegalArgumentException("fromIndex(" + from + ") > toIndex(" + to + ")");
        }
        if (from < 0 || to > length) {
            throw new ArrayIndexOutOfBoundsException("Array index out of range: " + (from < 0 ? from : to));
        }
    }

    public static <T> T[] copyOf(T[] source, int length) {
        return (T[]) copyOf(source, length, source.getClass());
    }

    public static <T, U> T[] copyOf(U[] source, int length, Class<? extends T[]> type) {
        T[] copy = (T[]) java.lang.reflect.Array.newInstance(type.getComponentType(), length);
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static <T> T[] copyOfRange(T[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        T[] copy = (T[]) java.lang.reflect.Array.newInstance(source.getClass().getComponentType(), to - from);
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(Object[] target, Object value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(Object[] target, int from, int to, Object value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static int hashCode(Object[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (Object value : values) {
            hash = 31 * hash + Objects.hashCode(value);
        }
        return hash;
    }

    public static boolean equals(Object[] a, Object[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (!Objects.equals(a[i], b[i])) {
                return false;
            }
        }
        return true;
    }

    public static String toString(Object[] values) {
        if (values == null) {
            return "null";
        }
        return new ArrayView<Object>(values).toString();
    }

    public static void sort(Object[] values) {
        sort(values, 0, values.length, null);
    }

    public static <T> void sort(T[] values, Comparator<? super T> order) {
        sort(values, 0, values.length, order);
    }

    /** Merge sort, jadi stabil seperti sort objek di JDK. */
    public static <T> void sort(T[] values, int from, int to, Comparator<? super T> order) {
        checkRange(values.length, from, to);
        if (order == null) {
            order = (Comparator<? super T>) Comparators.Natural.INSTANCE;
        }
        Object[] scratch = new Object[to];
        merge(values, scratch, from, to, (Comparator<Object>) order);
    }

    private static void merge(Object[] values, Object[] scratch, int from, int to, Comparator<Object> order) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle, order);
        merge(values, scratch, middle, to, order);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && order.compare(values[right], scratch[left]) < 0) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static boolean[] copyOf(boolean[] source, int length) {
        boolean[] copy = new boolean[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static boolean[] copyOfRange(boolean[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        boolean[] copy = new boolean[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(boolean[] target, boolean value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(boolean[] target, int from, int to, boolean value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(boolean[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (boolean value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(boolean[] a, boolean[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(boolean[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (boolean value : values) {
            hash = 31 * hash + Boolean.hashCode(value);
        }
        return hash;
    }

    public static byte[] copyOf(byte[] source, int length) {
        byte[] copy = new byte[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static byte[] copyOfRange(byte[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        byte[] copy = new byte[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(byte[] target, byte value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(byte[] target, int from, int to, byte value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(byte[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (byte value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append((int) value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(byte[] a, byte[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(byte[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (byte value : values) {
            hash = 31 * hash + value;
        }
        return hash;
    }

    /** Merge sort; untuk primitif, kestabilan tidak terlihat. */
    public static void sort(byte[] values) {
        merge(values, new byte[values.length], 0, values.length);
    }

    private static void merge(byte[] values, byte[] scratch, int from, int to) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle);
        merge(values, scratch, middle, to);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && values[right] < scratch[left]) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static char[] copyOf(char[] source, int length) {
        char[] copy = new char[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static char[] copyOfRange(char[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        char[] copy = new char[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(char[] target, char value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(char[] target, int from, int to, char value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(char[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (char value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(char[] a, char[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(char[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (char value : values) {
            hash = 31 * hash + value;
        }
        return hash;
    }

    /** Merge sort; untuk primitif, kestabilan tidak terlihat. */
    public static void sort(char[] values) {
        merge(values, new char[values.length], 0, values.length);
    }

    private static void merge(char[] values, char[] scratch, int from, int to) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle);
        merge(values, scratch, middle, to);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && values[right] < scratch[left]) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static short[] copyOf(short[] source, int length) {
        short[] copy = new short[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static short[] copyOfRange(short[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        short[] copy = new short[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(short[] target, short value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(short[] target, int from, int to, short value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(short[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (short value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append((int) value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(short[] a, short[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(short[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (short value : values) {
            hash = 31 * hash + value;
        }
        return hash;
    }

    /** Merge sort; untuk primitif, kestabilan tidak terlihat. */
    public static void sort(short[] values) {
        merge(values, new short[values.length], 0, values.length);
    }

    private static void merge(short[] values, short[] scratch, int from, int to) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle);
        merge(values, scratch, middle, to);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && values[right] < scratch[left]) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static int[] copyOf(int[] source, int length) {
        int[] copy = new int[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static int[] copyOfRange(int[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        int[] copy = new int[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(int[] target, int value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(int[] target, int from, int to, int value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(int[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (int value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(int[] a, int[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(int[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (int value : values) {
            hash = 31 * hash + value;
        }
        return hash;
    }

    /** Merge sort; untuk primitif, kestabilan tidak terlihat. */
    public static void sort(int[] values) {
        merge(values, new int[values.length], 0, values.length);
    }

    private static void merge(int[] values, int[] scratch, int from, int to) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle);
        merge(values, scratch, middle, to);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && values[right] < scratch[left]) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static long[] copyOf(long[] source, int length) {
        long[] copy = new long[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static long[] copyOfRange(long[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        long[] copy = new long[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(long[] target, long value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(long[] target, int from, int to, long value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(long[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (long value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(long[] a, long[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (a[i] != b[i]) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(long[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (long value : values) {
            hash = 31 * hash + Long.hashCode(value);
        }
        return hash;
    }

    /** Merge sort; untuk primitif, kestabilan tidak terlihat. */
    public static void sort(long[] values) {
        merge(values, new long[values.length], 0, values.length);
    }

    private static void merge(long[] values, long[] scratch, int from, int to) {
        if (to - from < 2) {
            return;
        }
        int middle = (from + to) >>> 1;
        merge(values, scratch, from, middle);
        merge(values, scratch, middle, to);
        System.arraycopy(values, from, scratch, from, middle - from);
        int left = from;
        int right = middle;
        int at = from;
        while (left < middle) {
            if (right < to && values[right] < scratch[left]) {
                values[at++] = values[right++];
            } else {
                values[at++] = scratch[left++];
            }
        }
    }

    public static float[] copyOf(float[] source, int length) {
        float[] copy = new float[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static float[] copyOfRange(float[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        float[] copy = new float[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(float[] target, float value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(float[] target, int from, int to, float value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(float[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (float value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(float[] a, float[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (Float.floatToIntBits(a[i]) != Float.floatToIntBits(b[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(float[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (float value : values) {
            hash = 31 * hash + Float.floatToIntBits(value);
        }
        return hash;
    }

    public static double[] copyOf(double[] source, int length) {
        double[] copy = new double[length];
        System.arraycopy(source, 0, copy, 0, Math.min(source.length, length));
        return copy;
    }

    public static double[] copyOfRange(double[] source, int from, int to) {
        checkRange(Math.max(to, source.length), from, to);
        double[] copy = new double[to - from];
        System.arraycopy(source, from, copy, 0, Math.min(source.length - from, to - from));
        return copy;
    }

    public static void fill(double[] target, double value) {
        fill(target, 0, target.length, value);
    }

    public static void fill(double[] target, int from, int to, double value) {
        checkRange(target.length, from, to);
        for (int i = from; i < to; i++) {
            target[i] = value;
        }
    }

    public static String toString(double[] values) {
        if (values == null) {
            return "null";
        }
        StringBuilder out = new StringBuilder("[");
        for (double value : values) {
            if (out.length() > 1) {
                out.append(", ");
            }
            out.append(value);
        }
        return out.append(']').toString();
    }

    public static boolean equals(double[] a, double[] b) {
        if (a == b) {
            return true;
        }
        if (a == null || b == null || a.length != b.length) {
            return false;
        }
        for (int i = 0; i < a.length; i++) {
            if (Double.doubleToLongBits(a[i]) != Double.doubleToLongBits(b[i])) {
                return false;
            }
        }
        return true;
    }

    public static int hashCode(double[] values) {
        if (values == null) {
            return 0;
        }
        int hash = 1;
        for (double value : values) {
            hash = 31 * hash + Double.hashCode(value);
        }
        return hash;
    }
}
