package java.lang;

public final class Byte extends Number implements Comparable<Byte> {
    public static final Class<Byte> TYPE = (Class<Byte>) byte[].class.getComponentType();
    public static final byte MIN_VALUE = -128;
    public static final byte MAX_VALUE = 127;

    private final byte value;

    public Byte(byte value) {
        this.value = value;
    }

    public static Byte valueOf(byte value) {
        return new Byte(value);
    }

    public static byte parseByte(String text) {
        int value = Integer.parseInt(text);
        if (value < MIN_VALUE || value > MAX_VALUE) {
            throw new NumberFormatException(
                    "Value out of range. Value:\"" + text + "\" Radix:10");
        }
        return (byte) value;
    }

    public static String toString(byte value) {
        return Integer.toString(value);
    }

    public static int compare(byte a, byte b) {
        return a - b;
    }

    public static int hashCode(byte value) {
        return value;
    }

    public byte byteValue() {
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

    public int compareTo(Byte other) {
        return compare(value, other.value);
    }

    public boolean equals(Object other) {
        return other instanceof Byte && ((Byte) other).value == value;
    }

    public int hashCode() {
        return value;
    }

    public String toString() {
        return toString(value);
    }
}
