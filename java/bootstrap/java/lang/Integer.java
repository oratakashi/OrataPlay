package java.lang;

public final class Integer extends Number implements Comparable<Integer> {
    public static final Class<Integer> TYPE = (Class<Integer>) int[].class.getComponentType();
    public static final int MIN_VALUE = 0x80000000;
    public static final int MAX_VALUE = 0x7fffffff;
    private static final Integer[] CACHE = new Integer[256];

    private final int value;

    public Integer(int value) {
        this.value = value;
    }

    public static Integer valueOf(int value) {
        if (value < -128 || value > 127) {
            return new Integer(value);
        }
        Integer cached = CACHE[value + 128];
        if (cached == null) {
            cached = new Integer(value);
            CACHE[value + 128] = cached;
        }
        return cached;
    }

    public static Integer valueOf(String text) {
        return valueOf(parseInt(text, 10));
    }

    public static int parseInt(String text) {
        return parseInt(text, 10);
    }

    public static int parseInt(String text, int radix) {
        long value = Long.parseLong(text, radix);
        if (value < MIN_VALUE || value > MAX_VALUE) {
            throw NumberFormatException.forInput(text, radix);
        }
        return (int) value;
    }

    public static String toString(int value) {
        return Long.toString(value, 10);
    }

    public static String toString(int value, int radix) {
        return Long.toString(value, radix);
    }

    public static String toHexString(int value) {
        return Long.toUnsigned(value & 0xffffffffL, 4);
    }

    public static String toOctalString(int value) {
        return Long.toUnsigned(value & 0xffffffffL, 3);
    }

    public static String toBinaryString(int value) {
        return Long.toUnsigned(value & 0xffffffffL, 1);
    }

    public static int compare(int a, int b) {
        return a < b ? -1 : (a == b ? 0 : 1);
    }

    public static int signum(int value) {
        return (value >> 31) | (-value >>> 31);
    }

    public static int bitCount(int value) {
        return Long.bitCount(value & 0xffffffffL);
    }

    public static int numberOfLeadingZeros(int value) {
        int zeros = 32;
        for (; value != 0; value >>>= 1) {
            zeros--;
        }
        return zeros;
    }

    public static int numberOfTrailingZeros(int value) {
        return value == 0 ? 32 : 31 - numberOfLeadingZeros(value & -value);
    }

    public static int highestOneBit(int value) {
        return value & (MIN_VALUE >>> numberOfLeadingZeros(value));
    }

    public static int rotateLeft(int value, int distance) {
        return (value << distance) | (value >>> -distance);
    }

    public static int rotateRight(int value, int distance) {
        return (value >>> distance) | (value << -distance);
    }

    public static int sum(int a, int b) {
        return a + b;
    }

    public static int max(int a, int b) {
        return Math.max(a, b);
    }

    public static int min(int a, int b) {
        return Math.min(a, b);
    }

    public static int hashCode(int value) {
        return value;
    }

    public int intValue() {
        return value;
    }

    public long longValue() {
        return value;
    }

    public float floatValue() {
        return value;
    }

    public double doubleValue() {
        return value;
    }

    public int compareTo(Integer other) {
        return compare(value, other.value);
    }

    public boolean equals(Object other) {
        return other instanceof Integer && ((Integer) other).value == value;
    }

    public int hashCode() {
        return value;
    }

    public String toString() {
        return toString(value);
    }
}
