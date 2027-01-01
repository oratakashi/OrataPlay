package java.lang;

public abstract class Enum<E extends Enum<E>> implements Comparable<E>, java.io.Serializable {
    private final String name;
    private final int ordinal;

    protected Enum(String name, int ordinal) {
        this.name = name;
        this.ordinal = ordinal;
    }

    public final String name() {
        return name;
    }

    public final int ordinal() {
        return ordinal;
    }

    public final int compareTo(E other) {
        return ordinal - other.ordinal();
    }

    public final boolean equals(Object other) {
        return this == other;
    }

    public final int hashCode() {
        return super.hashCode();
    }

    public String toString() {
        return name;
    }

    public final Class<E> getDeclaringClass() {
        Class<?> type = getClass();
        Class<?> parent = type.getSuperclass();
        return (Class<E>) (parent == Enum.class ? type : parent);
    }

    private static native Enum<?> find(Class<?> type, String name);

    public static <T extends Enum<T>> T valueOf(Class<T> type, String name) {
        if (name == null) {
            throw new NullPointerException("Name is null");
        }
        return (T) find(type, name);
    }
}
