package java.lang;

public final class Boolean implements java.io.Serializable, Comparable<Boolean> {
    public static final Class<Boolean> TYPE = (Class<Boolean>) boolean[].class.getComponentType();
    public static final Boolean TRUE = new Boolean(true);
    public static final Boolean FALSE = new Boolean(false);

    private final boolean value;

    public Boolean(boolean value) {
        this.value = value;
    }

    public static Boolean valueOf(boolean value) {
        return value ? TRUE : FALSE;
    }

    public static boolean parseBoolean(String text) {
        return "true".equalsIgnoreCase(text);
    }

    public static String toString(boolean value) {
        return value ? "true" : "false";
    }

    public static int compare(boolean a, boolean b) {
        return a == b ? 0 : (a ? 1 : -1);
    }

    public static int hashCode(boolean value) {
        return value ? 1231 : 1237;
    }

    public boolean booleanValue() {
        return value;
    }

    public int compareTo(Boolean other) {
        return compare(value, other.value);
    }

    public boolean equals(Object other) {
        return other instanceof Boolean && ((Boolean) other).value == value;
    }

    public int hashCode() {
        return hashCode(value);
    }

    public String toString() {
        return toString(value);
    }
}
