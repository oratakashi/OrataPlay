package java.lang;

public final class Long extends Number implements Comparable<Long> {
    public static final Class<Long> TYPE = (Class<Long>) long[].class.getComponentType();
    public static final long MIN_VALUE = 0x8000000000000000L;
    public static final long MAX_VALUE = 0x7fffffffffffffffL;
    private static final Long[] CACHE = new Long[256];

    private final long value;

    public Long(long value) {
        this.value = value;
    }

    public static Long valueOf(long value) {
        if (value < -128 || value > 127) {
            return new Long(value);
        }
        Long cached = CACHE[(int) value + 128];
        if (cached == null) {
            cached = new Long(value);
            CACHE[(int) value + 128] = cached;
        }
        return cached;
    }

    public static long parseLong(String text) {
        return parseLong(text, 10);
    }

    public static long parseLong(String text, int radix) {
        if (text == null) {
            throw new NumberFormatException("Cannot parse null string: null");
        }
        int length = text.length();
        boolean negative = length > 0 && text.charAt(0) == '-';
        int start = negative || (length > 0 && text.charAt(0) == '+') ? 1 : 0;
        if (start == length) {
            throw NumberFormatException.forInput(text, radix);
        }
        // Dikumpulkan sebagai negatif supaya MIN_VALUE tidak meluap.
        long result = 0;
        for (int i = start; i < length; i++) {
            int digit = Character.digit(text.charAt(i), radix);
            if (digit < 0 || result < MIN_VALUE / radix || result * radix < MIN_VALUE + digit) {
                throw NumberFormatException.forInput(text, radix);
            }
            result = result * radix - digit;
        }
        if (!negative && result == MIN_VALUE) {
            throw NumberFormatException.forInput(text, radix);
        }
        return negative ? result : -result;
    }

    public static String toString(long value) {
        return toString(value, 10);
    }

    public static String toString(long value, int radix) {
        if (radix < Character.MIN_RADIX || radix > Character.MAX_RADIX) {
            radix = 10;
        }
        char[] digits = new char[65];
        int at = digits.length;
        long rest = value < 0 ? value : -value;
        do {
            digits[--at] = Character.forDigit((int) -(rest % radix), radix);
            rest /= radix;
        } while (rest != 0);
        if (value < 0) {
            digits[--at] = '-';
        }
        return String.fromChars(digits, at, digits.length - at);
    }

    /** Untuk radix pangkat dua: `shift` bit per digit. */
    static String toUnsigned(long value, int shift) {
        char[] digits = new char[64];
        int at = digits.length;
        do {
            digits[--at] = Character.forDigit((int) value & ((1 << shift) - 1), 1 << shift);
            value >>>= shift;
        } while (value != 0);
        return String.fromChars(digits, at, digits.length - at);
    }

    public static String toHexString(long value) {
        return toUnsigned(value, 4);
    }

    public static String toBinaryString(long value) {
        return toUnsigned(value, 1);
    }

    public static int compare(long a, long b) {
        return a < b ? -1 : (a == b ? 0 : 1);
    }

    public static int signum(long value) {
        return (int) ((value >> 63) | (-value >>> 63));
    }

    public static int bitCount(long value) {
        int count = 0;
        for (; value != 0; value &= value - 1) {
            count++;
        }
        return count;
    }

    public static long sum(long a, long b) {
        return a + b;
    }

    public static int hashCode(long value) {
        return (int) (value ^ (value >>> 32));
    }

    public int intValue() {
        return (int) value;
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

    public int compareTo(Long other) {
        return compare(value, other.value);
    }

    public boolean equals(Object other) {
        return other instanceof Long && ((Long) other).value == value;
    }

    public int hashCode() {
        return hashCode(value);
    }

    public String toString() {
        return toString(value);
    }
}
