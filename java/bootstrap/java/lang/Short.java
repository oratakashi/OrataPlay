package java.lang;

public final class Short extends Number implements Comparable<Short> {
    public static final Class<Short> TYPE = (Class<Short>) short[].class.getComponentType();
    public static final short MIN_VALUE = -32768;
    public static final short MAX_VALUE = 32767;

    private final short value;

    public Short(short value) {
        this.value = value;
    }

    public static Short valueOf(short value) {
        return new Short(value);
    }

    public static short parseShort(String text) {
        int value = Integer.parseInt(text);
        if (value < MIN_VALUE || value > MAX_VALUE) {
            throw new NumberFormatException(
                    "Value out of range. Value:\"" + text + "\" Radix:10");
        }
        return (short) value;
    }

    public static String toString(short value) {
        return Integer.toString(value);
    }

    public static int compare(short a, short b) {
        return a - b;
    }

    public static int hashCode(short value) {
        return value;
    }

    public short shortValue() {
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

    public int compareTo(Short other) {
        return compare(value, other.value);
    }

    public boolean equals(Object other) {
        return other instanceof Short && ((Short) other).value == value;
    }

    public int hashCode() {
        return value;
    }

    public String toString() {
        return toString(value);
    }
}
